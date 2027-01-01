use std::sync::Arc;

use anyhow::Result;
use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use routine_core::ParsedTimetable;
use routine_server::agent::PersonalAgent;
use routine_server::config::AppConfig;
use routine_server::db::Database;
use routine_server::http::{AppState, build_router};
use routine_server::llm::{LlmMessage, LlmProvider, LlmTurn, ToolSpec};
use routine_server::messaging::MessagingChannel;
use routine_server::service::RoutineService;
use serde_json::Value;
use tower::ServiceExt;

struct StubLlm;

#[async_trait]
impl LlmProvider for StubLlm {
    fn provider_name(&self) -> &'static str {
        "stub"
    }

    async fn chat_with_tools(&self, _messages: &[LlmMessage], _tools: &[ToolSpec]) -> Result<LlmTurn> {
        Ok(LlmTurn::Text("ok".into()))
    }

    async fn extract_schedule_from_pdf(
        &self,
        _pdf_bytes: &[u8],
        _hint: Option<&str>,
    ) -> Result<ParsedTimetable> {
        anyhow::bail!("unused")
    }
}

struct StubMessenger;

#[async_trait]
impl MessagingChannel for StubMessenger {
    async fn send_text(&self, _chat_id: &str, _text: &str) -> Result<()> {
        Ok(())
    }

    async fn download_media(&self, _media_url: &str) -> Result<Vec<u8>> {
        Ok(vec![])
    }
}

fn default_oauth_test_config() -> AppConfig {
    AppConfig {
        bind_addr: "127.0.0.1:0".into(),
        database_url: "sqlite::memory:".into(),
        api_auth_token: "test-api-token".into(),
        mcp_auth_token: "test-mcp-secret".into(),
        mcp_public_base_url: Some("https://home.tail.ts.net".into()),
        mcp_oauth_password: "super-secret-owner-pass".into(),
        mcp_allow_static_token: false,
        mcp_oauth_static_client_id: None,
        mcp_oauth_static_client_secret: None,
        mcp_oauth_static_redirect_uris: vec![],
        local_tz_offset_minutes: -180,
        llm_provider: "stub".into(),
        gemini_api_key: String::new(),
        gemini_model: "stub".into(),
        openai_compat_base_url: String::new(),
        openai_compat_api_key: String::new(),
        openai_compat_model: String::new(),
        notification_provider: "ntfy".into(),
        ntfy_base_url: "http://ntfy".into(),
        ntfy_public_base_url: None,
        ntfy_topic: String::new(),
        ntfy_token: String::new(),
        waha_base_url: "http://mock".into(),
        waha_session: "default".into(),
        waha_api_key: String::new(),
        waha_webhook_secret: "hook-secret".into(),
        whatsapp_allowed_chat_ids: vec![],
        whatsapp_primary_chat_id: String::new(),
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

async fn setup_oauth_app(
    configure: impl FnOnce(&mut AppConfig),
) -> (axum::Router, RoutineService) {
    let mut config = default_oauth_test_config();
    configure(&mut config);
    let db = Database::connect(&config.database_url).await.unwrap();
    let service = RoutineService::new(db, config);
    let llm: Arc<dyn LlmProvider> = Arc::new(StubLlm);
    let agent = PersonalAgent::new(service.clone(), llm.clone());
    let messenger: Arc<dyn MessagingChannel> = Arc::new(StubMessenger);
    let state = AppState {
        service: service.clone(),
        agent,
        llm,
        messenger,
        google_sync: routine_server::google_calendar::GoogleCalendarSyncer::new(
            service.clone(),
            Arc::new(routine_server::google_calendar::client::ReqwestGoogleCalendarClient::new()),
        ),
    };
    (build_router(state), service)
}

async fn read_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn well_known_protected_resource_and_as_metadata_use_public_base_url() {
    let (app, _) = setup_oauth_app(|cfg| {
        cfg.mcp_public_base_url = Some("https://home.tail.ts.net/".into());
    })
    .await;

    for path in [
        "/.well-known/oauth-protected-resource",
        "/.well-known/oauth-protected-resource/mcp",
    ] {
        let resp = app
            .clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "path {path}");
        let body = read_json(resp).await;
        assert_eq!(body["resource"], "https://home.tail.ts.net/mcp");
        assert_eq!(body["authorization_servers"], serde_json::json!(["https://home.tail.ts.net"]));
        assert_eq!(body["bearer_methods_supported"], serde_json::json!(["header"]));
        assert_eq!(
            body["scopes_supported"],
            serde_json::json!(["mcp:tools", "offline_access"])
        );
    }

    for path in [
        "/.well-known/oauth-authorization-server",
        "/.well-known/openid-configuration",
    ] {
        let resp = app
            .clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "path {path}");
        let body = read_json(resp).await;
        assert_eq!(body["issuer"], "https://home.tail.ts.net");
        assert_eq!(
            body["authorization_endpoint"],
            "https://home.tail.ts.net/oauth/authorize"
        );
        assert_eq!(body["token_endpoint"], "https://home.tail.ts.net/oauth/token");
        assert_eq!(
            body["registration_endpoint"],
            "https://home.tail.ts.net/oauth/register"
        );
        assert_eq!(
            body["revocation_endpoint"],
            "https://home.tail.ts.net/oauth/revoke"
        );
        assert_eq!(
            body["code_challenge_methods_supported"],
            serde_json::json!(["S256"])
        );
        assert_eq!(body["authorization_response_iss_parameter_supported"], true);
        assert_eq!(
            body["grant_types_supported"],
            serde_json::json!(["authorization_code", "refresh_token"])
        );
        assert_eq!(
            body["token_endpoint_auth_methods_supported"],
            serde_json::json!(["none", "client_secret_post", "client_secret_basic"])
        );
    }
}

