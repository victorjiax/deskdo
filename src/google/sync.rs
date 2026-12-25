use crate::google::auth::{self, StoredTokens};
use crate::google::calendar::GoogleCalendarClient;
use crate::google::tasks::GoogleTasksClient;
use crate::model::{
    CalendarEvent, CalendarInfo, PendingOp, PendingOpRecord, TaskItem, TaskList, TaskPriority,
};
use crate::platform;
use chrono::{Duration, NaiveDate, NaiveTime, Utc};
use reqwest::Client;
use std::collections::{HashMap, HashSet};
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub struct SyncRequestContext {
    pub client_id: String,
    pub client_secret: String,
    pub calendar_read_only: bool,
    pub hidden_calendar_ids: HashSet<String>,
    pub anchor_date: NaiveDate,
    pub local_priorities: HashMap<String, TaskPriority>,
    pub local_quadrants: HashMap<String, crate::model::TaskQuadrant>,
    pub local_reminder_times: HashMap<String, NaiveTime>,
    pub pending_ops: Vec<PendingOpRecord>,
}

#[derive(Debug)]
pub enum SyncCommand {
    SignIn(SyncRequestContext),
    SignOut,
    SyncNow(SyncRequestContext),
}

#[derive(Debug)]
pub struct SyncSnapshot {
    pub account_email: Option<String>,
    pub task_lists: Vec<TaskList>,
    pub tasks: Vec<TaskItem>,
    pub calendars: Vec<CalendarInfo>,
    pub events: Vec<CalendarEvent>,
    pub remaining_pending_ops: Vec<PendingOpRecord>,
    pub synced_at: chrono::DateTime<Utc>,
}

#[derive(Debug)]
pub enum SyncEvent {
    StatusAuthenticating,
    StatusSyncing,
    SignedIn,
    SignedOut,
    SyncSucceeded(SyncSnapshot),
    SyncFailed(String),
    Offline(String),
}

/// Spawns the background Tokio sync worker and returns the command sender + event receiver.
pub fn spawn_sync_worker(
    repaint_cb: std::sync::Arc<dyn Fn() + Send + Sync>,
) -> (
    mpsc::UnboundedSender<SyncCommand>,
    std::sync::mpsc::Receiver<SyncEvent>,
) {
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<SyncCommand>();
    let (ev_tx, ev_rx) = std::sync::mpsc::channel::<SyncEvent>();

    std::thread::Builder::new()
        .name("deskdo-sync".to_string())
        .stack_size(1024 * 1024)
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("failed to start tokio runtime");

            rt.block_on(async move {
                // Lazy HTTP/TLS client so idle/demo mode allocates zero rustls root-store memory
                let mut http_slot: Option<Client> = None;
                fn get_http(slot: &mut Option<Client>) -> &Client {
                    slot.get_or_insert_with(|| {
                        Client::builder()
                            .user_agent("DeskDo/0.1 (Pure-Rust Windows Google Calendar & Tasks Client)")
                            .timeout(std::time::Duration::from_secs(20))
                            .pool_max_idle_per_host(1)
                            .build()
                            .expect("failed to build reqwest client")
                    })
                }

                let emit = |ev: SyncEvent| {
                    let _ = ev_tx.send(ev);
                    repaint_cb();
                };

                while let Some(cmd) = cmd_rx.recv().await {
                    match cmd {
                        SyncCommand::SignIn(ctx) => {
                            emit(SyncEvent::StatusAuthenticating);
                            let http = get_http(&mut http_slot);
                            match auth::sign_in_interactive(
                                http,
                                &ctx.client_id,
                                &ctx.client_secret,
                                ctx.calendar_read_only,
                            )
                            .await
                            {
                                Ok(tokens) => {
                                    if let Err(e) = platform::save_oauth_tokens(&tokens) {
                                        emit(SyncEvent::SyncFailed(format!(
                                            "Failed to save token to credential store: {e}"
                                        )));
                                        continue;
                                    }
                                    emit(SyncEvent::SignedIn);
                                    emit(SyncEvent::StatusSyncing);
                                    match perform_full_sync(http, &ctx, tokens).await {
                                        Ok(snap) => emit(SyncEvent::SyncSucceeded(snap)),
                                        Err(e) => emit(classify_error(e)),
                                    }
                                }
                                Err(e) => emit(SyncEvent::SyncFailed(e.to_string())),
                            }
                        }
                        SyncCommand::SignOut => {
                            if let Ok(Some(tokens)) = platform::load_oauth_tokens() {
                                let http = get_http(&mut http_slot);
                                if let Some(rt) = tokens.refresh_token.as_deref() {
                                    auth::revoke_token(http, rt).await;
                                } else {
                                    auth::revoke_token(http, &tokens.access_token).await;
                                }
                            }
                            let _ = platform::delete_oauth_tokens();
                            http_slot = None;
                            emit(SyncEvent::SignedOut);
                        }
                        SyncCommand::SyncNow(ctx) => {
                            let tokens = match platform::load_oauth_tokens() {
                                Ok(Some(t)) => t,
                                Ok(None) => {
                                    emit(SyncEvent::SyncFailed(
                                        "Not signed in to Google yet.".to_string(),
                                    ));
                                    continue;
                                }
                                Err(e) => {
                                    emit(SyncEvent::SyncFailed(format!(
                                        "Credential read error: {e}"
                                    )));
                                    continue;
                                }
                            };
                            emit(SyncEvent::StatusSyncing);
                            let http = get_http(&mut http_slot);
                            match perform_full_sync(http, &ctx, tokens).await {
                                Ok(snap) => emit(SyncEvent::SyncSucceeded(snap)),
                                Err(e) => emit(classify_error(e)),
                            }
                        }
                    }
                }
            });
        })
        .expect("failed to spawn deskdo-sync thread");

    (cmd_tx, ev_rx)
}

