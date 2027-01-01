use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::{TimeZone, Utc};
use http_body_util::BodyExt;
use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Document, Object, Stream};
use routine_core::workouts::*;
use routine_core::{
    BlockKind, BlockStatus, ParsedTimetable, Priority, RecurringHabit, TimeBlock, TimeWindow,
};
use routine_server::agent::PersonalAgent;
use routine_server::config::AppConfig;
use routine_server::db::Database;
use routine_server::http::{AppState, build_router};
use routine_server::daemon::tick_once;
use routine_server::llm::{LlmMessage, LlmProvider, LlmTurn, ToolCall, ToolSpec};
use routine_server::messaging::MessagingChannel;
use routine_server::service::RoutineService;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

struct MockLlm {
    turns: Mutex<VecDeque<LlmTurn>>,
}

impl MockLlm {
    fn new(turns: Vec<LlmTurn>) -> Self {
        Self {
            turns: Mutex::new(turns.into()),
        }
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
        Ok(ParsedTimetable {
            semester_label: "2026/1".into(),
            courses: vec![],
            warnings: vec![],
        })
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
        Ok(vec![])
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
        ntfy_base_url: String::new(),
        ntfy_public_base_url: None,
        ntfy_topic: String::new(),
        ntfy_token: String::new(),
        waha_base_url: String::new(),
        waha_api_key: String::new(),
        waha_session: "default".into(),
        waha_webhook_secret: String::new(),
        whatsapp_primary_chat_id: "5535999999999@c.us".into(),
        whatsapp_allowed_chat_ids: vec![],
        morning_briefing_time: "08:00".into(),
        evening_checkin_time: "21:30".into(),
        reminder_lead_minutes: 15,
        google_client_id: String::new(),
        google_client_secret: String::new(),
        google_redirect_uri: None,
        google_sync_interval_secs: 180,
        google_sync_past_days: 7,
        google_sync_future_days: 30,
    }
}

async fn setup_app() -> (axum::Router, RoutineService, Arc<MockMessenger>) {
    let cfg = test_config();
    let db = Database::connect(&cfg.database_url).await.unwrap();
    let service = RoutineService::new(db, cfg);
    let llm: Arc<dyn LlmProvider> = Arc::new(MockLlm::new(vec![]));
    let messenger = Arc::new(MockMessenger::default());
    let agent = PersonalAgent::new(service.clone(), llm.clone());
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

fn build_synthetic_workout_pdf() -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(Dictionary::from_iter(vec![
        ("Type", Object::Name(b"Font".to_vec())),
        ("Subtype", Object::Name(b"Type1".to_vec())),
        ("BaseFont", Object::Name(b"Helvetica".to_vec())),
        ("Encoding", Object::Name(b"WinAnsiEncoding".to_vec())),
    ]));
    let resources_id = doc.add_object(Dictionary::from_iter(vec![(
        "Font",
        Object::Dictionary(Dictionary::from_iter(vec![("F1", Object::Reference(font_id))])),
    )]));

    let text_op = |x: f32, y: f32, text: &str| -> Vec<Operation> {
        let bytes: Vec<u8> = text
            .chars()
            .map(|c| {
                let cp = c as u32;
                if cp <= 0xFF { cp as u8 } else { b'?' }
            })
            .collect();
        vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), Object::Integer(14)]),
            Operation::new(
                "Tm",
                vec![
                    Object::Real(1.0),
                    Object::Real(0.0),
                    Object::Real(0.0),
                    Object::Real(1.0),
                    Object::Real(x),
                    Object::Real(y),
                ],
            ),
            Operation::new("Tj", vec![Object::string_literal(bytes)]),
            Operation::new("ET", vec![]),
        ]
    };

    let mut ops = Vec::new();
    ops.extend(text_op(60.0, 1380.0, "1ª ETAPA BASE"));
    ops.extend(text_op(60.0, 1340.0, "MUSCULAÇÃO"));
    ops.extend(text_op(60.0, 1300.0, "SEMANA 1"));
    ops.extend(text_op(60.0, 1260.0, "TREINO A"));
    ops.extend(text_op(60.0, 1220.0, "PEITO, OMBRO E BÍCEPS"));
    ops.extend(text_op(50.0, 1140.0, "BLOCO 01 - META DE REPETIÇÕES"));
    ops.extend(text_op(50.0, 1090.0, "4 X 10 VOADOR"));
    ops.extend(text_op(50.0, 980.0, "BLOCO 02 - ABDOMINAL"));
    ops.extend(text_op(50.0, 930.0, "2X SEQUÊNCIA TABATA"));

    let content_id = doc.add_object(Stream::new(
        Dictionary::new(),
        Content { operations: ops }.encode().unwrap(),
    ));
    let action = Dictionary::from_iter(vec![
        ("S", Object::Name(b"URI".to_vec())),
        ("URI", Object::string_literal("https://youtu.be/voador")),
    ]);
    let annot_id = doc.add_object(Dictionary::from_iter(vec![
        ("Type", Object::Name(b"Annot".to_vec())),
        ("Subtype", Object::Name(b"Link".to_vec())),
        (
            "Rect",
            Object::Array(vec![
                Object::Real(40.0),
                Object::Real(1070.0),
                Object::Real(300.0),
                Object::Real(1120.0),
            ]),
        ),
        ("A", Object::Dictionary(action)),
    ]));
    let p1_id = doc.add_object(Dictionary::from_iter(vec![
        ("Type", Object::Name(b"Page".to_vec())),
        ("Parent", Object::Reference(pages_id)),
        ("Resources", Object::Reference(resources_id)),
        (
            "MediaBox",
            Object::Array(vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Integer(810),
                Object::Integer(1440),
            ]),
        ),
        ("Contents", Object::Reference(content_id)),
        ("Annots", Object::Array(vec![Object::Reference(annot_id)])),
    ]));
    doc.objects.insert(
        pages_id,
        Object::Dictionary(Dictionary::from_iter(vec![
            ("Type", Object::Name(b"Pages".to_vec())),
            ("Count", Object::Integer(1)),
            ("Kids", Object::Array(vec![Object::Reference(p1_id)])),
        ])),
    );
    let catalog_id = doc.add_object(Dictionary::from_iter(vec![
        ("Type", Object::Name(b"Catalog".to_vec())),
        ("Pages", Object::Reference(pages_id)),
    ]));
    doc.trailer.set("Root", Object::Reference(catalog_id));
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

