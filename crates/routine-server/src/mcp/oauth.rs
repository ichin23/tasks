use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{Form, Query, Request, State};
use axum::http::header::{
    AUTHORIZATION, CACHE_CONTROL, CONTENT_SECURITY_POLICY, COOKIE, LOCATION, PRAGMA, SET_COOKIE,
    WWW_AUTHENTICATE,
};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{Html, IntoResponse, Response};
use axum::Json;
use base64::Engine;
use base64::engine::general_purpose::{STANDARD as BASE64_STANDARD, URL_SAFE_NO_PAD};
use chrono::{Duration as ChronoDuration, Utc};
use rand::RngCore;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tracing::{error, warn};
use url::Url;
use uuid::Uuid;

use crate::config::AppConfig;
use crate::db::{InsertClientError, OAuthAuthCode, OAuthClient, OAuthToken};
use crate::http::AppState;

pub const MAX_DYNAMIC_CLIENTS: i64 = 200;
pub const AUTH_CODE_TTL_SECONDS: i64 = 300;
pub const ACCESS_TOKEN_TTL_SECONDS: i64 = 3600;
pub const REFRESH_TOKEN_TTL_SECONDS: i64 = 2_592_000;
const OAUTH_MAX_FAILED_ATTEMPTS: usize = 5;
const OAUTH_LOCKOUT_WINDOW: Duration = Duration::from_secs(60);

/// Sliding-window failed password limiter for single-user `/oauth/authorize` consent submits.
#[derive(Clone, Default)]
pub struct OAuthPasswordLimiter {
    failures: Arc<Mutex<VecDeque<Instant>>>,
}

impl OAuthPasswordLimiter {
    pub fn is_locked(&self) -> bool {
        let mut guard = self.failures.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        while guard
            .front()
            .is_some_and(|t| now.duration_since(*t) >= OAUTH_LOCKOUT_WINDOW)
        {
            guard.pop_front();
        }
        guard.len() >= OAUTH_MAX_FAILED_ATTEMPTS
    }

    pub fn record_failure(&self) {
        let mut guard = self.failures.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        while guard
            .front()
            .is_some_and(|t| now.duration_since(*t) >= OAUTH_LOCKOUT_WINDOW)
        {
            guard.pop_front();
        }
        guard.push_back(now);
    }

    pub fn reset(&self) {
        let mut guard = self.failures.lock().unwrap_or_else(|e| e.into_inner());
        guard.clear();
    }
}

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn generate_random_b64url(num_bytes: usize) -> String {
    let mut buf = vec![0u8; num_bytes];
    rand::rng().fill_bytes(&mut buf);
    URL_SAFE_NO_PAD.encode(buf)
}

pub fn generate_client_id() -> String {
    let mut buf = [0u8; 16];
    rand::rng().fill_bytes(&mut buf);
    format!("mcp_{}", hex::encode(buf))
}

pub fn ct_eq(a: &str, b: &str) -> bool {
    a.as_bytes().ct_eq(b.as_bytes()).into()
}

pub fn verify_pkce_s256(verifier: &str, challenge: &str) -> bool {
    if !(43..=128).contains(&verifier.len()) {
        return false;
    }
    let digest = Sha256::digest(verifier.as_bytes());
    let computed = URL_SAFE_NO_PAD.encode(digest);
    ct_eq(&computed, challenge)
}

fn parse_validated_host_authority(raw: &str) -> Option<(String, bool)> {
    let candidate = raw.trim().trim_end_matches('/');
    if candidate.is_empty()
        || candidate.contains('"')
        || candidate.contains('/')
        || candidate.chars().any(char::is_whitespace)
    {
        return None;
    }
    let parsed = Url::parse(&format!("https://{candidate}")).ok()?;
    if !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.path() != "/"
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return None;
    }
    let host = parsed.host_str()?;
    let is_loopback = matches!(host, "localhost" | "127.0.0.1" | "[::1]" | "::1");
    let authority = match parsed.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    };
    Some((authority, is_loopback))
}

pub fn resolve_public_base_url(config: &AppConfig, headers: &HeaderMap) -> String {
    if let Some(configured) = &config.mcp_public_base_url {
        let trimmed = configured.trim().trim_end_matches('/');
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }

    let raw_host = headers
        .get("x-forwarded-host")
        .or_else(|| headers.get("host"))
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .unwrap_or("localhost:8080");

    let (authority, is_loopback) =
        parse_validated_host_authority(raw_host).unwrap_or_else(|| ("localhost:8080".into(), true));

    let proto = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| matches!(s.as_str(), "http" | "https"))
        .unwrap_or_else(|| {
            if is_loopback {
                "http".into()
            } else {
                "https".into()
            }
        });

    format!("{proto}://{authority}")
}

pub fn normalize_resource(raw: &str) -> String {
    raw.trim().trim_end_matches('/').to_string()
}

pub fn is_valid_resource_for_base(resource: &str, base: &str) -> bool {
    let norm_res = normalize_resource(resource);
    let norm_base = normalize_resource(base);
    norm_res == norm_base || norm_res == format!("{norm_base}/mcp")
}

pub fn validate_redirect_uri(uri: &str) -> Result<Url, &'static str> {
    let parsed = Url::parse(uri).map_err(|_| "invalid_redirect_uri")?;
    if parsed.fragment().is_some() {
        return Err("redirect_uri must not contain a fragment");
    }
    match parsed.scheme() {
        "https" => {
            if parsed.host_str().is_none() {
                return Err("https redirect_uri must include host");
            }
            Ok(parsed)
        }
        "http" => {
            let is_loopback = matches!(
                parsed.host_str(),
                Some("localhost") | Some("127.0.0.1") | Some("[::1]") | Some("::1")
            );
            if is_loopback {
                Ok(parsed)
            } else {
                Err("http redirect_uri is only allowed for loopback hosts")
            }
        }
        _ => Err("redirect_uri scheme must be https or loopback http"),
    }
}

