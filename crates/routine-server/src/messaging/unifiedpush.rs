use anyhow::{Context, Result, bail};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use tracing::{info, warn};
use url::Url;
use uuid::Uuid;

use crate::config::AppConfig;
use crate::db::Database;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnifiedPushPayload {
    pub kind: String,
    pub title: String,
    pub body: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block_id: Option<Uuid>,
    pub priority: u8,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct UnifiedPushDispatchReport {
    pub sent: usize,
    pub removed_stale: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

pub fn validate_endpoint_url(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        bail!("endpoint UnifiedPush inválido");
    }
    let parsed = Url::parse(trimmed).context("endpoint UnifiedPush não é uma URL válida")?;
    if !matches!(parsed.scheme(), "http" | "https") {
        bail!("endpoint UnifiedPush deve usar http:// ou https://");
    }
    if parsed.host_str().is_none() {
        bail!("endpoint UnifiedPush sem host");
    }
    Ok(trimmed.to_string())
}

/// Rewrites an endpoint matching `public_base_url` to `internal_base_url` (e.g. Docker internal `http://ntfy`),
/// preserving path and query (`?up=1`).
pub fn rewrite_matching_origin(
    endpoint: &str,
    public_base_url: Option<&str>,
    internal_base_url: &str,
) -> Option<String> {
    let internal = internal_base_url.trim().trim_end_matches('/');
    let public = public_base_url?.trim().trim_end_matches('/');
    if internal.is_empty() || public.is_empty() {
        return None;
    }
    let rest = endpoint.strip_prefix(public)?;
    if !rest.is_empty() && !rest.starts_with('/') && !rest.starts_with('?') {
        return None;
    }
    Some(format!("{internal}{rest}"))
}

/// Builds a Docker-internal fallback URL for ntfy UnifiedPush endpoints (`.../<topic>?up=1`)
/// when the phone registered a Tailscale/LAN address that cannot be reached from inside the container.
pub fn ntfy_internal_fallback_url(endpoint: &str, internal_base_url: &str) -> Option<String> {
    let internal = internal_base_url.trim().trim_end_matches('/');
    if internal.is_empty() {
        return None;
    }
    let parsed = Url::parse(endpoint).ok()?;
    let is_ntfy_up = parsed
        .query_pairs()
        .any(|(k, v)| (k == "up" || k == "unifiedpush") && (v == "1" || v.eq_ignore_ascii_case("true")));
    if !is_ntfy_up {
        return None;
    }
    let internal_parsed = Url::parse(internal).ok()?;
    if parsed.host_str() == internal_parsed.host_str() && parsed.port_or_known_default() == internal_parsed.port_or_known_default() {
        return None;
    }
    let mut rebuilt = format!("{internal}{}", parsed.path());
    if let Some(q) = parsed.query() {
        rebuilt.push('?');
        rebuilt.push_str(q);
    }
    Some(rebuilt)
}

#[derive(Debug)]
enum SendOutcome {
    Delivered,
    Gone,
}

async fn post_once(
    client: &reqwest::Client,
    url: &str,
    body_json: &str,
    bearer_token: Option<&str>,
) -> std::result::Result<SendOutcome, reqwest::Error> {
    let mut req = client
        .post(url)
        .header("Content-Type", "text/plain; charset=utf-8")
        .header("TTL", "86400")
        .body(body_json.to_string());
    if let Some(tok) = bearer_token.filter(|t| !t.trim().is_empty()) {
        req = req.bearer_auth(tok.trim());
    }
    let resp = req.send().await?;
    let status = resp.status();
    if status.is_success() {
        return Ok(SendOutcome::Delivered);
    }
    if matches!(status, StatusCode::NOT_FOUND | StatusCode::GONE) {
        return Ok(SendOutcome::Gone);
    }
    // Surface non-success HTTP errors as reqwest status errors
    resp.error_for_status()?;
    Ok(SendOutcome::Delivered)
}

pub async fn send_to_endpoint(
    config: &AppConfig,
    endpoint: &str,
    payload: &UnifiedPushPayload,
) -> Result<bool> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()?;
    let body_json = serde_json::to_string(payload)?;
    let ntfy_token = (!config.ntfy_token.trim().is_empty()).then_some(config.ntfy_token.as_str());

    if let Some(rewritten) = rewrite_matching_origin(
        endpoint,
        config.ntfy_public_base_url.as_deref(),
        &config.ntfy_base_url,
    ) {
        return match post_once(&client, &rewritten, &body_json, ntfy_token).await {
            Ok(SendOutcome::Delivered) => Ok(true),
            Ok(SendOutcome::Gone) => Ok(false),
            Err(e) => bail!("UnifiedPush HTTP falhou em {rewritten}: {e}"),
        };
    }

    match post_once(&client, endpoint, &body_json, None).await {
        Ok(SendOutcome::Delivered) => Ok(true),
        Ok(SendOutcome::Gone) => Ok(false),
        Err(first_err) => {
            if let Some(fallback) = ntfy_internal_fallback_url(endpoint, &config.ntfy_base_url) {
                warn!(
                    "UnifiedPush direto falhou em {endpoint} ({first_err}); tentando ntfy interno em {fallback}"
                );
                match post_once(&client, &fallback, &body_json, ntfy_token).await {
                    Ok(SendOutcome::Delivered) => return Ok(true),
                    Ok(SendOutcome::Gone) => return Ok(false),
                    Err(fallback_err) => {
                        bail!(
                            "UnifiedPush falhou direto ({first_err}) e no fallback interno ({fallback_err})"
                        );
                    }
                }
            }
            bail!("UnifiedPush falhou em {endpoint}: {first_err}");
        }
    }
}

