use std::sync::{Arc, Mutex};

use anyhow::Result;
use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::{FixedOffset, TimeZone, Utc};
use http_body_util::BodyExt;
use routine_core::ParsedTimetable;
use routine_core::hydration::HydrationStatus;
use routine_server::agent::PersonalAgent;
use routine_server::config::AppConfig;
use routine_server::daemon::tick_once;
use routine_server::db::Database;
use routine_server::http::{AppState, build_router};
use routine_server::llm::{LlmMessage, LlmProvider, LlmTurn, ToolSpec};
use routine_server::messaging::MessagingChannel;
use routine_server::service::RoutineService;
use serde_json::{Value, json};
use tower::ServiceExt;

struct DummyLlm;

#[async_trait]
impl LlmProvider for DummyLlm {
    fn provider_name(&self) -> &'static str {
        "dummy"
    }

    async fn chat_with_tools(&self, _messages: &[LlmMessage], _tools: &[ToolSpec]) -> Result<LlmTurn> {
        Ok(LlmTurn::Text("ok".into()))
    }

    async fn extract_schedule_from_pdf(
        &self,
        _pdf_bytes: &[u8],
        _hint: Option<&str>,
    ) -> Result<ParsedTimetable> {
        Ok(ParsedTimetable {
            semester_label: "2026/1".into(),
            courses: vec![],
            warnings: vec![],
        })
    }
}

#[derive(Default)]
struct RecordingMessenger {
    sent: Mutex<Vec<(String, String, String)>>,
}

#[async_trait]
impl MessagingChannel for RecordingMessenger {
    async fn send_text(&self, chat_id: &str, text: &str) -> Result<()> {
        self.sent
            .lock()
            .unwrap()
            .push((chat_id.into(), String::new(), text.into()));
        Ok(())
    }

    async fn send_notification(
        &self,
        target: &str,
        title: &str,
        body: &str,
        _priority: Option<u8>,
        _tags: &[&str],
    ) -> Result<()> {
        self.sent
            .lock()
            .unwrap()
            .push((target.into(), title.into(), body.into()));
        Ok(())
    }

    async fn download_media(&self, _media_url: &str) -> Result<Vec<u8>> {
        Ok(vec![])
    }
}

fn test_config() -> AppConfig {
    AppConfig {
        bind_addr: "127.0.0.1:0".into(),
        database_url: "sqlite::memory:".into(),
        api_auth_token: "test-secret".into(),
        mcp_auth_token: "test-mcp-secret".into(),
        mcp_public_base_url: None,
        mcp_oauth_password: "oauth-test-password".into(),
        mcp_allow_static_token: true,
        mcp_oauth_static_client_id: None,
        mcp_oauth_static_client_secret: None,
        mcp_oauth_static_redirect_uris: vec![],
        local_tz_offset_minutes: -180,
        llm_provider: "dummy".into(),
        gemini_api_key: String::new(),
        gemini_model: "dummy".into(),
        openai_compat_base_url: String::new(),
        openai_compat_api_key: String::new(),
        openai_compat_model: String::new(),
        notification_provider: "ntfy".into(),
        ntfy_base_url: "http://ntfy".into(),
        ntfy_public_base_url: None,
        ntfy_topic: "linity-test".into(),
        ntfy_token: String::new(),
        waha_base_url: String::new(),
        waha_api_key: String::new(),
        waha_session: "default".into(),
        waha_webhook_secret: String::new(),
        whatsapp_allowed_chat_ids: vec![],
        whatsapp_primary_chat_id: String::new(),
        morning_briefing_time: "07:00".into(),
        evening_checkin_time: "22:30".into(),
        reminder_lead_minutes: 15,
        google_client_id: String::new(),
        google_client_secret: String::new(),
        google_redirect_uri: None,
        google_sync_interval_secs: 180,
        google_sync_past_days: 7,
        google_sync_future_days: 30,
    }
}

