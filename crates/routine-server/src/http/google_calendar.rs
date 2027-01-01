use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::Router;
use routine_core::google_calendar::UpdateGoogleCalendarSettingsRequest;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{ApiError, AppState};

pub fn google_calendar_routes() -> Router<AppState> {
    Router::new()
        .route("/status", get(get_google_status))
        .route("/auth-url", post(post_google_auth_url))
        .route("/exchange-code", post(post_exchange_google_code))
        .route("/settings", patch(patch_google_settings))
        .route("/calendars/refresh", post(post_refresh_google_calendars))
        .route("/sync", post(post_sync_google_now))
        .route("/disconnect", post(post_disconnect_google))
}

async fn get_google_status(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let status = state.google_sync.status().await?;
    Ok(Json(serde_json::to_value(status)?))
}

async fn post_google_auth_url(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let (auth_url, redirect_uri) = state
        .google_sync
        .create_auth_url()
        .await
        .map_err(|e| ApiError::BadRequest(e.to_string()))?;
    Ok(Json(json!({
        "auth_url": auth_url,
        "redirect_uri": redirect_uri
    })))
}

#[derive(Debug, Deserialize)]
struct ExchangeCodeBody {
    code: String,
}

async fn post_exchange_google_code(
    State(state): State<AppState>,
    Json(body): Json<ExchangeCodeBody>,
) -> Result<Json<Value>, ApiError> {
    if body.code.trim().is_empty() {
        return Err(ApiError::BadRequest(
            "Código de autorização do Google ausente.".into(),
        ));
    }
    let status = state
        .google_sync
        .complete_native_auth_code(&body.code)
        .await
        .map_err(|e| ApiError::BadRequest(e.to_string()))?;
    Ok(Json(serde_json::to_value(status)?))
}

async fn patch_google_settings(
    State(state): State<AppState>,
    Json(req): Json<UpdateGoogleCalendarSettingsRequest>,
) -> Result<Json<Value>, ApiError> {
    let needs_pull = req.pull_calendar_ids.is_some()
        || req.pull_enabled == Some(true)
        || req.enabled == Some(true);
    let status = state
        .google_sync
        .update_settings(req)
        .await
        .map_err(|e| ApiError::BadRequest(e.to_string()))?;
    state.google_sync.notify_background_sync(needs_pull);
    Ok(Json(serde_json::to_value(status)?))
}

async fn post_refresh_google_calendars(
    State(state): State<AppState>,
) -> Result<Json<Value>, ApiError> {
    let status = state
        .google_sync
        .refresh_calendars()
        .await
        .map_err(|e| ApiError::BadRequest(e.to_string()))?;
    Ok(Json(serde_json::to_value(status)?))
}

async fn post_sync_google_now(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let (summary, status) = state.google_sync.sync_now().await?;
    Ok(Json(json!({
        "summary": summary,
        "status": status
    })))
}

#[derive(Debug, Default, Deserialize)]
struct DisconnectBody {
    #[serde(default)]
    delete_pushed_events: bool,
    #[serde(default)]
    remove_pulled_blocks: bool,
}

async fn post_disconnect_google(
    State(state): State<AppState>,
    body: Option<Json<DisconnectBody>>,
) -> Result<Json<Value>, ApiError> {
    let b = body.map(|j| j.0).unwrap_or_default();
    let status = state
        .google_sync
        .disconnect(b.delete_pushed_events, b.remove_pulled_blocks)
        .await?;
    Ok(Json(serde_json::to_value(status)?))
}

#[derive(Debug, Deserialize)]
pub struct GoogleCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
}

