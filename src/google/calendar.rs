use crate::model::{CalendarEvent, CalendarInfo};
use chrono::{DateTime, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use thiserror::Error;

const CALENDAR_API_BASE: &str = "https://www.googleapis.com/calendar/v3";

#[derive(Debug, Error)]
pub enum CalendarApiError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Google Calendar API error ({status}): {body}")]
    Api { status: u16, body: String },
}

#[derive(Debug, Deserialize)]
struct ApiCalendarListResponse {
    items: Option<Vec<ApiCalendarListEntry>>,
    #[serde(rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ApiCalendarListEntry {
    id: String,
    summary: Option<String>,
    #[serde(rename = "summaryOverride")]
    summary_override: Option<String>,
    #[serde(rename = "backgroundColor")]
    background_color: Option<String>,
    primary: Option<bool>,
    #[serde(rename = "accessRole")]
    access_role: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ApiEventsResponse {
    items: Option<Vec<ApiEvent>>,
    #[serde(rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ApiEventDateTime {
    date: Option<String>,
    #[serde(rename = "dateTime")]
    date_time: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ApiEvent {
    id: String,
    status: Option<String>,
    summary: Option<String>,
    description: Option<String>,
    location: Option<String>,
    #[serde(rename = "htmlLink")]
    html_link: Option<String>,
    #[serde(rename = "colorId")]
    color_id: Option<String>,
    start: Option<ApiEventDateTime>,
    end: Option<ApiEventDateTime>,
}

#[derive(Debug, Serialize)]
struct CreateEventDateTime {
    #[serde(skip_serializing_if = "Option::is_none")]
    date: Option<String>,
    #[serde(rename = "dateTime", skip_serializing_if = "Option::is_none")]
    date_time: Option<String>,
}

#[derive(Debug, Serialize)]
struct CreateEventBody<'a> {
    summary: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<&'a str>,
    start: CreateEventDateTime,
    end: CreateEventDateTime,
}

pub struct GoogleCalendarClient<'a> {
    http: &'a Client,
    access_token: &'a str,
}

impl<'a> GoogleCalendarClient<'a> {
    pub fn new(http: &'a Client, access_token: &'a str) -> Self {
        Self { http, access_token }
    }

    pub async fn list_calendars(&self) -> Result<Vec<CalendarInfo>, CalendarApiError> {
        let mut calendars = Vec::new();
        let mut page_token: Option<String> = None;

        loop {
            let mut req = self
                .http
                .get(format!("{CALENDAR_API_BASE}/users/me/calendarList"))
                .bearer_auth(self.access_token)
                .query(&[("maxResults", "100")]);
            if let Some(ref pt) = page_token {
                req = req.query(&[("pageToken", pt.as_str())]);
            }

            let resp = req.send().await?;
            if !resp.status().is_success() {
                return Err(CalendarApiError::Api {
                    status: resp.status().as_u16(),
                    body: resp.text().await.unwrap_or_default(),
                });
            }

            let body: ApiCalendarListResponse = resp.json().await?;
            for item in body.items.unwrap_or_default() {
                calendars.push(CalendarInfo {
                    id: item.id,
                    summary: item
                        .summary_override
                        .or(item.summary)
                        .unwrap_or_else(|| "Calendar".to_string()),
                    color_hex: item
                        .background_color
                        .unwrap_or_else(|| "#10B981".to_string()),
                    primary: item.primary.unwrap_or(false),
                    access_role: item.access_role.unwrap_or_else(|| "reader".to_string()),
                });
            }

            page_token = body.next_page_token;
            if page_token.is_none() {
                break;
            }
        }
        Ok(calendars)
    }