async fn setup() -> (axum::Router, RoutineService, Arc<RecordingMessenger>) {
    let cfg = test_config();
    let db = Database::connect(&cfg.database_url).await.unwrap();
    let service = RoutineService::new(db, cfg);
    let llm: Arc<dyn LlmProvider> = Arc::new(DummyLlm);
    let messenger = Arc::new(RecordingMessenger::default());
    let agent = PersonalAgent::new(service.clone(), llm.clone());
    let router = build_router(AppState {
        service: service.clone(),
        agent,
        llm,
        messenger: messenger.clone(),
        google_sync: routine_server::google_calendar::GoogleCalendarSyncer::new(
            service.clone(),
            Arc::new(routine_server::google_calendar::client::ReqwestGoogleCalendarClient::new()),
        ),
    });
    (router, service, messenger)
}

async fn read_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn hydration_http_lifecycle_log_settings_and_delete() {
    let (app, _service, _messenger) = setup().await;

    // 1. Default status
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/hydration")
                .header("authorization", "Bearer test-secret")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let initial: HydrationStatus = serde_json::from_value(read_json(resp).await).unwrap();
    assert_eq!(initial.today_total_ml, 0);
    assert_eq!(initial.settings.daily_goal_ml, 2500);
    assert_eq!(initial.recent_days.len(), 7);

    // 2. Update settings (goal = 1000 ml, interval = 60 min)
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/v1/hydration/settings")
                .header("authorization", "Bearer test-secret")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "daily_goal_ml": 1000,
                        "reminder_interval_minutes": 60,
                        "default_cup_ml": 300
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let updated: HydrationStatus = serde_json::from_value(read_json(resp).await).unwrap();
    assert_eq!(updated.settings.daily_goal_ml, 1000);
    assert_eq!(updated.settings.default_cup_ml, 300);

    // 3. Log 600 ml + 500 ml -> goal reached!
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/hydration/logs")
                .header("authorization", "Bearer test-secret")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "amount_ml": 600 }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let after1: HydrationStatus = serde_json::from_value(read_json(resp).await).unwrap();
    assert_eq!(after1.today_total_ml, 600);
    assert!(!after1.goal_reached);

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/hydration/logs")
                .header("authorization", "Bearer test-secret")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "amount_ml": 500 }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let after2: HydrationStatus = serde_json::from_value(read_json(resp).await).unwrap();
    assert_eq!(after2.today_total_ml, 1100);
    assert!(after2.goal_reached);
    assert_eq!(after2.current_streak_days, 1);
    assert_eq!(after2.today_entries.len(), 2);

    // 4. Delete one log entry -> back below goal
    let entry_id = after2.today_entries[0].id;
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/v1/hydration/logs/{entry_id}"))
                .header("authorization", "Bearer test-secret")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let after_del: HydrationStatus = serde_json::from_value(read_json(resp).await).unwrap();
    assert_eq!(after_del.today_entries.len(), 1);
    assert!(!after_del.goal_reached);
}

#[tokio::test]
async fn hydration_daemon_sends_once_and_respects_interval() {
    let (_app, service, messenger) = setup().await;

    // Configure an always-open active window (00:00..24:00) with 15 min interval
    service
        .update_hydration_settings(routine_core::hydration::UpdateHydrationSettingsRequest {
            enabled: Some(true),
            daily_goal_ml: Some(2000),
            default_cup_ml: Some(250),
            reminder_interval_minutes: Some(15),
            active_start_minute: Some(0),
            active_end_minute: Some(1440),
            respect_sleep_blocks: Some(true),
        })
        .await
        .unwrap();

    // Ensure local time is at least 15m past midnight; otherwise set last_reminded_at in the past
    let offset = FixedOffset::east_opt(-180 * 60).unwrap();
    let local_now = Utc::now().with_timezone(&offset);
    let midnight_plus_15 = offset
        .from_local_datetime(&local_now.date_naive().and_hms_opt(0, 15, 0).unwrap())
        .single()
        .unwrap()
        .with_timezone(&Utc);
    if Utc::now() < midnight_plus_15 {
        // Test ran in the first 15 minutes of local day; skip live clock assertion
        return;
    }

    // First tick should send hydration reminder
    tick_once(&service, messenger.as_ref()).await.unwrap();
    let count_after_first = messenger
        .sent
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, title, _)| title.contains("beber água"))
        .count();
    assert_eq!(count_after_first, 1);

    // Immediate second tick must NOT send again (deduped by last_reminded_at)
    tick_once(&service, messenger.as_ref()).await.unwrap();
    let count_after_second = messenger
        .sent
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, title, _)| title.contains("beber água"))
        .count();
    assert_eq!(count_after_second, 1);
}
