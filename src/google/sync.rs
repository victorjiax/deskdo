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
    pub proxy_url: String,
    pub google_api_mirror_url: String,
    pub calendar_read_only: bool,
    pub hidden_calendar_ids: HashSet<String>,
    pub anchor_date: NaiveDate,
    pub local_priorities: HashMap<String, TaskPriority>,
    pub local_quadrants: HashMap<String, crate::model::TaskQuadrant>,
    pub local_reminder_times: HashMap<String, NaiveTime>,
    pub local_pinned_ids: HashSet<String>,
    pub local_estimates: HashMap<String, u32>,
    pub local_focused_minutes: HashMap<String, u32>,
    pub pending_ops: Vec<PendingOpRecord>,
}

#[derive(Debug)]
pub enum SyncCommand {
    SignIn(SyncRequestContext),
    SignOut {
        proxy_url: String,
    },
    SyncNow(SyncRequestContext),
    SyncIcsFeeds {
        proxy_url: String,
        subscriptions: Vec<crate::config::IcsSubscription>,
    },
    FetchWeather {
        proxy_url: String,
        auto_location: bool,
        city_name: String,
        latitude: Option<f64>,
        longitude: Option<f64>,
    },
    SearchWeatherCities {
        proxy_url: String,
        query: String,
        is_zh: bool,
    },
    CheckForUpdate {
        proxy_url: String,
        github_proxy_url: String,
        manual: bool,
    },
    DownloadUpdate {
        proxy_url: String,
        github_proxy_url: String,
        info: crate::updater::ReleaseInfo,
        staging_dir: std::path::PathBuf,
    },
    SyncDav {
        proxy_url: String,
        dav: crate::config::DavConfig,
        local_cache: Box<crate::model::CachedData>,
    },
    DiscoverCalDavCalendars {
        proxy_url: String,
        dav: crate::config::DavConfig,
    },
}

#[derive(Debug)]
pub struct SyncSnapshot {
    pub account_email: Option<String>,
    pub tasks_ok: bool,
    pub cal_ok: bool,
    pub via_mirror: bool,
    pub task_lists: Vec<TaskList>,
    pub tasks: Vec<TaskItem>,
    pub calendars: Vec<CalendarInfo>,
    pub events: Vec<CalendarEvent>,
    pub sent_op_ids: HashSet<String>,
    pub remaining_pending_ops: Vec<PendingOpRecord>,
    pub synced_at: chrono::DateTime<Utc>,
    /// Non-fatal partial warning (e.g. Tasks synced OK, Calendar API not enabled yet).
    pub warning: Option<String>,
}

#[derive(Debug)]
pub enum SyncEvent {
    StatusAuthenticating,
    StatusSyncing,
    SignedIn,
    SignedOut,
    SyncSucceeded(SyncSnapshot),
    IcsSynced {
        events: Vec<CalendarEvent>,
        warning: Option<String>,
    },
    DavSyncSucceeded(Box<crate::dav::DavSyncOutcome>),
    DavSyncFailed(String),
    CalDavCalendarsDiscovered(Result<Vec<crate::dav::CalDavCalendarChoice>, String>),
    WeatherFetched(crate::weather::WeatherSnapshot),
    WeatherFailed(String),
    WeatherCitiesFound(Vec<crate::weather::CitySearchResult>),
    UpdateChecked {
        info: crate::updater::ReleaseInfo,
        manual: bool,
    },
    UpdateDownloadProgress {
        downloaded: u64,
        total: Option<u64>,
        via_proxy: bool,
    },
    UpdateDownloaded {
        info: crate::updater::ReleaseInfo,
        staged_path: std::path::PathBuf,
    },
    UpdateFailed {
        message: String,
        manual: bool,
    },
    SyncFailed(String),
    Offline(String),
}

/// Returns `true` when the proxy string specifies a SOCKS scheme (not compiled into DeskDo to
/// keep the single-file binary lean; users should specify their local HTTP proxy port instead).
pub fn is_unsupported_socks_proxy(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    lower.starts_with("socks://")
        || lower.starts_with("socks4://")
        || lower.starts_with("socks4a://")
        || lower.starts_with("socks5://")
        || lower.starts_with("socks5h://")
        || lower.starts_with("socks=")
}

pub fn resolve_effective_proxy(manual_proxy: &str) -> Option<String> {
    let trimmed = manual_proxy.trim();
    if !trimmed.is_empty() {
        if is_unsupported_socks_proxy(trimmed) {
            tracing::warn!(
                "Ignoring unsupported SOCKS manual proxy '{trimmed}'; please use HTTP proxy port (e.g. http://127.0.0.1:7890)"
            );
        } else if trimmed.contains("://") {
            return Some(trimmed.to_string());
        } else {
            return Some(format!("http://{trimmed}"));
        }
    }
    platform::detect_system_proxy().filter(|p| !is_unsupported_socks_proxy(p))
}

fn build_http_client(proxy: Option<&str>) -> Client {
    let mut builder = Client::builder()
        .user_agent(concat!(
            "DeskDo/",
            env!("CARGO_PKG_VERSION"),
            " (Pure-Rust Windows Google Calendar & Tasks Client)"
        ))
        .connect_timeout(std::time::Duration::from_secs(8))
        .timeout(std::time::Duration::from_secs(25))
        .pool_max_idle_per_host(1);

    if let Some(proxy_url) = proxy {
        match reqwest::Proxy::all(proxy_url) {
            Ok(p) => {
                tracing::info!("Using HTTP proxy for Google APIs: {proxy_url}");
                builder = builder.proxy(p);
            }
            Err(e) => {
                tracing::warn!("Invalid proxy URL '{proxy_url}': {e}");
            }
        }
    }

    builder.build().expect("failed to build reqwest client")
}