    pub async fn list_events(
        &self,
        calendar: &CalendarInfo,
        time_min: DateTime<Utc>,
        time_max: DateTime<Utc>,
    ) -> Result<Vec<CalendarEvent>, CalendarApiError> {
        let mut events = Vec::new();
        let mut page_token: Option<String> = None;
        let encoded_cal_id = url::form_urlencoded::byte_serialize(calendar.id.as_bytes())
            .collect::<String>();

        let min_str = time_min.to_rfc3339();
        let max_str = time_max.to_rfc3339();

        loop {
            let mut req = self
                .http
                .get(format!("{CALENDAR_API_BASE}/calendars/{encoded_cal_id}/events"))
                .bearer_auth(self.access_token)
                .query(&[
                    ("singleEvents", "true"),
                    ("orderBy", "startTime"),
                    ("maxResults", "250"),
                    ("timeMin", min_str.as_str()),
                    ("timeMax", max_str.as_str()),
                ]);
            if let Some(ref pt) = page_token {
                req = req.query(&[("pageToken", pt.as_str())]);
            }

            let resp = req.send().await?;
            if !resp.status().is_success() {
                return Err(CalendarApiError::Api {
                    status: resp.status().as_u16(),
                    body: resp.text().await.unwrap_or_default(),
                });
            }

            let body: ApiEventsResponse = resp.json().await?;
            for item in body.items.unwrap_or_default() {
                if item.status.as_deref() == Some("cancelled") {
                    continue;
                }
                if let Some(ev) = convert_api_event(item, calendar) {
                    events.push(ev);
                }
            }

            page_token = body.next_page_token;
            if page_token.is_none() {
                break;
            }
        }

        Ok(events)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn create_event(
        &self,
        calendar_id: &str,
        summary: &str,
        description: Option<&str>,
        start_date: NaiveDate,
        start_time: Option<NaiveTime>,
        end_time: Option<NaiveTime>,
        all_day: bool,
    ) -> Result<String, CalendarApiError> {
        let encoded_cal_id =
            url::form_urlencoded::byte_serialize(calendar_id.as_bytes()).collect::<String>();

        let (start, end) = if all_day || start_time.is_none() {
            let end_exclusive = start_date + Duration::days(1);
            (
                CreateEventDateTime {
                    date: Some(start_date.format("%Y-%m-%d").to_string()),
                    date_time: None,
                },
                CreateEventDateTime {
                    date: Some(end_exclusive.format("%Y-%m-%d").to_string()),
                    date_time: None,
                },
            )
        } else {
            let st = start_time.unwrap();
            let et = end_time.unwrap_or_else(|| {
                let dt = NaiveDateTime::new(start_date, st) + Duration::hours(1);
                dt.time()
            });
            let start_local = Local
                .from_local_datetime(&NaiveDateTime::new(start_date, st))
                .single()
                .unwrap_or_else(Local::now);
            let end_date = if et <= st {
                start_date + Duration::days(1)
            } else {
                start_date
            };
            let end_local = Local
                .from_local_datetime(&NaiveDateTime::new(end_date, et))
                .single()
                .unwrap_or(start_local + Duration::hours(1));
            (
                CreateEventDateTime {
                    date: None,
                    date_time: Some(start_local.to_rfc3339()),
                },
                CreateEventDateTime {
                    date: None,
                    date_time: Some(end_local.to_rfc3339()),
                },
            )
        };

        let resp = self
            .http
            .post(format!("{CALENDAR_API_BASE}/calendars/{encoded_cal_id}/events"))
            .bearer_auth(self.access_token)
            .json(&CreateEventBody {
                summary,
                description,
                start,
                end,
            })
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(CalendarApiError::Api {
                status: resp.status().as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }
        let created: ApiEvent = resp.json().await?;
        Ok(created.id)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_event(
        &self,
        calendar_id: &str,
        event_id: &str,
        summary: &str,
        description: Option<&str>,
        start_date: NaiveDate,
        start_time: Option<NaiveTime>,
        end_time: Option<NaiveTime>,
        all_day: bool,
    ) -> Result<(), CalendarApiError> {
        let encoded_cal_id =
            url::form_urlencoded::byte_serialize(calendar_id.as_bytes()).collect::<String>();
        let encoded_ev_id =
            url::form_urlencoded::byte_serialize(event_id.as_bytes()).collect::<String>();

        let (start, end) = if all_day || start_time.is_none() {
            let end_exclusive = start_date + Duration::days(1);
            (
                CreateEventDateTime {
                    date: Some(start_date.format("%Y-%m-%d").to_string()),
                    date_time: None,
                },
                CreateEventDateTime {
                    date: Some(end_exclusive.format("%Y-%m-%d").to_string()),
                    date_time: None,
                },
            )
        } else {
            let st = start_time.unwrap();
            let et = end_time.unwrap_or_else(|| {
                let dt = NaiveDateTime::new(start_date, st) + Duration::hours(1);
                dt.time()
            });
            let start_local = Local
                .from_local_datetime(&NaiveDateTime::new(start_date, st))
                .single()
                .unwrap_or_else(Local::now);
            let end_date = if et <= st {
                start_date + Duration::days(1)
            } else {
                start_date
            };
            let end_local = Local
                .from_local_datetime(&NaiveDateTime::new(end_date, et))
                .single()
                .unwrap_or(start_local + Duration::hours(1));
            (
                CreateEventDateTime {
                    date: None,
                    date_time: Some(start_local.to_rfc3339()),
                },
                CreateEventDateTime {
                    date: None,
                    date_time: Some(end_local.to_rfc3339()),
                },
            )
        };

        let resp = self
            .http
            .patch(format!(
                "{CALENDAR_API_BASE}/calendars/{encoded_cal_id}/events/{encoded_ev_id}"
            ))
            .bearer_auth(self.access_token)
            .json(&CreateEventBody {
                summary,
                description,
                start,
                end,
            })
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(CalendarApiError::Api {
                status: resp.status().as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }
        Ok(())
    }

    pub async fn delete_event(
        &self,
        calendar_id: &str,
        event_id: &str,
    ) -> Result<(), CalendarApiError> {
        let encoded_cal_id =
            url::form_urlencoded::byte_serialize(calendar_id.as_bytes()).collect::<String>();
        let encoded_ev_id =
            url::form_urlencoded::byte_serialize(event_id.as_bytes()).collect::<String>();

        let resp = self
            .http
            .delete(format!(
                "{CALENDAR_API_BASE}/calendars/{encoded_cal_id}/events/{encoded_ev_id}"
            ))
            .bearer_auth(self.access_token)
            .send()
            .await?;

        if !resp.status().is_success() && resp.status().as_u16() != 404 && resp.status().as_u16() != 410 {
            return Err(CalendarApiError::Api {
                status: resp.status().as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }
        Ok(())
    }
}

fn convert_api_event(item: ApiEvent, calendar: &CalendarInfo) -> Option<CalendarEvent> {
    let start = item.start?;
    let end = item.end;

    let color_hex = item
        .color_id
        .as_deref()
        .and_then(google_event_color_hex)
        .map(str::to_string)
        .unwrap_or_else(|| calendar.color_hex.clone());

    if let Some(date_str) = start.date {
        let start_date = NaiveDate::parse_from_str(&date_str, "%Y-%m-%d").ok()?;
        // Google Calendar all-day `end.date` is exclusive; subtract 1 day for inclusive range.
        let end_date = end
            .and_then(|e| e.date)
            .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok())
            .map(|d| (d - Duration::days(1)).max(start_date))
            .unwrap_or(start_date);

        return Some(CalendarEvent {
            id: item.id,
            calendar_id: calendar.id.clone(),
            summary: item.summary.unwrap_or_else(|| "(No title)".to_string()),
            description: item.description,
            location: item.location,
            html_link: item.html_link,
            color_hex,
            all_day: true,
            start_date,
            end_date,
            start_time: None,
            end_time: None,
            start_rfc3339: None,
            end_rfc3339: None,
        });
    }

    let start_dt_str = start.date_time?;
    let start_dt = DateTime::parse_from_rfc3339(&start_dt_str)
        .ok()?
        .with_timezone(&Local);
    let end_dt_str = end.and_then(|e| e.date_time);
    let end_dt = end_dt_str
        .as_deref()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Local));

    let start_date = start_dt.date_naive();
    let end_date = end_dt
        .map(|dt| dt.date_naive())
        .unwrap_or(start_date)
        .max(start_date);

    Some(CalendarEvent {
        id: item.id,
        calendar_id: calendar.id.clone(),
        summary: item.summary.unwrap_or_else(|| "(No title)".to_string()),
        description: item.description,
        location: item.location,
        html_link: item.html_link,
        color_hex,
        all_day: false,
        start_date,
        end_date,
        start_time: Some(start_dt.time()),
        end_time: end_dt.map(|dt| dt.time()),
        start_rfc3339: Some(start_dt_str),
        end_rfc3339: end_dt_str,
    })
}

/// Official Google Calendar event `colorId` palette ("1".."11").
pub fn google_event_color_hex(color_id: &str) -> Option<&'static str> {
    match color_id {
        "1" => Some("#7986CB"),  // Lavender
        "2" => Some("#33B679"),  // Sage
        "3" => Some("#8E24AA"),  // Grape
        "4" => Some("#E67C73"),  // Flamingo
        "5" => Some("#F6BF26"),  // Banana
        "6" => Some("#F4511E"),  // Tangerine
        "7" => Some("#039BE5"),  // Peacock
        "8" => Some("#616161"),  // Graphite
        "9" => Some("#3F51B5"),  // Blueberry
        "10" => Some("#0B8043"), // Basil
        "11" => Some("#D50000"), // Tomato
        _ => None,
    }
}
