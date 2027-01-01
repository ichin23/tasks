use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use routine_core::hydration::{LogWaterRequest, UpdateHydrationSettingsRequest};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::http::AppState;
use crate::hydration::HydrationServiceError;

pub fn hydration_routes() -> Router<AppState> {
    Router::new()
        .route("/", get(get_hydration_status))
        .route("/logs", post(post_water_log))
        .route("/logs/{id}", delete(delete_water_log))
        .route("/settings", patch(patch_hydration_settings))
}

async fn get_hydration_status(
    State(state): State<AppState>,
) -> Result<Json<Value>, HydrationApiError> {
    let status = state.service.hydration_status().await?;
    Ok(Json(serde_json::to_value(status)?))
}

async fn post_water_log(
    State(state): State<AppState>,
    Json(req): Json<LogWaterRequest>,
) -> Result<Json<Value>, HydrationApiError> {
    let status = state.service.log_water(req).await?;
    Ok(Json(serde_json::to_value(status)?))
}

async fn delete_water_log(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, HydrationApiError> {
    let status = state.service.delete_water_log(id).await?;
    Ok(Json(serde_json::to_value(status)?))
}

async fn patch_hydration_settings(
    State(state): State<AppState>,
    Json(req): Json<UpdateHydrationSettingsRequest>,
) -> Result<Json<Value>, HydrationApiError> {
    let status = state.service.update_hydration_settings(req).await?;
    Ok(Json(serde_json::to_value(status)?))
}

enum HydrationApiError {
    BadRequest(String),
    NotFound(String),
    Internal(anyhow::Error),
}

impl From<HydrationServiceError> for HydrationApiError {
    fn from(value: HydrationServiceError) -> Self {
        match value {
            HydrationServiceError::Validation(msg) => Self::BadRequest(msg),
            HydrationServiceError::NotFound(msg) => Self::NotFound(msg),
            HydrationServiceError::Internal(err) => Self::Internal(err),
        }
    }
}

impl From<serde_json::Error> for HydrationApiError {
    fn from(value: serde_json::Error) -> Self {
        Self::Internal(value.into())
    }
}

impl IntoResponse for HydrationApiError {
    fn into_response(self) -> Response {
        match self {
            Self::BadRequest(msg) => {
                (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response()
            }
            Self::NotFound(msg) => {
                (StatusCode::NOT_FOUND, Json(json!({ "error": msg }))).into_response()
            }
            Self::Internal(err) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": err.to_string() })),
            )
                .into_response(),
        }
    }
}