#[tokio::test]
async fn well_known_derives_base_url_from_forwarded_headers_and_localhost_host() {
    let (app, _) = setup_oauth_app(|cfg| {
        cfg.mcp_public_base_url = None;
    })
    .await;

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/.well-known/oauth-authorization-server")
                .header("x-forwarded-proto", "https")
                .header("x-forwarded-host", "nb.tail.ts.net")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = read_json(resp).await;
    assert_eq!(body["issuer"], "https://nb.tail.ts.net");

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/.well-known/oauth-authorization-server")
                .header("host", "127.0.0.1:8080")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = read_json(resp).await;
    assert_eq!(body["issuer"], "http://127.0.0.1:8080");
}

#[tokio::test]
async fn dcr_registers_public_and_confidential_clients_and_hashes_secret() {
    let (app, svc) = setup_oauth_app(|_| {}).await;

    // Public client (default auth method = "none")
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "client_name": "ChatGPT",
                        "redirect_uris": ["https://chatgpt.com/connector_platform_oauth_redirect"]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let body = read_json(resp).await;
    let client_id = body["client_id"].as_str().unwrap();
    assert!(client_id.starts_with("mcp_"));
    assert_eq!(body["token_endpoint_auth_method"], "none");
    assert!(body.get("client_secret").is_none());
    assert!(body["client_id_issued_at"].is_i64());

    // Confidential client with loopback redirect URI
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "client_name": "Gemini CLI",
                        "redirect_uris": ["http://127.0.0.1:43210/oauth/callback"],
                        "token_endpoint_auth_method": "client_secret_post"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let body = read_json(resp).await;
    let conf_id = body["client_id"].as_str().unwrap();
    let conf_secret = body["client_secret"].as_str().unwrap();
    assert!(!conf_secret.is_empty());
    assert_eq!(body["client_secret_expires_at"], 0);

    // Stored secret must be hashed (never plaintext)
    let stored = svc.db.get_oauth_client(conf_id).await.unwrap().unwrap();
    assert_eq!(
        stored.client_secret_hash.as_deref(),
        Some(routine_server::mcp::oauth::sha256_hex(conf_secret).as_str())
    );
}

