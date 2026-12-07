//! The Google Calendar v3 calls the agenda sync needs, each taking a current
//! access token (see `GoogleCalendarConnection::fresh_access_token`).

use laravel::http::client::{self, PendingRequest, Response};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::{Value, json};

pub const BASE_URL: &str = "https://www.googleapis.com/calendar/v3";

/// A Calendar call that did not go through. The reason is a short code that
/// never carries a token, so it is safe to report.
#[derive(Debug, thiserror::Error)]
pub enum CalendarError {
    /// Google refused the refresh token: access was revoked.
    #[error("google_calendar_access_revoked:{0}")]
    AccessRevoked(&'static str),
    #[error("google_calendar_request_failed:{0}")]
    RequestFailed(&'static str),
}

impl CalendarError {
    pub fn reason(&self) -> &'static str {
        match self {
            Self::AccessRevoked(reason) | Self::RequestFailed(reason) => reason,
        }
    }
}

/// A push-notification channel Google opened on a calendar.
#[derive(Clone, Debug, PartialEq)]
pub struct Watch {
    pub resource_id: String,
    pub expires_at: Timestamp,
}

/// One page of `events.list`.
#[derive(Clone, Debug, PartialEq)]
pub struct EventPage {
    pub events: Vec<Value>,
    pub next_page_token: Option<String>,
    pub next_sync_token: Option<String>,
}

/// The id and etag Google gave an event it stored.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredEvent {
    pub id: String,
    pub etag: String,
}

