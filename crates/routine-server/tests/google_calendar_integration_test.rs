use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use chrono::{Duration, Utc};
use http_body_util::BodyExt;
use routine_core::{
    BlockKind, BlockStatus, Priority, Project, ProjectStatus, Task, TaskStatus, TimeBlock,
};
use routine_server::agent::PersonalAgent;
use routine_server::config::AppConfig;
use routine_server::db::Database;
use routine_server::google_calendar::GoogleCalendarSyncer;
use routine_server::google_calendar::client::{
    GoogleApiError, GoogleCalendarApi, ListEventsQuery, OAuthTokenResponse, RemoteCalendar,
    RemoteEvent, RemoteEventsPage, UpsertRemoteEventRequest,
};
use routine_server::http::{AppState, build_router};
use routine_server::llm::{LlmMessage, LlmProvider, LlmTurn, ToolSpec};
use routine_server::messaging::MessagingChannel;
use routine_server::service::RoutineService;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

struct DummyLlm;

#[async_trait]
impl LlmProvider for DummyLlm {
    fn provider_name(&self) -> &'static str {
        "dummy"
    }
    async fn chat_with_tools(&self, _: &[LlmMessage], _: &[ToolSpec]) -> Result<LlmTurn> {
        Ok(LlmTurn::Text("ok".into()))
    }
    async fn extract_schedule_from_pdf(
        &self,
        _: &[u8],
        _: Option<&str>,
    ) -> Result<routine_core::ParsedTimetable> {
        anyhow::bail!("unused")
    }
}

struct DummyMessenger;

#[async_trait]
impl MessagingChannel for DummyMessenger {
    async fn send_text(&self, _: &str, _: &str) -> Result<()> {
        Ok(())
    }
    async fn download_media(&self, _: &str) -> Result<Vec<u8>> {
        Ok(vec![])
    }
}

#[derive(Default)]
struct MockState {
    calendars: Vec<RemoteCalendar>,
    events: HashMap<String, Vec<RemoteEvent>>,
    patched_count: u32,
    deleted_count: u32,
    next_id: u32,
    last_exchange_redirect_uri: Option<String>,
}

struct MockGoogleApi {
    state: Mutex<MockState>,
}

impl MockGoogleApi {
    fn new() -> Self {
        let mut s = MockState::default();
        s.calendars.push(RemoteCalendar {
            id: "primary".into(),
            summary: "Principal".into(),
            background_color: Some("#4285F4".into()),
            primary: true,
            access_role: "owner".into(),
        });
        s.calendars.push(RemoteCalendar {
            id: "holidays".into(),
            summary: "Feriados".into(),
            background_color: Some("#0B8043".into()),
            primary: false,
            access_role: "reader".into(),
        });
        Self {
            state: Mutex::new(s),
        }
    }
}

#[async_trait]
impl GoogleCalendarApi for MockGoogleApi {
    async fn exchange_code(
        &self,
        _: &str,
        _: &str,
        redirect_uri: &str,
        _: &str,
    ) -> Result<OAuthTokenResponse, GoogleApiError> {
        self.state.lock().unwrap().last_exchange_redirect_uri = Some(redirect_uri.to_string());
        Ok(OAuthTokenResponse {
            access_token: "acc-tok".into(),
            refresh_token: Some("ref-tok".into()),
            expires_in: 3600,
        })
    }

    async fn refresh_access_token(
        &self,
        _: &str,
        _: &str,
        _: &str,
    ) -> Result<OAuthTokenResponse, GoogleApiError> {
        Ok(OAuthTokenResponse {
            access_token: "acc-tok-2".into(),
            refresh_token: None,
            expires_in: 3600,
        })
    }

    async fn get_userinfo_email(&self, _: &str) -> Result<String, GoogleApiError> {
        Ok("alice@example.com".into())
    }

    async fn list_calendars(&self, _: &str) -> Result<Vec<RemoteCalendar>, GoogleApiError> {
        Ok(self.state.lock().unwrap().calendars.clone())
    }

