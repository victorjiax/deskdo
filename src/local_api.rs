use crate::model::{CalendarEvent, HabitItem, TaskItem, TaskList};
use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

/// Lightweight read-only snapshot mirrored from UI state so local REST & MCP queries respond
/// in < 1 ms without blocking the UI thread.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LocalApiSnapshot {
    pub version: String,
    pub task_lists: Vec<TaskList>,
    pub tasks: Vec<TaskItem>,
    pub events: Vec<CalendarEvent>,
    #[serde(default)]
    pub habits: Vec<HabitItem>,
    #[serde(default)]
    pub weekly_markdown: String,
    pub pomodoro_running: bool,
    pub pomodoro_remaining_secs: u64,
    pub pomodoro_task_title: Option<String>,
}

/// Write commands sent from localhost REST API or MCP `tools/call` back to the main UI thread.
#[derive(Debug, Clone)]
pub enum LocalApiCommand {
    AddTask {
        text: String,
        list_id: Option<String>,
    },
    CompleteTask {
        task_id: String,
    },
    AddEvent {
        summary: String,
        date: String,
        start_time: Option<String>,
        end_time: Option<String>,
        description: Option<String>,
    },
    ToggleHabit {
        habit_id: String,
        date: Option<String>,
    },
    StartPomodoro {
        task_id: Option<String>,
    },
    PausePomodoro,
}

/// Handle to the optional localhost-only (`127.0.0.1`) HTTP REST + MCP JSON-RPC 2.0 server.
/// Dropping or calling `stop()` cleanly shuts down the listener and frees its background thread.
pub struct LocalApiServer {
    pub port: u16,
    pub token: String,
    pub snapshot: Arc<RwLock<LocalApiSnapshot>>,
    stop_flag: Arc<AtomicBool>,
}

impl LocalApiServer {
    pub fn start(
        port: u16,
        token: String,
        initial_snapshot: LocalApiSnapshot,
        repaint_cb: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<(Self, std::sync::mpsc::Receiver<LocalApiCommand>), String> {
        let port = port.max(1024);
        let addr = format!("127.0.0.1:{port}");
        let listener =
            std::net::TcpListener::bind(&addr).map_err(|e| format!("无法绑定 {addr}：{e}"))?;

        let snapshot = Arc::new(RwLock::new(initial_snapshot));
        let snap_bg = Arc::clone(&snapshot);
        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<LocalApiCommand>();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_bg = Arc::clone(&stop_flag);
        let token_bg = token.clone();

        std::thread::Builder::new()
            .name("deskdo-local-api".to_string())
            .stack_size(512 * 1024)
            .spawn(move || {
                tracing::info!("Local REST/MCP API listening on http://127.0.0.1:{port} (blocking, 0 idle wakeups)");
                while !stop_bg.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((mut stream, _peer)) => {
                            if stop_bg.load(Ordering::Acquire) {
                                break;
                            }
                            let _ =
                                stream.set_read_timeout(Some(std::time::Duration::from_secs(3)));
                            let _ =
                                stream.set_write_timeout(Some(std::time::Duration::from_secs(3)));
                            let raw_bytes = read_full_http_request(&mut stream);
                            if !raw_bytes.is_empty() {
                                let raw = String::from_utf8_lossy(&raw_bytes);
                                let (status, body) = handle_http_request(
                                    &raw,
                                    &token_bg,
                                    &snap_bg,
                                    &cmd_tx,
                                    &repaint_cb,
                                );
                                let response = format!(
                                    "HTTP/1.1 {status}\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: http://127.0.0.1\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Authorization, Content-Type\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                    body.len(),
                                    body
                                );
                                let _ = stream.write_all(response.as_bytes());
                                let _ = stream.flush();
                            }
                        }
                        Err(_) => {
                            if stop_bg.load(Ordering::Acquire) {
                                break;
                            }
                            std::thread::sleep(std::time::Duration::from_millis(120));
                        }
                    }
                }
                tracing::info!("Local REST/MCP API stopped");
            })
            .map_err(|e| format!("启动本地 API 线程失败：{e}"))?;

        Ok((
            Self {
                port,
                token,
                snapshot,
                stop_flag,
            },
            cmd_rx,
        ))
    }

    pub fn update_snapshot(&self, next: LocalApiSnapshot) {
        if let Ok(mut guard) = self.snapshot.write() {
            *guard = next;
        }
    }

    fn signal_shutdown(&self) {
        self.stop_flag.store(true, Ordering::Release);
        // Wake blocking listener.accept() instantaneously without polling timers
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], self.port));
        let _ = std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(80));
    }

    pub fn stop(self) {
        self.signal_shutdown();
    }
}

