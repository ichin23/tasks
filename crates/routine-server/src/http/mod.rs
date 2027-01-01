mod google_calendar;
mod hydration;
mod media;
mod workouts;

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Multipart, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use chrono::{Duration as ChronoDuration, FixedOffset, NaiveDate, NaiveTime, TimeZone, Utc};
use futures_util::Stream;
use routine_core::api::{
    ChatRequest, CreateProjectRequest, CreateTaskRequest, UpsertFixedRoutineRequest,
    UpsertHabitRequest,
};
use routine_core::google_calendar::UpdateTimeBlockRequest;
use routine_core::{
    BlockKind, BlockStatus, FixedRoutine, ParsedTimetable, Priority, Project, ProjectStatus,
    RecurringHabit, Task, TaskStatus, TimeBlock, parse_hhmm,
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing::{error, info, warn};
use uuid::Uuid;

use crate::agent::PersonalAgent;
use crate::google_calendar::GoogleCalendarSyncer;
use crate::llm::LlmProvider;
use crate::messaging::MessagingChannel;
use crate::messaging::waha::WahaWebhookEvent;
use crate::service::RoutineService;

#[derive(Clone)]
pub struct AppState {
    pub service: RoutineService,
    pub agent: PersonalAgent,
    pub llm: Arc<dyn LlmProvider>,
    pub messenger: Arc<dyn MessagingChannel>,
    pub google_sync: GoogleCalendarSyncer,
}

pub fn build_router(state: AppState) -> Router {
    let api_routes = Router::new()
        .route("/overview", get(get_overview))
        .route("/chat", post(post_chat))
        .route("/chat/history", get(get_chat_history))
        .route("/reschedule", post(post_reschedule))
        .route("/undo", post(post_undo))
        .route("/projects", post(post_project))
        .route("/projects/{id}/priority", patch(patch_project_priority))
        .route("/tasks", post(post_task))
        .route("/tasks/{id}", delete(delete_task_route))
        .route("/tasks/{id}/progress", post(post_task_progress))
        .route("/habits", post(post_habit))
        .route("/routines", post(post_fixed_routine))
        .route("/blocks/fixed", post(post_fixed_event))
        .route("/blocks/{id}", patch(patch_block_route).delete(delete_block_route))
        .route("/blocks/{id}/lock", patch(patch_block_lock))
        .route("/blocks/{id}/status", patch(patch_block_status))
        .route("/schedule/import-pdf", post(post_import_pdf))
        .route("/proposals/{id}/approve", post(post_approve_proposal))
        .route("/proposals/{id}/reject", post(post_reject_proposal))
        .route("/events", get(get_sse_events))
        .route("/settings", get(get_settings).patch(patch_settings))
        .route("/push/subscriptions", get(get_push_subscriptions))
        .route(
            "/push/register",
            post(post_register_push).delete(delete_register_push),
        )
        .route("/push/test", post(post_test_push))
        .nest("/integrations/google", google_calendar::google_calendar_routes())
        .nest("/hydration", hydration::hydration_routes())
        .nest("/media", media::media_routes())
        .nest("/workouts", workouts::workout_routes())
        .route_layer(middleware::from_fn_with_state(state.clone(), bearer_auth));

    let mcp_routes = Router::new()
        .route(
            "/mcp",
            post(crate::mcp::post_mcp)
                .get(crate::mcp::get_mcp)
                .delete(crate::mcp::delete_mcp),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            crate::mcp::oauth::mcp_auth_middleware,
        ));

    Router::new()
        .route("/health", get(health))
        .route(
            "/.well-known/oauth-protected-resource",
            get(crate::mcp::oauth::get_protected_resource_metadata),
        )
        .route(
            "/.well-known/oauth-protected-resource/mcp",
            get(crate::mcp::oauth::get_protected_resource_metadata),
        )
        .route(
            "/.well-known/oauth-authorization-server",
            get(crate::mcp::oauth::get_authorization_server_metadata),
        )
        .route(
            "/.well-known/openid-configuration",
            get(crate::mcp::oauth::get_authorization_server_metadata),
        )
        .route("/oauth/register", post(crate::mcp::oauth::post_register))
        .route(
            "/oauth/authorize",
            get(crate::mcp::oauth::get_authorize).post(crate::mcp::oauth::post_authorize),
        )
        .route("/oauth/token", post(crate::mcp::oauth::post_token))
        .route("/oauth/revoke", post(crate::mcp::oauth::post_revoke))
        .route(
            "/oauth/google/callback",
            get(google_calendar::get_google_oauth_callback),
        )
        .merge(mcp_routes)
        .route("/webhooks/waha", post(post_waha_webhook))
        .nest("/api/v1", api_routes)
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[derive(Deserialize)]
struct AuthQuery {
    token: Option<String>,
}

async fn bearer_auth(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
    request: axum::extract::Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let expected = state.service.config.api_auth_token.as_str();
    let header_token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "));

    let supplied = header_token.or(query.token.as_deref());
    if supplied == Some(expected) {
        Ok(next.run(request).await)
    } else {
        Err(StatusCode::UNAUTHORIZED)
    }
}

async fn health(State(state): State<AppState>) -> Json<Value> {
    Json(json!({
        "status": "ok",
        "llm_provider": state.llm.provider_name(),
        "timestamp": Utc::now()
    }))
}

async fn get_overview(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let overview = state.service.overview().await?;
    Ok(Json(serde_json::to_value(overview)?))
}

async fn post_chat(
    State(state): State<AppState>,
    Json(req): Json<ChatRequest>,
) -> Result<Json<Value>, ApiError> {
    let resp = state.agent.handle_message(&req.source, &req.message).await?;
    Ok(Json(serde_json::to_value(resp)?))
}

#[derive(Deserialize)]
struct HistoryQuery {
    #[serde(default = "default_history_limit")]
    limit: i64,
}

fn default_history_limit() -> i64 {
    50
}

async fn get_chat_history(
    State(state): State<AppState>,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<Value>, ApiError> {
    let limit = query.limit.clamp(1, 200);
    let messages = state.service.db.list_chat_messages(limit).await?;
    Ok(Json(serde_json::to_value(messages)?))
}

#[derive(Deserialize)]
struct RescheduleBody {
    #[serde(default = "default_horizon")]
    horizon_days: u32,
}

fn default_horizon() -> u32 {
    14
}

async fn post_reschedule(
    State(state): State<AppState>,
    body: Option<Json<RescheduleBody>>,
) -> Result<Json<Value>, ApiError> {
    let horizon = body.map(|b| b.horizon_days).unwrap_or(14);
    let (cs, proposal, out) = state.service.reschedule("manual", horizon).await?;
    Ok(Json(json!({
        "changeset_id": cs.id,
        "summary_pt": out.summary_pt,
        "task_deficits": out.task_deficits,
        "habit_deficits": out.habit_deficits,
        "pending_proposal": proposal
    })))
}

#[derive(Deserialize)]
struct UndoBody {
    changeset_id: Option<Uuid>,
}

async fn post_undo(
    State(state): State<AppState>,
    body: Option<Json<UndoBody>>,
) -> Result<Json<Value>, ApiError> {
    let specific = body.and_then(|b| b.changeset_id);
    let reverted = state.service.undo_last(specific).await?;
    Ok(Json(json!({
        "reverted": reverted.is_some(),
        "changeset": reverted
    })))
}

async fn post_project(
    State(state): State<AppState>,
    Json(req): Json<CreateProjectRequest>,
) -> Result<Json<Value>, ApiError> {
    let project = Project {
        id: Uuid::new_v4(),
        name: req.name,
        description: req.description,
        priority: req.priority,
        color_token: req.color_token,
        deadline_at: req.deadline_at,
        status: ProjectStatus::Active,
        created_at: Utc::now(),
    };
    state.service.db.insert_project(&project).await?;
    Ok(Json(serde_json::to_value(project)?))
}

#[derive(Deserialize)]
struct PriorityBody {
    priority: Priority,
}

async fn patch_project_priority(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<PriorityBody>,
) -> Result<Json<Value>, ApiError> {
    let updated = state
        .service
        .db
        .update_project_priority(id, req.priority)
        .await?;
    Ok(Json(json!({ "updated": updated })))
}

async fn post_task(
    State(state): State<AppState>,
    Json(req): Json<CreateTaskRequest>,
) -> Result<Json<Value>, ApiError> {
    let task = Task {
        id: Uuid::new_v4(),
        project_id: req.project_id,
        parent_task_id: req.parent_task_id,
        title: req.title,
        notes: req.notes,
        estimated_minutes: req.estimated_minutes,
        actual_minutes: 0,
        remaining_minutes: req.estimated_minutes,
        deadline_at: req.deadline_at,
        priority_override: req.priority_override,
        min_chunk_minutes: req.min_chunk_minutes,
        max_chunk_minutes: req.max_chunk_minutes,
        status: TaskStatus::Todo,
        depends_on: req.depends_on,
        created_at: Utc::now(),
    };
    state.service.db.insert_task(&task).await?;
    Ok(Json(serde_json::to_value(task)?))
}

#[derive(Deserialize)]
struct ProgressBody {
    #[serde(default)]
    add_actual_minutes: u32,
    new_remaining_minutes: Option<u32>,
    delay_extra_minutes: Option<u32>,
    #[serde(default)]
    mark_done: bool,
    #[serde(default = "default_true")]
    auto_reschedule: bool,
}

fn default_true() -> bool {
    true
}

async fn post_task_progress(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<ProgressBody>,
) -> Result<Json<Value>, ApiError> {
    let updated = state
        .service
        .db
        .update_task_progress(
            id,
            req.add_actual_minutes,
            req.new_remaining_minutes,
            req.delay_extra_minutes,
            req.mark_done,
        )
        .await?;

    let mut proposal = None;
    let mut auto_rescheduled = false;
    if req.auto_reschedule {
        if let Some((_, prop, _)) = state.service.maybe_auto_reschedule("manual", 14).await? {
            proposal = prop;
            auto_rescheduled = true;
        }
    }

    Ok(Json(json!({
        "task": updated,
        "pending_proposal": proposal,
        "auto_rescheduled": auto_rescheduled
    })))
}

async fn post_habit(
    State(state): State<AppState>,
    Json(req): Json<UpsertHabitRequest>,
) -> Result<Json<Value>, ApiError> {
    let habit = RecurringHabit {
        id: req.id.unwrap_or_else(Uuid::new_v4),
        name: req.name,
        priority: req.priority,
        duration_minutes: req.duration_minutes,
        target_per_week: req.target_per_week,
        min_per_week: req.min_per_week,
        max_per_day: req.max_per_day,
        allowed_windows: req.allowed_windows,
        preferred_windows: req.preferred_windows,
        color_token: req.color_token,
        active: true,
        created_at: Utc::now(),
    };
    state.service.db.upsert_habit(&habit).await?;
    Ok(Json(serde_json::to_value(habit)?))
}

async fn post_fixed_routine(
    State(state): State<AppState>,
    Json(req): Json<UpsertFixedRoutineRequest>,
) -> Result<Json<Value>, ApiError> {
    let start_minute =
        parse_hhmm(&req.start_hhmm).ok_or_else(|| ApiError::BadRequest("start_hhmm inválido".into()))?;
    let end_minute =
        parse_hhmm(&req.end_hhmm).ok_or_else(|| ApiError::BadRequest("end_hhmm inválido".into()))?;
    let routine = FixedRoutine {
        id: req.id.unwrap_or_else(Uuid::new_v4),
        name: req.name,
        kind: req.kind,
        weekdays: req.weekdays,
        start_minute,
        end_minute,
        active: true,
    };
    state.service.db.upsert_fixed_routine(&routine).await?;
    Ok(Json(serde_json::to_value(routine)?))
}

#[derive(Deserialize)]
struct LockBody {
    is_locked: bool,
}

async fn patch_block_lock(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<LockBody>,
) -> Result<Json<Value>, ApiError> {
    let updated = state.service.db.set_block_locked(id, req.is_locked).await?;
    Ok(Json(json!({ "updated": updated })))
}

#[derive(Deserialize)]
struct StatusBody {
    status: BlockStatus,
}

async fn patch_block_status(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<StatusBody>,
) -> Result<Json<Value>, ApiError> {
    let updated = state.service.db.set_block_status(id, req.status).await?;
    Ok(Json(json!({ "updated": updated })))
}

#[derive(Deserialize)]
struct FixedEventBody {
    title: String,
    date_local: String,
    start_hhmm: String,
    end_hhmm: String,
    #[serde(default)]
    kind: Option<String>,
    task_id: Option<Uuid>,
}

async fn post_fixed_event(
    State(state): State<AppState>,
    Json(req): Json<FixedEventBody>,
) -> Result<Json<Value>, ApiError> {
    let date = NaiveDate::parse_from_str(req.date_local.trim(), "%Y-%m-%d")
        .map_err(|_| ApiError::BadRequest("date_local inválido (use YYYY-MM-DD)".into()))?;
    let start_min = parse_hhmm(&req.start_hhmm)
        .ok_or_else(|| ApiError::BadRequest("start_hhmm inválido".into()))?;
    let end_min = parse_hhmm(&req.end_hhmm)
        .ok_or_else(|| ApiError::BadRequest("end_hhmm inválido".into()))?;

    let offset = FixedOffset::east_opt(state.service.config.local_tz_offset_minutes * 60)
        .unwrap_or_else(|| FixedOffset::east_opt(-180 * 60).unwrap());
    let start_time = NaiveTime::from_hms_opt((start_min / 60) as u32, (start_min % 60) as u32, 0)
        .ok_or_else(|| ApiError::BadRequest("horário inicial inválido".into()))?;
    let end_date = if end_min > start_min {
        date
    } else {
        date + ChronoDuration::days(1)
    };
    let end_time =
        NaiveTime::from_hms_opt(((end_min % 1440) / 60) as u32, (end_min % 60) as u32, 0)
            .ok_or_else(|| ApiError::BadRequest("horário final inválido".into()))?;

    let start_utc = offset
        .from_local_datetime(&date.and_time(start_time))
        .single()
        .ok_or_else(|| ApiError::BadRequest("data/hora inicial inválida".into()))?
        .with_timezone(&Utc);
    let end_utc = offset
        .from_local_datetime(&end_date.and_time(end_time))
        .single()
        .ok_or_else(|| ApiError::BadRequest("data/hora final inválida".into()))?
        .with_timezone(&Utc);

    let kind = match req.kind.as_deref().unwrap_or("personal") {
        "work" => BlockKind::Work,
        "task" => BlockKind::Task,
        "class" => BlockKind::Class,
        _ => BlockKind::Personal,
    };

    let block = TimeBlock {
        id: Uuid::new_v4(),
        kind,
        ref_id: req.task_id,
        course_id: None,
        title: req.title.trim().to_string(),
        start_at: start_utc,
        end_at: end_utc,
        is_locked: true,
        is_skipped: false,
        absence_weight: 0,
        status: BlockStatus::Planned,
    };
    state.service.db.insert_time_block(&block).await?;
    let (changeset_id, proposal, summary_pt, auto_rescheduled) =
        match state.service.maybe_auto_reschedule("manual", 14).await? {
            Some((cs, prop, out)) => (Some(cs.id), prop, out.summary_pt, true),
            None => (
                None,
                None,
                "Compromisso fixo salvo (reorganização automática desativada).".to_string(),
                false,
            ),
        };
    state.google_sync.notify_background_push();
    Ok(Json(json!({
        "block": block,
        "changeset_id": changeset_id,
        "summary_pt": summary_pt,
        "pending_proposal": proposal,
        "auto_rescheduled": auto_rescheduled
    })))
}

async fn patch_block_route(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateTimeBlockRequest>,
) -> Result<Json<Value>, ApiError> {
    let Some(mut block) = state.service.db.get_time_block(id).await? else {
        return Err(ApiError::NotFound("Bloco não encontrado.".into()));
    };
    if block.ref_id.is_some() {
        return Err(ApiError::BadRequest(
            "Apenas compromissos fixos avulsos e eventos do Google podem ser editados diretamente aqui."
                .into(),
        ));
    }
    if state
        .service
        .db
        .is_block_from_read_only_google_calendar(id)
        .await?
    {
        return Err(ApiError::Forbidden(
            "Este evento pertence a um calendário somente leitura no Google Agenda.".into(),
        ));
    }

    if let Some(title) = req.title {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Err(ApiError::BadRequest("Título não pode ser vazio.".into()));
        }
        block.title = trimmed.to_string();
    }
    if let Some(kind) = req.kind {
        block.kind = kind;
    }

    let offset = FixedOffset::east_opt(state.service.config.local_tz_offset_minutes * 60)
        .unwrap_or_else(|| FixedOffset::east_opt(-180 * 60).unwrap());
    let cur_start = block.start_at.with_timezone(&offset);
    let cur_end = block.end_at.with_timezone(&offset);

    if req.date_local.is_some() || req.start_hhmm.is_some() || req.end_hhmm.is_some() {
        let date = match req.date_local {
            Some(ref d) => NaiveDate::parse_from_str(d.trim(), "%Y-%m-%d")
                .map_err(|_| ApiError::BadRequest("date_local inválido (use YYYY-MM-DD)".into()))?,
            None => cur_start.date_naive(),
        };
        let start_min = match req.start_hhmm {
            Some(ref s) => parse_hhmm(s)
                .ok_or_else(|| ApiError::BadRequest("start_hhmm inválido".into()))?,
            None => parse_hhmm(&cur_start.format("%H:%M").to_string()).unwrap_or(0),
        };
        let end_min = match req.end_hhmm {
            Some(ref e) => parse_hhmm(e)
                .ok_or_else(|| ApiError::BadRequest("end_hhmm inválido".into()))?,
            None => parse_hhmm(&cur_end.format("%H:%M").to_string()).unwrap_or(0),
        };
        if end_min <= start_min {
            return Err(ApiError::BadRequest(
                "Horário final deve ser depois do horário inicial.".into(),
            ));
        }
        let start_time =
            NaiveTime::from_hms_opt((start_min / 60) as u32, (start_min % 60) as u32, 0)
                .ok_or_else(|| ApiError::BadRequest("horário inicial inválido".into()))?;
        let end_time =
            NaiveTime::from_hms_opt(((end_min % 1440) / 60) as u32, (end_min % 60) as u32, 0)
                .ok_or_else(|| ApiError::BadRequest("horário final inválido".into()))?;
        block.start_at = offset
            .from_local_datetime(&date.and_time(start_time))
            .single()
            .ok_or_else(|| ApiError::BadRequest("data/hora inicial inválida".into()))?
            .with_timezone(&Utc);
        block.end_at = offset
            .from_local_datetime(&date.and_time(end_time))
            .single()
            .ok_or_else(|| ApiError::BadRequest("data/hora final inválida".into()))?
            .with_timezone(&Utc);
    }

    state.service.db.update_time_block(&block).await?;
    let _ = state.google_sync.sync_block_updated_background(block.id).await;
    let (changeset_id, summary_pt, auto_rescheduled) =
        match state.service.maybe_auto_reschedule("manual", 14).await? {
            Some((cs, _, out)) => (Some(cs.id), out.summary_pt, true),
            None => (
                None,
                "Compromisso atualizado (reorganização automática desativada).".to_string(),
                false,
            ),
        };
    Ok(Json(json!({
        "block": block,
        "changeset_id": changeset_id,
        "summary_pt": summary_pt,
        "auto_rescheduled": auto_rescheduled
    })))
}

async fn delete_block_route(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    if state
        .service
        .db
        .is_block_from_read_only_google_calendar(id)
        .await?
    {
        return Err(ApiError::Forbidden(
            "Este evento pertence a um calendário somente leitura no Google Agenda.".into(),
        ));
    }
    let _ = state.google_sync.sync_block_deleted_background(id).await;
    let deleted = state.service.db.delete_time_block(id).await?;
    let (changeset_id, summary_pt, auto_rescheduled) =
        match state.service.maybe_auto_reschedule("manual", 14).await? {
            Some((cs, _, out)) => (Some(cs.id), out.summary_pt, true),
            None => (
                None,
                "Bloco removido (reorganização automática desativada).".to_string(),
                false,
            ),
        };
    state.google_sync.notify_background_push();
    Ok(Json(json!({
        "deleted": deleted,
        "changeset_id": changeset_id,
        "summary_pt": summary_pt,
        "auto_rescheduled": auto_rescheduled
    })))
}

async fn delete_task_route(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let deleted = state.service.db.delete_task(id).await?;
    let (changeset_id, summary_pt, auto_rescheduled) =
        match state.service.maybe_auto_reschedule("manual", 14).await? {
            Some((cs, _, out)) => (Some(cs.id), out.summary_pt, true),
            None => (
                None,
                "Tarefa removida (reorganização automática desativada).".to_string(),
                false,
            ),
        };
    Ok(Json(json!({
        "deleted": deleted,
        "changeset_id": changeset_id,
        "summary_pt": summary_pt,
        "auto_rescheduled": auto_rescheduled
    })))
}

async fn post_import_pdf(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<Value>, ApiError> {
    let mut pdf_bytes: Option<Vec<u8>> = None;
    let mut hint: Option<String> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::BadRequest(e.to_string()))?
    {
        let name = field.name().unwrap_or_default().to_string();
        if name == "hint" {
            hint = Some(
                field
                    .text()
                    .await
                    .map_err(|e| ApiError::BadRequest(e.to_string()))?,
            );
        } else if name == "file" || name == "pdf" {
            pdf_bytes = Some(
                field
                    .bytes()
                    .await
                    .map_err(|e| ApiError::BadRequest(e.to_string()))?
                    .to_vec(),
            );
        }
    }

    let bytes =
        pdf_bytes.ok_or_else(|| ApiError::BadRequest("campo multipart 'file' ausente".into()))?;
    let timetable = state
        .llm
        .extract_schedule_from_pdf(&bytes, hint.as_deref())
        .await?;
    let proposal = state.service.create_pdf_import_proposal(timetable).await?;
    Ok(Json(serde_json::to_value(proposal)?))
}

#[derive(Deserialize)]
struct ApproveBody {
    timetable: Option<ParsedTimetable>,
}

async fn post_approve_proposal(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    body: Option<Json<ApproveBody>>,
) -> Result<Json<Value>, ApiError> {
    let override_tt = body.and_then(|b| b.0.timetable);
    let msg = state
        .service
        .approve_proposal(id, "api", override_tt)
        .await?;
    Ok(Json(json!({ "approved": true, "message": msg })))
}

async fn post_reject_proposal(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let msg = state.service.reject_proposal(id).await?;
    Ok(Json(json!({ "rejected": true, "message": msg })))
}

async fn get_sse_events(
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = state.service.events_tx.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|msg| match msg {
        Ok(ev) => serde_json::to_string(&ev)
            .ok()
            .map(|data| Ok(Event::default().data(data))),
        Err(_) => None,
    });
    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(20))
            .text("keep-alive"),
    )
}