pub fn extract_origin(url: &Url) -> String {
    let scheme = url.scheme();
    let host = url.host_str().unwrap_or_default();
    match url.port() {
        Some(port) => format!("{scheme}://{host}:{port}"),
        None => format!("{scheme}://{host}"),
    }
}

pub fn html_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn normalize_scope(_requested: Option<&str>, supports_refresh: bool) -> String {
    if supports_refresh {
        "mcp:tools offline_access".to_string()
    } else {
        "mcp:tools".to_string()
    }
}

/// RFC 9728 Protected Resource Metadata (`/.well-known/oauth-protected-resource` and `/mcp`).
pub async fn get_protected_resource_metadata(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Json<Value> {
    let base = resolve_public_base_url(&state.service.config, &headers);
    Json(json!({
        "resource": format!("{base}/mcp"),
        "authorization_servers": [base],
        "bearer_methods_supported": ["header"],
        "scopes_supported": ["mcp:tools", "offline_access"]
    }))
}

/// RFC 8414 Authorization Server Metadata (`/.well-known/oauth-authorization-server` and
/// `/.well-known/openid-configuration`).
pub async fn get_authorization_server_metadata(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Json<Value> {
    let base = resolve_public_base_url(&state.service.config, &headers);
    Json(json!({
        "issuer": base,
        "authorization_endpoint": format!("{base}/oauth/authorize"),
        "token_endpoint": format!("{base}/oauth/token"),
        "registration_endpoint": format!("{base}/oauth/register"),
        "revocation_endpoint": format!("{base}/oauth/revoke"),
        "response_types_supported": ["code"],
        "response_modes_supported": ["query"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "token_endpoint_auth_methods_supported": ["none", "client_secret_post", "client_secret_basic"],
        "code_challenge_methods_supported": ["S256"],
        "scopes_supported": ["mcp:tools", "offline_access"],
        "authorization_response_iss_parameter_supported": true
    }))
}

fn oauth_json_error(status: StatusCode, error: &str, description: &str) -> Response {
    (
        status,
        Json(json!({
            "error": error,
            "error_description": description
        })),
    )
        .into_response()
}

pub async fn resolve_oauth_client(
    state: &AppState,
    client_id: &str,
) -> Result<Option<OAuthClient>, StatusCode> {
    let cfg = &state.service.config;
    if let Some(static_id) = &cfg.mcp_oauth_static_client_id
        && !cfg.mcp_oauth_static_redirect_uris.is_empty()
        && ct_eq(client_id, static_id)
    {
        let (secret_hash, auth_method) = match &cfg.mcp_oauth_static_client_secret {
            Some(sec) if !sec.is_empty() => (Some(sha256_hex(sec)), "client_secret_basic".into()),
            _ => (None, "none".into()),
        };
        return Ok(Some(OAuthClient {
            client_id: static_id.clone(),
            client_secret_hash: secret_hash,
            client_name: "Static MCP Client".into(),
            redirect_uris: cfg.mcp_oauth_static_redirect_uris.clone(),
            grant_types: vec!["authorization_code".into(), "refresh_token".into()],
            token_endpoint_auth_method: auth_method,
            created_at: Utc::now(),
        }));
    }

    state
        .service
        .db
        .get_oauth_client(client_id)
        .await
        .map_err(|e| {
            error!("failed looking up OAuth client: {e:?}");
            StatusCode::INTERNAL_SERVER_ERROR
        })
}

#[derive(Debug, Deserialize)]
pub struct RegisterClientRequest {
    #[serde(default)]
    pub redirect_uris: Vec<String>,
    pub client_name: Option<String>,
    pub grant_types: Option<Vec<String>>,
    pub response_types: Option<Vec<String>>,
    pub token_endpoint_auth_method: Option<String>,
}

/// RFC 7591 Dynamic Client Registration (`POST /oauth/register`).
pub async fn post_register(
    State(state): State<AppState>,
    Json(req): Json<RegisterClientRequest>,
) -> Response {
    if req.redirect_uris.is_empty() {
        return oauth_json_error(
            StatusCode::BAD_REQUEST,
            "invalid_redirect_uri",
            "redirect_uris must be a non-empty array",
        );
    }
    for uri in &req.redirect_uris {
        if let Err(msg) = validate_redirect_uri(uri) {
            return oauth_json_error(StatusCode::BAD_REQUEST, "invalid_redirect_uri", msg);
        }
    }

    let grant_types = req
        .grant_types
        .unwrap_or_else(|| vec!["authorization_code".into(), "refresh_token".into()]);
    if grant_types.is_empty()
        || !grant_types.iter().any(|g| g == "authorization_code")
        || !grant_types
            .iter()
            .all(|g| matches!(g.as_str(), "authorization_code" | "refresh_token"))
    {
        return oauth_json_error(
            StatusCode::BAD_REQUEST,
            "invalid_client_metadata",
            "unsupported grant_types; supported: authorization_code, refresh_token",
        );
    }

    let response_types = req.response_types.unwrap_or_else(|| vec!["code".into()]);
    if response_types.is_empty() || !response_types.iter().all(|r| r == "code") {
        return oauth_json_error(
            StatusCode::BAD_REQUEST,
            "invalid_client_metadata",
            "unsupported response_types; only 'code' is supported",
        );
    }

    let auth_method = req
        .token_endpoint_auth_method
        .unwrap_or_else(|| "none".into());
    if !matches!(
        auth_method.as_str(),
        "none" | "client_secret_post" | "client_secret_basic"
    ) {
        return oauth_json_error(
            StatusCode::BAD_REQUEST,
            "invalid_client_metadata",
            "unsupported token_endpoint_auth_method",
        );
    }

    let client_name = req
        .client_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "MCP Client".into());

    let client_id = generate_client_id();
    let (plain_secret, secret_hash) = if auth_method == "none" {
        (None, None)
    } else {
        let sec = generate_random_b64url(32);
        let hash = sha256_hex(&sec);
        (Some(sec), Some(hash))
    };

    let now = Utc::now();
    let client = OAuthClient {
        client_id: client_id.clone(),
        client_secret_hash: secret_hash,
        client_name: client_name.clone(),
        redirect_uris: req.redirect_uris.clone(),
        grant_types: grant_types.clone(),
        token_endpoint_auth_method: auth_method.clone(),
        created_at: now,
    };

    match state
        .service
        .db
        .insert_oauth_client(&client, MAX_DYNAMIC_CLIENTS)
        .await
    {
        Ok(()) => {}
        Err(InsertClientError::CapacityExceeded) => {
            return oauth_json_error(
                StatusCode::TOO_MANY_REQUESTS,
                "temporarily_unavailable",
                "maximum active dynamic OAuth clients reached",
            );
        }
        Err(InsertClientError::Db(e)) => {
            error!("failed storing dynamic OAuth client: {e:?}");
            return oauth_json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "server_error",
                "failed registering client",
            );
        }
    }

    let mut body = json!({
        "client_id": client_id,
        "client_id_issued_at": now.timestamp(),
        "client_name": client_name,
        "redirect_uris": req.redirect_uris,
        "grant_types": grant_types,
        "response_types": response_types,
        "token_endpoint_auth_method": auth_method
    });
    if let Some(sec) = plain_secret {
        body["client_secret"] = json!(sec);
        body["client_secret_expires_at"] = json!(0);
    }

    (StatusCode::CREATED, Json(body)).into_response()
}

#[derive(Debug, Deserialize)]
pub struct AuthorizeParams {
    #[serde(default)]
    pub response_type: String,
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub redirect_uri: String,
    pub scope: Option<String>,
    pub state: Option<String>,
    pub code_challenge: Option<String>,
    pub code_challenge_method: Option<String>,
    pub resource: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AuthorizeSubmitForm {
    #[serde(default)]
    pub csrf_token: String,
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub redirect_uri: String,
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub code_challenge: String,
    #[serde(default)]
    pub code_challenge_method: String,
    #[serde(default)]
    pub resource: String,
    #[serde(default)]
    pub decision: String,
    #[serde(default)]
    pub password: String,
}

fn redirect_with_params(
    mut redirect_url: Url,
    pairs: &[(&str, &str)],
    clear_csrf_cookie: bool,
    secure_cookie: bool,
) -> Response {
    {
        let mut qp = redirect_url.query_pairs_mut();
        for (k, v) in pairs {
            qp.append_pair(k, v);
        }
    }
    let mut resp = StatusCode::FOUND.into_response();
    if let Ok(val) = HeaderValue::from_str(redirect_url.as_str()) {
        resp.headers_mut().insert(LOCATION, val);
    }
    resp.headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if clear_csrf_cookie {
        let secure = if secure_cookie { "; Secure" } else { "" };
        let clear = format!(
            "mcp_oauth_csrf=; HttpOnly; SameSite=Lax; Path=/oauth/authorize; Max-Age=0{secure}"
        );
        if let Ok(val) = HeaderValue::from_str(&clear) {
            resp.headers_mut().insert(SET_COOKIE, val);
        }
    }
    resp
}

fn redirect_error(
    redirect_url: Url,
    error_code: &str,
    description: &str,
    state: Option<&str>,
    issuer: &str,
    clear_csrf_cookie: bool,
    secure_cookie: bool,
) -> Response {
    let mut pairs = vec![
        ("error", error_code),
        ("error_description", description),
        ("iss", issuer),
    ];
    if let Some(st) = state.filter(|s| !s.is_empty()) {
        pairs.push(("state", st));
    }
    redirect_with_params(redirect_url, &pairs, clear_csrf_cookie, secure_cookie)
}

fn html_error_page(status: StatusCode, title: &str, message: &str) -> Response {
    let body = format!(
        r#"<!DOCTYPE html>
<html lang="pt-BR">
<head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{}</title>
<style>body{{font-family:system-ui,-apple-system,sans-serif;background:#111;color:#f3f4f6;display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0;padding:16px}}.card{{background:#1c1d22;border:1px solid #2e3038;border-radius:14px;padding:24px;max-width:440px;width:100%}}h1{{font-size:1.2rem;margin:0 0 12px}}p{{color:#cbd5e1;line-height:1.5;margin:0}}</style>
</head>
<body><main class="card"><h1>{}</h1><p>{}</p></main></body>
</html>"#,
        html_escape(title),
        html_escape(title),
        html_escape(message),
    );
    let mut resp = (status, Html(body)).into_response();
    resp.headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp.headers_mut()
        .insert("x-frame-options", HeaderValue::from_static("DENY"));
    resp.headers_mut().insert(
        CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'"),
    );
    resp
}

struct ConsentRenderInput<'a> {
    status: StatusCode,
    client_name: &'a str,
    client_id: &'a str,
    redirect_uri: &'a str,
    redirect_url: &'a Url,
    scope: &'a str,
    state: &'a str,
    code_challenge: &'a str,
    code_challenge_method: &'a str,
    resource: &'a str,
    error_message: Option<&'a str>,
    secure_cookie: bool,
}

fn render_consent_page(input: ConsentRenderInput<'_>) -> Response {
    let csrf = generate_random_b64url(32);
    let redirect_origin = extract_origin(input.redirect_url);
    let redirect_host = input.redirect_url.host_str().unwrap_or(input.redirect_uri);
    let error_html = match input.error_message {
        Some(msg) => format!(r#"<div class="err">{}</div>"#, html_escape(msg)),
        None => String::new(),
    };

    let body = format!(
        r#"<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Autorizar acesso MCP — Routine Server</title>
<style>
body{{font-family:system-ui,-apple-system,sans-serif;background:#0f1115;color:#f3f4f6;display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0;padding:16px}}
.card{{background:#181b22;border:1px solid #2b303b;border-radius:16px;padding:28px;max-width:440px;width:100%;box-sizing:border-box}}
h1{{font-size:1.25rem;margin:0 0 8px}}
.sub{{color:#9ca3af;font-size:.92rem;margin:0 0 20px;line-height:1.45}}
.meta{{background:#111318;border:1px solid #252a34;border-radius:10px;padding:12px 14px;margin-bottom:18px;font-size:.88rem}}
.meta div{{margin:4px 0}}
.label{{color:#9ca3af}}
label{{display:block;font-size:.9rem;margin-bottom:6px;color:#e5e7eb}}
input[type=password]{{width:100%;box-sizing:border-box;padding:10px 12px;border-radius:10px;border:1px solid #374151;background:#0f1115;color:#f9fafb;font-size:1rem;margin-bottom:16px}}
.actions{{display:flex;flex-direction:row-reverse;gap:10px}}
button{{flex:1;padding:11px 14px;border-radius:10px;border:0;font-size:.95rem;font-weight:600;cursor:pointer}}
.approve{{background:#3b82f6;color:#fff}}
.deny{{background:#2b303b;color:#e5e7eb}}
.err{{background:#451a1a;border:1px solid #991b1b;color:#fecaca;border-radius:10px;padding:10px 12px;margin-bottom:14px;font-size:.9rem}}
</style>
</head>
<body>
<main class="card">
<h1>Autorizar conector MCP</h1>
<p class="sub"><strong>{}</strong> está solicitando acesso às ferramentas MCP do seu Routine Server.</p>
<div class="meta">
  <div><span class="label">Destino:</span> {}</div>
  <div><span class="label">Escopos:</span> {}</div>
</div>
{}
<form method="POST" action="/oauth/authorize">
  <input type="hidden" name="csrf_token" value="{}">
  <input type="hidden" name="client_id" value="{}">
  <input type="hidden" name="redirect_uri" value="{}">
  <input type="hidden" name="scope" value="{}">
  <input type="hidden" name="state" value="{}">
  <input type="hidden" name="code_challenge" value="{}">
  <input type="hidden" name="code_challenge_method" value="{}">
  <input type="hidden" name="resource" value="{}">
  <label for="password">Senha de autorização (MCP_OAUTH_PASSWORD)</label>
  <input id="password" name="password" type="password" autocomplete="current-password" autofocus>
  <div class="actions">
    <button class="approve" type="submit" name="decision" value="approve">Autorizar</button>
    <button class="deny" type="submit" name="decision" value="deny">Negar</button>
  </div>
</form>
</main>
</body>
</html>"#,
        html_escape(input.client_name),
        html_escape(redirect_host),
        html_escape(input.scope),
        error_html,
        html_escape(&csrf),
        html_escape(input.client_id),
        html_escape(input.redirect_uri),
        html_escape(input.scope),
        html_escape(input.state),
        html_escape(input.code_challenge),
        html_escape(input.code_challenge_method),
        html_escape(input.resource),
    );

    let mut resp = (input.status, Html(body)).into_response();
    resp.headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp.headers_mut()
        .insert("x-frame-options", HeaderValue::from_static("DENY"));
    let csp = format!(
        "default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'; form-action 'self' {redirect_origin} https:"
    );
    if let Ok(val) = HeaderValue::from_str(&csp) {
        resp.headers_mut().insert(CONTENT_SECURITY_POLICY, val);
    }
    let secure = if input.secure_cookie { "; Secure" } else { "" };
    let cookie = format!(
        "mcp_oauth_csrf={csrf}; HttpOnly; SameSite=Lax; Path=/oauth/authorize; Max-Age=600{secure}"
    );
    if let Ok(val) = HeaderValue::from_str(&cookie) {
        resp.headers_mut().insert(SET_COOKIE, val);
    }
    resp
}

fn extract_cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    for val in headers.get_all(COOKIE) {
        let Ok(raw) = val.to_str() else { continue };
        for part in raw.split(';') {
            let trimmed = part.trim();
            if let Some((k, v)) = trimmed.split_once('=')
                && k.trim() == name
            {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

fn validate_pkce_and_resource(
    client: &OAuthClient,
    code_challenge: Option<&str>,
    code_challenge_method: Option<&str>,
    resource: Option<&str>,
    base: &str,
) -> Result<(), (&'static str, &'static str)> {
    let challenge = code_challenge.map(str::trim).filter(|s| !s.is_empty());
    let method = code_challenge_method
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if client.token_endpoint_auth_method == "none" && challenge.is_none() {
        return Err(("invalid_request", "PKCE code_challenge is required for public clients"));
    }
    if challenge.is_some() && method != Some("S256") {
        return Err(("invalid_request", "only PKCE code_challenge_method=S256 is supported"));
    }
    if let Some(res) = resource.map(str::trim).filter(|s| !s.is_empty())
        && !is_valid_resource_for_base(res, base)
    {
        return Err(("invalid_target", "resource parameter does not match this MCP server"));
    }
    Ok(())
}

/// OAuth 2.1 Authorization Endpoint (`GET /oauth/authorize`).
pub async fn get_authorize(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<AuthorizeParams>,
) -> Response {
    let base = resolve_public_base_url(&state.service.config, &headers);
    let secure_cookie = base.starts_with("https://");

    let client = match resolve_oauth_client(&state, &params.client_id).await {
        Ok(Some(c)) => c,
        Ok(None) => {
            return html_error_page(
                StatusCode::BAD_REQUEST,
                "Cliente OAuth inválido",
                "O client_id informado não está registrado neste servidor.",
            );
        }
        Err(status) => {
            return html_error_page(status, "Erro interno", "Falha ao consultar cliente OAuth.");
        }
    };

    if params.redirect_uri.is_empty() || !client.redirect_uris.iter().any(|u| u == &params.redirect_uri) {
        return html_error_page(
            StatusCode::BAD_REQUEST,
            "redirect_uri inválido",
            "A URL de redirecionamento informada não corresponde às URLs registradas para este cliente.",
        );
    }

    let Ok(redirect_url) = validate_redirect_uri(&params.redirect_uri) else {
        return html_error_page(
            StatusCode::BAD_REQUEST,
            "redirect_uri inválido",
            "A URL de redirecionamento registrada não é válida.",
        );
    };

    if params.response_type != "code" {
        return redirect_error(
            redirect_url,
            "unsupported_response_type",
            "only response_type=code is supported",
            params.state.as_deref(),
            &base,
            false,
            secure_cookie,
        );
    }

    if let Err((code, desc)) = validate_pkce_and_resource(
        &client,
        params.code_challenge.as_deref(),
        params.code_challenge_method.as_deref(),
        params.resource.as_deref(),
        &base,
    ) {
        return redirect_error(
            redirect_url,
            code,
            desc,
            params.state.as_deref(),
            &base,
            false,
            secure_cookie,
        );
    }

    let supports_refresh = client.grant_types.iter().any(|g| g == "refresh_token");
    let granted_scope = normalize_scope(params.scope.as_deref(), supports_refresh);
    let normalized_resource = params
        .resource
        .as_deref()
        .map(normalize_resource)
        .filter(|s| !s.is_empty())
        .unwrap_or_default();

    render_consent_page(ConsentRenderInput {
        status: StatusCode::OK,
        client_name: &client.client_name,
        client_id: &client.client_id,
        redirect_uri: &params.redirect_uri,
        redirect_url: &redirect_url,
        scope: &granted_scope,
        state: params.state.as_deref().unwrap_or_default(),
        code_challenge: params.code_challenge.as_deref().unwrap_or_default(),
        code_challenge_method: params.code_challenge_method.as_deref().unwrap_or_default(),
        resource: &normalized_resource,
        error_message: None,
        secure_cookie,
    })
}

/// OAuth 2.1 Authorization Consent Submission (`POST /oauth/authorize`).
pub async fn post_authorize(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<AuthorizeSubmitForm>,
) -> Response {
    let base = resolve_public_base_url(&state.service.config, &headers);
    let secure_cookie = base.starts_with("https://");

    let client = match resolve_oauth_client(&state, &form.client_id).await {
        Ok(Some(c)) => c,
        Ok(None) => {
            return html_error_page(
                StatusCode::BAD_REQUEST,
                "Cliente OAuth inválido",
                "O client_id informado não está registrado neste servidor.",
            );
        }
        Err(status) => {
            return html_error_page(status, "Erro interno", "Falha ao consultar cliente OAuth.");
        }
    };

    if form.redirect_uri.is_empty() || !client.redirect_uris.iter().any(|u| u == &form.redirect_uri) {
        return html_error_page(
            StatusCode::BAD_REQUEST,
            "redirect_uri inválido",
            "A URL de redirecionamento informada não corresponde às URLs registradas para este cliente.",
        );
    }

    let Ok(redirect_url) = validate_redirect_uri(&form.redirect_uri) else {
        return html_error_page(
            StatusCode::BAD_REQUEST,
            "redirect_uri inválido",
            "A URL de redirecionamento registrada não é válida.",
        );
    };

    let Some(cookie_csrf) = extract_cookie_value(&headers, "mcp_oauth_csrf") else {
        return html_error_page(
            StatusCode::FORBIDDEN,
            "Sessão expirada",
            "Token CSRF ausente. Reabra a autorização a partir do conector.",
        );
    };
    if form.csrf_token.is_empty() || !ct_eq(&cookie_csrf, &form.csrf_token) {
        return html_error_page(
            StatusCode::FORBIDDEN,
            "Requisição inválida",
            "Falha na validação CSRF. Reabra a autorização a partir do conector.",
        );
    }

    let state_opt = (!form.state.is_empty()).then_some(form.state.as_str());

    match form.decision.as_str() {
        "deny" => {
            return redirect_error(
                redirect_url,
                "access_denied",
                "user denied authorization request",
                state_opt,
                &base,
                true,
                secure_cookie,
            );
        }
        "approve" => {}
        _ => {
            return html_error_page(
                StatusCode::BAD_REQUEST,
                "Ação inválida",
                "Decisão de autorização inválida.",
            );
        }
    }

    if let Err((code, desc)) = validate_pkce_and_resource(
        &client,
        Some(form.code_challenge.as_str()),
        Some(form.code_challenge_method.as_str()),
        Some(form.resource.as_str()),
        &base,
    ) {
        return redirect_error(
            redirect_url,
            code,
            desc,
            state_opt,
            &base,
            true,
            secure_cookie,
        );
    }

    if state.service.config.mcp_oauth_password.trim().is_empty() {
        return html_error_page(
            StatusCode::SERVICE_UNAVAILABLE,
            "OAuth não configurado",
            "Defina MCP_OAUTH_PASSWORD no servidor antes de autorizar conectores.",
        );
    }

    if state.service.oauth_limiter.is_locked() {
        warn!("rate-limited /oauth/authorize after repeated failed password attempts");
        return html_error_page(
            StatusCode::TOO_MANY_REQUESTS,
            "Muitas tentativas",
            "Muitas tentativas de senha incorreta. Aguarde 1 minuto e tente novamente.",
        );
    }

    let supports_refresh = client.grant_types.iter().any(|g| g == "refresh_token");
    let granted_scope = normalize_scope(Some(&form.scope), supports_refresh);
    let normalized_resource = normalize_resource(&form.resource);

    if !ct_eq(&form.password, &state.service.config.mcp_oauth_password) {
        warn!("rejected /oauth/authorize submission with invalid owner password");
        state.service.oauth_limiter.record_failure();
        return render_consent_page(ConsentRenderInput {
            status: StatusCode::UNAUTHORIZED,
            client_name: &client.client_name,
            client_id: &client.client_id,
            redirect_uri: &form.redirect_uri,
            redirect_url: &redirect_url,
            scope: &granted_scope,
            state: &form.state,
            code_challenge: &form.code_challenge,
            code_challenge_method: &form.code_challenge_method,
            resource: &normalized_resource,
            error_message: Some("Senha incorreta. Tente novamente."),
            secure_cookie,
        });
    }

    state.service.oauth_limiter.reset();

    let plain_code = generate_random_b64url(32);
    let now = Utc::now();
    let record = OAuthAuthCode {
        code_hash: sha256_hex(&plain_code),
        client_id: client.client_id.clone(),
        redirect_uri: form.redirect_uri.clone(),
        code_challenge: (!form.code_challenge.trim().is_empty())
            .then(|| form.code_challenge.trim().to_string()),
        code_challenge_method: (!form.code_challenge_method.trim().is_empty())
            .then(|| form.code_challenge_method.trim().to_string()),
        scope: granted_scope,
        resource: (!normalized_resource.is_empty()).then_some(normalized_resource),
        expires_at: now + ChronoDuration::seconds(AUTH_CODE_TTL_SECONDS),
        used_at: None,
        created_at: now,
    };

    if let Err(e) = state.service.db.insert_oauth_auth_code(&record).await {
        error!("failed persisting OAuth auth code: {e:?}");
        return redirect_error(
            redirect_url,
            "server_error",
            "failed issuing authorization code",
            state_opt,
            &base,
            true,
            secure_cookie,
        );
    }

    let mut pairs = vec![("code", plain_code.as_str()), ("iss", base.as_str())];
    if let Some(st) = state_opt {
        pairs.push(("state", st));
    }
    redirect_with_params(redirect_url, &pairs, true, secure_cookie)
}

#[derive(Debug, Deserialize)]
pub struct TokenRequest {
    #[serde(default)]
    pub grant_type: String,
    pub code: Option<String>,
    pub redirect_uri: Option<String>,
    pub code_verifier: Option<String>,
    pub refresh_token: Option<String>,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub resource: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RevokeRequest {
    #[serde(default)]
    pub token: String,
    #[allow(dead_code)]
    pub token_type_hint: Option<String>,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
}

fn rfc6749_form_decode(raw: &str) -> Result<String, &'static str> {
    if raw.contains('&') {
        return Err("malformed Basic auth credentials");
    }
    let probe = format!("k={raw}");
    let mut pairs = url::form_urlencoded::parse(probe.as_bytes());
    let Some((_, val)) = pairs.next() else {
        return Err("malformed Basic auth credentials");
    };
    if pairs.next().is_some() {
        return Err("malformed Basic auth credentials");
    }
    Ok(val.into_owned())
}

fn parse_basic_auth(headers: &HeaderMap) -> Result<Option<(String, String)>, &'static str> {
    let Some(header) = headers.get(AUTHORIZATION) else {
        return Ok(None);
    };
    let Ok(raw) = header.to_str() else {
        return Err("invalid Authorization header");
    };
    let Some(b64) = raw
        .strip_prefix("Basic ")
        .or_else(|| raw.strip_prefix("basic "))
    else {
        return Ok(None);
    };
    let decoded_bytes = BASE64_STANDARD
        .decode(b64.trim())
        .map_err(|_| "invalid Base64 in Basic auth")?;
    let decoded = String::from_utf8(decoded_bytes).map_err(|_| "invalid UTF-8 in Basic auth")?;
    let Some((raw_id, raw_secret)) = decoded.split_once(':') else {
        return Err("malformed Basic auth credentials");
    };
    Ok(Some((
        rfc6749_form_decode(raw_id)?,
        rfc6749_form_decode(raw_secret)?,
    )))
}

fn invalid_client_response(description: &str) -> Response {
    let mut resp = oauth_json_error(StatusCode::UNAUTHORIZED, "invalid_client", description);
    resp.headers_mut().insert(
        WWW_AUTHENTICATE,
        HeaderValue::from_static("Basic realm=\"routine-mcp\""),
    );
    resp
}

async fn authenticate_client_credentials(
    state: &AppState,
    headers: &HeaderMap,
    form_client_id: Option<&str>,
    form_client_secret: Option<&str>,
) -> Result<OAuthClient, Response> {
    let basic = parse_basic_auth(headers)
        .map_err(|msg| invalid_client_response(msg))?;

    let (client_id, client_secret) = match (basic, form_client_id, form_client_secret) {
        (Some((bid, _)), Some(fid), _) if !fid.is_empty() && !ct_eq(&bid, fid) => {
            return Err(oauth_json_error(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "conflicting client_id between Basic header and request body",
            ));
        }
        (Some((_, _)), _, Some(fsec)) if !fsec.is_empty() => {
            return Err(oauth_json_error(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "multiple client authentication methods provided",
            ));
        }
        (Some((bid, bsec)), _, _) => (bid, Some(bsec)),
        (None, Some(fid), fsec) if !fid.is_empty() => (
            fid.to_string(),
            fsec.filter(|s| !s.is_empty()).map(ToString::to_string),
        ),
        _ => {
            return Err(invalid_client_response("missing client_id"));
        }
    };

    let client = match resolve_oauth_client(state, &client_id).await {
        Ok(Some(c)) => c,
        Ok(None) => return Err(invalid_client_response("unknown client_id")),
        Err(_) => {
            return Err(oauth_json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "server_error",
                "failed resolving client",
            ));
        }
    };

    if client.token_endpoint_auth_method != "none" {
        let Some(expected_hash) = &client.client_secret_hash else {
            return Err(invalid_client_response("client missing secret configuration"));
        };
        let Some(supplied_secret) = client_secret else {
            return Err(invalid_client_response("client_secret required"));
        };
        let supplied_hash = sha256_hex(&supplied_secret);
        if !ct_eq(&supplied_hash, expected_hash) {
            return Err(invalid_client_response("invalid client_secret"));
        }
    }

    Ok(client)
}

fn token_json_response(
    access_token: &str,
    refresh_token: Option<&str>,
    scope: &str,
) -> Response {
    let mut body = json!({
        "access_token": access_token,
        "token_type": "Bearer",
        "expires_in": ACCESS_TOKEN_TTL_SECONDS,
        "scope": scope
    });
    if let Some(rt) = refresh_token {
        body["refresh_token"] = json!(rt);
    }
    let mut resp = (StatusCode::OK, Json(body)).into_response();
    resp.headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp.headers_mut()
        .insert(PRAGMA, HeaderValue::from_static("no-cache"));
    resp
}

/// OAuth 2.1 Token Endpoint (`POST /oauth/token`).
pub async fn post_token(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<TokenRequest>,
) -> Response {
    let client = match authenticate_client_credentials(
        &state,
        &headers,
        form.client_id.as_deref(),
        form.client_secret.as_deref(),
    )
    .await
    {
        Ok(c) => c,
        Err(resp) => return resp,
    };

    let base = resolve_public_base_url(&state.service.config, &headers);
    let now = Utc::now();

    match form.grant_type.as_str() {
        "authorization_code" => {
            let Some(code) = form.code.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
                return oauth_json_error(StatusCode::BAD_REQUEST, "invalid_request", "missing code");
            };

            let code_hash = sha256_hex(code);
            let auth_code = match state.service.db.consume_oauth_auth_code(&code_hash, now).await {
                Ok(Some(ac)) => ac,
                Ok(None) => {
                    return oauth_json_error(
                        StatusCode::BAD_REQUEST,
                        "invalid_grant",
                        "authorization code is invalid, expired, or already used",
                    );
                }
                Err(e) => {
                    error!("failed consuming OAuth auth code: {e:?}");
                    return oauth_json_error(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "server_error",
                        "failed validating authorization code",
                    );
                }
            };

            if auth_code.client_id != client.client_id {
                return oauth_json_error(
                    StatusCode::BAD_REQUEST,
                    "invalid_grant",
                    "authorization code was not issued to this client",
                );
            }

            if form.redirect_uri.as_deref() != Some(auth_code.redirect_uri.as_str()) {
                return oauth_json_error(
                    StatusCode::BAD_REQUEST,
                    "invalid_grant",
                    "redirect_uri mismatch",
                );
            }

            if let Some(challenge) = &auth_code.code_challenge {
                let Some(verifier) = form.code_verifier.as_deref() else {
                    return oauth_json_error(
                        StatusCode::BAD_REQUEST,
                        "invalid_grant",
                        "missing PKCE code_verifier",
                    );
                };
                if !verify_pkce_s256(verifier, challenge) {
                    return oauth_json_error(
                        StatusCode::BAD_REQUEST,
                        "invalid_grant",
                        "PKCE code_verifier verification failed",
                    );
                }
            }

            let token_resource = match (
                auth_code.resource.as_deref(),
                form.resource.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            ) {
                (Some(orig), Some(req_res)) => {
                    let norm_req = normalize_resource(req_res);
                    if !is_valid_resource_for_base(&norm_req, &base)
                        || norm_req != normalize_resource(orig)
                    {
                        return oauth_json_error(
                            StatusCode::BAD_REQUEST,
                            "invalid_target",
                            "resource does not match authorization request",
                        );
                    }
                    Some(norm_req)
                }
                (Some(orig), None) => Some(normalize_resource(orig)),
                (None, Some(req_res)) => {
                    let norm_req = normalize_resource(req_res);
                    if !is_valid_resource_for_base(&norm_req, &base) {
                        return oauth_json_error(
                            StatusCode::BAD_REQUEST,
                            "invalid_target",
                            "resource does not match this MCP server",
                        );
                    }
                    Some(norm_req)
                }
                (None, None) => None,
            };

            let access_token = generate_random_b64url(32);
            let supports_refresh = client.grant_types.iter().any(|g| g == "refresh_token");
            let refresh_token = supports_refresh.then(|| generate_random_b64url(32));

            let record = OAuthToken {
                id: Uuid::new_v4(),
                client_id: client.client_id.clone(),
                access_token_hash: sha256_hex(&access_token),
                refresh_token_hash: refresh_token.as_deref().map(sha256_hex),
                scope: auth_code.scope.clone(),
                resource: token_resource,
                access_expires_at: now + ChronoDuration::seconds(ACCESS_TOKEN_TTL_SECONDS),
                refresh_expires_at: supports_refresh
                    .then(|| now + ChronoDuration::seconds(REFRESH_TOKEN_TTL_SECONDS)),
                revoked_at: None,
                created_at: now,
            };

            if let Err(e) = state.service.db.insert_oauth_token(&record).await {
                error!("failed persisting OAuth token: {e:?}");
                return oauth_json_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "server_error",
                    "failed issuing token",
                );
            }
            let _ = state.service.db.cleanup_expired_oauth_records(now).await;

            token_json_response(&access_token, refresh_token.as_deref(), &auth_code.scope)
        }
        "refresh_token" => {
            if !client.grant_types.iter().any(|g| g == "refresh_token") {
                return oauth_json_error(
                    StatusCode::BAD_REQUEST,
                    "unauthorized_client",
                    "client is not authorized to use refresh_token grant",
                );
            }
            let Some(rt) = form
                .refresh_token
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                return oauth_json_error(
                    StatusCode::BAD_REQUEST,
                    "invalid_request",
                    "missing refresh_token",
                );
            };

            let new_access = generate_random_b64url(32);
            let new_refresh = generate_random_b64url(32);
            let rotated = match state
                .service
                .db
                .rotate_oauth_refresh_token(
                    &sha256_hex(rt),
                    &client.client_id,
                    Uuid::new_v4(),
                    &sha256_hex(&new_access),
                    &sha256_hex(&new_refresh),
                    now + ChronoDuration::seconds(ACCESS_TOKEN_TTL_SECONDS),
                    now + ChronoDuration::seconds(REFRESH_TOKEN_TTL_SECONDS),
                    now,
                )
                .await
            {
                Ok(Some(tok)) => tok,
                Ok(None) => {
                    return oauth_json_error(
                        StatusCode::BAD_REQUEST,
                        "invalid_grant",
                        "refresh_token is invalid, expired, or revoked",
                    );
                }
                Err(e) => {
                    error!("failed rotating OAuth refresh token: {e:?}");
                    return oauth_json_error(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "server_error",
                        "failed rotating refresh token",
                    );
                }
            };

            let _ = state.service.db.cleanup_expired_oauth_records(now).await;
            token_json_response(&new_access, Some(&new_refresh), &rotated.scope)
        }
        _ => oauth_json_error(
            StatusCode::BAD_REQUEST,
            "unsupported_grant_type",
            "supported grant_types: authorization_code, refresh_token",
        ),
    }
}

/// RFC 7009 Token Revocation Endpoint (`POST /oauth/revoke`).
pub async fn post_revoke(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<RevokeRequest>,
) -> Response {
    let has_basic = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| s.starts_with("Basic ") || s.starts_with("basic "));
    let has_form_creds = form
        .client_id
        .as_deref()
        .is_some_and(|s| !s.is_empty());

    let authenticated_client = if has_basic || has_form_creds {
        match authenticate_client_credentials(
            &state,
            &headers,
            form.client_id.as_deref(),
            form.client_secret.as_deref(),
        )
        .await
        {
            Ok(c) => Some(c),
            Err(resp) => return resp,
        }
    } else {
        None
    };

    let token = form.token.trim();
    if token.is_empty() {
        return StatusCode::OK.into_response();
    }

    let token_hash = sha256_hex(token);
    let existing = match state.service.db.get_oauth_token_by_hash(&token_hash).await {
        Ok(Some(t)) => t,
        Ok(None) => return StatusCode::OK.into_response(),
        Err(e) => {
            error!("failed looking up token for revocation: {e:?}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    let owning_client = match resolve_oauth_client(&state, &existing.client_id).await {
        Ok(c) => c,
        Err(status) => return status.into_response(),
    };

    if let Some(ref owner) = owning_client
        && owner.token_endpoint_auth_method != "none"
    {
        match &authenticated_client {
            Some(auth_c) if auth_c.client_id == owner.client_id => {}
            _ => return invalid_client_response("client authentication required to revoke token"),
        }
    }

    let scope_client_id = authenticated_client.as_ref().map(|c| c.client_id.as_str());
    if let Err(e) = state
        .service
        .db
        .revoke_oauth_token_by_hash(&token_hash, scope_client_id, Utc::now())
        .await
    {
        error!("failed revoking OAuth token: {e:?}");
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    StatusCode::OK.into_response()
}

/// Validates an incoming `/mcp` Bearer token against SQLite OAuth access tokens (or optional
/// static `MCP_AUTH_TOKEN` fallback when `MCP_ALLOW_STATIC_TOKEN=true`).
pub async fn authenticate_mcp_request(state: &AppState, headers: &HeaderMap) -> bool {
    let Some(token) = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer ").or_else(|| s.strip_prefix("bearer ")))
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return false;
    };

    let base = resolve_public_base_url(&state.service.config, headers);
    let token_hash = sha256_hex(token);
    match state
        .service
        .db
        .get_active_oauth_token_by_access_hash(&token_hash, Utc::now())
        .await
    {
        Ok(Some(record)) => {
            if let Some(res) = &record.resource {
                return is_valid_resource_for_base(res, &base);
            }
            return true;
        }
        Ok(None) => {}
        Err(e) => {
            error!("failed validating MCP OAuth access token: {e:?}");
            return false;
        }
    }

    if state.service.config.mcp_allow_static_token {
        return ct_eq(token, state.service.config.mcp_auth_token.as_str());
    }

    false
}

/// Returns a `401 Unauthorized` response advertising RFC 9728 protected-resource metadata via
/// `WWW-Authenticate` so ChatGPT, Gemini, and MCP clients start OAuth discovery automatically.
pub fn unauthorized_mcp_response(state: &AppState, headers: &HeaderMap) -> Response {
    let base = resolve_public_base_url(&state.service.config, headers);
    let challenge = format!(
        "Bearer realm=\"routine-mcp\", resource_metadata=\"{base}/.well-known/oauth-protected-resource/mcp\""
    );
    let mut resp = StatusCode::UNAUTHORIZED.into_response();
    if let Ok(val) = HeaderValue::from_str(&challenge) {
        resp.headers_mut().insert(WWW_AUTHENTICATE, val);
    }
    resp
}

/// Axum middleware enforcing OAuth 2.1 authentication on `/mcp` before body extraction so even
/// bare unauthenticated `POST /mcp` probes receive `401` with `WWW-Authenticate`.
pub async fn mcp_auth_middleware(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    if !authenticate_mcp_request(&state, request.headers()).await {
        warn!("rejected unauthorized {} /mcp request", request.method());
        return unauthorized_mcp_response(&state, request.headers());
    }
    next.run(request).await
}