impl Drop for LocalApiServer {
    fn drop(&mut self) {
        self.signal_shutdown();
    }
}

/// Reads an HTTP/1.1 request across multiple TCP packets until `\r\n\r\n` + `Content-Length`
/// bytes arrive (capped at 64 KB so a misbehaving local client can never grow memory unboundedly).
fn read_full_http_request(stream: &mut std::net::TcpStream) -> Vec<u8> {
    const MAX_REQ_BYTES: usize = 64 * 1024;
    let mut data: Vec<u8> = Vec::with_capacity(2048);
    let mut chunk = [0u8; 4096];
    let mut header_end: Option<usize> = None;
    let mut expected_total: Option<usize> = None;

    while data.len() < MAX_REQ_BYTES {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                let remaining = MAX_REQ_BYTES - data.len();
                data.extend_from_slice(&chunk[..n.min(remaining)]);

                if header_end.is_none() {
                    if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                        let end = pos + 4;
                        header_end = Some(end);
                        let head_str = String::from_utf8_lossy(&data[..pos]);
                        let content_len = head_str
                            .lines()
                            .skip(1)
                            .find_map(|line| {
                                let (k, v) = line.split_once(':')?;
                                if k.trim().eq_ignore_ascii_case("content-length") {
                                    v.trim().parse::<usize>().ok()
                                } else {
                                    None
                                }
                            })
                            .unwrap_or(0)
                            .min(MAX_REQ_BYTES.saturating_sub(end));
                        expected_total = Some(end + content_len);
                    }
                }
                if let Some(total) = expected_total {
                    if data.len() >= total {
                        break;
                    }
                }
            }
            Err(_) => break,
        }
    }
    data
}