/// Short-backoff retry schedule (in seconds) when local `pending_ops` fail to push due to a transient
/// network error: 30s -> 2m -> 5m, then returns `None` to fall back to the periodic 30-min sync.
pub fn next_pending_op_retry_delay_secs(attempt: u32) -> Option<u64> {
    match attempt {
        0 => Some(30),
        1 => Some(120),
        2 => Some(300),
        _ => None,
    }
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
                // Lazy HTTP/TLS client that dynamically tracks Windows System Proxy / manual proxy
                let mut http_slot: Option<(Option<String>, Client)> = None;
                let mut direct_http_slot: Option<Client> = None;
                // Remember when personal Google API mirror succeeded so subsequent syncs skip the
                // 8s blocked-direct probe until proxy or mirror URL changes.
                let mut prefer_mirror = false;
                let mut last_mirror_url = String::new();
                fn get_http<'a>(
                    slot: &'a mut Option<(Option<String>, Client)>,
                    manual_proxy: &str,
                ) -> (&'a Client, bool, bool) {
                    let effective = resolve_effective_proxy(manual_proxy);
                    let has_proxy = effective.is_some();
                    let proxy_changed = match slot {
                        Some((prev, _)) => *prev != effective,
                        None => false,
                    };
                    if slot.is_none() || proxy_changed {
                        let client = build_http_client(effective.as_deref());
                        *slot = Some((effective, client));
                    }
                    (&slot.as_ref().unwrap().1, has_proxy, proxy_changed)
                }
                fn get_direct_http(slot: &mut Option<Client>) -> &Client {
                    slot.get_or_insert_with(|| build_http_client(None))
                }

                let emit = |ev: SyncEvent| {
                    let _ = ev_tx.send(ev);
                    repaint_cb();
                };

                let mut pending_cmds: std::collections::VecDeque<SyncCommand> =
                    std::collections::VecDeque::new();

                loop {
                    let next_cmd = if let Some(c) = pending_cmds.pop_front() {
                        c
                    } else if http_slot.is_some() || direct_http_slot.is_some() {
                        match tokio::time::timeout(
                            std::time::Duration::from_secs(120),
                            cmd_rx.recv(),
                        )
                        .await
                        {
                            Ok(Some(c)) => c,
                            Ok(None) => break,
                            Err(_) => {
                                // Idle for 2 minutes: release rustls root store & TLS buffers!
                                http_slot = None;
                                direct_http_slot = None;
                                platform::trim_process_working_set();
                                continue;
                            }
                        }
                    } else {
                        match cmd_rx.recv().await {
                            Some(c) => c,
                            None => break,
                        }
                    };
                    match next_cmd {
                        SyncCommand::SignIn(ctx) => {
                            tracing::info!("Sync worker: SignIn requested");
                            emit(SyncEvent::StatusAuthenticating);
                            let (http, _, proxy_changed) = get_http(&mut http_slot, &ctx.proxy_url);
                            if proxy_changed || ctx.google_api_mirror_url.trim() != last_mirror_url {
                                prefer_mirror = false;
                                last_mirror_url = ctx.google_api_mirror_url.trim().to_string();
                            }
                            let direct_opt = if auth::resolve_google_endpoints(&ctx.google_api_mirror_url).is_some() {
                                Some(get_direct_http(&mut direct_http_slot))
                            } else {
                                None
                            };
                            match auth::sign_in_interactive_with_mirror(
                                http,
                                direct_opt,
                                &ctx.client_id,
                                &ctx.client_secret,
                                ctx.calendar_read_only,
                                &ctx.google_api_mirror_url,
                            )
                            .await
                            {
                                Ok(tokens) => {
                                    tracing::info!("Google OAuth sign-in succeeded");
                                    if let Err(e) = platform::save_oauth_tokens(&tokens) {
                                        tracing::error!("Failed to save OAuth tokens: {e}");
                                        emit(SyncEvent::SyncFailed(format!(
                                            "保存登录凭据失败：{e}"
                                        )));
                                        continue;
                                    }
                                    emit(SyncEvent::SignedIn);
                                    emit(SyncEvent::StatusSyncing);
                                    let res = perform_full_sync_with_fallback(
                                        http,
                                        &mut direct_http_slot,
                                        &ctx,
                                        tokens,
                                        &mut prefer_mirror,
                                    )
                                    .await;
                                    match res {
                                        Ok(snap) => {
                                            tracing::info!(
                                                "Initial sync succeeded (lists={}, tasks={}, events={}, via_mirror={})",
                                                snap.task_lists.len(),
                                                snap.tasks.len(),
                                                snap.events.len(),
                                                snap.via_mirror
                                            );
                                            emit(SyncEvent::SyncSucceeded(snap));
                                        }
                                        Err(e) => {
                                            tracing::warn!("Initial sync failed: {e}");
                                            emit(classify_error(e));
                                        }
                                    }
                                }
                                Err(e) => {
                                    tracing::warn!("Google OAuth sign-in failed: {e}");
                                    emit(classify_error(e.to_string()));
                                }
                            }
                        }
                        SyncCommand::SignOut { proxy_url } => {
                            tracing::info!("Sync worker: SignOut requested");
                            if let Ok(Some(tokens)) = platform::load_oauth_tokens() {
                                let (http, _, _) = get_http(&mut http_slot, &proxy_url);
                                if let Some(rt) = tokens.refresh_token.as_deref() {
                                    auth::revoke_token(http, rt).await;
                                } else {
                                    auth::revoke_token(http, &tokens.access_token).await;
                                }
                            }
                            let _ = platform::delete_oauth_tokens();
                            http_slot = None;
                            direct_http_slot = None;
                            prefer_mirror = false;
                            emit(SyncEvent::SignedOut);
                        }
                        SyncCommand::SyncNow(mut ctx) => {
                            // Coalesce any stacked SyncNow commands into the latest snapshot while
                            // preserving non-SyncNow commands in order (prevents rapid-click API storms).
                            let mut coalesced = 0usize;
                            while let Ok(extra) = cmd_rx.try_recv() {
                                match extra {
                                    SyncCommand::SyncNow(newer) => {
                                        ctx = newer;
                                        coalesced += 1;
                                    }
                                    other => pending_cmds.push_back(other),
                                }
                            }
                            tracing::info!(
                                "Sync worker: SyncNow requested (pending_ops={}, coalesced={})",
                                ctx.pending_ops.len(),
                                coalesced
                            );
                            let tokens = match platform::load_oauth_tokens() {
                                Ok(Some(t)) => t,
                                Ok(None) => {
                                    tracing::warn!("SyncNow skipped: no saved OAuth tokens");
                                    emit(SyncEvent::SyncFailed(
                                        "尚未登录 Google 账号。".to_string(),
                                    ));
                                    continue;
                                }
                                Err(e) => {
                                    tracing::error!("Failed to load OAuth tokens: {e}");
                                    emit(SyncEvent::SyncFailed(format!(
                                        "读取登录凭据失败：{e}"
                                    )));
                                    continue;
                                }
                            };
                            emit(SyncEvent::StatusSyncing);
                            let (http, _, proxy_changed) = get_http(&mut http_slot, &ctx.proxy_url);
                            if proxy_changed || ctx.google_api_mirror_url.trim() != last_mirror_url {
                                prefer_mirror = false;
                                last_mirror_url = ctx.google_api_mirror_url.trim().to_string();
                            }
                            match perform_full_sync_with_fallback(
                                http,
                                &mut direct_http_slot,
                                &ctx,
                                tokens,
                                &mut prefer_mirror,
                            )
                            .await
                            {
                                Ok(snap) => {
                                    tracing::info!(
                                        "Sync succeeded (lists={}, tasks={}, events={}, via_mirror={}, warning={:?})",
                                        snap.task_lists.len(),
                                        snap.tasks.len(),
                                        snap.events.len(),
                                        snap.via_mirror,
                                        snap.warning
                                    );
                                    emit(SyncEvent::SyncSucceeded(snap));
                                }
                                Err(e) => {
                                    tracing::warn!("Sync failed: {e}");
                                    emit(classify_error(e));
                                }
                            }
                        }
                        SyncCommand::SyncIcsFeeds {
                            proxy_url,
                            subscriptions,
                        } => {
                            let enabled: Vec<_> = subscriptions
                                .into_iter()
                                .filter(|s| s.enabled && !s.url.trim().is_empty())
                                .collect();
                            if enabled.is_empty() {
                                emit(SyncEvent::IcsSynced {
                                    events: Vec::new(),
                                    warning: None,
                                });
                                continue;
                            }
                            let (http, has_proxy, proxy_changed) =
                                get_http(&mut http_slot, &proxy_url);
                            if proxy_changed {
                                prefer_mirror = false;
                            }
                            let mut all_events = Vec::new();
                            let mut warns = Vec::new();
                            for sub in enabled {
                                let normalized = crate::model::ics::normalize_ics_url(&sub.url);
                                let url = normalized.as_str();
                                let cal_id = format!("ics:{}", sub.id);
                                let raw_res: Result<String, String> = if url.starts_with("http://")
                                    || url.starts_with("https://")
                                {
                                    let first = match http.get(url).send().await {
                                        Ok(resp) if resp.status().is_success() => {
                                            resp.text().await.map_err(|e| e.to_string())
                                        }
                                        Ok(resp) => Err(format!("HTTP {}", resp.status())),
                                        Err(e) => Err(e.to_string()),
                                    };
                                    match first {
                                        Err(e) if has_proxy && is_transport_error(&e) => {
                                            let direct = get_direct_http(&mut direct_http_slot);
                                            match direct.get(url).send().await {
                                                Ok(resp) if resp.status().is_success() => {
                                                    resp.text().await.map_err(|e2| e2.to_string())
                                                }
                                                Ok(resp) => Err(format!("HTTP {}", resp.status())),
                                                Err(e2) => Err(e2.to_string()),
                                            }
                                        }
                                        other => other,
                                    }
                                } else {
                                    let path = url.strip_prefix("file://").unwrap_or(url);
                                    std::fs::read_to_string(path).map_err(|e| e.to_string())
                                };
                                match raw_res {
                                    Ok(text) => {
                                        let parsed = crate::model::ics::parse_ics_events(
                                            &text,
                                            &cal_id,
                                            &sub.color_hex,
                                        );
                                        tracing::info!(
                                            "ICS feed '{}' loaded {} events",
                                            sub.name,
                                            parsed.len()
                                        );
                                        all_events.extend(parsed);
                                    }
                                    Err(e) => {
                                        tracing::warn!("ICS feed '{}' failed: {e}", sub.name);
                                        warns.push(format!("{}: {e}", sub.name));
                                    }
                                }
                            }
                            emit(SyncEvent::IcsSynced {
                                events: all_events,
                                warning: if warns.is_empty() {
                                    None
                                } else {
                                    Some(warns.join("；"))
                                },
                            });
                        }
                        SyncCommand::FetchWeather {
                            proxy_url,
                            auto_location,
                            city_name,
                            latitude,
                            longitude,
                        } => {
                            let (http, has_proxy, proxy_changed) =
                                get_http(&mut http_slot, &proxy_url);
                            if proxy_changed {
                                prefer_mirror = false;
                            }
                            let mut active_client = http;
                            let resolved = if !auto_location {
                                if let (Some(lat), Some(lon)) = (latitude, longitude) {
                                    Ok((
                                        if city_name.trim().is_empty() {
                                            "Local".to_string()
                                        } else {
                                            city_name
                                        },
                                        lat,
                                        lon,
                                    ))
                                } else {
                                    match crate::weather::detect_location_by_ip(active_client).await {
                                        Ok(loc) => Ok(loc),
                                        Err(e) if has_proxy && is_transport_error(&e) => {
                                            active_client = get_direct_http(&mut direct_http_slot);
                                            crate::weather::detect_location_by_ip(active_client).await
                                        }
                                        Err(e) => Err(e),
                                    }
                                }
                            } else {
                                match crate::weather::detect_location_by_ip(active_client).await {
                                    Ok(loc) => Ok(loc),
                                    Err(e) => {
                                        if has_proxy && is_transport_error(&e) {
                                            active_client = get_direct_http(&mut direct_http_slot);
                                            match crate::weather::detect_location_by_ip(active_client).await {
                                                Ok(loc) => Ok(loc),
                                                Err(e2) => {
                                                    if let (Some(lat), Some(lon)) = (latitude, longitude) {
                                                        Ok((city_name, lat, lon))
                                                    } else {
                                                        Err(e2)
                                                    }
                                                }
                                            }
                                        } else if let (Some(lat), Some(lon)) = (latitude, longitude) {
                                            Ok((city_name, lat, lon))
                                        } else {
                                            Err(e)
                                        }
                                    }
                                }
                            };
                            match resolved {
                                Ok((city, lat, lon)) => {
                                    let wres = crate::weather::fetch_weather(
                                        active_client,
                                        city.clone(),
                                        lat,
                                        lon,
                                    )
                                    .await;
                                    let wres = match wres {
                                        Err(e) if has_proxy && is_transport_error(&e) => {
                                            let direct = get_direct_http(&mut direct_http_slot);
                                            crate::weather::fetch_weather(direct, city, lat, lon).await
                                        }
                                        other => other,
                                    };
                                    match wres {
                                        Ok(snap) => emit(SyncEvent::WeatherFetched(snap)),
                                        Err(e) => emit(SyncEvent::WeatherFailed(e)),
                                    }
                                }
                                Err(e) => emit(SyncEvent::WeatherFailed(e)),
                            }
                        }
                        SyncCommand::SearchWeatherCities {
                            proxy_url,
                            query,
                            is_zh,
                        } => {
                            let (http, has_proxy, proxy_changed) =
                                get_http(&mut http_slot, &proxy_url);
                            if proxy_changed {
                                prefer_mirror = false;
                            }
                            let res = match crate::weather::search_cities(http, &query, is_zh).await {
                                Err(e) if has_proxy && is_transport_error(&e) => {
                                    let direct = get_direct_http(&mut direct_http_slot);
                                    crate::weather::search_cities(direct, &query, is_zh).await
                                }
                                other => other,
                            };
                            match res {
                                Ok(list) => emit(SyncEvent::WeatherCitiesFound(list)),
                                Err(e) => emit(SyncEvent::WeatherFailed(e)),
                            }
                        }
                        SyncCommand::CheckForUpdate {
                            proxy_url,
                            github_proxy_url,
                            manual,
                        } => {
                            let (http, has_proxy, proxy_changed) =
                                get_http(&mut http_slot, &proxy_url);
                            if proxy_changed {
                                prefer_mirror = false;
                            }
                            let first = crate::updater::check_latest_release(
                                http,
                                &github_proxy_url,
                                env!("CARGO_PKG_VERSION"),
                            )
                            .await;
                            let res = match first {
                                Err(ref msg) if has_proxy && is_transport_error(msg) => {
                                    tracing::warn!(
                                        "Update check failed via proxy ({msg}); retrying direct connection"
                                    );
                                    let direct = get_direct_http(&mut direct_http_slot);
                                    crate::updater::check_latest_release(
                                        direct,
                                        &github_proxy_url,
                                        env!("CARGO_PKG_VERSION"),
                                    )
                                    .await
                                }
                                other => other,
                            };
                            match res {
                                Ok(info) => emit(SyncEvent::UpdateChecked { info, manual }),
                                Err(message) => emit(SyncEvent::UpdateFailed { message, manual }),
                            }
                        }
                        SyncCommand::DownloadUpdate {
                            proxy_url,
                            github_proxy_url,
                            info,
                            staging_dir,
                        } => {
                            let (http, has_proxy, proxy_changed) =
                                get_http(&mut http_slot, &proxy_url);
                            if proxy_changed {
                                prefer_mirror = false;
                            }
                            let first = crate::updater::download_release_binary(
                                http,
                                &info,
                                &github_proxy_url,
                                &staging_dir,
                                |downloaded, total, via_proxy| {
                                    emit(SyncEvent::UpdateDownloadProgress {
                                        downloaded,
                                        total,
                                        via_proxy,
                                    });
                                },
                            )
                            .await;
                            let res = match first {
                                Err(ref msg) if has_proxy && is_transport_error(msg) => {
                                    tracing::warn!(
                                        "Update download failed via proxy ({msg}); retrying direct connection"
                                    );
                                    let direct = get_direct_http(&mut direct_http_slot);
                                    crate::updater::download_release_binary(
                                        direct,
                                        &info,
                                        &github_proxy_url,
                                        &staging_dir,
                                        |downloaded, total, via_proxy| {
                                            emit(SyncEvent::UpdateDownloadProgress {
                                                downloaded,
                                                total,
                                                via_proxy,
                                            });
                                        },
                                    )
                                    .await
                                }
                                other => other,
                            };
                            match res {
                                Ok(staged_path) => {
                                    emit(SyncEvent::UpdateDownloaded { info, staged_path });
                                }
                                Err(message) => emit(SyncEvent::UpdateFailed {
                                    message,
                                    manual: true,
                                }),
                            }
                        }
                        SyncCommand::SyncDav {
                            proxy_url,
                            dav,
                            local_cache,
                        } => {
                            let (http, has_proxy, proxy_changed) =
                                get_http(&mut http_slot, &proxy_url);
                            if proxy_changed {
                                prefer_mirror = false;
                            }
                            let res = match crate::dav::sync_dav(http, &dav, &local_cache).await {
                                Err(err) if has_proxy && is_transport_error(&err) => {
                                    tracing::warn!("DAV sync failed through proxy ({err}); retrying direct connection");
                                    let direct = get_direct_http(&mut direct_http_slot);
                                    crate::dav::sync_dav(direct, &dav, &local_cache).await
                                }
                                other => other,
                            };
                            match res {
                                Ok(outcome) => emit(SyncEvent::DavSyncSucceeded(Box::new(outcome))),
                                Err(err) => emit(SyncEvent::DavSyncFailed(err)),
                            }
                        }
                        SyncCommand::DiscoverCalDavCalendars { proxy_url, dav } => {
                            let (http, has_proxy, proxy_changed) =
                                get_http(&mut http_slot, &proxy_url);
                            if proxy_changed {
                                prefer_mirror = false;
                            }
                            let url = dav.server_url.trim();
                            let user = dav.username.trim();
                            let pass = dav.password.trim();
                            let first =
                                crate::dav::discover_caldav_calendars(http, url, user, pass).await;
                            let res = match first {
                                Err(err) if has_proxy && is_transport_error(&err) => {
                                    tracing::warn!(
                                        "CalDAV discovery failed via proxy ({err}); retrying direct connection"
                                    );
                                    let direct = get_direct_http(&mut direct_http_slot);
                                    crate::dav::discover_caldav_calendars(direct, url, user, pass)
                                        .await
                                }
                                other => other,
                            };
                            emit(SyncEvent::CalDavCalendarsDiscovered(res));
                        }
                    }
                }
            });
        })
        .expect("failed to spawn deskdo-sync thread");

    (cmd_tx, ev_rx)
}

