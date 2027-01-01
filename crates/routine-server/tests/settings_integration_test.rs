use std::sync::{Arc, Mutex};

use anyhow::Result;
use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::{FixedOffset, TimeZone, Utc};
use http_body_util::BodyExt;
use routine_core::settings::{AppSettings, UpdateAppSettingsRequest, UpdateFeatureModules};
use routine_core::{
    ParsedCourseEntry, ParsedCourseSession, ParsedTimetable, PendingProposal, ProposalKind,
    ProposalPayload, ProposalStatus,
};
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
use uuid::Uuid;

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

async fn setup() -> (axum::Router, RoutineService, PersonalAgent, Arc<RecordingMessenger>) {
    let cfg = test_config();
    let db = Database::connect(&cfg.database_url).await.unwrap();
    let service = RoutineService::new(db, cfg);
    let llm: Arc<dyn LlmProvider> = Arc::new(DummyLlm);
    let messenger = Arc::new(RecordingMessenger::default());
    let agent = PersonalAgent::new(service.clone(), llm.clone());
    let router = build_router(AppState {
        service: service.clone(),
        agent: agent.clone(),
        llm,
        messenger: messenger.clone(),
        google_sync: routine_server::google_calendar::GoogleCalendarSyncer::new(
            service.clone(),
            Arc::new(routine_server::google_calendar::client::ReqwestGoogleCalendarClient::new()),
        ),
    });
    (router, service, agent, messenger)
}

async fn read_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn settings_http_get_and_partial_patch_persist() {
    let (app, _service, _agent, _messenger) = setup().await;

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/settings")
                .header("authorization", "Bearer test-secret")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let initial: AppSettings = serde_json::from_value(read_json(resp).await).unwrap();
    assert!(initial.auto_reschedule_enabled);
    assert!(initial.modules.hydration);
    assert!(initial.modules.courses);

    // Partial PATCH 1: disable only auto_reschedule_enabled
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/v1/settings")
                .header("authorization", "Bearer test-secret")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "auto_reschedule_enabled": false }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let p1: AppSettings = serde_json::from_value(read_json(resp).await).unwrap();
    assert!(!p1.auto_reschedule_enabled);
    assert!(p1.modules.hydration);
    assert!(p1.modules.projects);

    // Partial PATCH 2: disable hydration & courses -> preserves auto_reschedule_enabled == false
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/v1/settings")
                .header("authorization", "Bearer test-secret")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "modules": { "hydration": false, "courses": false } }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let p2: AppSettings = serde_json::from_value(read_json(resp).await).unwrap();
    assert!(!p2.auto_reschedule_enabled);
    assert!(!p2.modules.hydration);
    assert!(!p2.modules.courses);
    assert!(p2.modules.agent);
    assert!(p2.modules.projects);
    assert!(p2.modules.habits);
    assert!(p2.modules.workouts);
    assert!(p2.modules.lists);

    // Re-read via GET to verify SQLite persistence
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/settings")
                .header("authorization", "Bearer test-secret")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let persisted: AppSettings = serde_json::from_value(read_json(resp).await).unwrap();
    assert_eq!(persisted.auto_reschedule_enabled, false);
    assert_eq!(persisted.modules, p2.modules);
}

