use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::{DateTime, Utc};
use http_body_util::BodyExt;
use routine_core::{
    BlockKind, BlockStatus, Course, FixedRoutine, FixedRoutineKind, ParsedCourseEntry,
    ParsedCourseSession, ParsedTimetable, Priority, Project, ProjectStatus, Task, TaskStatus,
    TimeBlock,
};
use routine_server::agent::PersonalAgent;
use routine_server::config::AppConfig;
use routine_server::db::Database;
use routine_server::http::{AppState, build_router};
use routine_server::llm::{LlmMessage, LlmProvider, LlmTurn, ToolCall, ToolSpec};
use routine_server::messaging::MessagingChannel;
use routine_server::service::RoutineService;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

struct MockLlm {
    turns: Mutex<VecDeque<LlmTurn>>,
    pdf_result: Mutex<Option<ParsedTimetable>>,
}

impl MockLlm {
    fn new(turns: Vec<LlmTurn>) -> Self {
        Self {
            turns: Mutex::new(turns.into()),
            pdf_result: Mutex::new(None),
        }
    }

    fn with_pdf(mut self, tt: ParsedTimetable) -> Self {
        self.pdf_result = Mutex::new(Some(tt));
        self
    }
}

#[async_trait]
impl LlmProvider for MockLlm {
    fn provider_name(&self) -> &'static str {
        "mock"
    }

    async fn chat_with_tools(&self, _messages: &[LlmMessage], _tools: &[ToolSpec]) -> Result<LlmTurn> {
        let mut q = self.turns.lock().unwrap();
        Ok(q.pop_front()
            .unwrap_or_else(|| LlmTurn::Text("Ok!".to_string())))
    }

    async fn extract_schedule_from_pdf(
        &self,
        _pdf_bytes: &[u8],
        _hint: Option<&str>,
    ) -> Result<ParsedTimetable> {
        let guard = self.pdf_result.lock().unwrap();
        Ok(guard.clone().unwrap_or(ParsedTimetable {
            semester_label: "2026/1".into(),
            courses: vec![ParsedCourseEntry {
                code: "COMP101".into(),
                name: "Compiladores".into(),
                professor: "Dr. Silva".into(),
                room: "Lab 3".into(),
                total_semester_classes: 60,
                max_absence_percent: 0.25,
                sessions: vec![ParsedCourseSession {
                    weekday: 1,
                    start_hhmm: "19:00".into(),
                    end_hhmm: "21:00".into(),
                    absence_weight: 2,
                }],
            }],
            warnings: vec![],
        }))
    }
}

#[derive(Default)]
struct MockMessenger {
    sent: Mutex<Vec<(String, String)>>,
}

#[async_trait]
impl MessagingChannel for MockMessenger {
    async fn send_text(&self, chat_id: &str, text: &str) -> Result<()> {
        self.sent
            .lock()
            .unwrap()
            .push((chat_id.to_string(), text.to_string()));
        Ok(())
    }

    async fn download_media(&self, _media_url: &str) -> Result<Vec<u8>> {
        Ok(b"%PDF-1.4 mock timetable".to_vec())
    }
}

fn test_config() -> AppConfig {
    AppConfig {
        bind_addr: "127.0.0.1:0".into(),
        database_url: "sqlite::memory:".into(),
        api_auth_token: "test-secret-token".into(),
        mcp_auth_token: "test-mcp-secret".into(),
        mcp_public_base_url: None,
        mcp_oauth_password: "test-oauth-password".into(),
        mcp_allow_static_token: false,
        mcp_oauth_static_client_id: None,
        mcp_oauth_static_client_secret: None,
        mcp_oauth_static_redirect_uris: vec![],
        local_tz_offset_minutes: -180,
        llm_provider: "mock".into(),
        gemini_api_key: String::new(),
        gemini_model: "mock".into(),
        openai_compat_base_url: String::new(),
        openai_compat_api_key: String::new(),
        openai_compat_model: String::new(),
        notification_provider: "waha".into(),
        waha_base_url: "http://mock".into(),
        waha_session: "default".into(),
        waha_api_key: String::new(),
        waha_webhook_secret: "hook-secret".into(),
        whatsapp_allowed_chat_ids: vec!["5511999999999@c.us".into()],
        whatsapp_primary_chat_id: "5511999999999@c.us".into(),
        reminder_lead_minutes: 15,
        morning_briefing_time: "07:30".into(),
        evening_checkin_time: "21:30".into(),
        google_client_id: String::new(),
        google_client_secret: String::new(),
        google_redirect_uri: None,
        google_sync_interval_secs: 180,
        google_sync_past_days: 7,
        google_sync_future_days: 30,
    }
}