#[derive(Deserialize)]
struct RegisterPushBody {
    endpoint: String,
    #[serde(default)]
    device_name: String,
}

#[derive(Deserialize)]
struct UnregisterPushBody {
    endpoint: String,
}

#[derive(Deserialize, Default)]
struct TestPushBody {
    #[serde(default)]
    endpoint: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    body: Option<String>,
}

async fn get_settings(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let settings = state.service.app_settings().await?;
    Ok(Json(serde_json::to_value(settings)?))
}

async fn patch_settings(
    State(state): State<AppState>,
    Json(req): Json<routine_core::settings::UpdateAppSettingsRequest>,
) -> Result<Json<Value>, ApiError> {
    let settings = state.service.update_app_settings(req).await?;
    Ok(Json(serde_json::to_value(settings)?))
}

async fn get_push_subscriptions(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let subscriptions = state.service.db.list_push_subscriptions().await?;
    Ok(Json(json!({ "subscriptions": subscriptions })))
}

async fn post_register_push(
    State(state): State<AppState>,
    Json(body): Json<RegisterPushBody>,
) -> Result<Json<Value>, ApiError> {
    let endpoint = crate::messaging::unifiedpush::validate_endpoint_url(&body.endpoint)
        .map_err(|e| ApiError::BadRequest(e.to_string()))?;
    let sub = state
        .service
        .db
        .upsert_push_subscription(&endpoint, &body.device_name)
        .await?;
    Ok(Json(json!({
        "registered": true,
        "subscription": sub,
    })))
}