fn friendly_google_error(service: &str, raw: &str) -> String {
    let lower = raw.to_lowercase();
    if lower.contains("service_disabled")
        || lower.contains("has not been used in project")
        || lower.contains("is disabled")
    {
        return format!(
            "{service} 未在你的 Google Cloud 项目中启用（403）— 请打开「设置 → Google 账号与同步」点击 1/2 一键启用该 API 后等待 1 分钟重试。"
        );
    }
    if lower.contains("401") || lower.contains("invalid_grant") || lower.contains("unauthenticated") {
        return format!("{service} 授权已失效（401），请退出后重新连接 Google 账号。");
    }
    if lower.contains("timed out")
        || lower.contains("connect")
        || lower.contains("dns")
        || lower.contains("error sending request")
    {
        return format!(
            "连接 {service} 超时或网络不可达 — 如使用代理（Clash/v2ray），请确认系统代理已开启或在「设置 → 代理地址」中填写如 http://127.0.0.1:7890。详情：{raw}"
        );
    }
    // Trim very long JSON error bodies for clean UI display
    let short: String = raw.chars().take(260).collect();
    format!("{service} 失败：{short}")
}

fn is_transport_error(err: &str) -> bool {
    let lower = err.to_lowercase();
    lower.contains("dns")
        || lower.contains("connect")
        || lower.contains("timed out")
        || lower.contains("timeout")
        || lower.contains("network")
        || lower.contains("error sending request")
        || lower.contains("connection reset")
        || lower.contains("connection refused")
        || lower.contains("proxy")
        || lower.contains("超时")
        || lower.contains("连接失败")
        || lower.contains("网络不可达")
}