    async fn create_calendar(
        &self,
        _: &str,
        summary: &str,
        _: &str,
    ) -> Result<RemoteCalendar, GoogleApiError> {
        let mut s = self.state.lock().unwrap();
        s.next_id += 1;
        let cal = RemoteCalendar {
            id: format!("linity-cal-{}", s.next_id),
            summary: summary.to_string(),
            background_color: None,
            primary: false,
            access_role: "owner".into(),
        };
        s.calendars.push(cal.clone());
        Ok(cal)
    }

    async fn list_events(
        &self,
        _: &str,
        calendar_id: &str,
        _: &ListEventsQuery,
    ) -> Result<RemoteEventsPage, GoogleApiError> {
        let events = self
            .state
            .lock()
            .unwrap()
            .events
            .get(calendar_id)
            .cloned()
            .unwrap_or_default();
        Ok(RemoteEventsPage {
            events,
            next_sync_token: Some(format!("st-{calendar_id}")),
        })
    }

    async fn get_event(
        &self,
        _: &str,
        calendar_id: &str,
        event_id: &str,
    ) -> Result<RemoteEvent, GoogleApiError> {
        self.state
            .lock()
            .unwrap()
            .events
            .get(calendar_id)
            .and_then(|l| l.iter().find(|e| e.id == event_id).cloned())
            .ok_or(GoogleApiError::NotFound404)
    }

    async fn create_event(
        &self,
        _: &str,
        calendar_id: &str,
        req: &UpsertRemoteEventRequest,
    ) -> Result<RemoteEvent, GoogleApiError> {
        let mut s = self.state.lock().unwrap();
        s.next_id += 1;
        let ev = RemoteEvent {
            id: format!("gev-{}", s.next_id),
            status: "confirmed".into(),
            summary: Some(req.summary.clone()),
            start_dt: Some(req.start_at),
            end_dt: Some(req.end_at),
            is_all_day: false,
            etag: Some("e-new".into()),
            updated: Some(Utc::now()),
            linity_managed: req.linity_managed,
            linity_origin: req.linity_origin.clone(),
            linity_block_id: req.linity_block_id.map(|u| u.to_string()),
        };
        s.events
            .entry(calendar_id.to_string())
            .or_default()
            .push(ev.clone());
        Ok(ev)
    }

    async fn patch_event(
        &self,
        _: &str,
        calendar_id: &str,
        event_id: &str,
        req: &UpsertRemoteEventRequest,
    ) -> Result<RemoteEvent, GoogleApiError> {
        let mut s = self.state.lock().unwrap();
        s.patched_count += 1;
        let ev = s
            .events
            .entry(calendar_id.to_string())
            .or_default()
            .iter_mut()
            .find(|e| e.id == event_id)
            .ok_or(GoogleApiError::NotFound404)?;
        ev.summary = Some(req.summary.clone());
        ev.start_dt = Some(req.start_at);
        ev.end_dt = Some(req.end_at);
        ev.updated = Some(Utc::now());
        Ok(ev.clone())
    }

    async fn delete_event(
        &self,
        _: &str,
        calendar_id: &str,
        event_id: &str,
    ) -> Result<(), GoogleApiError> {
        let mut s = self.state.lock().unwrap();
        s.deleted_count += 1;
        if let Some(list) = s.events.get_mut(calendar_id) {
            list.retain(|e| e.id != event_id);
        }
        Ok(())
    }
}

fn test_config(configured: bool) -> AppConfig {
    AppConfig {
        bind_addr: "127.0.0.1:0".into(),
        database_url: "sqlite::memory:".into(),
        api_auth_token: "test-secret".into(),
        mcp_auth_token: "test-mcp".into(),
        mcp_public_base_url: if configured {
            Some("https://box.tail.ts.net".into())
        } else {
            None
        },
        mcp_oauth_password: "pass".into(),
        mcp_allow_static_token: true,
        mcp_oauth_static_client_id: None,
        mcp_oauth_static_client_secret: None,
        mcp_oauth_static_redirect_uris: vec![],
        local_tz_offset_minutes: -180,
        llm_provider: "dummy".into(),
        gemini_api_key: String::new(),
        gemini_model: String::new(),
        openai_compat_base_url: String::new(),
        openai_compat_api_key: String::new(),
        openai_compat_model: String::new(),
        notification_provider: "none".into(),
        waha_base_url: String::new(),
        waha_session: "default".into(),
        waha_api_key: String::new(),
        waha_webhook_secret: String::new(),
        whatsapp_allowed_chat_ids: vec![],
        whatsapp_primary_chat_id: String::new(),
        reminder_lead_minutes: 15,
        morning_briefing_time: "07:30".into(),
        evening_checkin_time: "21:30".into(),
        google_client_id: if configured { "cid".into() } else { String::new() },
        google_client_secret: if configured { "csec".into() } else { String::new() },
        google_redirect_uri: None,
        google_sync_interval_secs: 180,
        google_sync_past_days: 7,
        google_sync_future_days: 30,
    }
}