#[tokio::test]
async fn auto_reschedule_disabled_blocks_automatic_reschedules_but_allows_manual() {
    let (app, service, agent, _messenger) = setup().await;

    service
        .update_app_settings(UpdateAppSettingsRequest {
            auto_reschedule_enabled: Some(false),
            modules: None,
        })
        .await
        .unwrap();

    // Create project + task via HTTP
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/projects")
                .header("authorization", "Bearer test-secret")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "name": "Manual Proj", "priority": "high" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let proj_id = read_json(resp).await["id"].as_str().unwrap().to_string();

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/tasks")
                .header("authorization", "Bearer test-secret")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "project_id": proj_id,
                        "title": "Estudar Rust",
                        "estimated_minutes": 60
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let task_id = read_json(resp).await["id"].as_str().unwrap().to_string();

    // 1. POST /api/v1/tasks/{id}/progress must NOT reschedule when server auto_reschedule_enabled == false
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/tasks/{task_id}/progress"))
                .header("authorization", "Bearer test-secret")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "add_actual_minutes": 30, "auto_reschedule": true }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = read_json(resp).await;
    assert_eq!(body["auto_rescheduled"], json!(false));
    assert!(service.db.list_recent_changesets(10).await.unwrap().is_empty());

    // 2. POST /api/v1/blocks/fixed must NOT auto-reschedule
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/blocks/fixed")
                .header("authorization", "Bearer test-secret")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "title": "Consulta",
                        "date_local": "2027-01-02",
                        "start_hhmm": "14:00",
                        "end_hhmm": "15:00"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = read_json(resp).await;
    let block_id = body["block"]["id"].as_str().unwrap().to_string();
    assert_eq!(body["auto_rescheduled"], json!(false));
    assert!(body["changeset_id"].is_null());
    assert!(service.db.list_recent_changesets(10).await.unwrap().is_empty());

    // 3. DELETE /api/v1/blocks/{id} must NOT auto-reschedule
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/v1/blocks/{block_id}"))
                .header("authorization", "Bearer test-secret")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = read_json(resp).await;
    assert_eq!(body["auto_rescheduled"], json!(false));
    assert!(service.db.list_recent_changesets(10).await.unwrap().is_empty());

    // 4. Agent mutation tool schedule_fixed_event must NOT auto-reschedule
    let (tool_val, tool_cs) = agent
        .execute_tool_value(
            "api",
            "schedule_fixed_event",
            &json!({
                "title": "Reunião",
                "date_local": "2027-01-03",
                "start_hhmm": "10:00",
                "end_hhmm": "11:00"
            }),
        )
        .await
        .unwrap();
    assert!(tool_cs.is_none());
    assert_eq!(tool_val["auto_rescheduled"], json!(false));
    assert!(service.db.list_recent_changesets(10).await.unwrap().is_empty());

    // 5. DELETE /api/v1/tasks/{id} must NOT auto-reschedule
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/v1/tasks/{task_id}"))
                .header("authorization", "Bearer test-secret")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(read_json(resp).await["auto_rescheduled"], json!(false));
    assert!(service.db.list_recent_changesets(10).await.unwrap().is_empty());

    // 6. Explicit manual POST /api/v1/reschedule MUST still execute!
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/reschedule")
                .header("authorization", "Bearer test-secret")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "horizon_days": 7 }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let manual = read_json(resp).await;
    assert!(manual["changeset_id"].as_str().is_some());
    assert_eq!(service.db.list_recent_changesets(10).await.unwrap().len(), 1);
}

#[tokio::test]
async fn approve_proposal_respects_auto_reschedule_flag() {
    let (_app, service, _agent, _messenger) = setup().await;

    service
        .update_app_settings(UpdateAppSettingsRequest {
            auto_reschedule_enabled: Some(false),
            modules: None,
        })
        .await
        .unwrap();

    // PdfImport approval must import courses WITHOUT rescheduling when auto_reschedule is off
    let pdf_prop = service
        .create_pdf_import_proposal(ParsedTimetable {
            semester_label: "2027/1".into(),
            courses: vec![ParsedCourseEntry {
                code: "MAT101".into(),
                name: "Cálculo".into(),
                professor: "Prof".into(),
                room: "B1".into(),
                total_semester_classes: 60,
                max_absence_percent: 0.25,
                sessions: vec![ParsedCourseSession {
                    weekday: 0,
                    start_hhmm: "08:00".into(),
                    end_hhmm: "10:00".into(),
                    absence_weight: 2,
                }],
            }],
            warnings: vec![],
        })
        .await
        .unwrap();

    let msg = service.approve_proposal(pdf_prop.id, "api", None).await.unwrap();
    assert!(msg.contains("1 disciplina"));
    assert_eq!(service.db.list_courses().await.unwrap().len(), 1);
    assert!(service.db.list_recent_changesets(10).await.unwrap().is_empty());

    // MajorReschedule approval is an explicit reschedule -> MUST run even when auto_reschedule is off
    let major_prop = PendingProposal {
        id: Uuid::new_v4(),
        kind: ProposalKind::MajorReschedule,
        summary_pt: "Replanejamento completo".into(),
        payload: ProposalPayload::MajorReschedule {
            description: "teste".into(),
        },
        status: ProposalStatus::Pending,
        created_at: Utc::now(),
    };
    service.db.insert_proposal(&major_prop).await.unwrap();
    service.approve_proposal(major_prop.id, "api", None).await.unwrap();
    assert_eq!(service.db.list_recent_changesets(10).await.unwrap().len(), 1);
}