pub async fn watch_events(
    access_token: &str,
    calendar_id: &str,
    channel_id: &str,
    channel_token: &str,
    address: &str,
    ttl_seconds: i64,
) -> Result<Watch, CalendarError> {
    let response = send(
        api(access_token)
            .post("/calendars/{calendar}/events/watch")
            .url_parameters([("calendar", calendar_id)])
            .json(json!({
                "id": channel_id,
                "type": "web_hook",
                "address": address,
                "token": channel_token,
                "params": { "ttl": ttl_seconds.to_string() },
            })),
    )
    .await?;

    let body = ensure_successful(&response)?;

    let resource_id = non_empty(&body["resourceId"]).ok_or(MALFORMED)?;
    let expiration: i64 = non_empty(&body["expiration"])
        .and_then(|expiration| expiration.parse().ok())
        .ok_or(MALFORMED)?;

    Ok(Watch {
        resource_id,
        expires_at: Timestamp::from_millisecond(expiration).map_err(|_| MALFORMED)?,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EventsQuery<'a> {
    single_events: &'a str,
    show_deleted: &'a str,
    max_results: u16,
    sync_token: Option<&'a str>,
    page_token: Option<&'a str>,
}

pub async fn list_events(
    access_token: &str,
    calendar_id: &str,
    sync_token: Option<&str>,
    page_token: Option<&str>,
) -> Result<EventPage, CalendarError> {
    let response = send(
        api(access_token)
            .get("/calendars/{calendar}/events")
            .url_parameters([("calendar", calendar_id)])
            .query(EventsQuery {
                single_events: "true",
                show_deleted: "true",
                max_results: 250,
                sync_token,
                page_token,
            }),
    )
    .await?;

    let body = ensure_successful(&response)?;

    Ok(EventPage {
        events: body["items"].as_array().cloned().unwrap_or_default(),
        next_page_token: body["nextPageToken"].as_str().map(str::to_owned),
        next_sync_token: body["nextSyncToken"].as_str().map(str::to_owned),
    })
}

/// Creates a secondary calendar and returns its id.
pub async fn create_calendar(access_token: &str, summary: &str, time_zone: &str) -> Result<String, CalendarError> {
    let response = send(
        api(access_token)
            .post("/calendars")
            .json(json!({ "summary": summary, "timeZone": time_zone })),
    )
    .await?;

    non_empty(&ensure_successful(&response)?["id"]).ok_or(MALFORMED)
}

/// Deleting a calendar Google no longer has counts as done.
pub async fn delete_calendar(access_token: &str, calendar_id: &str) -> Result<(), CalendarError> {
    let response = send(
        api(access_token)
            .delete("/calendars/{calendar}")
            .url_parameters([("calendar", calendar_id)]),
    )
    .await?;

    ensure_gone_or_successful(&response)
}

pub async fn calendar_exists(access_token: &str, calendar_id: &str) -> Result<bool, CalendarError> {
    let response = send(
        api(access_token)
            .get("/calendars/{calendar}")
            .url_parameters([("calendar", calendar_id)]),
    )
    .await?;

    if is_gone(&response) {
        return Ok(false);
    }

    ensure_successful(&response)?;

    Ok(true)
}

pub async fn stop_channel(access_token: &str, channel_id: &str, resource_id: &str) -> Result<(), CalendarError> {
    let response = send(
        api(access_token)
            .post("/channels/stop")
            .json(json!({ "id": channel_id, "resourceId": resource_id })),
    )
    .await?;

    ensure_gone_or_successful(&response)
}

pub async fn insert_event(
    access_token: &str,
    calendar_id: &str,
    payload: &Value,
) -> Result<StoredEvent, CalendarError> {
    let response = send(
        api(access_token)
            .post("/calendars/{calendar}/events")
            .url_parameters([("calendar", calendar_id)])
            .json(payload),
    )
    .await?;

    stored_event(&response)
}

pub async fn patch_event(
    access_token: &str,
    calendar_id: &str,
    event_id: &str,
    payload: &Value,
) -> Result<StoredEvent, CalendarError> {
    let response = send(
        api(access_token)
            .patch("/calendars/{calendar}/events/{event}")
            .url_parameters([("calendar", calendar_id), ("event", event_id)])
            .json(payload),
    )
    .await?;

    stored_event(&response)
}

/// Deleting an event Google no longer has counts as done.
pub async fn delete_event(access_token: &str, calendar_id: &str, event_id: &str) -> Result<(), CalendarError> {
    let response = send(
        api(access_token)
            .delete("/calendars/{calendar}/events/{event}")
            .url_parameters([("calendar", calendar_id), ("event", event_id)]),
    )
    .await?;

    ensure_gone_or_successful(&response)
}

const MALFORMED: CalendarError = CalendarError::RequestFailed("malformed_response");

fn api(access_token: &str) -> PendingRequest {
    client::base_url(BASE_URL)
        .token(access_token)
        .accept_json()
        .timeout(5.seconds())
}

async fn send(request: PendingRequest) -> Result<Response, CalendarError> {
    request
        .await
        .map_err(|_| CalendarError::RequestFailed("connection_failed"))
}

fn ensure_successful(response: &Response) -> Result<Value, CalendarError> {
    if response.failed() {
        return Err(CalendarError::RequestFailed(failure_reason(response.status().as_u16())));
    }

    Ok(response.json().unwrap_or(Value::Null))
}

fn ensure_gone_or_successful(response: &Response) -> Result<(), CalendarError> {
    if is_gone(response) {
        return Ok(());
    }

    ensure_successful(response).map(drop)
}

fn stored_event(response: &Response) -> Result<StoredEvent, CalendarError> {
    let body = ensure_successful(response)?;

    Ok(StoredEvent {
        id: non_empty(&body["id"]).ok_or(MALFORMED)?,
        etag: non_empty(&body["etag"]).ok_or(MALFORMED)?,
    })
}

fn is_gone(response: &Response) -> bool {
    response.status() == 404 || response.status() == 410
}

fn non_empty(value: &Value) -> Option<String> {
    value.as_str().filter(|value| !value.is_empty()).map(str::to_owned)
}

fn failure_reason(status: u16) -> &'static str {
    match status {
        401 => "unauthorized",
        403 => "forbidden",
        404 => "not_found",
        409 => "conflict",
        410 => "gone",
        429 => "rate_limited",
        500.. => "server_error",
        _ => "http_error",
    }
}
