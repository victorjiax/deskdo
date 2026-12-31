use crate::model::{TaskItem, TaskList, TaskPriority, TaskStatus};
use crate::storage::extract_reminder_time_from_notes;
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

const TASKS_API_BASE: &str = "https://tasks.googleapis.com/tasks/v1";

#[derive(Debug, Error)]
pub enum TasksApiError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Google Tasks API error ({status}): {body}")]
    Api { status: u16, body: String },
}

#[derive(Debug, Deserialize)]
struct ApiTaskListsResponse {
    items: Option<Vec<ApiTaskList>>,
    #[serde(rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ApiTaskList {
    id: String,
    title: Option<String>,
    updated: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ApiTasksResponse {
    items: Option<Vec<ApiTask>>,
    #[serde(rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ApiAssignmentInfo {
    #[serde(rename = "surfaceType")]
    surface_type: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ApiTask {
    id: String,
    title: Option<String>,
    notes: Option<String>,
    due: Option<String>,
    status: Option<String>,
    completed: Option<String>,
    updated: Option<String>,
    parent: Option<String>,
    position: Option<String>,
    deleted: Option<bool>,
    #[serde(rename = "assignmentInfo")]
    assignment_info: Option<ApiAssignmentInfo>,
}

#[derive(Debug, Serialize)]
struct CreateListBody<'a> {
    title: &'a str,
}

#[derive(Debug, Serialize)]
struct UpsertTaskBody<'a> {
    title: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    notes: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    due: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<&'a str>,
}

pub struct GoogleTasksClient<'a> {
    http: &'a Client,
    access_token: &'a str,
    base_url: &'a str,
}

impl<'a> GoogleTasksClient<'a> {
    pub fn new(http: &'a Client, access_token: &'a str) -> Self {
        Self::new_with_base(http, access_token, TASKS_API_BASE)
    }

    pub fn new_with_base(http: &'a Client, access_token: &'a str, base_url: &'a str) -> Self {
        Self {
            http,
            access_token,
            base_url: base_url.trim_end_matches('/'),
        }
    }

    pub async fn list_task_lists(&self) -> Result<Vec<TaskList>, TasksApiError> {
        let mut lists = Vec::new();
        let mut page_token: Option<String> = None;

        loop {
            let mut req = self
                .http
                .get(format!("{}/users/@me/lists", self.base_url))
                .bearer_auth(self.access_token)
                .query(&[("maxResults", "100")]);
            if let Some(ref pt) = page_token {
                req = req.query(&[("pageToken", pt.as_str())]);
            }

            let resp = req.send().await?;
            if !resp.status().is_success() {
                return Err(TasksApiError::Api {
                    status: resp.status().as_u16(),
                    body: resp.text().await.unwrap_or_default(),
                });
            }

            let body: ApiTaskListsResponse = resp.json().await?;
            for item in body.items.unwrap_or_default() {
                lists.push(TaskList {
                    id: item.id,
                    title: item.title.unwrap_or_else(|| "Untitled".to_string()),
                    updated: item
                        .updated
                        .as_deref()
                        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                        .map(|dt| dt.with_timezone(&Utc)),
                    is_local_only: false,
                });
            }

            page_token = body.next_page_token;
            if page_token.is_none() {
                break;
            }
        }
        Ok(lists)
    }