#[tokio::test]
async fn daemon_skips_hydration_reminders_when_hydration_module_disabled() {
    let (_app, service, _agent, messenger) = setup().await;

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

    let offset = FixedOffset::east_opt(-180 * 60).unwrap();
    let local_now = Utc::now().with_timezone(&offset);
    let midnight_plus_15 = offset
        .from_local_datetime(&local_now.date_naive().and_hms_opt(0, 15, 0).unwrap())
        .single()
        .unwrap()
        .with_timezone(&Utc);
    if Utc::now() < midnight_plus_15 {
        return;
    }

    // Disable hydration module -> daemon must NOT send water reminder
    service
        .update_app_settings(UpdateAppSettingsRequest {
            auto_reschedule_enabled: None,
            modules: Some(UpdateFeatureModules {
                hydration: Some(false),
                ..Default::default()
            }),
        })
        .await
        .unwrap();

    tick_once(&service, messenger.as_ref()).await.unwrap();
    let water_count = messenger
        .sent
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, title, _)| title.contains("beber água"))
        .count();
    assert_eq!(water_count, 0);

    // Re-enable hydration module -> daemon sends water reminder
    service
        .update_app_settings(UpdateAppSettingsRequest {
            auto_reschedule_enabled: None,
            modules: Some(UpdateFeatureModules {
                hydration: Some(true),
                ..Default::default()
            }),
        })
        .await
        .unwrap();

    tick_once(&service, messenger.as_ref()).await.unwrap();
    let water_count_after = messenger
        .sent
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, title, _)| title.contains("beber água"))
        .count();
    assert_eq!(water_count_after, 1);
}

#[tokio::test]
async fn agent_system_prompt_omits_auto_reschedule_commands_when_disabled() {
    let (_app, service, agent, _messenger) = setup().await;

    service
        .update_app_settings(UpdateAppSettingsRequest {
            auto_reschedule_enabled: Some(false),
            modules: Some(UpdateFeatureModules {
                courses: Some(false),
                ..Default::default()
            }),
        })
        .await
        .unwrap();

    let prompt = agent.build_system_prompt_for_test().await.unwrap();
    assert!(prompt.contains("DESATIVADA pelo usuário"));
    assert!(prompt.contains("Aulas e Faltas"));
    assert!(
        !prompt.contains("e chame `reschedule_horizon`"),
        "Rule 5 must not instruct automatic reschedule_horizon when disabled"
    );
    assert!(
        !prompt.contains("aplicados automaticamente via `reschedule_horizon`"),
        "Rule 7 must not instruct automatic reschedule_horizon when disabled"
    );
}

#[tokio::test]
async fn concurrent_partial_patches_preserve_both_updates() {
    let (_app, service, _agent, _messenger) = setup().await;

    let req1 = UpdateAppSettingsRequest {
        auto_reschedule_enabled: Some(false),
        modules: None,
    };
    let req2 = UpdateAppSettingsRequest {
        auto_reschedule_enabled: None,
        modules: Some(UpdateFeatureModules {
            hydration: Some(false),
            ..Default::default()
        }),
    };

    let (r1, r2) = tokio::join!(
        service.update_app_settings(req1),
        service.update_app_settings(req2),
    );
    r1.unwrap();
    r2.unwrap();

    let final_settings = service.app_settings().await.unwrap();
    assert!(!final_settings.auto_reschedule_enabled);
    assert!(!final_settings.modules.hydration);
    assert!(final_settings.modules.projects);
}