async fn delete_register_push(
    State(state): State<AppState>,
    Json(body): Json<UnregisterPushBody>,
) -> Result<Json<Value>, ApiError> {
    let removed = state
        .service
        .db
        .delete_push_subscription(&body.endpoint)
        .await?;
    Ok(Json(json!({ "removed": removed })))
}

async fn post_test_push(
    State(state): State<AppState>,
    body: Option<Json<TestPushBody>>,
) -> Result<Json<Value>, ApiError> {
    let req = body.map(|Json(b)| b).unwrap_or_default();
    let payload = crate::messaging::unifiedpush::UnifiedPushPayload {
        kind: "test".into(),
        title: req
            .title
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Linity — Push ativo".into()),
        body: req
            .body
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                "Notificações via UnifiedPush configuradas com sucesso!".into()
            }),
        block_id: None,
        priority: 4,
    };

    if let Some(ep) = req.endpoint.filter(|s| !s.trim().is_empty()) {
        let validated = crate::messaging::unifiedpush::validate_endpoint_url(&ep)
            .map_err(|e| ApiError::BadRequest(e.to_string()))?;
        match crate::messaging::unifiedpush::send_to_endpoint(
            &state.service.config,
            &validated,
            &payload,
        )
        .await
        {
            Ok(true) => {
                return Ok(Json(json!({
                    "sent": 1,
                    "removed_stale": 0,
                    "failed": 0,
                    "errors": [],
                })));
            }
            Ok(false) => {
                let _ = state.service.db.delete_push_subscription(&validated).await;
                return Ok(Json(json!({
                    "sent": 0,
                    "removed_stale": 1,
                    "failed": 0,
                    "errors": ["endpoint expirado (404/410) e removido"],
                })));
            }
            Err(e) => {
                return Ok(Json(json!({
                    "sent": 0,
                    "removed_stale": 0,
                    "failed": 1,
                    "errors": [e.to_string()],
                })));
            }
        }
    }

    let report = crate::messaging::unifiedpush::dispatch_to_all(
        &state.service.db,
        &state.service.config,
        &payload,
    )
    .await?;
    Ok(Json(serde_json::to_value(report)?))
}