    pub async fn create_task_list(&self, title: &str) -> Result<TaskList, TasksApiError> {
        let resp = self
            .http
            .post(format!("{}/users/@me/lists", self.base_url))
            .bearer_auth(self.access_token)
            .json(&CreateListBody { title })
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(TasksApiError::Api {
                status: resp.status().as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }

        let item: ApiTaskList = resp.json().await?;
        Ok(TaskList {
            id: item.id,
            title: item.title.unwrap_or_else(|| title.to_string()),
            updated: Some(Utc::now()),
            is_local_only: false,
        })
    }

    pub async fn rename_task_list(&self, list_id: &str, title: &str) -> Result<(), TasksApiError> {
        let resp = self
            .http
            .patch(format!("{}/users/@me/lists/{list_id}", self.base_url))
            .bearer_auth(self.access_token)
            .json(&CreateListBody { title })
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(TasksApiError::Api {
                status: resp.status().as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }
        Ok(())
    }

    pub async fn delete_task_list(&self, list_id: &str) -> Result<(), TasksApiError> {
        let resp = self
            .http
            .delete(format!("{}/users/@me/lists/{list_id}", self.base_url))
            .bearer_auth(self.access_token)
            .send()
            .await?;

        if !resp.status().is_success() && resp.status().as_u16() != 404 {
            return Err(TasksApiError::Api {
                status: resp.status().as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn list_tasks(
        &self,
        list_id: &str,
        local_priorities: &HashMap<String, TaskPriority>,
        local_quadrants: &HashMap<String, crate::model::TaskQuadrant>,
        local_reminder_times: &HashMap<String, NaiveTime>,
        local_pinned_ids: &std::collections::HashSet<String>,
        local_estimates: &HashMap<String, u32>,
        local_focused_minutes: &HashMap<String, u32>,
    ) -> Result<Vec<TaskItem>, TasksApiError> {
        let mut tasks = Vec::new();
        let mut page_token: Option<String> = None;
        let today = chrono::Local::now().date_naive();

        let mut include_assigned = true;

        loop {
            let mut query_params: Vec<(&str, &str)> = vec![
                ("maxResults", "100"),
                ("showCompleted", "true"),
                ("showHidden", "true"),
            ];
            if include_assigned {
                query_params.push(("showAssigned", "true"));
            }
            if let Some(ref pt) = page_token {
                query_params.push(("pageToken", pt.as_str()));
            }

            let resp = self
                .http
                .get(format!("{}/lists/{list_id}/tasks", self.base_url))
                .bearer_auth(self.access_token)
                .query(&query_params)
                .send()
                .await?;
            if resp.status().as_u16() == 400 && include_assigned {
                // Some personal Google accounts / API configurations reject `showAssigned=true`;
                // gracefully fall back to standard parameters.
                include_assigned = false;
                continue;
            }
            if !resp.status().is_success() {
                return Err(TasksApiError::Api {
                    status: resp.status().as_u16(),
                    body: resp.text().await.unwrap_or_default(),
                });
            }

            let body: ApiTasksResponse = resp.json().await?;
            for item in body.items.unwrap_or_default() {
                if item.deleted.unwrap_or(false) {
                    continue;
                }
                let due_date = item.due.as_deref().and_then(parse_google_due_date);
                let reminder_time = local_reminder_times
                    .get(&item.id)
                    .copied()
                    .or_else(|| extract_reminder_time_from_notes(item.notes.as_deref()));
                let notes_quadrant =
                    crate::storage::extract_quadrant_from_notes(item.notes.as_deref());
                let priority = crate::storage::extract_priority_from_notes(item.notes.as_deref())
                    .or_else(|| local_priorities.get(&item.id).copied())
                    .or_else(|| {
                        notes_quadrant.map(|q| match q {
                            crate::model::TaskQuadrant::Q1UrgentImportant => TaskPriority::High,
                            crate::model::TaskQuadrant::Q2NotUrgentImportant
                            | crate::model::TaskQuadrant::Q3UrgentNotImportant => {
                                TaskPriority::Medium
                            }
                            crate::model::TaskQuadrant::Q4Neither => TaskPriority::Low,
                        })
                    })
                    .unwrap_or(TaskPriority::Medium);
                let quadrant = notes_quadrant
                    .or_else(|| local_quadrants.get(&item.id).copied())
                    .unwrap_or_else(|| {
                        crate::model::TaskQuadrant::infer(priority, due_date, today)
                    });
                let recurrence =
                    crate::storage::extract_recurrence_from_notes(item.notes.as_deref())
                        .unwrap_or(crate::model::TaskRecurrence::None);
                let pinned = crate::storage::extract_pinned_from_notes(item.notes.as_deref())
                    || local_pinned_ids.contains(&item.id);
                let estimate_minutes =
                    crate::storage::extract_estimate_from_notes(item.notes.as_deref())
                        .or_else(|| local_estimates.get(&item.id).copied());
                let focused_minutes = local_focused_minutes.get(&item.id).copied().unwrap_or(0);
                let assignment_source = item
                    .assignment_info
                    .and_then(|a| a.surface_type)
                    .map(|s| match s.as_str() {
                        "DOCUMENT" => "Google Docs".to_string(),
                        "SPACE" => "Google Chat".to_string(),
                        other => other.to_string(),
                    });

                tasks.push(TaskItem {
                    id: item.id,
                    list_id: list_id.to_string(),
                    title: item.title.unwrap_or_default(),
                    notes: item.notes,
                    due_date,
                    reminder_time,
                    status: TaskStatus::from_google_str(
                        item.status.as_deref().unwrap_or("needsAction"),
                    ),
                    completed_at: item
                        .completed
                        .as_deref()
                        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                        .map(|dt| dt.with_timezone(&Utc)),
                    updated_at: item
                        .updated
                        .as_deref()
                        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(Utc::now),
                    parent_id: item.parent,
                    position: item.position,
                    priority,
                    quadrant,
                    recurrence,
                    pinned,
                    estimate_minutes,
                    focused_minutes,
                    assignment_source,
                    deleted: false,
                    is_local_only: false,
                });
            }

            page_token = body.next_page_token;
            if page_token.is_none() {
                break;
            }
        }
        Ok(tasks)
    }

    pub async fn create_task(
        &self,
        list_id: &str,
        title: &str,
        notes: Option<&str>,
        due_date: Option<NaiveDate>,
        parent_id: Option<&str>,
    ) -> Result<String, TasksApiError> {
        let mut req = self
            .http
            .post(format!("{}/lists/{list_id}/tasks", self.base_url))
            .bearer_auth(self.access_token)
            .json(&UpsertTaskBody {
                title,
                notes,
                due: due_date.map(format_google_due_date),
                status: Some("needsAction"),
            });
        if let Some(parent) = parent_id {
            req = req.query(&[("parent", parent)]);
        }

        let resp = req.send().await?;
        if !resp.status().is_success() {
            return Err(TasksApiError::Api {
                status: resp.status().as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }
        let created: ApiTask = resp.json().await?;
        Ok(created.id)
    }

    pub async fn update_task(
        &self,
        list_id: &str,
        task_id: &str,
        title: &str,
        notes: Option<&str>,
        due_date: Option<NaiveDate>,
        status: TaskStatus,
    ) -> Result<(), TasksApiError> {
        let resp = self
            .http
            .patch(format!("{}/lists/{list_id}/tasks/{task_id}", self.base_url))
            .bearer_auth(self.access_token)
            .json(&UpsertTaskBody {
                title,
                notes,
                due: due_date.map(format_google_due_date),
                status: Some(status.as_google_str()),
            })
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(TasksApiError::Api {
                status: resp.status().as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }
        Ok(())
    }

    pub async fn delete_task(&self, list_id: &str, task_id: &str) -> Result<(), TasksApiError> {
        let resp = self
            .http
            .delete(format!("{}/lists/{list_id}/tasks/{task_id}", self.base_url))
            .bearer_auth(self.access_token)
            .send()
            .await?;

        if !resp.status().is_success() && resp.status().as_u16() != 404 {
            return Err(TasksApiError::Api {
                status: resp.status().as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }
        Ok(())
    }
}

pub fn parse_google_due_date(rfc3339: &str) -> Option<NaiveDate> {
    if rfc3339.len() >= 10 {
        NaiveDate::parse_from_str(&rfc3339[..10], "%Y-%m-%d").ok()
    } else {
        None
    }
}

pub fn format_google_due_date(date: NaiveDate) -> String {
    format!("{}T00:00:00.000Z", date.format("%Y-%m-%d"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn google_due_date_roundtrip() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        let s = format_google_due_date(d);
        assert_eq!(s, "2026-12-25T00:00:00.000Z");
        assert_eq!(parse_google_due_date(&s), Some(d));
    }
}
