use anyhow::Result;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;
use url::Url;
use uuid::Uuid;

const GOOGLE_AUTH_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const GOOGLE_TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_USERINFO_ENDPOINT: &str = "https://www.googleapis.com/oauth2/v3/userinfo";
const GOOGLE_CALENDAR_API_BASE: &str = "https://www.googleapis.com/calendar/v3";
const GOOGLE_CALENDAR_SCOPES: &str = "https://www.googleapis.com/auth/calendar openid email";

#[derive(Debug, Error)]
pub enum GoogleApiError {
    #[error("Google OAuth não autorizado: {0}")]
    Unauthorized(String),
    #[error("Autorização do Google expirou ou foi revogada: {0}")]
    InvalidGrant(String),
    #[error("syncToken do Google expirou (410 Gone)")]
    Gone410,
    #[error("Recurso não encontrado no Google Calendar (404)")]
    NotFound404,
    #[error("Sem permissão de escrita no calendário Google (403): {0}")]
    Forbidden403(String),
    #[error("Erro na API do Google Calendar: {0}")]
    Other(String),
}

#[derive(Debug, Clone, Deserialize)]
pub struct OAuthTokenResponse {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default = "default_expires_in")]
    pub expires_in: i64,
}

fn default_expires_in() -> i64 {
    3600
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteCalendar {
    pub id: String,
    pub summary: String,
    pub background_color: Option<String>,
    pub primary: bool,
    pub access_role: String,
}

#[derive(Debug, Clone)]
pub struct RemoteEvent {
    pub id: String,
    pub status: String,
    pub summary: Option<String>,
    pub start_dt: Option<DateTime<Utc>>,
    pub end_dt: Option<DateTime<Utc>>,
    pub is_all_day: bool,
    pub etag: Option<String>,
    pub updated: Option<DateTime<Utc>>,
    pub linity_managed: bool,
    pub linity_origin: Option<String>,
    pub linity_block_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct RemoteEventsPage {
    pub events: Vec<RemoteEvent>,
    pub next_sync_token: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UpsertRemoteEventRequest {
    pub summary: String,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub color_id: Option<String>,
    pub linity_managed: bool,
    pub linity_origin: Option<String>,
    pub linity_block_id: Option<Uuid>,
}

#[derive(Debug, Clone, Default)]
pub struct ListEventsQuery {
    pub time_min: Option<DateTime<Utc>>,
    pub time_max: Option<DateTime<Utc>>,
    pub sync_token: Option<String>,
}

#[async_trait]
pub trait GoogleCalendarApi: Send + Sync {
    async fn exchange_code(
        &self,
        client_id: &str,
        client_secret: &str,
        redirect_uri: &str,
        code: &str,
    ) -> Result<OAuthTokenResponse, GoogleApiError>;

    async fn refresh_access_token(
        &self,
        client_id: &str,
        client_secret: &str,
        refresh_token: &str,
    ) -> Result<OAuthTokenResponse, GoogleApiError>;

    async fn get_userinfo_email(&self, access_token: &str) -> Result<String, GoogleApiError>;

    async fn list_calendars(
        &self,
        access_token: &str,
    ) -> Result<Vec<RemoteCalendar>, GoogleApiError>;

    async fn create_calendar(
        &self,
        access_token: &str,
        summary: &str,
        time_zone: &str,
    ) -> Result<RemoteCalendar, GoogleApiError>;

    async fn list_events(
        &self,
        access_token: &str,
        calendar_id: &str,
        query: &ListEventsQuery,
    ) -> Result<RemoteEventsPage, GoogleApiError>;

    async fn get_event(
        &self,
        access_token: &str,
        calendar_id: &str,
        event_id: &str,
    ) -> Result<RemoteEvent, GoogleApiError>;

    async fn create_event(
        &self,
        access_token: &str,
        calendar_id: &str,
        req: &UpsertRemoteEventRequest,
    ) -> Result<RemoteEvent, GoogleApiError>;

    async fn patch_event(
        &self,
        access_token: &str,
        calendar_id: &str,
        event_id: &str,
        req: &UpsertRemoteEventRequest,
    ) -> Result<RemoteEvent, GoogleApiError>;

    async fn delete_event(
        &self,
        access_token: &str,
        calendar_id: &str,
        event_id: &str,
    ) -> Result<(), GoogleApiError>;
}

pub fn build_google_oauth_url(client_id: &str, redirect_uri: &str, state: &str) -> Result<String> {
    let url = Url::parse_with_params(
        GOOGLE_AUTH_ENDPOINT,
        &[
            ("client_id", client_id),
            ("redirect_uri", redirect_uri),
            ("response_type", "code"),
            ("scope", GOOGLE_CALENDAR_SCOPES),
            ("access_type", "offline"),
            ("prompt", "consent"),
            ("include_granted_scopes", "true"),
            ("state", state),
        ],
    )?;
    Ok(url.into())
}

/// Percent-encodes a single URL path segment (safe for Google calendar IDs containing `@` and `#`).
pub fn encode_path_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for b in segment.bytes() {
        let unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if unreserved {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn classify_google_http_error(status: u16, body: &str) -> GoogleApiError {
    if status == 410 {
        return GoogleApiError::Gone410;
    }
    if status == 404 {
        return GoogleApiError::NotFound404;
    }
    if status == 403 {
        return GoogleApiError::Forbidden403(truncate_body(body));
    }
    if status == 401 {
        return GoogleApiError::Unauthorized(truncate_body(body));
    }
    if body.contains("invalid_grant") {
        return GoogleApiError::InvalidGrant(truncate_body(body));
    }
    GoogleApiError::Other(format!("HTTP {status}: {}", truncate_body(body)))
}

fn truncate_body(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.chars().count() > 280 {
        let s: String = trimmed.chars().take(280).collect();
        format!("{s}…")
    } else {
        trimmed.to_string()
    }
}

pub fn parse_remote_event(val: &Value) -> Result<RemoteEvent, GoogleApiError> {
    let id = val
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| GoogleApiError::Other("evento Google sem campo 'id'".into()))?
        .to_string();
    let status = val
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("confirmed")
        .to_string();
    let summary = val
        .get("summary")
        .and_then(Value::as_str)
        .map(str::to_string);

    let start_obj = val.get("start");
    let end_obj = val.get("end");
    let start_dt = start_obj
        .and_then(|s| s.get("dateTime"))
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.with_timezone(&Utc));
    let end_dt = end_obj
        .and_then(|e| e.get("dateTime"))
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.with_timezone(&Utc));
    let is_all_day = start_dt.is_none()
        && start_obj
            .and_then(|s| s.get("date"))
            .and_then(Value::as_str)
            .is_some();

    let etag = val.get("etag").and_then(Value::as_str).map(str::to_string);
    let updated = val
        .get("updated")
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.with_timezone(&Utc));

    let priv_props = val
        .get("extendedProperties")
        .and_then(|ep| ep.get("private"));
    let linity_managed = priv_props
        .and_then(|p| p.get("linity_managed"))
        .and_then(Value::as_str)
        == Some("1");
    let linity_origin = priv_props
        .and_then(|p| p.get("linity_origin"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let linity_block_id = priv_props
        .and_then(|p| p.get("linity_block_id"))
        .and_then(Value::as_str)
        .map(str::to_string);

    Ok(RemoteEvent {
        id,
        status,
        summary,
        start_dt,
        end_dt,
        is_all_day,
        etag,
        updated,
        linity_managed,
        linity_origin,
        linity_block_id,
    })
}

fn build_event_body(req: &UpsertRemoteEventRequest) -> Value {
    let mut map = serde_json::Map::new();
    map.insert("summary".into(), json!(req.summary));
    map.insert(
        "start".into(),
        json!({ "dateTime": req.start_at.to_rfc3339() }),
    );
    map.insert("end".into(), json!({ "dateTime": req.end_at.to_rfc3339() }));
    if let Some(ref cid) = req.color_id {
        map.insert("colorId".into(), json!(cid));
    }
    if req.linity_managed {
        let mut priv_map = serde_json::Map::new();
        priv_map.insert("linity_managed".into(), json!("1"));
        if let Some(ref origin) = req.linity_origin {
            priv_map.insert("linity_origin".into(), json!(origin));
        }
        if let Some(bid) = req.linity_block_id {
            priv_map.insert("linity_block_id".into(), json!(bid.to_string()));
        }
        map.insert(
            "extendedProperties".into(),
            json!({ "private": Value::Object(priv_map) }),
        );
    }
    Value::Object(map)
}

#[derive(Clone)]
pub struct ReqwestGoogleCalendarClient {
    http: Client,
}

impl Default for ReqwestGoogleCalendarClient {
    fn default() -> Self {
        Self::new()
    }
}

impl ReqwestGoogleCalendarClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self { http }
    }

    async fn decode_json_response(&self, resp: reqwest::Response) -> Result<Value, GoogleApiError> {
        let status = resp.status().as_u16();
        let body = resp
            .text()
            .await
            .map_err(|e| GoogleApiError::Other(e.to_string()))?;
        if !(200..300).contains(&status) {
            return Err(classify_google_http_error(status, &body));
        }
        serde_json::from_str(&body)
            .map_err(|e| GoogleApiError::Other(format!("JSON inválido do Google: {e}")))
    }
}

#[async_trait]
impl GoogleCalendarApi for ReqwestGoogleCalendarClient {
    async fn exchange_code(
        &self,
        client_id: &str,
        client_secret: &str,
        redirect_uri: &str,
        code: &str,
    ) -> Result<OAuthTokenResponse, GoogleApiError> {
        let mut form = vec![
            ("code", code),
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("grant_type", "authorization_code"),
        ];
        if !redirect_uri.is_empty() {
            form.push(("redirect_uri", redirect_uri));
        }
        let resp = self
            .http
            .post(GOOGLE_TOKEN_ENDPOINT)
            .form(&form)
            .send()
            .await
            .map_err(|e| GoogleApiError::Other(e.to_string()))?;
        let val = self.decode_json_response(resp).await?;
        serde_json::from_value(val)
            .map_err(|e| GoogleApiError::Other(format!("OAuth token inválido: {e}")))
    }

    async fn refresh_access_token(
        &self,
        client_id: &str,
        client_secret: &str,
        refresh_token: &str,
    ) -> Result<OAuthTokenResponse, GoogleApiError> {
        let resp = self
            .http
            .post(GOOGLE_TOKEN_ENDPOINT)
            .form(&[
                ("client_id", client_id),
                ("client_secret", client_secret),
                ("refresh_token", refresh_token),
                ("grant_type", "refresh_token"),
            ])
            .send()
            .await
            .map_err(|e| GoogleApiError::Other(e.to_string()))?;
        let val = self.decode_json_response(resp).await?;
        serde_json::from_value(val)
            .map_err(|e| GoogleApiError::Other(format!("OAuth refresh inválido: {e}")))
    }

    async fn get_userinfo_email(&self, access_token: &str) -> Result<String, GoogleApiError> {
        let resp = self
            .http
            .get(GOOGLE_USERINFO_ENDPOINT)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| GoogleApiError::Other(e.to_string()))?;
        let val = self.decode_json_response(resp).await?;
        val.get("email")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| GoogleApiError::Other("userinfo Google sem e-mail".into()))
    }

    async fn list_calendars(
        &self,
        access_token: &str,
    ) -> Result<Vec<RemoteCalendar>, GoogleApiError> {
        let mut out = Vec::new();
        let mut page_token: Option<String> = None;

        loop {
            let mut url =
                Url::parse(&format!("{GOOGLE_CALENDAR_API_BASE}/users/me/calendarList"))
                    .map_err(|e| GoogleApiError::Other(e.to_string()))?;
            {
                let mut q = url.query_pairs_mut();
                q.append_pair("minAccessRole", "reader");
                q.append_pair("maxResults", "250");
                if let Some(ref pt) = page_token {
                    q.append_pair("pageToken", pt);
                }
            }

            let resp = self
                .http
                .get(url)
                .bearer_auth(access_token)
                .send()
                .await
                .map_err(|e| GoogleApiError::Other(e.to_string()))?;
            let val = self.decode_json_response(resp).await?;

            if let Some(items) = val.get("items").and_then(Value::as_array) {
                for item in items {
                    let Some(id) = item.get("id").and_then(Value::as_str) else {
                        continue;
                    };
                    let summary = item
                        .get("summaryOverride")
                        .or_else(|| item.get("summary"))
                        .and_then(Value::as_str)
                        .unwrap_or(id)
                        .to_string();
                    let background_color = item
                        .get("backgroundColor")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    let primary = item
                        .get("primary")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let access_role = item
                        .get("accessRole")
                        .and_then(Value::as_str)
                        .unwrap_or("reader")
                        .to_string();
                    out.push(RemoteCalendar {
                        id: id.to_string(),
                        summary,
                        background_color,
                        primary,
                        access_role,
                    });
                }
            }

            match val.get("nextPageToken").and_then(Value::as_str) {
                Some(next) if !next.is_empty() => page_token = Some(next.to_string()),
                _ => break,
            }
        }

        Ok(out)
    }

    async fn create_calendar(
        &self,
        access_token: &str,
        summary: &str,
        time_zone: &str,
    ) -> Result<RemoteCalendar, GoogleApiError> {
        let resp = self
            .http
            .post(format!("{GOOGLE_CALENDAR_API_BASE}/calendars"))
            .bearer_auth(access_token)
            .json(&json!({
                "summary": summary,
                "timeZone": time_zone
            }))
            .send()
            .await
            .map_err(|e| GoogleApiError::Other(e.to_string()))?;
        let val = self.decode_json_response(resp).await?;
        let id = val
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| GoogleApiError::Other("calendário criado sem id".into()))?
            .to_string();
        Ok(RemoteCalendar {
            id,
            summary: val
                .get("summary")
                .and_then(Value::as_str)
                .unwrap_or(summary)
                .to_string(),
            background_color: None,
            primary: false,
            access_role: "owner".to_string(),
        })
    }

    async fn list_events(
        &self,
        access_token: &str,
        calendar_id: &str,
        query: &ListEventsQuery,
    ) -> Result<RemoteEventsPage, GoogleApiError> {
        let cal_seg = encode_path_segment(calendar_id);
        let base = format!("{GOOGLE_CALENDAR_API_BASE}/calendars/{cal_seg}/events");
        let mut all_events = Vec::new();
        let mut page_token: Option<String> = None;
        let mut next_sync_token: Option<String> = None;

        loop {
            let mut url =
                Url::parse(&base).map_err(|e| GoogleApiError::Other(e.to_string()))?;
            {
                let mut q = url.query_pairs_mut();
                q.append_pair("maxResults", "250");
                if let Some(ref st) = query.sync_token {
                    q.append_pair("syncToken", st);
                } else {
                    q.append_pair("singleEvents", "true");
                    q.append_pair("showDeleted", "true");
                    if let Some(min) = query.time_min {
                        q.append_pair("timeMin", &min.to_rfc3339());
                    }
                    if let Some(max) = query.time_max {
                        q.append_pair("timeMax", &max.to_rfc3339());
                    }
                }
                if let Some(ref pt) = page_token {
                    q.append_pair("pageToken", pt);
                }
            }

            let resp = self
                .http
                .get(url)
                .bearer_auth(access_token)
                .send()
                .await
                .map_err(|e| GoogleApiError::Other(e.to_string()))?;
            let val = self.decode_json_response(resp).await?;

            if let Some(items) = val.get("items").and_then(Value::as_array) {
                for item in items {
                    if let Ok(ev) = parse_remote_event(item) {
                        all_events.push(ev);
                    }
                }
            }

            if let Some(st) = val.get("nextSyncToken").and_then(Value::as_str) {
                next_sync_token = Some(st.to_string());
            }

            match val.get("nextPageToken").and_then(Value::as_str) {
                Some(next) if !next.is_empty() => page_token = Some(next.to_string()),
                _ => break,
            }
        }

        Ok(RemoteEventsPage {
            events: all_events,
            next_sync_token,
        })
    }

    async fn get_event(
        &self,
        access_token: &str,
        calendar_id: &str,
        event_id: &str,
    ) -> Result<RemoteEvent, GoogleApiError> {
        let cal_seg = encode_path_segment(calendar_id);
        let ev_seg = encode_path_segment(event_id);
        let url = format!("{GOOGLE_CALENDAR_API_BASE}/calendars/{cal_seg}/events/{ev_seg}");
        let resp = self
            .http
            .get(url)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| GoogleApiError::Other(e.to_string()))?;
        let val = self.decode_json_response(resp).await?;
        parse_remote_event(&val)
    }

    async fn create_event(
        &self,
        access_token: &str,
        calendar_id: &str,
        req: &UpsertRemoteEventRequest,
    ) -> Result<RemoteEvent, GoogleApiError> {
        let cal_seg = encode_path_segment(calendar_id);
        let url = format!("{GOOGLE_CALENDAR_API_BASE}/calendars/{cal_seg}/events");
        let resp = self
            .http
            .post(url)
            .bearer_auth(access_token)
            .json(&build_event_body(req))
            .send()
            .await
            .map_err(|e| GoogleApiError::Other(e.to_string()))?;
        let val = self.decode_json_response(resp).await?;
        parse_remote_event(&val)
    }

    async fn patch_event(
        &self,
        access_token: &str,
        calendar_id: &str,
        event_id: &str,
        req: &UpsertRemoteEventRequest,
    ) -> Result<RemoteEvent, GoogleApiError> {
        let cal_seg = encode_path_segment(calendar_id);
        let ev_seg = encode_path_segment(event_id);
        let url = format!("{GOOGLE_CALENDAR_API_BASE}/calendars/{cal_seg}/events/{ev_seg}");
        let resp = self
            .http
            .patch(url)
            .bearer_auth(access_token)
            .json(&build_event_body(req))
            .send()
            .await
            .map_err(|e| GoogleApiError::Other(e.to_string()))?;
        let val = self.decode_json_response(resp).await?;
        parse_remote_event(&val)
    }

    async fn delete_event(
        &self,
        access_token: &str,
        calendar_id: &str,
        event_id: &str,
    ) -> Result<(), GoogleApiError> {
        let cal_seg = encode_path_segment(calendar_id);
        let ev_seg = encode_path_segment(event_id);
        let url = format!("{GOOGLE_CALENDAR_API_BASE}/calendars/{cal_seg}/events/{ev_seg}");
        let resp = self
            .http
            .delete(url)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| GoogleApiError::Other(e.to_string()))?;
        let status = resp.status().as_u16();
        if (200..300).contains(&status) || status == 204 {
            return Ok(());
        }
        let body = resp.text().await.unwrap_or_default();
        Err(classify_google_http_error(status, &body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn oauth_url_includes_offline_consent_and_calendar_scope() {
        let url = build_google_oauth_url(
            "cid-123",
            "https://box.tail.ts.net/oauth/google/callback",
            "st-xyz",
        )
        .unwrap();
        assert!(url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"));
        assert!(url.contains("client_id=cid-123"));
        assert!(url.contains("access_type=offline"));
        assert!(url.contains("prompt=consent"));
        assert!(url.contains("state=st-xyz"));
        assert!(url.contains("calendar"));
    }

    #[test]
    fn parses_all_day_vs_timed_and_extended_properties() {
        let all_day = parse_remote_event(&json!({
            "id": "ev-all-day",
            "status": "confirmed",
            "summary": "Feriado",
            "start": { "date": "2027-01-01" },
            "end": { "date": "2027-01-02" }
        }))
        .unwrap();
        assert!(all_day.is_all_day);
        assert!(all_day.start_dt.is_none());
        assert!(!all_day.linity_managed);

        let timed = parse_remote_event(&json!({
            "id": "ev-timed",
            "status": "confirmed",
            "summary": "[TCC] Escrever",
            "etag": "\"abc\"",
            "updated": "2027-01-01T12:00:00Z",
            "start": { "dateTime": "2027-01-02T14:00:00-03:00" },
            "end": { "dateTime": "2027-01-02T15:30:00-03:00" },
            "extendedProperties": {
                "private": {
                    "linity_managed": "1",
                    "linity_origin": "linity",
                    "linity_block_id": "11111111-1111-1111-1111-111111111111"
                }
            }
        }))
        .unwrap();
        assert!(!timed.is_all_day);
        assert!(timed.start_dt.is_some());
        assert!(timed.end_dt.is_some());
        assert!(timed.linity_managed);
        assert_eq!(timed.linity_origin.as_deref(), Some("linity"));
        assert_eq!(
            timed.linity_block_id.as_deref(),
            Some("11111111-1111-1111-1111-111111111111")
        );
    }

    #[test]
    fn maps_google_http_error_statuses_precisely() {
        assert!(matches!(
            classify_google_http_error(410, "sync token expired"),
            GoogleApiError::Gone410
        ));
        assert!(matches!(
            classify_google_http_error(404, "not found"),
            GoogleApiError::NotFound404
        ));
        assert!(matches!(
            classify_google_http_error(403, "forbidden"),
            GoogleApiError::Forbidden403(_)
        ));
        assert!(matches!(
            classify_google_http_error(401, "unauthorized"),
            GoogleApiError::Unauthorized(_)
        ));
        assert!(matches!(
            classify_google_http_error(400, r#"{"error":"invalid_grant"}"#),
            GoogleApiError::InvalidGrant(_)
        ));
    }

    #[test]
    fn encodes_calendar_id_path_segments_safely() {
        let encoded = encode_path_segment("pt.brazilian#holiday@group.v.calendar.google.com");
        assert!(!encoded.contains('#'));
        assert!(encoded.contains("%23"));
        assert!(encoded.contains("%40"));
    }
}