fn classify_error(err: String) -> SyncEvent {
    if is_transport_error(&err) {
        SyncEvent::Offline(err)
    } else {
        SyncEvent::SyncFailed(err)
    }
}

async fn ensure_fresh_tokens(
    http: &Client,
    token_url: &str,
    ctx: &SyncRequestContext,
    tokens: StoredTokens,
) -> Result<StoredTokens, String> {
    if !tokens.is_expired_or_expiring() {
        return Ok(tokens);
    }
    tracing::info!("Access token expired/expiring; refreshing OAuth token...");
    let refreshed = auth::refresh_access_token_with_url(
        http,
        token_url,
        &ctx.client_id,
        &ctx.client_secret,
        &tokens,
    )
    .await
    .map_err(|e| {
        tracing::warn!("OAuth token refresh error: {e}");
        friendly_google_error("Google OAuth Token 刷新", &e.to_string())
    })?;
    let _ = platform::save_oauth_tokens(&refreshed);
    tracing::info!("OAuth token refreshed and saved successfully");
    Ok(refreshed)
}

fn is_demo_id(id: &str) -> bool {
    crate::storage::is_demo_id(id)
}

fn is_permanent_client_error(err: &str) -> bool {
    let lower = err.to_lowercase();
    lower.contains("api error 400")
        || lower.contains("api error 404")
        || lower.contains("api error 410")
        || lower.contains("not found")
        || lower.contains("invalid value")
        || lower.contains("read-only scope")
}