pub async fn get_google_oauth_callback(
    State(state): State<AppState>,
    Query(query): Query<GoogleCallbackQuery>,
) -> Response {
    if let Some(err) = query.error {
        let escaped = html_escape(&err);
        let deep = format!(
            "linity://oauth/google?status=error&reason={}",
            url_query_encode(&err)
        );
        return (
            StatusCode::BAD_REQUEST,
            Html(render_callback_html(
                false,
                "Conexão cancelada",
                &format!("O Google retornou: {escaped}. Você pode tentar novamente no app Linity."),
                &deep,
            )),
        )
            .into_response();
    }

    let (Some(code), Some(oauth_state)) = (query.code.as_deref(), query.state.as_deref()) else {
        return (
            StatusCode::BAD_REQUEST,
            Html(render_callback_html(
                false,
                "Parâmetros ausentes",
                "Faltam os parâmetros 'code' ou 'state' no retorno do Google OAuth.",
                "linity://oauth/google?status=error&reason=missing_params",
            )),
        )
            .into_response();
    };

    match state
        .google_sync
        .complete_oauth_callback(code, oauth_state)
        .await
    {
        Ok(status) => {
            let email = status
                .account_email
                .as_deref()
                .map(html_escape)
                .unwrap_or_else(|| "sua conta Google".to_string());
            (
                StatusCode::OK,
                Html(render_callback_html(
                    true,
                    "Google Agenda conectado!",
                    &format!(
                        "Conta <strong>{email}</strong> conectada ao Linity com sucesso. Volte para o app para escolher seus calendários e começar a sincronizar."
                    ),
                    "linity://oauth/google?status=ok",
                )),
            )
                .into_response()
        }
        Err(err) => {
            let msg = err.to_string();
            let deep = format!(
                "linity://oauth/google?status=error&reason={}",
                url_query_encode(&msg)
            );
            (
                StatusCode::BAD_REQUEST,
                Html(render_callback_html(
                    false,
                    "Não foi possível conectar",
                    &html_escape(&msg),
                    &deep,
                )),
            )
                .into_response()
        }
    }
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn url_query_encode(s: &str) -> String {
    crate::google_calendar::client::encode_path_segment(s)
}

fn render_callback_html(ok: bool, title: &str, body_html: &str, deep_link: &str) -> String {
    let accent = if ok { "#16A34A" } else { "#DC2626" };
    let icon = if ok { "✓" } else { "!" };
    let meta_refresh = if ok {
        format!(r#"<meta http-equiv="refresh" content="1;url={deep_link}">"#)
    } else {
        String::new()
    };
    format!(
        r#"<!DOCTYPE html>
<html lang="pt-BR">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  {meta_refresh}
  <title>Linity · Google Agenda</title>
  <style>
    body {{ font-family: system-ui, -apple-system, sans-serif; background: #0f172a; color: #f8fafc; display: flex; align-items: center; justify-content: center; min-height: 100vh; margin: 0; padding: 24px; }}
    .card {{ background: #1e293b; border-radius: 20px; padding: 32px; max-width: 420px; width: 100%; text-align: center; box-shadow: 0 20px 50px rgba(0,0,0,0.4); }}
    .badge {{ width: 56px; height: 56px; border-radius: 999px; background: {accent}; color: #fff; font-size: 28px; font-weight: 700; display: inline-flex; align-items: center; justify-content: center; margin-bottom: 16px; }}
    h1 {{ font-size: 22px; margin: 0 0 10px; }}
    p {{ color: #cbd5e1; line-height: 1.5; margin: 0 0 24px; font-size: 15px; }}
    a.btn {{ display: inline-block; background: #6366f1; color: #fff; text-decoration: none; font-weight: 600; padding: 12px 24px; border-radius: 999px; }}
    .hint {{ font-size: 12px; color: #94a3b8; margin-top: 16px; }}
  </style>
</head>
<body>
  <div class="card">
    <div class="badge">{icon}</div>
    <h1>{title}</h1>
    <p>{body_html}</p>
    <a class="btn" href="{deep_link}">Voltar para o Linity</a>
    <div class="hint">Se você abriu no computador, pode fechar esta aba e continuar no app.</div>
  </div>
</body>
</html>"#
    )
}