#[tokio::test]
async fn dcr_rejects_invalid_redirect_uris_and_unsupported_grants() {
    let (app, _) = setup_oauth_app(|_| {}).await;

    for bad_uris in [
        serde_json::json!([]),
        serde_json::json!(["http://evil.example.com/cb"]),
        serde_json::json!(["javascript:alert(1)"]),
        serde_json::json!(["https://chatgpt.com/cb#frag"]),
    ] {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/oauth/register")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({ "redirect_uris": bad_uris }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST, "uris {bad_uris}");
        let body = read_json(resp).await;
        assert_eq!(body["error"], "invalid_redirect_uri");
    }

    for bad_meta in [
        serde_json::json!({
            "redirect_uris": ["https://chatgpt.com/cb"],
            "grant_types": ["implicit"]
        }),
        serde_json::json!({
            "redirect_uris": ["https://chatgpt.com/cb"],
            "response_types": ["token"]
        }),
        serde_json::json!({
            "redirect_uris": ["https://chatgpt.com/cb"],
            "token_endpoint_auth_method": "private_key_jwt"
        }),
    ] {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/oauth/register")
                    .header("content-type", "application/json")
                    .body(Body::from(bad_meta.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST, "meta {bad_meta}");
        let body = read_json(resp).await;
        assert_eq!(body["error"], "invalid_client_metadata");
    }
}

async fn read_text(resp: axum::response::Response) -> String {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn extract_csrf_cookie(resp: &axum::response::Response) -> String {
    let set_cookie = resp
        .headers()
        .get("set-cookie")
        .expect("missing set-cookie")
        .to_str()
        .unwrap();
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Lax"));
    assert!(set_cookie.contains("Path=/oauth/authorize"));
    set_cookie
        .split(';')
        .next()
        .unwrap()
        .strip_prefix("mcp_oauth_csrf=")
        .unwrap()
        .to_string()
}

fn pkce_challenge(verifier: &str) -> String {
    use base64::Engine;
    use sha2::{Digest, Sha256};
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

async fn register_client(app: &axum::Router, payload: Value) -> Value {
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/register")
                .header("content-type", "application/json")
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    read_json(resp).await
}

fn form_encode(pairs: &[(&str, &str)]) -> String {
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in pairs {
        ser.append_pair(k, v);
    }
    ser.finish()
}

#[tokio::test]
async fn authorize_rejects_unknown_client_or_unregistered_redirect_without_redirecting() {
    let (app, _) = setup_oauth_app(|_| {}).await;
    let client = register_client(
        &app,
        serde_json::json!({
            "client_name": "ChatGPT",
            "redirect_uris": ["https://chatgpt.com/cb"]
        }),
    )
    .await;
    let cid = client["client_id"].as_str().unwrap();

    // Unknown client_id
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/oauth/authorize?response_type=code&client_id=mcp_nope&redirect_uri=https://chatgpt.com/cb")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    assert!(resp.headers().get("location").is_none());

    // Unregistered redirect_uri
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/oauth/authorize?response_type=code&client_id={cid}&redirect_uri=https://evil.example.com/cb"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    assert!(resp.headers().get("location").is_none());
}

#[tokio::test]
async fn authorize_validates_pkce_resource_and_escapes_xss_with_dynamic_csp() {
    let (app, _) = setup_oauth_app(|_| {}).await;
    let redirect = "https://chatgpt.com/connector/oauth?flow=1";
    let client = register_client(
        &app,
        serde_json::json!({
            "client_name": "<script>alert(1)</script>",
            "redirect_uris": [redirect]
        }),
    )
    .await;
    let cid = client["client_id"].as_str().unwrap();
    let challenge = pkce_challenge("verifier-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");

    // 1. Missing PKCE on public client -> 302 error=invalid_request
    let q = form_encode(&[
        ("response_type", "code"),
        ("client_id", cid),
        ("redirect_uri", redirect),
        ("state", "st1"),
    ]);
    let resp = app
        .clone()
        .oneshot(Request::builder().uri(format!("/oauth/authorize?{q}")).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FOUND);
    let loc = url::Url::parse(resp.headers()["location"].to_str().unwrap()).unwrap();
    let params: std::collections::HashMap<_, _> = loc.query_pairs().into_owned().collect();
    assert_eq!(params.get("error").map(String::as_str), Some("invalid_request"));
    assert_eq!(params.get("iss").map(String::as_str), Some("https://home.tail.ts.net"));

    // 2. code_challenge_method=plain -> 302 error=invalid_request
    let q = form_encode(&[
        ("response_type", "code"),
        ("client_id", cid),
        ("redirect_uri", redirect),
        ("code_challenge", &challenge),
        ("code_challenge_method", "plain"),
    ]);
    let resp = app
        .clone()
        .oneshot(Request::builder().uri(format!("/oauth/authorize?{q}")).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FOUND);
    let loc = url::Url::parse(resp.headers()["location"].to_str().unwrap()).unwrap();
    let params: std::collections::HashMap<_, _> = loc.query_pairs().into_owned().collect();
    assert_eq!(params.get("error").map(String::as_str), Some("invalid_request"));

    // 3. Invalid resource -> 302 error=invalid_target
    let q = form_encode(&[
        ("response_type", "code"),
        ("client_id", cid),
        ("redirect_uri", redirect),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("resource", "https://other.example.com/mcp"),
    ]);
    let resp = app
        .clone()
        .oneshot(Request::builder().uri(format!("/oauth/authorize?{q}")).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FOUND);
    let loc = url::Url::parse(resp.headers()["location"].to_str().unwrap()).unwrap();
    let params: std::collections::HashMap<_, _> = loc.query_pairs().into_owned().collect();
    assert_eq!(params.get("error").map(String::as_str), Some("invalid_target"));

    // 4. Valid GET with unknown scopes & XSS client_name -> 200 HTML escaped + dynamic CSP + CSRF cookie
    let q = form_encode(&[
        ("response_type", "code"),
        ("client_id", cid),
        ("redirect_uri", redirect),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("scope", "openid mcp"),
        ("state", "a+b/c=d&e"),
        ("resource", "https://home.tail.ts.net/mcp"),
    ]);
    let resp = app
        .clone()
        .oneshot(Request::builder().uri(format!("/oauth/authorize?{q}")).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.headers()["x-frame-options"], "DENY");
    assert_eq!(resp.headers()["cache-control"], "no-store");
    let csp = resp.headers()["content-security-policy"].to_str().unwrap();
    assert!(
        csp.contains("form-action 'self' https://chatgpt.com https:"),
        "CSP must allow multi-hop HTTPS OAuth callback redirect chains in Chromium; got: {csp}"
    );
    let csrf = extract_csrf_cookie(&resp);
    assert!(!csrf.is_empty());
    let html = read_text(resp).await;
    assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(!html.contains("<script>alert(1)</script>"));
}

#[tokio::test]
async fn authorize_post_enforces_csrf_password_deny_and_approve_preserving_query_and_iss() {
    let (app, _) = setup_oauth_app(|_| {}).await;
    let redirect = "https://chatgpt.com/connector/oauth?flow=1";
    let client = register_client(
        &app,
        serde_json::json!({
            "client_name": "ChatGPT",
            "redirect_uris": [redirect]
        }),
    )
    .await;
    let cid = client["client_id"].as_str().unwrap();
    let challenge = pkce_challenge("verifier-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
    let state_val = "a+b/c=d&e";

    let q = form_encode(&[
        ("response_type", "code"),
        ("client_id", cid),
        ("redirect_uri", redirect),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("state", state_val),
        ("resource", "https://home.tail.ts.net/mcp"),
    ]);
    let get_resp = app
        .clone()
        .oneshot(Request::builder().uri(format!("/oauth/authorize?{q}")).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(get_resp.status(), StatusCode::OK);
    let csrf = extract_csrf_cookie(&get_resp);

    // 1. CSRF mismatch -> 403 Forbidden
    let bad_csrf_body = form_encode(&[
        ("csrf_token", "wrong-csrf"),
        ("client_id", cid),
        ("redirect_uri", redirect),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("state", state_val),
        ("resource", "https://home.tail.ts.net/mcp"),
        ("decision", "approve"),
        ("password", "super-secret-owner-pass"),
    ]);
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/authorize")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", format!("mcp_oauth_csrf={csrf}"))
                .body(Body::from(bad_csrf_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    // 2. Wrong password -> 401 Unauthorized HTML + renewed CSRF cookie
    let wrong_pw_body = form_encode(&[
        ("csrf_token", &csrf),
        ("client_id", cid),
        ("redirect_uri", redirect),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("state", state_val),
        ("resource", "https://home.tail.ts.net/mcp"),
        ("decision", "approve"),
        ("password", "wrong-pass"),
    ]);
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/authorize")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", format!("mcp_oauth_csrf={csrf}"))
                .body(Body::from(wrong_pw_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    let renewed_csrf = extract_csrf_cookie(&resp);
    assert_ne!(renewed_csrf, csrf);

    // 3. Deny -> 302 with error=access_denied, preserved flow=1, state, iss
    let deny_body = form_encode(&[
        ("csrf_token", &renewed_csrf),
        ("client_id", cid),
        ("redirect_uri", redirect),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("state", state_val),
        ("decision", "deny"),
        ("password", ""),
    ]);
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/authorize")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", format!("mcp_oauth_csrf={renewed_csrf}"))
                .body(Body::from(deny_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FOUND);
    let loc_str = resp.headers()["location"].to_str().unwrap();
    assert_eq!(loc_str.matches('?').count(), 1, "must not emit double ?");
    let loc = url::Url::parse(loc_str).unwrap();
    let params: std::collections::HashMap<_, _> = loc.query_pairs().into_owned().collect();
    assert_eq!(params.get("flow").map(String::as_str), Some("1"));
    assert_eq!(params.get("error").map(String::as_str), Some("access_denied"));
    assert_eq!(params.get("state").map(String::as_str), Some(state_val));
    assert_eq!(params.get("iss").map(String::as_str), Some("https://home.tail.ts.net"));

    // 4. Approve -> 302 with code, preserved flow=1, state, iss
    let approve_body = form_encode(&[
        ("csrf_token", &renewed_csrf),
        ("client_id", cid),
        ("redirect_uri", redirect),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("state", state_val),
        ("resource", "https://home.tail.ts.net/mcp"),
        ("decision", "approve"),
        ("password", "super-secret-owner-pass"),
    ]);
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/authorize")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", format!("mcp_oauth_csrf={renewed_csrf}"))
                .body(Body::from(approve_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FOUND);
    let loc_str = resp.headers()["location"].to_str().unwrap();
    assert_eq!(loc_str.matches('?').count(), 1, "must not emit double ?");
    let loc = url::Url::parse(loc_str).unwrap();
    let params: std::collections::HashMap<_, _> = loc.query_pairs().into_owned().collect();
    assert_eq!(params.get("flow").map(String::as_str), Some("1"));
    assert!(!params.get("code").unwrap().is_empty());
    assert_eq!(params.get("state").map(String::as_str), Some(state_val));
    assert_eq!(params.get("iss").map(String::as_str), Some("https://home.tail.ts.net"));
}

async fn obtain_auth_code(
    app: &axum::Router,
    client_id: &str,
    redirect_uri: &str,
    verifier: &str,
    resource: Option<&str>,
) -> String {
    let challenge = pkce_challenge(verifier);
    let mut query_pairs = vec![
        ("response_type", "code"),
        ("client_id", client_id),
        ("redirect_uri", redirect_uri),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("state", "st_test"),
    ];
    if let Some(res) = resource {
        query_pairs.push(("resource", res));
    }
    let q = form_encode(&query_pairs);
    let get_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/oauth/authorize?{q}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(get_resp.status(), StatusCode::OK);
    let csrf = extract_csrf_cookie(&get_resp);

    let mut form_pairs = vec![
        ("csrf_token", csrf.as_str()),
        ("client_id", client_id),
        ("redirect_uri", redirect_uri),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("state", "st_test"),
        ("decision", "approve"),
        ("password", "super-secret-owner-pass"),
    ];
    if let Some(res) = resource {
        form_pairs.push(("resource", res));
    }
    let body = form_encode(&form_pairs);
    let post_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/authorize")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", format!("mcp_oauth_csrf={csrf}"))
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(post_resp.status(), StatusCode::FOUND);
    let loc = url::Url::parse(post_resp.headers()["location"].to_str().unwrap()).unwrap();
    loc.query_pairs()
        .find(|(k, _)| k == "code")
        .map(|(_, v)| v.into_owned())
        .expect("missing code in redirect")
}

#[tokio::test]
async fn token_exchange_validates_pkce_redirect_resource_and_single_use_code() {
    let (app, _) = setup_oauth_app(|_| {}).await;
    let redirect = "https://chatgpt.com/connector_platform_oauth_redirect";
    let client = register_client(
        &app,
        serde_json::json!({
            "client_name": "ChatGPT",
            "redirect_uris": [redirect]
        }),
    )
    .await;
    let cid = client["client_id"].as_str().unwrap();

    // 1. Wrong code_verifier -> 400 invalid_grant
    let verifier1 = "verifier-1111111111111111111111111111111111111111111";
    let code1 = obtain_auth_code(&app, cid, redirect, verifier1, Some("https://home.tail.ts.net/mcp")).await;
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(form_encode(&[
                    ("grant_type", "authorization_code"),
                    ("code", &code1),
                    ("client_id", cid),
                    ("redirect_uri", redirect),
                    ("code_verifier", "wrong-verifier-0000000000000000000000000000000000"),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    assert_eq!(read_json(resp).await["error"], "invalid_grant");

    // 2. Wrong redirect_uri -> 400 invalid_grant
    let verifier2 = "verifier-2222222222222222222222222222222222222222222";
    let code2 = obtain_auth_code(&app, cid, redirect, verifier2, Some("https://home.tail.ts.net/mcp")).await;
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(form_encode(&[
                    ("grant_type", "authorization_code"),
                    ("code", &code2),
                    ("client_id", cid),
                    ("redirect_uri", "https://chatgpt.com/other"),
                    ("code_verifier", verifier2),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    assert_eq!(read_json(resp).await["error"], "invalid_grant");

    // 3. Valid exchange with trailing-slash resource equivalence -> 200 OK
    let verifier3 = "verifier-3333333333333333333333333333333333333333333";
    let code3 = obtain_auth_code(&app, cid, redirect, verifier3, Some("https://home.tail.ts.net/mcp")).await;
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(form_encode(&[
                    ("grant_type", "authorization_code"),
                    ("code", &code3),
                    ("client_id", cid),
                    ("redirect_uri", redirect),
                    ("code_verifier", verifier3),
                    ("resource", "https://home.tail.ts.net/mcp/"),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.headers()["cache-control"], "no-store");
    assert_eq!(resp.headers()["pragma"], "no-cache");
    let tok = read_json(resp).await;
    assert_eq!(tok["token_type"], "Bearer");
    assert_eq!(tok["expires_in"], 3600);
    assert!(!tok["access_token"].as_str().unwrap().is_empty());
    assert!(!tok["refresh_token"].as_str().unwrap().is_empty());

    // 4. Replaying code3 -> 400 invalid_grant
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(form_encode(&[
                    ("grant_type", "authorization_code"),
                    ("code", &code3),
                    ("client_id", cid),
                    ("redirect_uri", redirect),
                    ("code_verifier", verifier3),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    assert_eq!(read_json(resp).await["error"], "invalid_grant");
}

#[tokio::test]
async fn token_supports_confidential_basic_url_decoded_and_static_env_client() {
    let redirect = "https://vertexaisearch.cloud.google.com/oauth-redirect";
    let (app, _) = setup_oauth_app(|cfg| {
        cfg.mcp_oauth_static_client_id = Some("id+1".into());
        cfg.mcp_oauth_static_client_secret = Some("sec=ret/2".into());
        cfg.mcp_oauth_static_redirect_uris = vec![redirect.into()];
    })
    .await;

    let verifier = "verifier-4444444444444444444444444444444444444444444";
    let code = obtain_auth_code(&app, "id+1", redirect, verifier, None).await;

    // Wrong Basic secret -> 401 invalid_client
    use base64::Engine;
    let bad_basic = base64::engine::general_purpose::STANDARD.encode("id%2B1:wrong");
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("authorization", format!("Basic {bad_basic}"))
                .body(Body::from(form_encode(&[
                    ("grant_type", "authorization_code"),
                    ("code", &code),
                    ("redirect_uri", redirect),
                    ("code_verifier", verifier),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(read_json(resp).await["error"], "invalid_client");

    // Valid RFC 6749 §2.3.1 URL-encoded Basic credentials -> 200 OK
    let good_basic = base64::engine::general_purpose::STANDARD.encode("id%2B1:sec%3Dret%2F2");
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("authorization", format!("Basic {good_basic}"))
                .body(Body::from(form_encode(&[
                    ("grant_type", "authorization_code"),
                    ("code", &code),
                    ("redirect_uri", redirect),
                    ("code_verifier", verifier),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let tok = read_json(resp).await;
    assert!(!tok["access_token"].as_str().unwrap().is_empty());

    // Client registered without refresh_token grant -> response omits refresh_token
    let no_ref_client = register_client(
        &app,
        serde_json::json!({
            "client_name": "Short-lived",
            "redirect_uris": [redirect],
            "grant_types": ["authorization_code"]
        }),
    )
    .await;
    let ncid = no_ref_client["client_id"].as_str().unwrap();
    let v2 = "verifier-5555555555555555555555555555555555555555555";
    let c2 = obtain_auth_code(&app, ncid, redirect, v2, None).await;
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(form_encode(&[
                    ("grant_type", "authorization_code"),
                    ("code", &c2),
                    ("client_id", ncid),
                    ("redirect_uri", redirect),
                    ("code_verifier", v2),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let tok2 = read_json(resp).await;
    assert!(tok2.get("refresh_token").is_none());
    assert_eq!(tok2["scope"], "mcp:tools");
}

#[tokio::test]
async fn token_refresh_rotates_and_revoke_invalidates_tokens() {
    let (app, _) = setup_oauth_app(|_| {}).await;
    let redirect = "https://chatgpt.com/connector_platform_oauth_redirect";
    let client = register_client(
        &app,
        serde_json::json!({
            "client_name": "ChatGPT",
            "redirect_uris": [redirect]
        }),
    )
    .await;
    let cid = client["client_id"].as_str().unwrap();

    let verifier = "verifier-6666666666666666666666666666666666666666666";
    let code = obtain_auth_code(&app, cid, redirect, verifier, None).await;
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(form_encode(&[
                    ("grant_type", "authorization_code"),
                    ("code", &code),
                    ("client_id", cid),
                    ("redirect_uri", redirect),
                    ("code_verifier", verifier),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let tok1 = read_json(resp).await;
    let ref1 = tok1["refresh_token"].as_str().unwrap().to_string();

    // Refresh -> rotated pair
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(form_encode(&[
                    ("grant_type", "refresh_token"),
                    ("refresh_token", &ref1),
                    ("client_id", cid),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let tok2 = read_json(resp).await;
    let ref2 = tok2["refresh_token"].as_str().unwrap().to_string();
    assert_ne!(ref2, ref1);

    // Replaying old refresh token -> 400 invalid_grant
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(form_encode(&[
                    ("grant_type", "refresh_token"),
                    ("refresh_token", &ref1),
                    ("client_id", cid),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    assert_eq!(read_json(resp).await["error"], "invalid_grant");

    // Revoke new refresh token -> 200 OK
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/revoke")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(form_encode(&[
                    ("token", &ref2),
                    ("client_id", cid),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Refresh with revoked ref2 -> 400 invalid_grant
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(form_encode(&[
                    ("grant_type", "refresh_token"),
                    ("refresh_token", &ref2),
                    ("client_id", cid),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    // Unknown token revocation still returns 200 OK per RFC 7009
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/revoke")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(form_encode(&[("token", "nonexistent-token")])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn mcp_oauth_full_end_to_end_flow_with_chatgpt_and_gemini_handshake() {
    let (app, _) = setup_oauth_app(|_| {}).await;

    let expected_www_auth =
        r#"Bearer realm="routine-mcp", resource_metadata="https://home.tail.ts.net/.well-known/oauth-protected-resource/mcp""#;

    // 1. Unauthenticated POST, GET, DELETE on /mcp all return 401 + WWW-Authenticate
    for method in ["POST", "GET", "DELETE"] {
        let req = if method == "POST" {
            Request::builder()
                .method(method)
                .uri("/mcp")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} })
                        .to_string(),
                ))
                .unwrap()
        } else {
            Request::builder()
                .method(method)
                .uri("/mcp")
                .body(Body::empty())
                .unwrap()
        };
        let resp = app.clone().oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED, "method {method}");
        assert_eq!(
            resp.headers()
                .get("www-authenticate")
                .and_then(|v| v.to_str().ok()),
            Some(expected_www_auth),
            "method {method}"
        );
    }

    // 2. Discover metadata -> DCR -> Authorize -> Token
    let prm_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/.well-known/oauth-protected-resource/mcp")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let prm = read_json(prm_resp).await;
    let resource = prm["resource"].as_str().unwrap();

    let redirect = "https://chatgpt.com/connector_platform_oauth_redirect";
    let client = register_client(
        &app,
        serde_json::json!({
            "client_name": "ChatGPT",
            "redirect_uris": [redirect]
        }),
    )
    .await;
    let cid = client["client_id"].as_str().unwrap();

    let verifier = "verifier-7777777777777777777777777777777777777777777";
    let code = obtain_auth_code(&app, cid, redirect, verifier, Some(resource)).await;

    let tok_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(form_encode(&[
                    ("grant_type", "authorization_code"),
                    ("code", &code),
                    ("client_id", cid),
                    ("redirect_uri", redirect),
                    ("code_verifier", verifier),
                    ("resource", resource),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tok_resp.status(), StatusCode::OK);
    let tok = read_json(tok_resp).await;
    let access_token = tok["access_token"].as_str().unwrap().to_string();

    // 3. Authenticated POST /mcp initialize + tools/list -> 200 OK
    let init_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {access_token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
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
    assert_eq!(init_resp.status(), StatusCode::OK);
    assert_eq!(read_json(init_resp).await["result"]["serverInfo"]["name"], "routine-server");

    let list_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {access_token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_resp.status(), StatusCode::OK);
    assert!(!read_json(list_resp).await["result"]["tools"].as_array().unwrap().is_empty());

    // 4. Authenticated GET /mcp -> 405, DELETE /mcp -> 204
    let get_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/mcp")
                .header("authorization", format!("Bearer {access_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(get_resp.status(), StatusCode::METHOD_NOT_ALLOWED);

    let del_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/mcp")
                .header("authorization", format!("Bearer {access_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_resp.status(), StatusCode::NO_CONTENT);

    // 5. Revoke access token -> POST /mcp returns 401 WITH WWW-Authenticate
    let rev_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/revoke")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(form_encode(&[("token", &access_token)])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rev_resp.status(), StatusCode::OK);

    let post_revoked = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {access_token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({ "jsonrpc": "2.0", "id": 3, "method": "ping", "params": {} })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(post_revoked.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        post_revoked
            .headers()
            .get("www-authenticate")
            .and_then(|v| v.to_str().ok()),
        Some(expected_www_auth)
    );
}

#[tokio::test]
async fn mcp_static_token_rejected_by_default_and_allowed_only_when_opted_in() {
    // Default: mcp_allow_static_token = false -> rejected with 401 + WWW-Authenticate
    let (app_default, _) = setup_oauth_app(|_| {}).await;
    let resp = app_default
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", "Bearer test-mcp-secret")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "ping", "params": {} })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    assert!(resp.headers().get("www-authenticate").is_some());

    // Opt-in: mcp_allow_static_token = true -> allowed
    let (app_optin, _) = setup_oauth_app(|cfg| {
        cfg.mcp_allow_static_token = true;
    })
    .await;
    let resp = app_optin
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", "Bearer test-mcp-secret")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "ping", "params": {} })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn mcp_unauthenticated_bare_post_without_json_returns_401_with_www_authenticate() {
    let (app, _) = setup_oauth_app(|_| {}).await;

    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        resp.headers()
            .get("www-authenticate")
            .and_then(|v| v.to_str().ok()),
        Some(
            r#"Bearer realm="routine-mcp", resource_metadata="https://home.tail.ts.net/.well-known/oauth-protected-resource/mcp""#
        )
    );
}

#[tokio::test]
async fn mcp_expired_oauth_token_returns_401_with_www_authenticate() {
    let (app, svc) = setup_oauth_app(|_| {}).await;
    let expired_token = "expired-access-token";
    svc.db
        .insert_oauth_token(&routine_server::db::OAuthToken {
            id: uuid::Uuid::new_v4(),
            client_id: "mcp_expired".into(),
            access_token_hash: routine_server::mcp::oauth::sha256_hex(expired_token),
            refresh_token_hash: None,
            scope: "mcp:tools".into(),
            resource: Some("https://home.tail.ts.net/mcp".into()),
            access_expires_at: chrono::Utc::now() - chrono::Duration::seconds(10),
            refresh_expires_at: None,
            revoked_at: None,
            created_at: chrono::Utc::now() - chrono::Duration::hours(2),
        })
        .await
        .unwrap();

    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {expired_token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "ping", "params": {} })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    assert!(resp.headers().get("www-authenticate").is_some());
}

#[tokio::test]
async fn authorize_consent_dom_puts_approve_before_deny_and_rejects_unknown_decision_and_blank_password() {
    let (app, _) = setup_oauth_app(|_| {}).await;
    let redirect = "https://chatgpt.com/cb";
    let client = register_client(
        &app,
        serde_json::json!({ "client_name": "ChatGPT", "redirect_uris": [redirect] }),
    )
    .await;
    let cid = client["client_id"].as_str().unwrap();
    let challenge = pkce_challenge("verifier-8888888888888888888888888888888888888888888");
    let q = form_encode(&[
        ("response_type", "code"),
        ("client_id", cid),
        ("redirect_uri", redirect),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
    ]);
    let get_resp = app
        .clone()
        .oneshot(Request::builder().uri(format!("/oauth/authorize?{q}")).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(get_resp.status(), StatusCode::OK);
    let csrf = extract_csrf_cookie(&get_resp);
    let html = read_text(get_resp).await;
    let approve_pos = html.find(r#"value="approve""#).expect("approve button missing");
    let deny_pos = html.find(r#"value="deny""#).expect("deny button missing");
    assert!(
        approve_pos < deny_pos,
        "approve button must precede deny in DOM so pressing Enter approves"
    );

    // Unknown decision value -> 400 Bad Request (must NOT approve)
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/authorize")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", format!("mcp_oauth_csrf={csrf}"))
                .body(Body::from(form_encode(&[
                    ("csrf_token", &csrf),
                    ("client_id", cid),
                    ("redirect_uri", redirect),
                    ("code_challenge", &challenge),
                    ("code_challenge_method", "S256"),
                    ("decision", "bogus"),
                    ("password", "super-secret-owner-pass"),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    // Server configured with blank mcp_oauth_password must refuse authorization
    let (blank_app, _) = setup_oauth_app(|cfg| {
        cfg.mcp_oauth_password = String::new();
    })
    .await;
    let c2 = register_client(
        &blank_app,
        serde_json::json!({ "client_name": "ChatGPT", "redirect_uris": [redirect] }),
    )
    .await;
    let cid2 = c2["client_id"].as_str().unwrap();
    let q2 = form_encode(&[
        ("response_type", "code"),
        ("client_id", cid2),
        ("redirect_uri", redirect),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
    ]);
    let g2 = blank_app
        .clone()
        .oneshot(Request::builder().uri(format!("/oauth/authorize?{q2}")).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let csrf2 = extract_csrf_cookie(&g2);
    let resp = blank_app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/authorize")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", format!("mcp_oauth_csrf={csrf2}"))
                .body(Body::from(form_encode(&[
                    ("csrf_token", &csrf2),
                    ("client_id", cid2),
                    ("redirect_uri", redirect),
                    ("code_challenge", &challenge),
                    ("code_challenge_method", "S256"),
                    ("decision", "approve"),
                    ("password", ""),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn well_known_handles_uppercase_forwarded_proto_rejects_spoofed_localhost_and_malformed_host() {
    let (app, _) = setup_oauth_app(|cfg| {
        cfg.mcp_public_base_url = None;
    })
    .await;

    // Uppercase X-Forwarded-Proto: HTTPS
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/.well-known/oauth-authorization-server")
                .header("x-forwarded-proto", "HTTPS")
                .header("x-forwarded-host", "nb.tail.ts.net")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(read_json(resp).await["issuer"], "https://nb.tail.ts.net");

    // Host: localhost.evil.com must NOT be treated as loopback http
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/.well-known/oauth-authorization-server")
                .header("host", "localhost.evil.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(read_json(resp).await["issuer"], "https://localhost.evil.com");

    // Malformed Host with quote must NOT inject into WWW-Authenticate
    let resp = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/mcp")
                .header("host", "evil.com\"injected")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    let www_auth = resp.headers()["www-authenticate"].to_str().unwrap();
    assert!(!www_auth.contains("evil.com"));
    assert!(www_auth.contains("http://localhost:8080/.well-known/oauth-protected-resource/mcp"));
}

#[tokio::test]
async fn authorize_post_rate_limits_repeated_wrong_passwords() {
    let (app, _) = setup_oauth_app(|_| {}).await;
    let redirect = "https://chatgpt.com/cb";
    let client = register_client(
        &app,
        serde_json::json!({ "client_name": "ChatGPT", "redirect_uris": [redirect] }),
    )
    .await;
    let cid = client["client_id"].as_str().unwrap();
    let challenge = pkce_challenge("verifier-9999999999999999999999999999999999999999999");
    let q = form_encode(&[
        ("response_type", "code"),
        ("client_id", cid),
        ("redirect_uri", redirect),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
    ]);
    let g = app
        .clone()
        .oneshot(Request::builder().uri(format!("/oauth/authorize?{q}")).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let mut csrf = extract_csrf_cookie(&g);

    for _ in 0..5 {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/oauth/authorize")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .header("cookie", format!("mcp_oauth_csrf={csrf}"))
                    .body(Body::from(form_encode(&[
                        ("csrf_token", &csrf),
                        ("client_id", cid),
                        ("redirect_uri", redirect),
                        ("code_challenge", &challenge),
                        ("code_challenge_method", "S256"),
                        ("decision", "approve"),
                        ("password", "bad-guess"),
                    ])))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
        csrf = extract_csrf_cookie(&resp);
    }

    // 6th attempt within the lockout window -> 429 Too Many Requests
    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/authorize")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", format!("mcp_oauth_csrf={csrf}"))
                .body(Body::from(form_encode(&[
                    ("csrf_token", &csrf),
                    ("client_id", cid),
                    ("redirect_uri", redirect),
                    ("code_challenge", &challenge),
                    ("code_challenge_method", "S256"),
                    ("decision", "approve"),
                    ("password", "super-secret-owner-pass"),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn token_basic_auth_rejects_unencoded_ampersand_truncation() {
    let redirect = "https://vertexaisearch.cloud.google.com/oauth-redirect";
    let (app, _) = setup_oauth_app(|cfg| {
        cfg.mcp_oauth_static_client_id = Some("id1".into());
        cfg.mcp_oauth_static_client_secret = Some("abc".into());
        cfg.mcp_oauth_static_redirect_uris = vec![redirect.into()];
    })
    .await;

    let verifier = "verifier-zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz";
    let code = obtain_auth_code(&app, "id1", redirect, verifier, None).await;

    use base64::Engine;
    let forged_basic = base64::engine::general_purpose::STANDARD.encode("id1:abc&extra");
    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("authorization", format!("Basic {forged_basic}"))
                .body(Body::from(form_encode(&[
                    ("grant_type", "authorization_code"),
                    ("code", &code),
                    ("redirect_uri", redirect),
                    ("code_verifier", verifier),
                ])))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(read_json(resp).await["error"], "invalid_client");
}