async fn setup_test_app(
    llm: Arc<dyn LlmProvider>,
) -> (axum::Router, RoutineService, Arc<MockMessenger>) {
    let config = test_config();
    let db = Database::connect(&config.database_url).await.unwrap();
    let service = RoutineService::new(db, config);
    let agent = PersonalAgent::new(service.clone(), llm.clone());
    let messenger = Arc::new(MockMessenger::default());

    let state = AppState {
        service: service.clone(),
        agent,
        llm,
        messenger: messenger.clone(),
        google_sync: routine_server::google_calendar::GoogleCalendarSyncer::new(
            service.clone(),
            Arc::new(routine_server::google_calendar::client::ReqwestGoogleCalendarClient::new()),
        ),
    };
    (build_router(state), service, messenger)
}

async fn read_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn api_requires_bearer_token_and_webhook_enforces_whitelist() {
    let llm = Arc::new(MockLlm::new(vec![]));
    let (app, _svc, messenger) = setup_test_app(llm).await;

    // 1. Missing bearer token -> 401
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/overview")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // 2. Valid bearer token -> 200
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/overview")
                .header("authorization", "Bearer test-secret-token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // 3. WAHA webhook with wrong secret -> 401
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/webhooks/waha")
                .header("content-type", "application/json")
                .header("x-webhook-secret", "wrong")
                .body(Body::from(
                    json!({
                        "event": "message",
                        "payload": {
                            "from": "5511999999999@c.us",
                            "fromMe": false,
                            "body": "oi"
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // 4. WAHA webhook from non-whitelisted number -> ignored, nothing sent
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/webhooks/waha")
                .header("content-type", "application/json")
                .header("x-webhook-secret", "hook-secret")
                .body(Body::from(
                    json!({
                        "event": "message",
                        "payload": {
                            "from": "5511888888888@c.us",
                            "fromMe": false,
                            "body": "hack"
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = read_json(resp).await;
    assert_eq!(body["ignored"], true);
    assert!(messenger.sent.lock().unwrap().is_empty());
}

#[tokio::test]
async fn agent_tool_calling_creates_habit_and_project_then_undo_reverts_schedule() {
    let llm = Arc::new(MockLlm::new(vec![
        LlmTurn::ToolCalls(vec![
            ToolCall {
                id: "c1".into(),
                name: "upsert_recurring_habit".into(),
                arguments: json!({
                    "name": "Academia",
                    "priority": 4,
                    "duration_minutes": 75,
                    "target_per_week": 4,
                    "min_per_week": 3,
                    "allowed_windows": [{ "start_hhmm": "06:00", "end_hhmm": "22:00" }]
                }),
                thought_signature: None,
            },
            ToolCall {
                id: "c2".into(),
                name: "reschedule_horizon".into(),
                arguments: json!({ "horizon_days": 7 }),
                thought_signature: None,
            },
        ]),
        LlmTurn::Text("Encaixei a Academia 4x/semana na sua rotina! Responda 'desfazer' se quiser reverter.".into()),
    ]));

    let (app, svc, _messenger) = setup_test_app(llm).await;

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat")
                .header("authorization", "Bearer test-secret-token")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "message": "Coloca academia 4x por semana", "source": "desktop" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = read_json(resp).await;
    assert!(body["changeset_id"].is_string());

    let blocks_after = svc.db.list_time_blocks().await.unwrap();
    assert!(blocks_after.iter().any(|b| b.kind == BlockKind::Habit && b.title == "Academia"));

    // Now send "desfazer" shortcut
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/chat")
                .header("authorization", "Bearer test-secret-token")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "message": "desfazer", "source": "desktop" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let blocks_reverted = svc.db.list_time_blocks().await.unwrap();
    assert!(blocks_reverted.is_empty(), "Undo should restore empty initial schedule");
}

#[tokio::test]
async fn crunch_creates_class_skip_proposal_and_whatsapp_sim_approves_it() {
    let llm = Arc::new(MockLlm::new(vec![]));
    let (app, svc, messenger) = setup_test_app(llm).await;

    let now = DateTime::parse_from_rfc3339("2026-03-02T10:00:00Z")
        .unwrap()
        .with_timezone(&Utc); // Mon 07:00 BRT
    let deadline = DateTime::parse_from_rfc3339("2026-03-03T02:00:00Z")
        .unwrap()
        .with_timezone(&Utc); // Mon 23:00 BRT

    // Work 09-18, Sleep 23-07
    svc.db
        .upsert_fixed_routine(&FixedRoutine {
            id: Uuid::new_v4(),
            name: "Trabalho".into(),
            kind: FixedRoutineKind::Work,
            weekdays: vec![0, 1, 2, 3, 4],
            start_minute: 9 * 60,
            end_minute: 18 * 60,
            active: true,
        })
        .await
        .unwrap();
    svc.db
        .upsert_fixed_routine(&FixedRoutine {
            id: Uuid::new_v4(),
            name: "Sono".into(),
            kind: FixedRoutineKind::Sleep,
            weekdays: vec![0, 1, 2, 3, 4, 5, 6],
            start_minute: 23 * 60,
            end_minute: 7 * 60,
            active: true,
        })
        .await
        .unwrap();

    // Course with plenty of absence budget + class block 18-22 BRT
    let course = Course {
        id: Uuid::new_v4(),
        code: "OPT200".into(),
        name: "Tópicos Especiais".into(),
        professor: "Prof".into(),
        total_semester_classes: 60,
        max_absence_percent: 0.25,
        absences_used: 0,
        safety_buffer_classes: 1,
        importance: 2,
        room: "A2".into(),
    };
    svc.db.upsert_course(&course).await.unwrap();

    let class_block = TimeBlock {
        id: Uuid::new_v4(),
        kind: BlockKind::Class,
        ref_id: None,
        course_id: Some(course.id),
        title: "Tópicos Especiais".into(),
        start_at: DateTime::parse_from_rfc3339("2026-03-02T21:00:00Z")
            .unwrap()
            .with_timezone(&Utc), // 18:00 BRT
        end_at: DateTime::parse_from_rfc3339("2026-03-03T01:00:00Z")
            .unwrap()
            .with_timezone(&Utc), // 22:00 BRT
        is_locked: false,
        is_skipped: false,
        absence_weight: 2,
        status: BlockStatus::Planned,
    };
    svc.db
        .apply_schedule_with_changeset("seed", "seed", &[class_block.clone()])
        .await
        .unwrap();

    // Critical TCC task needing 5h today (only 3h free without skipping class!)
    let tcc = Project {
        id: Uuid::new_v4(),
        name: "TCC".into(),
        description: "".into(),
        priority: Priority::Critical,
        color_token: "primary".into(),
        deadline_at: Some(deadline),
        status: ProjectStatus::Active,
        created_at: now,
    };
    svc.db.insert_project(&tcc).await.unwrap();
    svc.db
        .insert_task(&Task {
            id: Uuid::new_v4(),
            project_id: tcc.id,
            parent_task_id: None,
            title: "Entrega Final TCC".into(),
            notes: "".into(),
            estimated_minutes: 300,
            actual_minutes: 0,
            remaining_minutes: 300,
            deadline_at: Some(deadline),
            priority_override: Some(Priority::Critical),
            min_chunk_minutes: 60,
            max_chunk_minutes: 180,
            status: TaskStatus::Todo,
            depends_on: vec![],
            created_at: now,
        })
        .await
        .unwrap();

    // Run deterministic reschedule at fixed `now` -> should emit PendingProposal::ClassSkip
    let (_cs, proposal, _out) = svc.reschedule_at("test", 1, now).await.unwrap();
    assert!(proposal.is_some(), "Crunch should create a pending class_skip proposal");

    // Verify absence was NOT recorded yet
    let before_course = svc.db.list_courses().await.unwrap().pop().unwrap();
    assert_eq!(before_course.absences_used, 0);

    // User replies "sim" on WhatsApp via WAHA webhook
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/webhooks/waha")
                .header("content-type", "application/json")
                .header("x-webhook-secret", "hook-secret")
                .body(Body::from(
                    json!({
                        "event": "message",
                        "payload": {
                            "from": "5511999999999@c.us",
                            "fromMe": false,
                            "body": "sim"
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Absence must now be incremented and proposal resolved
    let after_course = svc.db.list_courses().await.unwrap().pop().unwrap();
    assert_eq!(after_course.absences_used, 2);
    assert!(svc.db.list_pending_proposals().await.unwrap().is_empty());
    assert_eq!(messenger.sent.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn whatsapp_pdf_attachment_creates_proposal_and_imports_courses_on_approval() {
    let llm = Arc::new(MockLlm::new(vec![]).with_pdf(ParsedTimetable {
        semester_label: "2026/1".into(),
        courses: vec![ParsedCourseEntry {
            code: "IA301".into(),
            name: "Inteligência Artificial".into(),
            professor: "Profa. Ana".into(),
            room: "Sala 12".into(),
            total_semester_classes: 60,
            max_absence_percent: 0.25,
            sessions: vec![ParsedCourseSession {
                weekday: 2,
                start_hhmm: "19:00".into(),
                end_hhmm: "21:00".into(),
                absence_weight: 2,
            }],
        }],
        warnings: vec![],
    }));
    let (app, svc, messenger) = setup_test_app(llm).await;

    // 1. Send PDF via WhatsApp webhook with explicit `body: null` (common for captionless media in WAHA NOWEB)
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/webhooks/waha")
                .header("content-type", "application/json")
                .header("x-webhook-secret", "hook-secret")
                .body(Body::from(
                    json!({
                        "event": "message",
                        "session": "wpp",
                        "payload": {
                            "from": "5511999999999@c.us",
                            "fromMe": false,
                            "body": null,
                            "hasMedia": true,
                            "media": {
                                "url": "http://waha:3000/api/files/grade.pdf",
                                "mimetype": "application/pdf",
                                "filename": "grade.pdf"
                            }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(svc.db.list_pending_proposals().await.unwrap().len(), 1);
    assert!(svc.db.list_courses().await.unwrap().is_empty());

    // 2. Confirm with "sim"
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/webhooks/waha")
                .header("content-type", "application/json")
                .header("x-webhook-secret", "hook-secret")
                .body(Body::from(
                    json!({
                        "event": "message",
                        "payload": {
                            "from": "5511999999999@c.us",
                            "fromMe": false,
                            "body": "sim"
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let courses = svc.db.list_courses().await.unwrap();
    assert_eq!(courses.len(), 1);
    assert_eq!(courses[0].name, "Inteligência Artificial");
    assert_eq!(svc.db.list_course_sessions().await.unwrap().len(), 1);
    assert_eq!(messenger.sent.lock().unwrap().len(), 2);
}

struct PanickingLlm;

#[async_trait]
impl LlmProvider for PanickingLlm {
    fn provider_name(&self) -> &'static str {
        "panicking"
    }

    async fn chat_with_tools(&self, _messages: &[LlmMessage], _tools: &[ToolSpec]) -> Result<LlmTurn> {
        panic!("LLM should NOT have been called for deterministic zero-IA commands!");
    }

    async fn extract_schedule_from_pdf(
        &self,
        _pdf_bytes: &[u8],
        _hint: Option<&str>,
    ) -> Result<ParsedTimetable> {
        panic!("PDF LLM should NOT have been called!");
    }
}

#[tokio::test]
async fn zero_llm_router_handles_quick_commands_without_calling_llm() {
    let llm = Arc::new(PanickingLlm);
    let (app, _svc, _messenger) = setup_test_app(llm).await;

    for cmd in ["hoje", "semana", "faltas", "projetos", "replanejar", "desfazer", "ajuda"] {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/chat")
                    .header("authorization", "Bearer test-secret-token")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "message": cmd, "source": "agent_whatsapp" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "command {cmd} failed");
        let body = read_json(resp).await;
        assert!(
            !body["reply"].as_str().unwrap_or_default().is_empty(),
            "empty reply for {cmd}"
        );
    }
}

#[tokio::test]
async fn mcp_endpoint_auth_initialize_list_and_call_tools_end_to_end() {
    let llm = Arc::new(PanickingLlm);
    let (app, svc, _messenger) = setup_test_app(llm).await;

    // 1. Unauthorized without Bearer token -> 401 with WWW-Authenticate resource_metadata
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("host", "127.0.0.1:8080")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    assert!(
        resp.headers()
            .get("www-authenticate")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.contains("resource_metadata="))
    );

    // Seed an active OAuth access token in SQLite for MCP requests
    let oauth_access_token = "test-oauth-access-token";
    svc.db
        .insert_oauth_token(&routine_server::db::OAuthToken {
            id: Uuid::new_v4(),
            client_id: "mcp_test_client".into(),
            access_token_hash: routine_server::mcp::oauth::sha256_hex(oauth_access_token),
            refresh_token_hash: None,
            scope: "mcp:tools".into(),
            resource: None,
            access_expires_at: Utc::now() + chrono::Duration::hours(1),
            refresh_expires_at: None,
            revoked_at: None,
            created_at: Utc::now(),
        })
        .await
        .unwrap();

    // 2. Initialize with valid OAuth access token -> 200
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {oauth_access_token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 1,
                        "method": "initialize",
                        "params": { "protocolVersion": "2025-03-26" }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let init = read_json(resp).await;
    assert_eq!(init["result"]["serverInfo"]["name"], "routine-server");

    // 3. tools/list exposes all deterministic tools including import_timetable & upsert_recurring_habit
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {oauth_access_token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let listed = read_json(resp).await;
    let tools = listed["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|t| t["name"] == "import_timetable"));
    assert!(tools.iter().any(|t| t["name"] == "upsert_recurring_habit"));
    assert!(tools.iter().any(|t| t["name"] == "reschedule_horizon"));

    // 4. tools/call -> imports parsed timetable directly with zero API calls
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {oauth_access_token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 3,
                        "method": "tools/call",
                        "params": {
                            "name": "import_timetable",
                            "arguments": {
                                "auto_confirm": true,
                                "timetable": {
                                    "semester_label": "2026/1",
                                    "courses": [{
                                        "code": "ENG404",
                                        "name": "Engenharia de Software",
                                        "total_semester_classes": 60,
                                        "max_absence_percent": 0.25,
                                        "sessions": [{
                                            "weekday": 3,
                                            "start_hhmm": "19:00",
                                            "end_hhmm": "21:00",
                                            "absence_weight": 2
                                        }]
                                    }]
                                }
                            }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let called = read_json(resp).await;
    assert_eq!(called["result"]["isError"], false);
    assert_eq!(svc.db.list_courses().await.unwrap().len(), 1);
    assert_eq!(svc.db.list_courses().await.unwrap()[0].name, "Engenharia de Software");
}

#[tokio::test]
async fn schedule_fixed_event_keeps_meeting_pinned_across_reschedules() {
    let llm = Arc::new(MockLlm::new(vec![]));
    let (app, svc, _messenger) = setup_test_app(llm).await;

    // Pick tomorrow in local BRT (-03:00)
    let offset = chrono::FixedOffset::east_opt(-180 * 60).unwrap();
    let tomorrow = (Utc::now().with_timezone(&offset) + chrono::Duration::days(1)).date_naive();
    let tomorrow_str = tomorrow.format("%Y-%m-%d").to_string();

    // 1. Schedule a fixed meeting for tomorrow 14:00–15:00 via REST /api/v1/blocks/fixed
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/blocks/fixed")
                .header("authorization", "Bearer test-secret-token")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "title": "Reunião com cliente",
                        "date_local": tomorrow_str,
                        "start_hhmm": "14:00",
                        "end_hhmm": "15:00",
                        "kind": "work"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let created = read_json(resp).await;
    let meeting_id = Uuid::parse_str(created["block"]["id"].as_str().unwrap()).unwrap();

    // 2. Add a critical flexible task and trigger a full reschedule
    let proj = Project {
        id: Uuid::new_v4(),
        name: "TCC".into(),
        description: "".into(),
        priority: Priority::Critical,
        color_token: "primary".into(),
        deadline_at: Some(Utc::now() + chrono::Duration::days(3)),
        status: ProjectStatus::Active,
        created_at: Utc::now(),
    };
    svc.db.insert_project(&proj).await.unwrap();
    svc.db
        .insert_task(&Task {
            id: Uuid::new_v4(),
            project_id: proj.id,
            parent_task_id: None,
            title: "Revisar bibliografia".into(),
            notes: "".into(),
            estimated_minutes: 180,
            actual_minutes: 0,
            remaining_minutes: 180,
            deadline_at: Some(Utc::now() + chrono::Duration::days(3)),
            priority_override: None,
            min_chunk_minutes: 30,
            max_chunk_minutes: 120,
            status: TaskStatus::Todo,
            depends_on: vec![],
            created_at: Utc::now(),
        })
        .await
        .unwrap();

    svc.reschedule("test", 14).await.unwrap();

    // 3. Meeting MUST still be at exact tomorrow 14:00–15:00 local time and locked
    let blocks = svc.db.list_time_blocks().await.unwrap();
    let meeting = blocks
        .iter()
        .find(|b| b.id == meeting_id)
        .expect("fixed meeting must remain untouched after reschedule");
    assert!(meeting.is_locked);
    let start_local = meeting.start_at.with_timezone(&offset);
    let end_local = meeting.end_at.with_timezone(&offset);
    assert_eq!(start_local.date_naive(), tomorrow);
    assert_eq!(start_local.format("%H:%M").to_string(), "14:00");
    assert_eq!(end_local.format("%H:%M").to_string(), "15:00");
}

#[tokio::test]
async fn daemon_emits_sse_reminder_with_notification_provider_none_and_push_routes_are_removed() {
    let mut cfg = test_config();
    cfg.notification_provider = "none".into();
    cfg.whatsapp_primary_chat_id = String::new();
    let db = Database::connect(&cfg.database_url).await.unwrap();
    let service = RoutineService::new(db, cfg);
    let llm: Arc<dyn LlmProvider> = Arc::new(MockLlm::new(vec![]));
    let agent = PersonalAgent::new(service.clone(), llm.clone());
    let messenger = Arc::new(routine_server::messaging::NoopMessenger);
    let state = AppState {
        service: service.clone(),
        agent,
        llm,
        messenger: messenger.clone(),
        google_sync: routine_server::google_calendar::GoogleCalendarSyncer::new(
            service.clone(),
            Arc::new(routine_server::google_calendar::client::ReqwestGoogleCalendarClient::new()),
        ),
    };
    let app = build_router(state);

    // 1. Legacy UnifiedPush registration endpoint must be removed (404)
    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/push/register")
                .header("authorization", "Bearer test-secret-token")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "endpoint": "https://push.example/up123", "device_name": "Pixel" })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);

    // 2. Daemon still emits SseEvent::Reminder for upcoming blocks even with provider=none
    let mut rx = service.events_tx.subscribe();
    let block = routine_core::TimeBlock {
        id: Uuid::new_v4(),
        kind: routine_core::BlockKind::Personal,
        ref_id: None,
        title: "Dentista".into(),
        start_at: Utc::now() + chrono::Duration::minutes(10),
        end_at: Utc::now() + chrono::Duration::minutes(40),
        is_locked: true,
        is_skipped: false,
        status: routine_core::BlockStatus::Planned,
        course_id: None,
        absence_weight: 0,
    };
    service.db.insert_time_block(&block).await.unwrap();

    routine_server::daemon::tick_once(&service, messenger.as_ref())
        .await
        .unwrap();

    let ev = rx.try_recv().expect("expected SseEvent::Reminder");
    match ev {
        routine_core::api::SseEvent::Reminder { block_id, title, .. } => {
            assert_eq!(block_id, block.id);
            assert_eq!(title, "Dentista");
        }
        other => panic!("unexpected SSE event: {other:?}"),
    }
}