async fn send_json(
    app: &axum::Router,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header("authorization", "Bearer test-secret-token");
    let req = if let Some(b) = body {
        builder = builder.header("content-type", "application/json");
        builder.body(Body::from(b.to_string())).unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

async fn upload_workout_pdf(app: &axum::Router, pdf_bytes: &[u8]) -> (StatusCode, Value) {
    let boundary = "----RoutineTestBoundary";
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"ficha.pdf\"\r\nContent-Type: application/pdf\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(pdf_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/workouts/import-pdf")
        .header("authorization", "Bearer test-secret-token")
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

async fn insert_academia_habit(service: &RoutineService) -> RecurringHabit {
    let habit = RecurringHabit {
        id: Uuid::new_v4(),
        name: "Academia".to_string(),
        priority: Priority::High,
        duration_minutes: 60,
        target_per_week: 3,
        min_per_week: 2,
        max_per_day: 1,
        allowed_windows: vec![TimeWindow {
            start_minute: 7 * 60,
            end_minute: 22 * 60,
        }],
        preferred_windows: vec![],
        color_token: "emerald".to_string(),
        active: true,
        created_at: Utc::now(),
    };
    service.db.upsert_habit(&habit).await.unwrap();
    habit
}

#[tokio::test]
async fn test_unauthorized_request_rejected() {
    let (app, _, _) = setup_app().await;
    let req = Request::builder()
        .method("GET")
        .uri("/api/v1/workouts/dashboard")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_import_preview_activate_and_dashboard_flow() {
    let (app, service, _) = setup_app().await;
    let habit = insert_academia_habit(&service).await;

    let pdf = build_synthetic_workout_pdf();
    let (status, preview_val) = upload_workout_pdf(&app, &pdf).await;
    assert_eq!(status, StatusCode::OK, "preview resp: {preview_val}");
    let preview: WorkoutProgramPreview = serde_json::from_value(preview_val).unwrap();
    assert_eq!(preview.program.status, WorkoutProgramStatus::Draft);
    assert_eq!(preview.total_templates, 1);
    assert_eq!(preview.suggested_habit_id, Some(habit.id));

    let (act_status, act_val) = send_json(
        &app,
        "POST",
        &format!("/api/v1/workouts/programs/{}/activate", preview.program.id),
        Some(json!({ "start_template_order": 0 })),
    )
    .await;
    assert_eq!(act_status, StatusCode::OK, "activate resp: {act_val}");
    let active_prog: WorkoutProgram = serde_json::from_value(act_val).unwrap();
    assert_eq!(active_prog.status, WorkoutProgramStatus::Active);
    assert_eq!(active_prog.linked_habit_id, Some(habit.id));

    let (dash_status, dash_val) = send_json(&app, "GET", "/api/v1/workouts/dashboard", None).await;
    assert_eq!(dash_status, StatusCode::OK);
    let dash: WorkoutDashboardResponse = serde_json::from_value(dash_val).unwrap();
    assert_eq!(dash.active_program.as_ref().unwrap().id, active_prog.id);
    assert!(dash.next_workout.is_some());
    assert_eq!(dash.consistency.weekly_target, 3);
}

#[tokio::test]
async fn test_start_session_idempotent_on_double_tap() {
    let (app, _, _) = setup_app().await;
    let pdf = build_synthetic_workout_pdf();
    let (_, preview_val) = upload_workout_pdf(&app, &pdf).await;
    let preview: WorkoutProgramPreview = serde_json::from_value(preview_val).unwrap();
    send_json(
        &app,
        "POST",
        &format!("/api/v1/workouts/programs/{}/activate", preview.program.id),
        Some(json!({ "start_template_order": 0 })),
    )
    .await;

    let tid = preview.templates[0].id;
    let (st1, v1) = send_json(
        &app,
        "POST",
        "/api/v1/workouts/sessions",
        Some(json!({ "template_id": tid })),
    )
    .await;
    assert_eq!(st1, StatusCode::OK);
    let s1: WorkoutSessionDetail = serde_json::from_value(v1).unwrap();

    let (st2, v2) = send_json(
        &app,
        "POST",
        "/api/v1/workouts/sessions",
        Some(json!({ "template_id": tid })),
    )
    .await;
    assert_eq!(st2, StatusCode::OK);
    let s2: WorkoutSessionDetail = serde_json::from_value(v2).unwrap();
    assert_eq!(s1.session.id, s2.session.id);
}

#[tokio::test]
async fn test_block_complete_requires_one_set_returns_422() {
    let (app, _, _) = setup_app().await;
    let pdf = build_synthetic_workout_pdf();
    let (_, preview_val) = upload_workout_pdf(&app, &pdf).await;
    let preview: WorkoutProgramPreview = serde_json::from_value(preview_val).unwrap();
    let tid = preview.templates[0].id;

    let (_, sv) = send_json(
        &app,
        "POST",
        "/api/v1/workouts/sessions",
        Some(json!({ "template_id": tid })),
    )
    .await;
    let session: WorkoutSessionDetail = serde_json::from_value(sv).unwrap();
    let b1 = session.blocks[0].block.id;
    let ex1 = session.blocks[0].exercises[0].exercise.id;

    let (st_422, _) = send_json(
        &app,
        "PATCH",
        &format!("/api/v1/workouts/sessions/{}/blocks/{}", session.session.id, b1),
        Some(json!({ "action": "complete" })),
    )
    .await;
    assert_eq!(st_422, StatusCode::UNPROCESSABLE_ENTITY);

    let (st_set, _) = send_json(
        &app,
        "PUT",
        &format!("/api/v1/workouts/sessions/{}/sets", session.session.id),
        Some(json!({
            "session_exercise_id": ex1,
            "set_number": 1,
            "weight_kg": 40.0,
            "reps": 10,
            "note": "",
            "completed": true
        })),
    )
    .await;
    assert_eq!(st_set, StatusCode::OK);

    let (st_ok, _) = send_json(
        &app,
        "PATCH",
        &format!("/api/v1/workouts/sessions/{}/blocks/{}", session.session.id, b1),
        Some(json!({ "action": "complete" })),
    )
    .await;
    assert_eq!(st_ok, StatusCode::OK);
}

#[tokio::test]
async fn test_spontaneous_sunday_workout_surgically_reconciles_habit_blocks() {
    let (_, service, _) = setup_app().await;
    let habit = insert_academia_habit(&service).await;

    // Import & activate program linked to Academia
    let pdf = build_synthetic_workout_pdf();
    let preview = service.import_workout_pdf(&pdf, "ficha.pdf").await.unwrap();
    service
        .activate_workout_program(
            preview.program.id,
            ActivateProgramRequest {
                start_template_order: Some(0),
                linked_habit_id: Some(habit.id),
            },
        )
        .await
        .unwrap();

    // Sunday 2026-12-27 10:00 local (-03:00 => 13:00 UTC)
    let sunday_start = Utc.with_ymd_and_hms(2026, 12, 27, 13, 0, 0).unwrap();
    let sunday_finish = Utc.with_ymd_and_hms(2026, 12, 27, 14, 0, 0).unwrap();

    // Insert 3 unlocked planned Academia blocks Mon/Wed/Fri + 1 locked task block on Fri
    let mon_block = TimeBlock {
        id: Uuid::new_v4(),
        kind: BlockKind::Habit,
        ref_id: Some(habit.id),
        course_id: None,
        title: "Academia".into(),
        start_at: Utc.with_ymd_and_hms(2026, 12, 28, 13, 0, 0).unwrap(),
        end_at: Utc.with_ymd_and_hms(2026, 12, 28, 14, 0, 0).unwrap(),
        is_locked: false,
        is_skipped: false,
        absence_weight: 0,
        status: BlockStatus::Planned,
    };
    let wed_block = TimeBlock {
        id: Uuid::new_v4(),
        start_at: Utc.with_ymd_and_hms(2026, 12, 30, 13, 0, 0).unwrap(),
        end_at: Utc.with_ymd_and_hms(2026, 12, 30, 14, 0, 0).unwrap(),
        ..mon_block.clone()
    };
    let fri_block = TimeBlock {
        id: Uuid::new_v4(),
        start_at: Utc.with_ymd_and_hms(2027, 1, 1, 13, 0, 0).unwrap(),
        end_at: Utc.with_ymd_and_hms(2027, 1, 1, 14, 0, 0).unwrap(),
        ..mon_block.clone()
    };
    let fri_locked_task = TimeBlock {
        id: Uuid::new_v4(),
        kind: BlockKind::Task,
        ref_id: None,
        course_id: None,
        title: "Entrega importante".into(),
        start_at: Utc.with_ymd_and_hms(2027, 1, 1, 16, 0, 0).unwrap(),
        end_at: Utc.with_ymd_and_hms(2027, 1, 1, 17, 0, 0).unwrap(),
        is_locked: true,
        is_skipped: false,
        absence_weight: 0,
        status: BlockStatus::Planned,
    };
    for b in [&mon_block, &wed_block, &fri_block, &fri_locked_task] {
        service.db.insert_time_block(b).await.unwrap();
    }

    // Start and finish workout spontaneously on Sunday
    let session = service
        .db
        .create_workout_session_from_template(preview.templates[0].id, sunday_start)
        .await
        .unwrap();
    let summary = service
        .finish_workout_session_at(
            session.session.id,
            FinishSessionRequest::default(),
            sunday_finish,
        )
        .await
        .unwrap();

    assert!(summary.linked_habit_completed);
    assert!(summary.session.linked_time_block_created);
    assert!(summary.session.linked_time_block_id.is_some());

    let blocks = service.db.list_time_blocks().await.unwrap();
    // Friday unlocked Academia block should be surgically deleted; Mon, Wed, Sunday ad-hoc, and Fri locked task remain
    assert!(blocks.iter().any(|b| b.id == mon_block.id));
    assert!(blocks.iter().any(|b| b.id == wed_block.id));
    assert!(!blocks.iter().any(|b| b.id == fri_block.id));
    assert!(blocks.iter().any(|b| b.id == fri_locked_task.id));
    let adhoc = blocks
        .iter()
        .find(|b| Some(b.id) == summary.session.linked_time_block_id)
        .unwrap();
    assert_eq!(adhoc.status, BlockStatus::Completed);
    assert!(adhoc.is_locked);
    // Zero proposals or changesets created
    assert!(service.db.list_pending_proposals().await.unwrap().is_empty());
    assert!(service.db.list_recent_changesets(10).await.unwrap().is_empty());
}

#[tokio::test]
async fn test_post_finish_edit_and_delete_recomputes_prs_and_reverts_habit() {
    let (app, service, _) = setup_app().await;
    let habit = insert_academia_habit(&service).await;
    let pdf = build_synthetic_workout_pdf();
    let (_, preview_val) = upload_workout_pdf(&app, &pdf).await;
    let preview: WorkoutProgramPreview = serde_json::from_value(preview_val).unwrap();
    send_json(
        &app,
        "POST",
        &format!("/api/v1/workouts/programs/{}/activate", preview.program.id),
        Some(json!({ "start_template_order": 0, "linked_habit_id": habit.id })),
    )
    .await;
    let tid = preview.templates[0].id;

    // Session 1: 40kg x 10 (ad-hoc completed TimeBlock created)
    let (_, s1v) = send_json(
        &app,
        "POST",
        "/api/v1/workouts/sessions",
        Some(json!({ "template_id": tid })),
    )
    .await;
    let s1: WorkoutSessionDetail = serde_json::from_value(s1v).unwrap();
    send_json(
        &app,
        "PUT",
        &format!("/api/v1/workouts/sessions/{}/sets", s1.session.id),
        Some(json!({
            "session_exercise_id": s1.blocks[0].exercises[0].exercise.id,
            "set_number": 1,
            "weight_kg": 40.0,
            "reps": 10,
            "completed": true
        })),
    )
    .await;
    let (f1_st, f1_val) = send_json(
        &app,
        "POST",
        &format!("/api/v1/workouts/sessions/{}/finish", s1.session.id),
        Some(json!({})),
    )
    .await;
    assert_eq!(f1_st, StatusCode::OK);
    let f1: WorkoutFinishSummary = serde_json::from_value(f1_val).unwrap();
    let adhoc_block_id = f1.session.linked_time_block_id.unwrap();
    assert!(f1.session.linked_time_block_created);

    // Session 2: typo 500kg x 10 (pre-existing planned TimeBlock for today)
    let pre_existing_block = TimeBlock {
        id: Uuid::new_v4(),
        kind: BlockKind::Habit,
        ref_id: Some(habit.id),
        course_id: None,
        title: "Academia".into(),
        start_at: Utc::now(),
        end_at: Utc::now() + chrono::Duration::minutes(60),
        is_locked: false,
        is_skipped: false,
        absence_weight: 0,
        status: BlockStatus::Planned,
    };
    service.db.insert_time_block(&pre_existing_block).await.unwrap();

    let (_, s2v) = send_json(
        &app,
        "POST",
        "/api/v1/workouts/sessions",
        Some(json!({ "template_id": tid })),
    )
    .await;
    let s2: WorkoutSessionDetail = serde_json::from_value(s2v).unwrap();
    send_json(
        &app,
        "PUT",
        &format!("/api/v1/workouts/sessions/{}/sets", s2.session.id),
        Some(json!({
            "session_exercise_id": s2.blocks[0].exercises[0].exercise.id,
            "set_number": 1,
            "weight_kg": 500.0,
            "reps": 10,
            "completed": true
        })),
    )
    .await;
    let (_, f2_val) = send_json(
        &app,
        "POST",
        &format!("/api/v1/workouts/sessions/{}/finish", s2.session.id),
        Some(json!({})),
    )
    .await;
    let f2: WorkoutFinishSummary = serde_json::from_value(f2_val).unwrap();
    assert_eq!(f2.session.linked_time_block_id, Some(pre_existing_block.id));
    assert!(!f2.session.linked_time_block_created);

    // Fix typo 500kg -> 50kg after finish
    let (edit_st, _) = send_json(
        &app,
        "PUT",
        &format!("/api/v1/workouts/sessions/{}/sets", s2.session.id),
        Some(json!({
            "session_exercise_id": s2.blocks[0].exercises[0].exercise.id,
            "set_number": 1,
            "weight_kg": 50.0,
            "reps": 10,
            "completed": true
        })),
    )
    .await;
    assert_eq!(edit_st, StatusCode::OK);

    let (hist_st, hist_val) = send_json(
        &app,
        "GET",
        "/api/v1/workouts/exercises/voador/history",
        None,
    )
    .await;
    assert_eq!(hist_st, StatusCode::OK);
    let hist: ExerciseHistoryResponse = serde_json::from_value(hist_val).unwrap();
    assert_eq!(hist.best_weight_kg, Some(50.0));

    // Delete Session 2 -> pre-existing TimeBlock reverts to planned
    let (del2_st, _) = send_json(
        &app,
        "DELETE",
        &format!("/api/v1/workouts/sessions/{}", s2.session.id),
        None,
    )
    .await;
    assert_eq!(del2_st, StatusCode::OK);
    let blocks_after_del2 = service.db.list_time_blocks().await.unwrap();
    let reverted = blocks_after_del2
        .iter()
        .find(|b| b.id == pre_existing_block.id)
        .unwrap();
    assert_eq!(reverted.status, BlockStatus::Planned);

    // Delete Session 1 -> ad-hoc TimeBlock is deleted
    let (del1_st, _) = send_json(
        &app,
        "DELETE",
        &format!("/api/v1/workouts/sessions/{}", s1.session.id),
        None,
    )
    .await;
    assert_eq!(del1_st, StatusCode::OK);
    let blocks_after_del1 = service.db.list_time_blocks().await.unwrap();
    assert!(!blocks_after_del1.iter().any(|b| b.id == adhoc_block_id));
}

#[tokio::test]
async fn test_daemon_suppresses_gym_reminder_after_training_today_and_enriches_morning_briefing() {
    let mut cfg = test_config();
    let now = Utc::now();
    let offset = chrono::FixedOffset::east_opt(cfg.local_tz_offset_minutes * 60).unwrap();
    cfg.morning_briefing_time = now.with_timezone(&offset).format("%H:%M").to_string();

    let db = Database::connect(&cfg.database_url).await.unwrap();
    let service = RoutineService::new(db, cfg);
    let messenger = MockMessenger::default();

    let habit = insert_academia_habit(&service).await;
    let pdf = build_synthetic_workout_pdf();
    let preview = service.import_workout_pdf(&pdf, "ficha.pdf").await.unwrap();
    service
        .activate_workout_program(
            preview.program.id,
            ActivateProgramRequest {
                start_template_order: Some(0),
                linked_habit_id: Some(habit.id),
            },
        )
        .await
        .unwrap();

    // Upcoming Academia block in 10 minutes
    let upcoming_block = TimeBlock {
        id: Uuid::new_v4(),
        kind: BlockKind::Habit,
        ref_id: Some(habit.id),
        course_id: None,
        title: "Academia".into(),
        start_at: now + chrono::Duration::minutes(10),
        end_at: now + chrono::Duration::minutes(70),
        is_locked: false,
        is_skipped: false,
        absence_weight: 0,
        status: BlockStatus::Planned,
    };
    service.db.insert_time_block(&upcoming_block).await.unwrap();

    // Tick 1 (before training): sends enriched reminder + morning briefing with workout queue
    tick_once(&service, &messenger).await.unwrap();
    {
        let sent = messenger.sent.lock().unwrap();
        assert!(
            sent.iter()
                .any(|(_, txt)| txt.contains("Na fila da academia") && txt.contains("Treino A")),
            "expected morning briefing with next workout, got: {:?}",
            *sent
        );
        assert!(
            sent.iter()
                .any(|(_, txt)| txt.contains("Academia") && txt.contains("Treino A")),
            "expected enriched upcoming gym reminder, got: {:?}",
            *sent
        );
    }

    // Complete a workout today
    let s = service
        .start_or_resume_workout_session(StartSessionRequest {
            template_id: preview.templates[0].id,
            force_new: false,
        })
        .await
        .unwrap();
    service
        .finish_workout_session(s.session.id, FinishSessionRequest::default())
        .await
        .unwrap();

    // Insert a second upcoming planned Academia block today (e.g. evening)
    let second_block = TimeBlock {
        id: Uuid::new_v4(),
        kind: BlockKind::Habit,
        ref_id: Some(habit.id),
        course_id: None,
        title: "Academia".into(),
        start_at: Utc::now() + chrono::Duration::minutes(5),
        end_at: Utc::now() + chrono::Duration::minutes(65),
        is_locked: false,
        is_skipped: false,
        absence_weight: 0,
        status: BlockStatus::Planned,
    };
    service.db.insert_time_block(&second_block).await.unwrap();

    let count_before = messenger.sent.lock().unwrap().len();
    tick_once(&service, &messenger).await.unwrap();
    let count_after = messenger.sent.lock().unwrap().len();
    assert_eq!(
        count_before, count_after,
        "gym reminder should be suppressed after training today"
    );
}

#[tokio::test]
async fn test_agent_workout_tools_return_status_and_exercise_history() {
    let cfg = test_config();
    let db = Database::connect(&cfg.database_url).await.unwrap();
    let service = RoutineService::new(db, cfg);

    let pdf = build_synthetic_workout_pdf();
    let preview = service.import_workout_pdf(&pdf, "ficha.pdf").await.unwrap();
    service
        .activate_workout_program(
            preview.program.id,
            ActivateProgramRequest {
                start_template_order: Some(0),
                linked_habit_id: None,
            },
        )
        .await
        .unwrap();

    // Log a completed session for Voador
    let s = service
        .start_or_resume_workout_session(StartSessionRequest {
            template_id: preview.templates[0].id,
            force_new: false,
        })
        .await
        .unwrap();
    service
        .upsert_workout_set(
            s.session.id,
            UpsertSetLogRequest {
                session_exercise_id: s.blocks[0].exercises[0].exercise.id,
                set_number: 1,
                weight_kg: Some(45.0),
                reps: Some(10),
                note: String::new(),
                completed: true,
            },
        )
        .await
        .unwrap();
    service
        .finish_workout_session(s.session.id, FinishSessionRequest::default())
        .await
        .unwrap();

    // Capture tool result messages sent back to MockLlm
    struct CapturingLlm {
        turns: Mutex<VecDeque<LlmTurn>>,
        seen_tool_results: Arc<Mutex<Vec<(String, String)>>>,
    }

    #[async_trait]
    impl LlmProvider for CapturingLlm {
        fn provider_name(&self) -> &'static str {
            "mock"
        }
        async fn chat_with_tools(
            &self,
            messages: &[LlmMessage],
            _tools: &[ToolSpec],
        ) -> Result<LlmTurn> {
            let mut seen = self.seen_tool_results.lock().unwrap();
            seen.clear();
            for m in messages {
                if let LlmMessage::ToolResult { name, content, .. } = m {
                    seen.push((name.clone(), content.clone()));
                }
            }
            let mut q = self.turns.lock().unwrap();
            Ok(q.pop_front()
                .unwrap_or_else(|| LlmTurn::Text("Seu próximo treino é Treino A e seu último Voador foi 45 kg.".into())))
        }
        async fn extract_schedule_from_pdf(
            &self,
            _pdf_bytes: &[u8],
            _hint: Option<&str>,
        ) -> Result<ParsedTimetable> {
            unreachable!()
        }
    }

    let seen = Arc::new(Mutex::new(Vec::new()));
    let llm = Arc::new(CapturingLlm {
        turns: Mutex::new(
            vec![
                LlmTurn::ToolCalls(vec![
                    ToolCall {
                        id: "c1".into(),
                        name: "get_workout_status".into(),
                        arguments: json!({}),
                        thought_signature: None,
                    },
                    ToolCall {
                        id: "c2".into(),
                        name: "get_exercise_history".into(),
                        arguments: json!({ "exercise_query": "voador" }),
                        thought_signature: None,
                    },
                ]),
                LlmTurn::Text("Resumo pronto!".into()),
            ]
            .into(),
        ),
        seen_tool_results: seen.clone(),
    });

    let agent = PersonalAgent::new(service, llm);
    let resp = agent
        .handle_message("agent_mobile", "Qual meu próximo treino e minha carga no voador?")
        .await
        .unwrap();
    assert_eq!(resp.reply, "Resumo pronto!");

    let results = seen.lock().unwrap();
    let status_res = results
        .iter()
        .find(|(n, _)| n == "get_workout_status")
        .expect("get_workout_status result");
    assert!(
        status_res.1.contains("PEITO, OMBRO E BÍCEPS") && !status_res.1.contains("erro"),
        "unexpected status tool result: {}",
        status_res.1
    );

    let hist_res = results
        .iter()
        .find(|(n, _)| n == "get_exercise_history")
        .expect("get_exercise_history result");
    assert!(
        hist_res.1.contains("45.0") && hist_res.1.contains("voador"),
        "unexpected history tool result: {}",
        hist_res.1
    );
}

#[tokio::test]
async fn test_finish_is_idempotent_and_rejects_block_actions_after_finish() {
    let (app, service, _) = setup_app().await;
    let habit = insert_academia_habit(&service).await;
    let pdf = build_synthetic_workout_pdf();
    let (_, preview_val) = upload_workout_pdf(&app, &pdf).await;
    let preview: WorkoutProgramPreview = serde_json::from_value(preview_val).unwrap();
    send_json(
        &app,
        "POST",
        &format!("/api/v1/workouts/programs/{}/activate", preview.program.id),
        Some(json!({ "start_template_order": 0, "linked_habit_id": habit.id })),
    )
    .await;

    let tid = preview.templates[0].id;
    let (_, sv) = send_json(
        &app,
        "POST",
        "/api/v1/workouts/sessions",
        Some(json!({ "template_id": tid })),
    )
    .await;
    let session: WorkoutSessionDetail = serde_json::from_value(sv).unwrap();
    let b1 = session.blocks[0].block.id;
    let ex1 = session.blocks[0].exercises[0].exercise.id;

    send_json(
        &app,
        "PUT",
        &format!("/api/v1/workouts/sessions/{}/sets", session.session.id),
        Some(json!({
            "session_exercise_id": ex1,
            "set_number": 1,
            "weight_kg": 40.0,
            "reps": 10,
            "completed": true
        })),
    )
    .await;

    // First finish succeeds and creates 1 ad-hoc TimeBlock
    let (st1, f1v) = send_json(
        &app,
        "POST",
        &format!("/api/v1/workouts/sessions/{}/finish", session.session.id),
        Some(json!({})),
    )
    .await;
    assert_eq!(st1, StatusCode::OK);
    let f1: WorkoutFinishSummary = serde_json::from_value(f1v).unwrap();
    let blocks_after_1 = service.db.list_time_blocks().await.unwrap().len();

    // Second finish call must be idempotent (no duplicate TimeBlock, same linked_time_block_id)
    let (st2, f2v) = send_json(
        &app,
        "POST",
        &format!("/api/v1/workouts/sessions/{}/finish", session.session.id),
        Some(json!({})),
    )
    .await;
    assert_eq!(st2, StatusCode::OK);
    let f2: WorkoutFinishSummary = serde_json::from_value(f2v).unwrap();
    assert_eq!(f1.session.linked_time_block_id, f2.session.linked_time_block_id);
    assert_eq!(service.db.list_time_blocks().await.unwrap().len(), blocks_after_1);

    // Block mutation after finish must be rejected (400)
    let (blk_st, _) = send_json(
        &app,
        "PATCH",
        &format!("/api/v1/workouts/sessions/{}/blocks/{}", session.session.id, b1),
        Some(json!({ "action": "reopen" })),
    )
    .await;
    assert_eq!(blk_st, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_midnight_crossing_sunday_workout_reconciles_sunday_week_quota() {
    let (_, service, _) = setup_app().await;
    let habit = insert_academia_habit(&service).await;
    let pdf = build_synthetic_workout_pdf();
    let preview = service.import_workout_pdf(&pdf, "ficha.pdf").await.unwrap();
    service
        .activate_workout_program(
            preview.program.id,
            ActivateProgramRequest {
                start_template_order: Some(0),
                linked_habit_id: Some(habit.id),
            },
        )
        .await
        .unwrap();

    // Started Sat 2026-12-26 23:30 BRT (2026-12-27 02:30 UTC), finished Sun 2026-12-27 00:30 BRT (03:30 UTC)
    let sat_late = Utc.with_ymd_and_hms(2026, 12, 27, 2, 30, 0).unwrap();
    let sun_early = Utc.with_ymd_and_hms(2026, 12, 27, 3, 30, 0).unwrap();

    let mon_block = TimeBlock {
        id: Uuid::new_v4(),
        kind: BlockKind::Habit,
        ref_id: Some(habit.id),
        course_id: None,
        title: "Academia".into(),
        start_at: Utc.with_ymd_and_hms(2026, 12, 28, 13, 0, 0).unwrap(),
        end_at: Utc.with_ymd_and_hms(2026, 12, 28, 14, 0, 0).unwrap(),
        is_locked: false,
        is_skipped: false,
        absence_weight: 0,
        status: BlockStatus::Planned,
    };
    let wed_block = TimeBlock {
        id: Uuid::new_v4(),
        start_at: Utc.with_ymd_and_hms(2026, 12, 30, 13, 0, 0).unwrap(),
        end_at: Utc.with_ymd_and_hms(2026, 12, 30, 14, 0, 0).unwrap(),
        ..mon_block.clone()
    };
    let fri_block = TimeBlock {
        id: Uuid::new_v4(),
        start_at: Utc.with_ymd_and_hms(2027, 1, 1, 13, 0, 0).unwrap(),
        end_at: Utc.with_ymd_and_hms(2027, 1, 1, 14, 0, 0).unwrap(),
        ..mon_block.clone()
    };
    for b in [&mon_block, &wed_block, &fri_block] {
        service.db.insert_time_block(b).await.unwrap();
    }

    let session = service
        .db
        .create_workout_session_from_template(preview.templates[0].id, sat_late)
        .await
        .unwrap();
    service
        .finish_workout_session_at(session.session.id, FinishSessionRequest::default(), sun_early)
        .await
        .unwrap();

    let blocks = service.db.list_time_blocks().await.unwrap();
    assert!(
        !blocks.iter().any(|b| b.id == fri_block.id),
        "excess Friday block should be pruned even when workout crossed midnight into Sunday"
    );
}

#[tokio::test]
async fn test_invalid_linked_habit_id_returns_404_instead_of_500() {
    let (app, _, _) = setup_app().await;
    let pdf = build_synthetic_workout_pdf();
    let (_, preview_val) = upload_workout_pdf(&app, &pdf).await;
    let preview: WorkoutProgramPreview = serde_json::from_value(preview_val).unwrap();
    let bogus_habit = Uuid::new_v4();

    let (act_st, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/workouts/programs/{}/activate", preview.program.id),
        Some(json!({ "start_template_order": 0, "linked_habit_id": bogus_habit })),
    )
    .await;
    assert_eq!(act_st, StatusCode::NOT_FOUND);
}