async fn post_waha_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(event): Json<WahaWebhookEvent>,
) -> Result<Json<Value>, StatusCode> {
    // 1. Validate shared webhook secret if configured
    let expected_secret = state.service.config.waha_webhook_secret.as_str();
    if !expected_secret.is_empty() {
        let supplied = headers
            .get("x-webhook-secret")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        if supplied != expected_secret {
            warn!("rejected WAHA webhook with invalid secret");
            return Err(StatusCode::UNAUTHORIZED);
        }
    }

    if event.event != "message" || event.payload.from_me {
        return Ok(Json(json!({ "ignored": true })));
    }

    let sender = event.payload.from.trim().to_string();
    let allowed = &state.service.config.whatsapp_allowed_chat_ids;
    if !allowed.is_empty() && !allowed.iter().any(|id| id == &sender) {
        warn!("ignored WhatsApp message from unauthorized chatId: {sender}");
        return Ok(Json(json!({ "ignored": true, "reason": "unauthorized_sender" })));
    }

    info!("processing WhatsApp message from {sender}");

    // 2. Check if incoming message has a PDF timetable attached
    if event.payload.has_media
        && let Some(media) = &event.payload.media
        && media.mimetype.as_deref() == Some("application/pdf")
        && let Some(url) = &media.url
    {
        match state.messenger.download_media(url).await {
            Ok(bytes) => {
                let hint = if event.payload.body.trim().is_empty() {
                    None
                } else {
                    Some(event.payload.body.as_str())
                };
                match state.llm.extract_schedule_from_pdf(&bytes, hint).await {
                    Ok(timetable) => match state.service.create_pdf_import_proposal(timetable).await {
                        Ok(prop) => {
                            let _ = state.messenger.send_text(&sender, &prop.summary_pt).await;
                            return Ok(Json(json!({ "handled": "pdf_proposal", "proposal_id": prop.id })));
                        }
                        Err(e) => error!("failed creating PDF proposal: {e:?}"),
                    },
                    Err(e) => {
                        let _ = state
                            .messenger
                            .send_text(
                                &sender,
                                &format!("Não consegui ler esse PDF agora: {e}. Tente novamente ou envie pelo app desktop."),
                            )
                            .await;
                        return Ok(Json(json!({ "handled": "pdf_error" })));
                    }
                }
            }
            Err(e) => {
                error!("failed downloading PDF from WAHA: {e:?}");
                let _ = state
                    .messenger
                    .send_text(&sender, "Recebi seu PDF mas houve falha ao baixar o anexo do WAHA.")
                    .await;
                return Ok(Json(json!({ "handled": "media_download_error" })));
            }
        }
    }

    // 3. Regular text message -> PersonalAgent
    let text = event.payload.body.trim();
    if text.is_empty() {
        return Ok(Json(json!({ "ignored": true })));
    }

    match state.agent.handle_message("agent_whatsapp", text).await {
        Ok(resp) => {
            if let Err(e) = state.messenger.send_text(&sender, &resp.reply).await {
                error!("failed sending WhatsApp reply: {e:?}");
            }
            Ok(Json(json!({ "handled": true, "reply": resp.reply })))
        }
        Err(e) => {
            error!("agent error on WhatsApp message: {e:?}");
            let _ = state
                .messenger
                .send_text(
                    &sender,
                    &format!("Tive um problema ao processar seu pedido: {e}"),
                )
                .await;
            Ok(Json(json!({ "handled": false, "error": e.to_string() })))
        }
    }
}

enum ApiError {
    BadRequest(String),
    Forbidden(String),
    NotFound(String),
    Internal(anyhow::Error),
}

impl From<anyhow::Error> for ApiError {
    fn from(value: anyhow::Error) -> Self {
        Self::Internal(value)
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(value: serde_json::Error) -> Self {
        Self::Internal(value.into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self {
            ApiError::BadRequest(msg) => {
                (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response()
            }
            ApiError::Forbidden(msg) => {
                (StatusCode::FORBIDDEN, Json(json!({ "error": msg }))).into_response()
            }
            ApiError::NotFound(msg) => {
                (StatusCode::NOT_FOUND, Json(json!({ "error": msg }))).into_response()
            }
            ApiError::Internal(err) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": err.to_string() })),
            )
                .into_response(),
        }
    }
}