async fn perform_full_sync_with_fallback(
    http: &Client,
    direct_http_slot: &mut Option<Client>,
    ctx: &SyncRequestContext,
    tokens: StoredTokens,
    prefer_mirror: &mut bool,
) -> Result<SyncSnapshot, String> {
    let mirror_opt = auth::resolve_google_endpoints(&ctx.google_api_mirror_url);
    if *prefer_mirror {
        if let Some(ref mirror_ep) = mirror_opt {
            let direct = direct_http_slot.get_or_insert_with(|| build_http_client(None));
            match perform_full_sync(direct, ctx, tokens.clone(), Some(mirror_ep)).await {
                Ok(snap) => return Ok(snap),
                Err(mirror_err) => {
                    tracing::warn!(
                        "Preferred Google API mirror failed ({mirror_err}); resetting preference and retrying primary Google route"
                    );
                    *prefer_mirror = false;
                }
            }
        } else {
            *prefer_mirror = false;
        }
    }

    match perform_full_sync(http, ctx, tokens.clone(), None).await {
        Ok(snap) => Ok(snap),
        Err(primary_err) => {
            if is_transport_error(&primary_err) {
                if let Some(mirror_ep) = mirror_opt {
                    tracing::warn!(
                        "Primary Google sync failed ({primary_err}); falling back to personal Google API mirror"
                    );
                    let direct = direct_http_slot.get_or_insert_with(|| build_http_client(None));
                    let res = perform_full_sync(direct, ctx, tokens, Some(&mirror_ep)).await;
                    if res.is_ok() {
                        *prefer_mirror = true;
                    }
                    return res;
                }
            }
            Err(primary_err)
        }
    }
}