pub async fn dispatch_to_all(
    db: &Database,
    config: &AppConfig,
    payload: &UnifiedPushPayload,
) -> Result<UnifiedPushDispatchReport> {
    let subs = db.list_push_subscriptions().await?;
    let mut report = UnifiedPushDispatchReport::default();

    for sub in subs {
        match send_to_endpoint(config, &sub.endpoint, payload).await {
            Ok(true) => {
                report.sent += 1;
                info!("sent UnifiedPush notification to {}", sub.endpoint);
            }
            Ok(false) => {
                report.removed_stale += 1;
                warn!(
                    "removing stale UnifiedPush endpoint (404/410): {}",
                    sub.endpoint
                );
                let _ = db.delete_push_subscription(&sub.endpoint).await;
            }
            Err(e) => {
                report.failed += 1;
                let msg = format!("{}: {e}", sub.endpoint);
                warn!("UnifiedPush delivery error: {msg}");
                report.errors.push(msg);
            }
        }
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::Router;
    use axum::extract::State;
    use axum::http::{HeaderMap, StatusCode};
    use axum::routing::post;

    use super::{
        UnifiedPushPayload, dispatch_to_all, ntfy_internal_fallback_url, rewrite_matching_origin,
        validate_endpoint_url,
    };
    use crate::config::AppConfig;
    use crate::db::Database;

    fn sample_cfg(ntfy_base: String) -> AppConfig {
        AppConfig {
            bind_addr: "127.0.0.1:0".into(),
            database_url: "sqlite::memory:".into(),
            api_auth_token: "t".into(),
            mcp_auth_token: "t".into(),
            mcp_public_base_url: None,
            mcp_oauth_password: "p".into(),
            mcp_allow_static_token: false,
            mcp_oauth_static_client_id: None,
            mcp_oauth_static_client_secret: None,
            mcp_oauth_static_redirect_uris: vec![],
            local_tz_offset_minutes: -180,
            llm_provider: "mock".into(),
            gemini_api_key: String::new(),
            gemini_model: String::new(),
            openai_compat_base_url: String::new(),
            openai_compat_api_key: String::new(),
            openai_compat_model: String::new(),
            notification_provider: "ntfy".into(),
            ntfy_base_url: ntfy_base,
            ntfy_public_base_url: None,
            ntfy_topic: String::new(),
            ntfy_token: String::new(),
            waha_base_url: String::new(),
            waha_session: "default".into(),
            waha_api_key: String::new(),
            waha_webhook_secret: String::new(),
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

    #[test]
    fn validates_and_rewrites_unifiedpush_urls() {
        assert!(validate_endpoint_url("https://ntfy.sh/up123?up=1").is_ok());
        assert!(validate_endpoint_url("ftp://bad.example/up123").is_err());

        assert_eq!(
            rewrite_matching_origin(
                "https://home.tail.ts.net:10000/upAbc?up=1",
                Some("https://home.tail.ts.net:10000/"),
                "http://ntfy"
            ),
            Some("http://ntfy/upAbc?up=1".to_string())
        );

        assert_eq!(
            ntfy_internal_fallback_url("http://100.64.0.5:2586/upXYZ?up=1", "http://ntfy"),
            Some("http://ntfy/upXYZ?up=1".to_string())
        );
        assert_eq!(
            ntfy_internal_fallback_url("https://push.example.org/non-ntfy", "http://ntfy"),
            None
        );
    }

    #[tokio::test]
    async fn dispatches_raw_utf8_json_and_prunes_gone_endpoints() {
        let received = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
        let app = Router::new()
            .route(
                "/up-live",
                post(
                    |State(rx): State<Arc<Mutex<Vec<(String, String)>>>>,
                     headers: HeaderMap,
                     body: String| async move {
                        let ttl = headers
                            .get("ttl")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or_default()
                            .to_string();
                        rx.lock().unwrap().push((ttl, body));
                        StatusCode::OK
                    },
                ),
            )
            .route("/up-gone", post(|| async { StatusCode::GONE }))
            .with_state(received.clone());

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let db = Database::connect("sqlite::memory:").await.unwrap();
        let live_url = format!("http://{addr}/up-live?up=1");
        let gone_url = format!("http://{addr}/up-gone?up=1");
        db.upsert_push_subscription(&live_url, "Phone 1")
            .await
            .unwrap();
        db.upsert_push_subscription(&gone_url, "Old Phone")
            .await
            .unwrap();

        let cfg = sample_cfg(String::new());
        let payload = UnifiedPushPayload {
            kind: "reminder".into(),
            title: "Em 15 min: Cálculo II".into(),
            body: "Sala B12".into(),
            block_id: None,
            priority: 4,
        };

        let report = dispatch_to_all(&db, &cfg, &payload).await.unwrap();
        server_task.abort();

        assert_eq!(report.sent, 1);
        assert_eq!(report.removed_stale, 1);
        assert_eq!(report.failed, 0);

        let remaining = db.list_push_subscriptions().await.unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].endpoint, live_url);

        let captured = received.lock().unwrap();
        assert_eq!(captured.len(), 1);
        assert_eq!(captured[0].0, "86400");
        let parsed: UnifiedPushPayload = serde_json::from_str(&captured[0].1).unwrap();
        assert_eq!(parsed.title, "Em 15 min: Cálculo II");
        assert_eq!(parsed.body, "Sala B12");
    }
}