/// Pure function processing an HTTP/1.1 request against the snapshot and command queue (also directly unit-testable).
pub fn handle_http_request(
    raw_http: &str,
    expected_token: &str,
    snapshot: &Arc<RwLock<LocalApiSnapshot>>,
    cmd_tx: &std::sync::mpsc::Sender<LocalApiCommand>,
    repaint: &Arc<dyn Fn() + Send + Sync>,
) -> (&'static str, String) {
    let mut sections = raw_http.splitn(2, "\r\n\r\n");
    let head = sections.next().unwrap_or("");
    let body = sections.next().unwrap_or("").trim();
    let mut lines = head.lines();
    let req_line = lines.next().unwrap_or("");
    let mut req_parts = req_line.split_whitespace();
    let method = req_parts.next().unwrap_or("");
    let path = req_parts.next().unwrap_or("").split('?').next().unwrap_or("");

    if method == "OPTIONS" {
        return ("204 No Content", String::new());
    }

    // Health check does not require token
    if method == "GET" && path == "/api/v1/health" {
        let ver = snapshot
            .read()
            .map(|s| s.version.clone())
            .unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string());
        return (
            "200 OK",
            json!({ "ok": true, "app": "DeskDo", "version": ver }).to_string(),
        );
    }

    // Verify Bearer token if configured
    let trimmed_token = expected_token.trim();
    if !trimmed_token.is_empty() {
        let mut authorized = false;
        for h in lines {
            if let Some((k, v)) = h.split_once(':') {
                if k.trim().eq_ignore_ascii_case("authorization") {
                    let provided = v.trim().strip_prefix("Bearer ").unwrap_or(v.trim());
                    if provided == trimmed_token {
                        authorized = true;
                        break;
                    }
                }
            }
        }
        if !authorized {
            return (
                "401 Unauthorized",
                json!({ "error": "Missing or invalid Bearer token" }).to_string(),
            );
        }
    }

    let snap = snapshot.read().map(|s| s.clone()).unwrap_or_default();

    // MCP JSON-RPC 2.0 endpoint
    if method == "POST" && path == "/mcp" {
        return handle_mcp_jsonrpc(body, &snap, cmd_tx, repaint);
    }

    match (method, path) {
        ("GET", "/api/v1/today") => {
            let today = Local::now().date_naive();
            let tasks: Vec<&TaskItem> = snap
                .tasks
                .iter()
                .filter(|t| !t.deleted && (t.due_date == Some(today) || t.is_overdue(today)))
                .collect();
            let events: Vec<&CalendarEvent> = snap
                .events
                .iter()
                .filter(|e| e.occurs_on(today))
                .collect();
            (
                "200 OK",
                json!({
                    "date": today.format("%Y-%m-%d").to_string(),
                    "tasks": tasks,
                    "events": events,
                    "pomodoro": {
                        "running": snap.pomodoro_running,
                        "remaining_secs": snap.pomodoro_remaining_secs,
                        "task_title": snap.pomodoro_task_title,
                    }
                })
                .to_string(),
            )
        }
        ("GET", "/api/v1/tasks") => {
            let tasks: Vec<&TaskItem> = snap.tasks.iter().filter(|t| !t.deleted).collect();
            ("200 OK", json!({ "tasks": tasks, "lists": snap.task_lists }).to_string())
        }
        ("POST", "/api/v1/tasks") => {
            let parsed: Value = serde_json::from_str(body).unwrap_or(Value::Null);
            let text = parsed
                .get("text")
                .or_else(|| parsed.get("title"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if text.is_empty() {
                return (
                    "400 Bad Request",
                    json!({ "error": "Field 'text' or 'title' is required" }).to_string(),
                );
            }
            let list_id = parsed
                .get("list_id")
                .and_then(Value::as_str)
                .map(String::from);
            let _ = cmd_tx.send(LocalApiCommand::AddTask {
                text: text.clone(),
                list_id,
            });
            repaint();
            ("201 Created", json!({ "ok": true, "queued": text }).to_string())
        }
        ("POST", p) if p.starts_with("/api/v1/tasks/") && p.ends_with("/complete") => {
            let id = p
                .trim_start_matches("/api/v1/tasks/")
                .trim_end_matches("/complete")
                .trim_matches('/');
            if id.is_empty() {
                return ("400 Bad Request", json!({ "error": "Invalid task_id" }).to_string());
            }
            let _ = cmd_tx.send(LocalApiCommand::CompleteTask {
                task_id: id.to_string(),
            });
            repaint();
            ("200 OK", json!({ "ok": true, "completed_task_id": id }).to_string())
        }
        ("GET", "/api/v1/events") => ("200 OK", json!({ "events": snap.events }).to_string()),
        ("POST", "/api/v1/events") => {
            let parsed: Value = serde_json::from_str(body).unwrap_or(Value::Null);
            let summary = parsed
                .get("summary")
                .or_else(|| parsed.get("title"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let date = parsed
                .get("date")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| Local::now().date_naive().format("%Y-%m-%d").to_string());
            if summary.is_empty() {
                return (
                    "400 Bad Request",
                    json!({ "error": "Field 'summary' is required" }).to_string(),
                );
            }
            let start_time = parsed
                .get("start_time")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let end_time = parsed
                .get("end_time")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let description = parsed
                .get("description")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let _ = cmd_tx.send(LocalApiCommand::AddEvent {
                summary: summary.clone(),
                date: date.clone(),
                start_time,
                end_time,
                description,
            });
            repaint();
            (
                "201 Created",
                json!({ "ok": true, "queued_event": summary, "date": date }).to_string(),
            )
        }
        ("GET", "/api/v1/habits") => ("200 OK", json!({ "habits": snap.habits }).to_string()),
        ("POST", p) if p.starts_with("/api/v1/habits/") && p.ends_with("/toggle") => {
            let id = p
                .trim_start_matches("/api/v1/habits/")
                .trim_end_matches("/toggle")
                .trim_matches('/');
            if id.is_empty() {
                return ("400 Bad Request", json!({ "error": "Invalid habit_id" }).to_string());
            }
            let parsed: Value = serde_json::from_str(body).unwrap_or(Value::Null);
            let date = parsed
                .get("date")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let _ = cmd_tx.send(LocalApiCommand::ToggleHabit {
                habit_id: id.to_string(),
                date,
            });
            repaint();
            ("200 OK", json!({ "ok": true, "habit_id": id }).to_string())
        }
        ("GET", "/api/v1/weekly-report") => (
            "200 OK",
            json!({ "markdown": snap.weekly_markdown }).to_string(),
        ),
        ("POST", "/api/v1/pomodoro/start") => {
            let parsed: Value = serde_json::from_str(body).unwrap_or(Value::Null);
            let task_id = parsed
                .get("task_id")
                .and_then(Value::as_str)
                .map(String::from);
            let _ = cmd_tx.send(LocalApiCommand::StartPomodoro { task_id });
            repaint();
            ("200 OK", json!({ "ok": true, "state": "running" }).to_string())
        }
        ("POST", "/api/v1/pomodoro/pause") => {
            let _ = cmd_tx.send(LocalApiCommand::PausePomodoro);
            repaint();
            ("200 OK", json!({ "ok": true, "state": "paused" }).to_string())
        }
        _ => ("404 Not Found", json!({ "error": "Endpoint not found" }).to_string()),
    }
}

fn handle_mcp_jsonrpc(
    body: &str,
    snap: &LocalApiSnapshot,
    cmd_tx: &std::sync::mpsc::Sender<LocalApiCommand>,
    repaint: &Arc<dyn Fn() + Send + Sync>,
) -> (&'static str, String) {
    let Ok(req) = serde_json::from_str::<Value>(body) else {
        return (
            "400 Bad Request",
            json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32700, "message": "Parse error" }
            })
            .to_string(),
        );
    };
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");

    let result = match method {
        "initialize" => json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "deskdo", "version": env!("CARGO_PKG_VERSION") }
        }),
        "notifications/initialized" => json!({}),
        "tools/list" => json!({
            "tools": [
                {
                    "name": "get_today",
                    "description": "Get today's tasks, overdue tasks, calendar events, and Pomodoro status from DeskDo.",
                    "inputSchema": { "type": "object", "properties": {} }
                },
                {
                    "name": "list_tasks",
                    "description": "List all non-deleted tasks in DeskDo.",
                    "inputSchema": { "type": "object", "properties": { "only_active": { "type": "boolean" } } }
                },
                {
                    "name": "add_task",
                    "description": "Quick-add a task using natural language (supports date, time, !q1-q4, !high, #list).",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "text": { "type": "string", "description": "Task title or NLP quick-add string" },
                            "list_id": { "type": "string" }
                        },
                        "required": ["text"]
                    }
                },
                {
                    "name": "complete_task",
                    "description": "Mark a task completed by task_id.",
                    "inputSchema": {
                        "type": "object",
                        "properties": { "task_id": { "type": "string" } },
                        "required": ["task_id"]
                    }
                },
                {
                    "name": "list_events",
                    "description": "List calendar events, optionally filtered by date (YYYY-MM-DD).",
                    "inputSchema": {
                        "type": "object",
                        "properties": { "date": { "type": "string", "description": "Optional YYYY-MM-DD filter" } }
                    }
                },
                {
                    "name": "add_event",
                    "description": "Create a calendar event in DeskDo (syncs to Google Calendar if connected).",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "summary": { "type": "string" },
                            "date": { "type": "string", "description": "YYYY-MM-DD (defaults to today)" },
                            "start_time": { "type": "string", "description": "Optional HH:MM" },
                            "end_time": { "type": "string", "description": "Optional HH:MM" },
                            "description": { "type": "string" }
                        },
                        "required": ["summary"]
                    }
                },
                {
                    "name": "list_habits",
                    "description": "List daily habits and their check-in dates.",
                    "inputSchema": { "type": "object", "properties": {} }
                },
                {
                    "name": "toggle_habit",
                    "description": "Toggle daily habit check-in for today or a specified YYYY-MM-DD date.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "habit_id": { "type": "string" },
                            "date": { "type": "string", "description": "Optional YYYY-MM-DD" }
                        },
                        "required": ["habit_id"]
                    }
                },
                {
                    "name": "get_weekly_report",
                    "description": "Return DeskDo's weekly Markdown report of completed tasks, focus minutes, and habits.",
                    "inputSchema": { "type": "object", "properties": {} }
                },
                {
                    "name": "start_pomodoro",
                    "description": "Start a DeskDo Pomodoro focus session, optionally bound to a task_id.",
                    "inputSchema": {
                        "type": "object",
                        "properties": { "task_id": { "type": "string" } }
                    }
                }
            ]
        }),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or(Value::Null);
            let tool_name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(Value::Null);
            let text_payload = match tool_name {
                "get_today" => {
                    let today = Local::now().date_naive();
                    let tasks: Vec<&TaskItem> = snap
                        .tasks
                        .iter()
                        .filter(|t| !t.deleted && (t.due_date == Some(today) || t.is_overdue(today)))
                        .collect();
                    let events: Vec<&CalendarEvent> = snap
                        .events
                        .iter()
                        .filter(|e| e.occurs_on(today))
                        .collect();
                    json!({
                        "date": today.format("%Y-%m-%d").to_string(),
                        "tasks": tasks,
                        "events": events,
                        "pomodoro_running": snap.pomodoro_running
                    })
                    .to_string()
                }
                "list_tasks" => {
                    let only_active = args
                        .get("only_active")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let tasks: Vec<&TaskItem> = snap
                        .tasks
                        .iter()
                        .filter(|t| !t.deleted && (!only_active || t.is_active()))
                        .collect();
                    json!({ "count": tasks.len(), "tasks": tasks }).to_string()
                }
                "add_task" => {
                    let text = args
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let list_id = args.get("list_id").and_then(Value::as_str).map(String::from);
                    if text.is_empty() {
                        json!({ "ok": false, "error": "text is required" }).to_string()
                    } else {
                        let _ = cmd_tx.send(LocalApiCommand::AddTask {
                            text: text.clone(),
                            list_id,
                        });
                        repaint();
                        json!({ "ok": true, "queued": text }).to_string()
                    }
                }
                "complete_task" => {
                    let task_id = args
                        .get("task_id")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    if task_id.is_empty() {
                        json!({ "ok": false, "error": "task_id is required" }).to_string()
                    } else {
                        let _ = cmd_tx.send(LocalApiCommand::CompleteTask {
                            task_id: task_id.clone(),
                        });
                        repaint();
                        json!({ "ok": true, "completed_task_id": task_id }).to_string()
                    }
                }
                "list_events" => {
                    let date_filter = args
                        .get("date")
                        .and_then(Value::as_str)
                        .and_then(|s| chrono::NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok());
                    let events: Vec<&CalendarEvent> = snap
                        .events
                        .iter()
                        .filter(|e| date_filter.is_none_or(|d| e.occurs_on(d)))
                        .collect();
                    json!({ "count": events.len(), "events": events }).to_string()
                }
                "add_event" => {
                    let summary = args
                        .get("summary")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let date = args
                        .get("date")
                        .and_then(Value::as_str)
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| Local::now().date_naive().format("%Y-%m-%d").to_string());
                    if summary.is_empty() {
                        json!({ "ok": false, "error": "summary is required" }).to_string()
                    } else {
                        let start_time = args
                            .get("start_time")
                            .and_then(Value::as_str)
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty());
                        let end_time = args
                            .get("end_time")
                            .and_then(Value::as_str)
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty());
                        let description = args
                            .get("description")
                            .and_then(Value::as_str)
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty());
                        let _ = cmd_tx.send(LocalApiCommand::AddEvent {
                            summary: summary.clone(),
                            date: date.clone(),
                            start_time,
                            end_time,
                            description,
                        });
                        repaint();
                        json!({ "ok": true, "queued_event": summary, "date": date }).to_string()
                    }
                }
                "list_habits" => json!({ "count": snap.habits.len(), "habits": snap.habits }).to_string(),
                "toggle_habit" => {
                    let habit_id = args
                        .get("habit_id")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let date = args
                        .get("date")
                        .and_then(Value::as_str)
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                    if habit_id.is_empty() {
                        json!({ "ok": false, "error": "habit_id is required" }).to_string()
                    } else {
                        let _ = cmd_tx.send(LocalApiCommand::ToggleHabit {
                            habit_id: habit_id.clone(),
                            date,
                        });
                        repaint();
                        json!({ "ok": true, "habit_id": habit_id }).to_string()
                    }
                }
                "get_weekly_report" => {
                    json!({ "markdown": snap.weekly_markdown }).to_string()
                }
                "start_pomodoro" => {
                    let task_id = args.get("task_id").and_then(Value::as_str).map(String::from);
                    let _ = cmd_tx.send(LocalApiCommand::StartPomodoro { task_id });
                    repaint();
                    json!({ "ok": true, "pomodoro": "started" }).to_string()
                }
                other => json!({ "error": format!("Unknown tool: {other}") }).to_string(),
            };
            json!({
                "content": [{ "type": "text", "text": text_payload }]
            })
        }
        other => {
            return (
                "200 OK",
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": { "code": -32601, "message": format!("Method not found: {other}") }
                })
                .to_string(),
            );
        }
    };

    (
        "200 OK",
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": result
        })
        .to_string(),
    )
}