async fn setup(
    configured: bool,
) -> (axum::Router, RoutineService, PersonalAgent, Arc<MockGoogleApi>) {
    let cfg = test_config(configured);
    let db = Database::connect(&cfg.database_url).await.unwrap();
    let service = RoutineService::new(db, cfg);
    let api = Arc::new(MockGoogleApi::new());
    let google_sync = GoogleCalendarSyncer::new(service.clone(), api.clone());
    let llm: Arc<dyn LlmProvider> = Arc::new(DummyLlm);
    let agent = PersonalAgent::new(service.clone(), llm.clone())
        .with_google_sync(google_sync.clone());
    let messenger: Arc<dyn MessagingChannel> = Arc::new(DummyMessenger);
    let state = AppState {
        service: service.clone(),
        agent: agent.clone(),
        llm,
        messenger,
        google_sync,
    };
    (build_router(state), service, agent, api)
}

async fn authed_json(
    app: &axum::Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let req_body = match body {
        Some(v) => Body::from(serde_json::to_vec(&v).unwrap()),
        None => Body::empty(),
    };
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", "Bearer test-secret")
        .header("content-type", "application/json")
        .body(req_body)
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

async fn connect_via_oauth(app: &axum::Router) {
    let (st, val) = authed_json(app, Method::POST, "/api/v1/integrations/google/auth-url", None).await;
    assert_eq!(st, StatusCode::OK);
    let auth_url = val["auth_url"].as_str().unwrap();
    let parsed = url::Url::parse(auth_url).unwrap();
    let state_param = parsed
        .query_pairs()
        .find(|(k, _)| k == "state")
        .map(|(_, v)| v.to_string())
        .unwrap();

    let cb_req = Request::builder()
        .method(Method::GET)
        .uri(format!("/oauth/google/callback?code=ok-code&state={state_param}"))
        .body(Body::empty())
        .unwrap();
    let cb_resp = app.clone().oneshot(cb_req).await.unwrap();
    assert_eq!(cb_resp.status(), StatusCode::OK);
    let html = String::from_utf8(
        cb_resp
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("linity://oauth/google?status=ok"));

    // Replay same state must fail
    let replay_req = Request::builder()
        .method(Method::GET)
        .uri(format!("/oauth/google/callback?code=ok-code&state={state_param}"))
        .body(Body::empty())
        .unwrap();
    let replay_resp = app.clone().oneshot(replay_req).await.unwrap();
    assert_eq!(replay_resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn status_returns_unconfigured_when_env_missing_and_auth_url_returns_400() {
    let (app, _, _, _) = setup(false).await;
    let (st, val) = authed_json(&app, Method::GET, "/api/v1/integrations/google/status", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(val["configured_on_server"], false);
    assert_eq!(val["connected"], false);

    let (st2, _) = authed_json(&app, Method::POST, "/api/v1/integrations/google/auth-url", None).await;
    assert_eq!(st2, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn oauth_auth_url_and_callback_connects_account_and_renders_deep_link_html() {
    let (app, _, _, _) = setup(true).await;
    connect_via_oauth(&app).await;

    let (st, val) = authed_json(&app, Method::GET, "/api/v1/integrations/google/status", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(val["connected"], true);
    assert_eq!(val["account_email"], "alice@example.com");
    assert_eq!(val["calendars"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn patch_and_delete_block_propagate_to_google_and_enforce_standalone_and_readonly_guards() {
    let (app, service, _, api) = setup(true).await;
    connect_via_oauth(&app).await;

    let now = Utc::now();
    {
        let mut s = api.state.lock().unwrap();
        s.events.insert(
            "primary".into(),
            vec![RemoteEvent {
                id: "ev-write".into(),
                status: "confirmed".into(),
                summary: Some("Reunião Editável".into()),
                start_dt: Some(now + Duration::hours(3)),
                end_dt: Some(now + Duration::hours(4)),
                is_all_day: false,
                etag: Some("e1".into()),
                updated: Some(now - Duration::minutes(5)),
                linity_managed: false,
                linity_origin: None,
                linity_block_id: None,
            }],
        );
        s.events.insert(
            "holidays".into(),
            vec![RemoteEvent {
                id: "ev-ro".into(),
                status: "confirmed".into(),
                summary: Some("Evento Somente Leitura".into()),
                start_dt: Some(now + Duration::hours(5)),
                end_dt: Some(now + Duration::hours(6)),
                is_all_day: false,
                etag: Some("e2".into()),
                updated: Some(now - Duration::minutes(5)),
                linity_managed: false,
                linity_origin: None,
                linity_block_id: None,
            }],
        );
    }

    // Enable pulling both primary and holidays (reader)
    let (st, _) = authed_json(
        &app,
        Method::PATCH,
        "/api/v1/integrations/google/settings",
        Some(json!({ "pull_calendar_ids": ["primary", "holidays"] })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _) = authed_json(&app, Method::POST, "/api/v1/integrations/google/sync", None).await;
    assert_eq!(st, StatusCode::OK);

    let blocks = service.db.list_time_blocks().await.unwrap();
    let write_blk = blocks.iter().find(|b| b.title == "Reunião Editável").unwrap();
    let ro_blk = blocks.iter().find(|b| b.title == "Evento Somente Leitura").unwrap();

    // Status exposes read_only_block_ids
    let (_, status_val) = authed_json(&app, Method::GET, "/api/v1/integrations/google/status", None).await;
    let ro_ids: Vec<&str> = status_val["read_only_block_ids"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(ro_ids, vec![ro_blk.id.to_string().as_str()]);

    // 1. Standalone guard: PATCH on a Task block (ref_id != None) returns 400
    let task_blk = TimeBlock {
        id: Uuid::new_v4(),
        kind: BlockKind::Task,
        ref_id: Some(Uuid::new_v4()),
        course_id: None,
        title: "Task".into(),
        start_at: now + Duration::hours(7),
        end_at: now + Duration::hours(8),
        is_locked: false,
        is_skipped: false,
        absence_weight: 0,
        status: BlockStatus::Planned,
    };
    service.db.insert_time_block(&task_blk).await.unwrap();
    let (st_task, _) = authed_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/blocks/{}", task_blk.id),
        Some(json!({ "title": "Nope" })),
    )
    .await;
    assert_eq!(st_task, StatusCode::BAD_REQUEST);

    // 2. Read-only guard: PATCH and DELETE on reader calendar block return 403 and leave DB & mock untouched
    let (st_ro_patch, _) = authed_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/blocks/{}", ro_blk.id),
        Some(json!({ "title": "Hack" })),
    )
    .await;
    assert_eq!(st_ro_patch, StatusCode::FORBIDDEN);

    let (st_ro_del, _) = authed_json(
        &app,
        Method::DELETE,
        &format!("/api/v1/blocks/{}", ro_blk.id),
        None,
    )
    .await;
    assert_eq!(st_ro_del, StatusCode::FORBIDDEN);
    assert!(service.db.get_time_block(ro_blk.id).await.unwrap().is_some());
    assert_eq!(api.state.lock().unwrap().patched_count, 0);
    assert_eq!(api.state.lock().unwrap().deleted_count, 0);

    // 3. Writable Google block: PATCH persists pending update and propagates asynchronously to Google
    let (st_ok_patch, patch_val) = authed_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/blocks/{}", write_blk.id),
        Some(json!({ "title": "Reunião Remarcada" })),
    )
    .await;
    assert_eq!(st_ok_patch, StatusCode::OK);
    assert_eq!(patch_val["block"]["title"], "Reunião Remarcada");
    for _ in 0..20 {
        if api.state.lock().unwrap().patched_count == 1 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(api.state.lock().unwrap().patched_count, 1);

    // 4. Writable Google block: DELETE tombstones and propagates asynchronously to Google
    let (st_ok_del, _) = authed_json(
        &app,
        Method::DELETE,
        &format!("/api/v1/blocks/{}", write_blk.id),
        None,
    )
    .await;
    assert_eq!(st_ok_del, StatusCode::OK);
    assert!(service.db.get_time_block(write_blk.id).await.unwrap().is_none());
    for _ in 0..20 {
        if api.state.lock().unwrap().deleted_count == 1 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(api.state.lock().unwrap().deleted_count, 1);
}

#[tokio::test]
async fn settings_patch_and_manual_sync_endpoint_end_to_end() {
    let (app, service, _, _api) = setup(true).await;
    connect_via_oauth(&app).await;

    let now = Utc::now();
    let proj = Project {
        id: Uuid::new_v4(),
        name: "TCC".into(),
        description: String::new(),
        priority: Priority::High,
        color_token: "primary".into(),
        deadline_at: None,
        status: ProjectStatus::Active,
        created_at: now,
    };
    service.db.insert_project(&proj).await.unwrap();
    let task = Task {
        id: Uuid::new_v4(),
        project_id: proj.id,
        parent_task_id: None,
        title: "Capítulo 1".into(),
        notes: String::new(),
        estimated_minutes: 60,
        actual_minutes: 0,
        remaining_minutes: 60,
        deadline_at: None,
        priority_override: None,
        min_chunk_minutes: 60,
        max_chunk_minutes: 60,
        status: TaskStatus::Todo,
        depends_on: vec![],
        created_at: now,
    };
    service.db.insert_task(&task).await.unwrap();
    service
        .db
        .insert_time_block(&TimeBlock {
            id: Uuid::new_v4(),
            kind: BlockKind::Task,
            ref_id: Some(task.id),
            course_id: None,
            title: "[TCC] Capítulo 1".into(),
            start_at: now + Duration::hours(2),
            end_at: now + Duration::hours(3),
            is_locked: false,
            is_skipped: false,
            absence_weight: 0,
            status: BlockStatus::Planned,
        })
        .await
        .unwrap();

    let (st, _) = authed_json(
        &app,
        Method::PATCH,
        "/api/v1/integrations/google/settings",
        Some(json!({ "push_mode": "per_project" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, sync_val) =
        authed_json(&app, Method::POST, "/api/v1/integrations/google/sync", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(sync_val["summary"]["pushed_created"], 1);
    assert_eq!(sync_val["status"]["settings"]["push_mode"], "per_project");
}

#[tokio::test]
async fn disconnect_with_delete_pushed_events_clears_remote_events_and_account() {
    let (app, service, _, api) = setup(true).await;
    connect_via_oauth(&app).await;

    let now = Utc::now();
    service
        .db
        .insert_time_block(&TimeBlock {
            id: Uuid::new_v4(),
            kind: BlockKind::Personal,
            ref_id: None,
            course_id: None,
            title: "Compromisso Local".into(),
            start_at: now + Duration::hours(2),
            end_at: now + Duration::hours(3),
            is_locked: true,
            is_skipped: false,
            absence_weight: 0,
            status: BlockStatus::Planned,
        })
        .await
        .unwrap();

    let (st, _) = authed_json(&app, Method::POST, "/api/v1/integrations/google/sync", None).await;
    assert_eq!(st, StatusCode::OK);

    let (st, disc_val) = authed_json(
        &app,
        Method::POST,
        "/api/v1/integrations/google/disconnect",
        Some(json!({ "delete_pushed_events": true, "remove_pulled_blocks": false })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(disc_val["connected"], false);
    assert_eq!(api.state.lock().unwrap().deleted_count, 1);
}

#[tokio::test]
async fn agent_update_fixed_event_tool_updates_google_block() {
    let (app, service, agent, api) = setup(true).await;
    connect_via_oauth(&app).await;

    let now = Utc::now();
    api.state.lock().unwrap().events.insert(
        "primary".into(),
        vec![RemoteEvent {
            id: "ev-agent".into(),
            status: "confirmed".into(),
            summary: Some("Dentista".into()),
            start_dt: Some(now + Duration::hours(4)),
            end_dt: Some(now + Duration::hours(5)),
            is_all_day: false,
            etag: Some("e1".into()),
            updated: Some(now - Duration::minutes(5)),
            linity_managed: false,
            linity_origin: None,
            linity_block_id: None,
        }],
    );
    let (st, _) = authed_json(&app, Method::POST, "/api/v1/integrations/google/sync", None).await;
    assert_eq!(st, StatusCode::OK);

    let blk = service.db.list_time_blocks().await.unwrap().pop().unwrap();
    let (val, _) = agent
        .execute_tool_value(
            "mcp",
            "update_fixed_event",
            &json!({
                "block_id": blk.id.to_string(),
                "title": "Dentista (Remarcado)"
            }),
        )
        .await
        .unwrap();
    assert_eq!(val["fixed_event"]["title"], "Dentista (Remarcado)");
    assert_eq!(api.state.lock().unwrap().patched_count, 1);
}

#[tokio::test]
async fn patch_block_rejects_equal_or_inverted_time_range() {
    let (app, service, _, _) = setup(false).await;
    let now = Utc::now();
    let blk = TimeBlock {
        id: Uuid::new_v4(),
        kind: BlockKind::Personal,
        ref_id: None,
        course_id: None,
        title: "Reunião".into(),
        start_at: now + Duration::hours(2),
        end_at: now + Duration::hours(3),
        is_locked: true,
        is_skipped: false,
        absence_weight: 0,
        status: BlockStatus::Planned,
    };
    service.db.insert_time_block(&blk).await.unwrap();

    let (st_eq, _) = authed_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/blocks/{}", blk.id),
        Some(json!({ "start_hhmm": "11:00", "end_hhmm": "11:00" })),
    )
    .await;
    assert_eq!(st_eq, StatusCode::BAD_REQUEST);

    let (st_inv, _) = authed_json(
        &app,
        Method::PATCH,
        &format!("/api/v1/blocks/{}", blk.id),
        Some(json!({ "start_hhmm": "14:00", "end_hhmm": "13:00" })),
    )
    .await;
    assert_eq!(st_inv, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn native_exchange_code_works_without_redirect_uri_and_exposes_oauth_client_id() {
    let mut cfg = test_config(true);
    cfg.mcp_public_base_url = None;
    cfg.google_redirect_uri = None;
    let db = Database::connect(&cfg.database_url).await.unwrap();
    let service = RoutineService::new(db, cfg);
    let api = Arc::new(MockGoogleApi::new());
    let google_sync = GoogleCalendarSyncer::new(service.clone(), api.clone());
    let llm: Arc<dyn LlmProvider> = Arc::new(DummyLlm);
    let agent = PersonalAgent::new(service.clone(), llm.clone());
    let state = AppState {
        service: service.clone(),
        agent,
        llm,
        messenger: Arc::new(DummyMessenger),
        google_sync,
    };
    let app = build_router(state);

    // 1. Status must report configured_on_server = true and expose public oauth_client_id even without redirect URI
    let (st, body) = authed_json(&app, Method::GET, "/api/v1/integrations/google/status", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(body["configured_on_server"], true);
    assert_eq!(body["oauth_client_id"], "cid");

    // 2. Empty code rejected with 400
    let (st_empty, _) = authed_json(
        &app,
        Method::POST,
        "/api/v1/integrations/google/exchange-code",
        Some(json!({ "code": "   " })),
    )
    .await;
    assert_eq!(st_empty, StatusCode::BAD_REQUEST);

    // 3. Valid Android serverAuthCode connects account using empty redirect_uri ("")
    let (st_ok, connected) = authed_json(
        &app,
        Method::POST,
        "/api/v1/integrations/google/exchange-code",
        Some(json!({ "code": "android-server-auth-code" })),
    )
    .await;
    assert_eq!(st_ok, StatusCode::OK);
    assert_eq!(connected["connected"], true);
    assert_eq!(connected["account_email"], "alice@example.com");
    assert_eq!(connected["calendars"].as_array().unwrap().len(), 2);
    assert_eq!(
        api.state.lock().unwrap().last_exchange_redirect_uri.as_deref(),
        Some("")
    );
}