async fn perform_full_sync(
    http: &Client,
    ctx: &SyncRequestContext,
    tokens: StoredTokens,
    mirror_endpoints: Option<&(String, String, String)>,
) -> Result<SyncSnapshot, String> {
    let (token_url, tasks_base, cal_base) = match mirror_endpoints {
        Some((tok, t, c)) => (tok.as_str(), t.as_str(), c.as_str()),
        None => (
            auth::TOKEN_ENDPOINT,
            auth::TASKS_API_BASE,
            auth::CALENDAR_API_BASE,
        ),
    };
    let tokens = ensure_fresh_tokens(http, token_url, ctx, tokens).await?;
    let tasks_api = GoogleTasksClient::new_with_base(http, &tokens.access_token, tasks_base);
    let cal_api = GoogleCalendarClient::new_with_base(http, &tokens.access_token, cal_base);

    // 1. Flush offline pending operations in FIFO order, skipping any demo_* ops
    //    and remapping local-list-* / local-task-* / local-event-* IDs cleanly.
    let mut list_id_map: HashMap<String, String> = HashMap::new();
    let mut task_id_map: HashMap<String, String> = HashMap::new();
    let mut event_id_map: HashMap<String, String> = HashMap::new();
    let mut sent_op_ids: HashSet<String> = HashSet::with_capacity(ctx.pending_ops.len());
    let mut remaining_pending_ops = Vec::new();

    for mut rec in ctx.pending_ops.clone() {
        sent_op_ids.insert(rec.op_id.clone());
        let res: Result<(), String> = match &rec.op {
            PendingOp::CreateList { local_id, title } => {
                if is_demo_id(local_id) {
                    Ok(())
                } else {
                    match tasks_api.create_task_list(title).await {
                        Ok(created) => {
                            list_id_map.insert(local_id.clone(), created.id);
                            Ok(())
                        }
                        Err(e) => Err(e.to_string()),
                    }
                }
            }
            PendingOp::RenameList { list_id, title } => {
                if is_demo_id(list_id) {
                    Ok(())
                } else {
                    let real_list = list_id_map
                        .get(list_id)
                        .map(String::as_str)
                        .unwrap_or(list_id);
                    tasks_api
                        .rename_task_list(real_list, title)
                        .await
                        .map_err(|e| e.to_string())
                }
            }
            PendingOp::DeleteList { list_id } => {
                if is_demo_id(list_id) {
                    Ok(())
                } else {
                    let real_list = list_id_map
                        .get(list_id)
                        .map(String::as_str)
                        .unwrap_or(list_id);
                    tasks_api
                        .delete_task_list(real_list)
                        .await
                        .map_err(|e| e.to_string())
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
                if is_demo_id(local_id) {
                    Ok(())
                } else {
                    let real_list = list_id_map
                        .get(list_id)
                        .map(String::as_str)
                        .unwrap_or_else(|| {
                            if is_demo_id(list_id) || list_id.starts_with("local-list-") {
                                "@default"
                            } else {
                                list_id.as_str()
                            }
                        });
                    let real_parent = parent_id
                        .as_ref()
                        .filter(|p| !is_demo_id(p))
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
            }
            PendingOp::UpdateTask {
                list_id,
                task_id,
                title,
                notes,
                due_date,
                status,
            } => {
                if is_demo_id(task_id) || is_demo_id(list_id) {
                    Ok(())
                } else {
                    let real_list = list_id_map
                        .get(list_id)
                        .map(String::as_str)
                        .unwrap_or_else(|| {
                            if list_id.starts_with("local-list-") {
                                "@default"
                            } else {
                                list_id.as_str()
                            }
                        });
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
            }
            PendingOp::DeleteTask { list_id, task_id } => {
                if is_demo_id(task_id) || is_demo_id(list_id) {
                    Ok(())
                } else {
                    let real_list = list_id_map
                        .get(list_id)
                        .map(String::as_str)
                        .unwrap_or_else(|| {
                            if list_id.starts_with("local-list-") {
                                "@default"
                            } else {
                                list_id.as_str()
                            }
                        });
                    let real_task = task_id_map
                        .get(task_id)
                        .map(String::as_str)
                        .unwrap_or(task_id);
                    tasks_api
                        .delete_task(real_list, real_task)
                        .await
                        .map_err(|e| e.to_string())
                }
            }
            PendingOp::CreateCalendarEvent {
                local_id,
                calendar_id,
                summary,
                description,
                start_date,
                end_date,
                start_time,
                end_time,
                all_day,
            } => {
                if is_demo_id(local_id) || calendar_id.starts_with("caldav:") {
                    Ok(())
                } else if ctx.calendar_read_only {
                    Err("Calendar is in read-only scope mode".to_string())
                } else {
                    let target_cal = if is_demo_id(calendar_id) || calendar_id == "local_calendar" {
                        "primary"
                    } else {
                        calendar_id.as_str()
                    };
                    match cal_api
                        .create_event(
                            target_cal,
                            summary,
                            description.as_deref(),
                            *start_date,
                            *end_date,
                            *start_time,
                            *end_time,
                            *all_day,
                        )
                        .await
                    {
                        Ok(real_ev_id) => {
                            event_id_map.insert(local_id.clone(), real_ev_id);
                            Ok(())
                        }
                        Err(e) => Err(e.to_string()),
                    }
                }
            }
            PendingOp::UpdateCalendarEvent {
                event_id,
                calendar_id,
                summary,
                description,
                start_date,
                end_date,
                start_time,
                end_time,
                all_day,
            } => {
                if is_demo_id(event_id) || calendar_id.starts_with("caldav:") {
                    Ok(())
                } else if ctx.calendar_read_only {
                    Err("Calendar is in read-only scope mode".to_string())
                } else {
                    let target_cal = if is_demo_id(calendar_id) || calendar_id == "local_calendar" {
                        "primary"
                    } else {
                        calendar_id.as_str()
                    };
                    let real_event_id = event_id_map
                        .get(event_id)
                        .map(String::as_str)
                        .unwrap_or(event_id);
                    cal_api
                        .update_event(
                            target_cal,
                            real_event_id,
                            summary,
                            description.as_deref(),
                            *start_date,
                            *end_date,
                            *start_time,
                            *end_time,
                            *all_day,
                        )
                        .await
                        .map_err(|e| e.to_string())
                }
            }
            PendingOp::DeleteCalendarEvent {
                calendar_id,
                event_id,
            } => {
                if is_demo_id(event_id) || calendar_id.starts_with("caldav:") {
                    Ok(())
                } else if ctx.calendar_read_only {
                    Err("Calendar is in read-only scope mode".to_string())
                } else {
                    let target_cal = if is_demo_id(calendar_id) || calendar_id == "local_calendar" {
                        "primary"
                    } else {
                        calendar_id.as_str()
                    };
                    let real_event_id = event_id_map
                        .get(event_id)
                        .map(String::as_str)
                        .unwrap_or(event_id);
                    cal_api
                        .delete_event(target_cal, real_event_id)
                        .await
                        .map_err(|e| e.to_string())
                }
            }
        };

        if let Err(err_msg) = res {
            let permanent = is_permanent_client_error(&err_msg);
            if permanent {
                rec.attempts += 1;
            }
            rec.last_error = Some(err_msg);
            // Transient errors (network/timeout/5xx/401/429) are NEVER silently dropped!
            if !permanent || rec.attempts < 3 {
                remaining_pending_ops.push(rec);
            } else {
                tracing::warn!(
                    "Dropping permanently failing pending op {:?} after {} attempts",
                    rec.op_id,
                    rec.attempts
                );
            }
        }
    }

    // 2 & 3. Pull Google Tasks lists & Google Calendars CONCURRENTLY on the single-thread Tokio runtime
    //        (0 extra OS threads, ~2-3x faster sync when an account has multiple lists and calendars).
    let access_token = std::sync::Arc::new(tokens.access_token.clone());
    let tasks_base_arc = std::sync::Arc::new(tasks_base.to_string());
    let cal_base_arc = std::sync::Arc::new(cal_base.to_string());
    let local_priorities = std::sync::Arc::new(ctx.local_priorities.clone());
    let local_quadrants = std::sync::Arc::new(ctx.local_quadrants.clone());
    let local_reminder_times = std::sync::Arc::new(ctx.local_reminder_times.clone());
    let local_pinned_ids = std::sync::Arc::new(ctx.local_pinned_ids.clone());
    let local_estimates = std::sync::Arc::new(ctx.local_estimates.clone());
    let local_focused_minutes = std::sync::Arc::new(ctx.local_focused_minutes.clone());

    let tasks_handle = {
        let http_t = http.clone();
        let tok_t = std::sync::Arc::clone(&access_token);
        let base_t = std::sync::Arc::clone(&tasks_base_arc);
        tokio::spawn(async move {
            let mut t_warnings: Vec<String> = Vec::new();
            let mut t_ok = false;
            let mut t_lists = Vec::new();
            let mut t_items = Vec::new();
            let tasks_client = GoogleTasksClient::new_with_base(&http_t, &tok_t, &base_t);
            match tasks_client.list_task_lists().await {
                Ok(lists) => {
                    t_ok = true;
                    let mut handles = Vec::with_capacity(lists.len());
                    for list in &lists {
                        let http_c = http_t.clone();
                        let tok_c = std::sync::Arc::clone(&tok_t);
                        let base_c = std::sync::Arc::clone(&base_t);
                        let list_id = list.id.clone();
                        let list_title = list.title.clone();
                        let prios = std::sync::Arc::clone(&local_priorities);
                        let quads = std::sync::Arc::clone(&local_quadrants);
                        let rems = std::sync::Arc::clone(&local_reminder_times);
                        let pins = std::sync::Arc::clone(&local_pinned_ids);
                        let ests = std::sync::Arc::clone(&local_estimates);
                        let fmins = std::sync::Arc::clone(&local_focused_minutes);
                        handles.push(tokio::spawn(async move {
                            let api = GoogleTasksClient::new_with_base(&http_c, &tok_c, &base_c);
                            let res = api
                                .list_tasks(&list_id, &prios, &quads, &rems, &pins, &ests, &fmins)
                                .await
                                .map_err(|e| e.to_string());
                            (list_title, res)
                        }));
                    }
                    for h in handles {
                        match h.await {
                            Ok((_, Ok(mut items))) => t_items.append(&mut items),
                            Ok((title, Err(e))) => {
                                t_warnings.push(friendly_google_error(
                                    &format!("Google Tasks 清单「{title}」"),
                                    &e,
                                ));
                            }
                            Err(e) => tracing::warn!("Task list fetch join error: {e}"),
                        }
                    }
                    t_lists = lists;
                }
                Err(e) => {
                    t_warnings.push(friendly_google_error("Google Tasks API", &e.to_string()));
                }
            }
            (t_ok, t_lists, t_items, t_warnings)
        })
    };

    let cal_handle = {
        let http_cal = http.clone();
        let tok_cal = std::sync::Arc::clone(&access_token);
        let base_cal = std::sync::Arc::clone(&cal_base_arc);
        let hidden_cals = ctx.hidden_calendar_ids.clone();
        let anchor_date = ctx.anchor_date;
        tokio::spawn(async move {
            let mut c_warnings: Vec<String> = Vec::new();
            let mut c_ok = false;
            let mut c_cals = Vec::new();
            let mut c_events = Vec::new();
            let mut c_email = None;
            let cal_client = GoogleCalendarClient::new_with_base(&http_cal, &tok_cal, &base_cal);
            match cal_client.list_calendars().await {
                Ok(cals) => {
                    c_ok = true;
                    c_email = cals.iter().find(|c| c.primary).map(|c| c.id.clone());

                    let today_dt = chrono::Local::now()
                        .date_naive()
                        .and_hms_opt(0, 0, 0)
                        .unwrap()
                        .and_utc();
                    let anchor_dt = anchor_date
                        .and_hms_opt(0, 0, 0)
                        .unwrap()
                        .and_utc();
                    let time_min = (today_dt - Duration::days(90)).min(anchor_dt - Duration::days(60));
                    let time_max = (today_dt + Duration::days(365)).max(anchor_dt + Duration::days(120));

                    let mut handles = Vec::new();
                    for cal in &cals {
                        if hidden_cals.contains(&cal.id) {
                            continue;
                        }
                        let http_c = http_cal.clone();
                        let tok_c = std::sync::Arc::clone(&tok_cal);
                        let base_c = std::sync::Arc::clone(&base_cal);
                        let cal_c = cal.clone();
                        handles.push(tokio::spawn(async move {
                            let api = GoogleCalendarClient::new_with_base(&http_c, &tok_c, &base_c);
                            let res = api
                                .list_events(&cal_c, time_min, time_max)
                                .await
                                .map_err(|e| e.to_string());
                            (cal_c.summary, res)
                        }));
                    }
                    for h in handles {
                        match h.await {
                            Ok((_, Ok(mut evs))) => c_events.append(&mut evs),
                            Ok((summary, Err(e))) => {
                                tracing::warn!("Skipping calendar {summary}: {e}");
                            }
                            Err(e) => tracing::warn!("Calendar fetch join error: {e}"),
                        }
                    }
                    c_events.sort_by(|a, b| {
                        a.start_date
                            .cmp(&b.start_date)
                            .then_with(|| a.all_day.cmp(&b.all_day).reverse())
                            .then_with(|| a.start_time.cmp(&b.start_time))
                    });
                    c_cals = cals;
                }
                Err(e) => {
                    c_warnings.push(friendly_google_error("Google Calendar API", &e.to_string()));
                }
            }
            (c_ok, c_cals, c_events, c_email, c_warnings)
        })
    };

    let (tasks_ok, task_lists, all_tasks, mut warnings) = tasks_handle
        .await
        .unwrap_or_else(|e| (false, Vec::new(), Vec::new(), vec![e.to_string()]));
    let (cal_ok, calendars, all_events, account_email, cal_warnings) = cal_handle
        .await
        .unwrap_or_else(|e| (false, Vec::new(), Vec::new(), None, vec![e.to_string()]));
    warnings.extend(cal_warnings);

    // Only fail the entire sync if BOTH Tasks and Calendar failed!
    if !tasks_ok && !cal_ok {
        return Err(warnings.join(" | "));
    }

    let warning = if warnings.is_empty() {
        None
    } else {
        Some(warnings.join("；"))
    };

    Ok(SyncSnapshot {
        account_email,
        tasks_ok,
        cal_ok,
        via_mirror: mirror_endpoints.is_some(),
        task_lists,
        tasks: all_tasks,
        calendars,
        events: all_events,
        sent_op_ids,
        remaining_pending_ops,
        synced_at: Utc::now(),
        warning,
    })
}
