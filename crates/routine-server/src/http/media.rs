use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch};
use axum::{Json, Router};
use routine_core::media::{
    CreateMediaItemRequest, MediaKind, MediaStatusFilter, UpdateMediaItemRequest,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::http::AppState;
use crate::media::MediaServiceError;

pub fn media_routes() -> Router<AppState> {
    Router::new()
        .route("/", get(get_media_list).post(post_media_item))
        .route("/{id}", patch(patch_media_item).delete(delete_media_item))
}

#[derive(Debug, Deserialize)]
struct ListMediaQuery {
    kind: Option<String>,
    status: Option<String>,
    q: Option<String>,
    limit: Option<usize>,
}

async fn get_media_list(
    State(state): State<AppState>,
    Query(query): Query<ListMediaQuery>,
) -> Result<Json<Value>, MediaApiError> {
    let kind = match query.kind.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => Some(MediaKind::from_str_opt(raw).ok_or_else(|| {
            MediaApiError::BadRequest(format!(
                "Valor de 'kind' inválido: '{raw}'. Use read, listen ou watch."
            ))
        })?),
        None => None,
    };

    let status_filter = match query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => MediaStatusFilter::from_str_opt(raw).ok_or_else(|| {
            MediaApiError::BadRequest(format!(
                "Valor de 'status' inválido: '{raw}'. Use active, queued, in_progress, done ou all."
            ))
        })?,
        None => MediaStatusFilter::All,
    };

    let limit = query.limit.map(|l| l.clamp(1, 500));
    let resp = state
        .service
        .list_media_items(kind, status_filter, query.q.as_deref(), limit)
        .await?;
    Ok(Json(serde_json::to_value(resp)?))
}

async fn post_media_item(
    State(state): State<AppState>,
    Json(req): Json<CreateMediaItemRequest>,
) -> Result<Json<Value>, MediaApiError> {
    let item = state.service.create_media_item(req).await?;
    Ok(Json(serde_json::to_value(item)?))
}

async fn patch_media_item(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateMediaItemRequest>,
) -> Result<Json<Value>, MediaApiError> {
    let item = state.service.update_media_item(id, req).await?;
    Ok(Json(serde_json::to_value(item)?))
}

async fn delete_media_item(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, MediaApiError> {
    let deleted = state.service.delete_media_item(id).await?;
    Ok(Json(json!({ "deleted": deleted })))
}

enum MediaApiError {
    BadRequest(String),
    NotFound(String),
    Internal(anyhow::Error),
}

impl From<MediaServiceError> for MediaApiError {
    fn from(value: MediaServiceError) -> Self {
        match value {
            MediaServiceError::Validation(msg) => Self::BadRequest(msg),
            MediaServiceError::NotFound(msg) => Self::NotFound(msg),
            MediaServiceError::Internal(err) => Self::Internal(err),
        }
    }
}

impl From<serde_json::Error> for MediaApiError {
    fn from(value: serde_json::Error) -> Self {
        Self::Internal(value.into())
    }
}

impl IntoResponse for MediaApiError {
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
