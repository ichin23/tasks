use axum::extract::{DefaultBodyLimit, Multipart, Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use routine_core::workouts::*;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::db::WorkoutDbError;
use crate::http::AppState;

const WORKOUT_PDF_MAX_BYTES: usize = 64 * 1024 * 1024;

pub fn workout_routes() -> Router<AppState> {
    let import_route = Router::new()
        .route("/import-pdf", post(post_import_workout_pdf))
        .layer(DefaultBodyLimit::max(WORKOUT_PDF_MAX_BYTES));

    Router::new()
        .route("/dashboard", get(get_workout_dashboard))
        .merge(import_route)
        .route("/programs/{id}/activate", post(post_activate_program))
        .route("/programs/{id}/settings", patch(patch_program_settings))
        .route("/programs/{id}", delete(delete_program))
        .route(
            "/exercises/{canonical_key}/history",
            get(get_exercise_history),
        )
        .route("/sessions", post(post_start_session))
        .route(
            "/sessions/{id}",
            get(get_session).delete(delete_session),
        )
        .route("/sessions/{id}/sets", put(put_session_set))
        .route("/sessions/{id}/sets/{set_id}", delete(delete_session_set))
        .route(
            "/sessions/{id}/blocks/{block_id}",
            patch(patch_session_block),
        )
        .route("/sessions/{id}/finish", post(post_finish_session))
}

async fn get_workout_dashboard(State(state): State<AppState>) -> Result<Json<Value>, WorkoutApiError> {
    let dash = state.service.workout_dashboard().await?;
    Ok(Json(serde_json::to_value(dash)?))
}

async fn post_import_workout_pdf(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<Value>, WorkoutApiError> {
    let mut pdf_bytes: Option<Vec<u8>> = None;
    let mut filename = "ficha.pdf".to_string();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| WorkoutApiError::BadRequest(e.to_string()))?
    {
        let name = field.name().unwrap_or_default().to_string();
        if name == "file" || name == "pdf" {
            if let Some(fname) = field.file_name() {
                if !fname.trim().is_empty() {
                    filename = fname.trim().to_string();
                }
            }
            pdf_bytes = Some(
                field
                    .bytes()
                    .await
                    .map_err(|e| WorkoutApiError::BadRequest(e.to_string()))?
                    .to_vec(),
            );
        }
    }

    let bytes = pdf_bytes
        .ok_or_else(|| WorkoutApiError::BadRequest("campo multipart 'file' ausente".into()))?;
    let preview = state
        .service
        .import_workout_pdf(&bytes, &filename)
        .await
        .map_err(|e| WorkoutApiError::BadRequest(e.to_string()))?;
    Ok(Json(serde_json::to_value(preview)?))
}

async fn post_activate_program(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    body: Option<Json<ActivateProgramRequest>>,
) -> Result<Json<Value>, WorkoutApiError> {
    let req = body.map(|b| b.0).unwrap_or_default();
    let prog = state.service.activate_workout_program(id, req).await?;
    Ok(Json(serde_json::to_value(prog)?))
}

async fn patch_program_settings(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateProgramSettingsRequest>,
) -> Result<Json<Value>, WorkoutApiError> {
    let updated = state
        .service
        .update_workout_program_settings(id, req)
        .await?
        .ok_or_else(|| WorkoutApiError::NotFound("Programa de treino não encontrado.".into()))?;
    Ok(Json(serde_json::to_value(updated)?))
}

async fn delete_program(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, WorkoutApiError> {
    let deleted = state.service.delete_workout_program(id).await?;
    Ok(Json(json!({ "deleted": deleted })))
}

async fn get_exercise_history(
    State(state): State<AppState>,
    Path(canonical_key): Path<String>,
) -> Result<Json<Value>, WorkoutApiError> {
    let hist = state
        .service
        .exercise_history(&canonical_key)
        .await?
        .ok_or_else(|| WorkoutApiError::NotFound("Histórico não encontrado para este exercício.".into()))?;
    Ok(Json(serde_json::to_value(hist)?))
}

async fn post_start_session(
    State(state): State<AppState>,
    Json(req): Json<StartSessionRequest>,
) -> Result<Json<Value>, WorkoutApiError> {
    let detail = state.service.start_or_resume_workout_session(req).await?;
    Ok(Json(serde_json::to_value(detail)?))
}

async fn get_session(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, WorkoutApiError> {
    let detail = state
        .service
        .get_workout_session(id)
        .await?
        .ok_or_else(|| WorkoutApiError::NotFound("Sessão de treino não encontrada.".into()))?;
    Ok(Json(serde_json::to_value(detail)?))
}

async fn put_session_set(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpsertSetLogRequest>,
) -> Result<Json<Value>, WorkoutApiError> {
    let resp = state.service.upsert_workout_set(id, req).await?;
    Ok(Json(serde_json::to_value(resp)?))
}

async fn delete_session_set(
    State(state): State<AppState>,
    Path((id, set_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, WorkoutApiError> {
    let detail = state
        .service
        .delete_workout_set(id, set_id)
        .await?
        .ok_or_else(|| WorkoutApiError::NotFound("Série não encontrada.".into()))?;
    Ok(Json(serde_json::to_value(detail)?))
}

async fn patch_session_block(
    State(state): State<AppState>,
    Path((id, block_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<BlockActionRequest>,
) -> Result<Json<Value>, WorkoutApiError> {
    let detail = state
        .service
        .apply_workout_block_action(id, block_id, req)
        .await?;
    Ok(Json(serde_json::to_value(detail)?))
}

async fn post_finish_session(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    body: Option<Json<FinishSessionRequest>>,
) -> Result<Json<Value>, WorkoutApiError> {
    let req = body.map(|b| b.0).unwrap_or_default();
    let summary = state.service.finish_workout_session(id, req).await?;
    Ok(Json(serde_json::to_value(summary)?))
}

async fn delete_session(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, WorkoutApiError> {
    let deleted = state
        .service
        .delete_workout_session_and_reconcile(id)
        .await?;
    Ok(Json(json!({ "deleted": deleted })))
}

enum WorkoutApiError {
    BadRequest(String),
    NotFound(String),
    Unprocessable(String),
    Internal(anyhow::Error),
}

impl From<anyhow::Error> for WorkoutApiError {
    fn from(err: anyhow::Error) -> Self {
        if let Some(werr) = err.downcast_ref::<WorkoutDbError>() {
            return match werr {
                WorkoutDbError::BlockRequiresAtLeastOneSet => {
                    Self::Unprocessable(werr.to_string())
                }
                WorkoutDbError::NotFound(msg) => Self::NotFound(msg.clone()),
                WorkoutDbError::InvalidInput(msg) => Self::BadRequest(msg.clone()),
            };
        }
        Self::Internal(err)
    }
}

impl From<serde_json::Error> for WorkoutApiError {
    fn from(value: serde_json::Error) -> Self {
        Self::Internal(value.into())
    }
}

impl IntoResponse for WorkoutApiError {
    fn into_response(self) -> Response {
        match self {
            Self::BadRequest(msg) => {
                (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response()
            }
            Self::NotFound(msg) => {
                (StatusCode::NOT_FOUND, Json(json!({ "error": msg }))).into_response()
            }
            Self::Unprocessable(msg) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({ "error": msg })),
            )
                .into_response(),
            Self::Internal(err) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": err.to_string() })),
            )
                .into_response(),
        }
    }
}