fn classify_error(err: String) -> SyncEvent {
    let lower = err.to_lowercase();
    if lower.contains("dns")
        || lower.contains("connect")
        || lower.contains("timed out")
        || lower.contains("network")
    {
        SyncEvent::Offline(err)
    } else {
        SyncEvent::SyncFailed(err)
    }
}

async fn ensure_fresh_tokens(
    http: &Client,
    ctx: &SyncRequestContext,
    tokens: StoredTokens,
) -> Result<StoredTokens, String> {
    if !tokens.is_expired_or_expiring() {
        return Ok(tokens);
    }
    let refreshed =
        auth::refresh_access_token(http, &ctx.client_id, &ctx.client_secret, &tokens)
            .await
            .map_err(|e| e.to_string())?;
    let _ = platform::save_oauth_tokens(&refreshed);
    Ok(refreshed)
}

async fn perform_full_sync(
    http: &Client,
    ctx: &SyncRequestContext,
    tokens: StoredTokens,
) -> Result<SyncSnapshot, String> {
    let tokens = ensure_fresh_tokens(http, ctx, tokens).await?;
    let tasks_api = GoogleTasksClient::new(http, &tokens.access_token);
    let cal_api = GoogleCalendarClient::new(http, &tokens.access_token);

    // 1. Flush offline pending operations in FIFO order, remapping temporary local IDs.
    let mut list_id_map: HashMap<String, String> = HashMap::new();
    let mut task_id_map: HashMap<String, String> = HashMap::new();
    let mut remaining_pending_ops = Vec::new();

    for mut rec in ctx.pending_ops.clone() {
        let res: Result<(), String> = match &rec.op {
            PendingOp::CreateList { local_id, title } => {
                match tasks_api.create_task_list(title).await {
                    Ok(created) => {
                        list_id_map.insert(local_id.clone(), created.id);
                        Ok(())
                    }
                    Err(e) => Err(e.to_string()),
                }
            }
            PendingOp::CreateTask {
                local_id,
                list_id,
                title,
                notes,
                due_date,
                parent_id,
            } => {
                let real_list = list_id_map
                    .get(list_id)
                    .map(String::as_str)
                    .unwrap_or(list_id);
                let real_parent = parent_id
                    .as_ref()
                    .map(|p| task_id_map.get(p).map(String::as_str).unwrap_or(p));
                match tasks_api
                    .create_task(real_list, title, notes.as_deref(), *due_date, real_parent)
                    .await
                {
                    Ok(real_id) => {
                        task_id_map.insert(local_id.clone(), real_id);
                        Ok(())
                    }
                    Err(e) => Err(e.to_string()),
                }
            }
            PendingOp::UpdateTask {
                list_id,
                task_id,
                title,
                notes,
                due_date,
                status,
            } => {
                let real_list = list_id_map
                    .get(list_id)
                    .map(String::as_str)
                    .unwrap_or(list_id);
                let real_task = task_id_map
                    .get(task_id)
                    .map(String::as_str)
                    .unwrap_or(task_id);
                tasks_api
                    .update_task(
                        real_list,
                        real_task,
                        title,
                        notes.as_deref(),
                        *due_date,
                        *status,
                    )
                    .await
                    .map_err(|e| e.to_string())
            }
            PendingOp::DeleteTask { list_id, task_id } => {
                let real_list = list_id_map
                    .get(list_id)
                    .map(String::as_str)
                    .unwrap_or(list_id);
                let real_task = task_id_map
                    .get(task_id)
                    .map(String::as_str)
                    .unwrap_or(task_id);
                tasks_api
                    .delete_task(real_list, real_task)
                    .await
                    .map_err(|e| e.to_string())
            }
            PendingOp::CreateCalendarEvent {
                local_id: _,
                calendar_id,
                summary,
                description,
                start_date,
                start_time,
                end_time,
                all_day,
            } => {
                if ctx.calendar_read_only {
                    Err("Calendar is in read-only scope mode".to_string())
                } else {
                    cal_api
                        .create_event(
                            calendar_id,
                            summary,
                            description.as_deref(),
                            *start_date,
                            *start_time,
                            *end_time,
                            *all_day,
                        )
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                }
            }
        };

        if let Err(err_msg) = res {
            rec.attempts += 1;
            rec.last_error = Some(err_msg);
            if rec.attempts < 5 {
                remaining_pending_ops.push(rec);
            }
        }
    }

    // 2. Pull all Google Tasks lists and tasks
    let task_lists = tasks_api
        .list_task_lists()
        .await
        .map_err(|e| e.to_string())?;
    let mut all_tasks = Vec::new();
    for list in &task_lists {
        let mut items = tasks_api
            .list_tasks(
                &list.id,
                &ctx.local_priorities,
                &ctx.local_quadrants,
                &ctx.local_reminder_times,
            )
            .await
            .map_err(|e| e.to_string())?;
        all_tasks.append(&mut items);
    }

    // 3. Pull Google Calendars and events in a 4-month window around anchor_date
    let calendars = cal_api
        .list_calendars()
        .await
        .map_err(|e| e.to_string())?;
    let account_email = calendars
        .iter()
        .find(|c| c.primary)
        .map(|c| c.id.clone());

    let anchor_dt = ctx
        .anchor_date
        .and_hms_opt(0, 0, 0)
        .unwrap()
        .and_utc();
    let time_min = anchor_dt - Duration::days(45);
    let time_max = anchor_dt + Duration::days(90);

    let mut all_events = Vec::new();
    for cal in &calendars {
        if ctx.hidden_calendar_ids.contains(&cal.id) {
            continue;
        }
        match cal_api.list_events(cal, time_min, time_max).await {
            Ok(mut evs) => all_events.append(&mut evs),
            Err(e) => tracing::warn!("Skipping calendar {}: {e}", cal.summary),
        }
    }
    all_events.sort_by(|a, b| {
        a.start_date
            .cmp(&b.start_date)
            .then_with(|| a.all_day.cmp(&b.all_day).reverse())
            .then_with(|| a.start_time.cmp(&b.start_time))
    });

    Ok(SyncSnapshot {
        account_email,
        task_lists,
        tasks: all_tasks,
        calendars,
        events: all_events,
        remaining_pending_ops,
        synced_at: Utc::now(),
    })
}
