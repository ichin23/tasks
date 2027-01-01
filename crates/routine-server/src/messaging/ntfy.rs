use anyhow::{Context, Result, bail};
use async_trait::async_trait;
use serde::Serialize;

use super::MessagingChannel;

#[derive(Clone)]
pub struct NtfyClient {
    client: reqwest::Client,
    base_url: String,
    token: String,
}

#[derive(Debug, Serialize)]
struct NtfyPublishPayload<'a> {
    topic: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    title: &'a str,
    message: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    priority: Option<u8>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tags: Vec<&'a str>,
}

impl NtfyClient {
    pub fn new(base_url: String, token: String) -> Self {
        Self {
            client: reqwest::Client::new(),
            base_url: base_url.trim().trim_end_matches('/').to_string(),
            token: token.trim().to_string(),
        }
    }
}

#[async_trait]
impl MessagingChannel for NtfyClient {
    async fn send_text(&self, target: &str, text: &str) -> Result<()> {
        self.send_notification(target, "Routine Agent", text, None, &[])
            .await
    }

    async fn send_notification(
        &self,
        target: &str,
        title: &str,
        body: &str,
        priority: Option<u8>,
        tags: &[&str],
    ) -> Result<()> {
        let topic = target.trim();
        if topic.is_empty() || self.base_url.is_empty() {
            return Ok(());
        }

        let payload = NtfyPublishPayload {
            topic,
            title: title.trim(),
            message: body,
            priority: priority.map(|p| p.clamp(1, 5)),
            tags: tags
                .iter()
                .copied()
                .filter(|t| !t.trim().is_empty())
                .collect(),
        };

        let mut req = self.client.post(&self.base_url).json(&payload);
        if !self.token.is_empty() {
            req = req.bearer_auth(&self.token);
        }

        let resp = req
            .send()
            .await
            .with_context(|| format!("falha ao enviar push via ntfy ({})", self.base_url))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let err_body = resp.text().await.unwrap_or_default();
            bail!("ntfy publish HTTP {status}: {err_body}");
        }
        Ok(())
    }

    async fn download_media(&self, _media_url: &str) -> Result<Vec<u8>> {
        bail!("ntfy não suporta download de mídia")
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::Router;
    use axum::extract::State;
    use axum::http::{HeaderMap, StatusCode};
    use axum::routing::post;
    use serde_json::Value;

    use super::NtfyClient;
    use crate::messaging::MessagingChannel;

    #[derive(Default)]
    struct Captured {
        auth: Option<String>,
        body: Option<Value>,
    }

    #[tokio::test]
    async fn publishes_utf8_json_payload_with_bearer_token() {
        let captured = Arc::new(Mutex::new(Captured::default()));
        let app = Router::new()
            .route(
                "/",
                post(
                    |State(cap): State<Arc<Mutex<Captured>>>,
                     headers: HeaderMap,
                     axum::Json(body): axum::Json<Value>| async move {
                        let mut guard = cap.lock().unwrap();
                        guard.auth = headers
                            .get("authorization")
                            .and_then(|v| v.to_str().ok())
                            .map(|s| s.to_string());
                        guard.body = Some(body);
                        StatusCode::OK
                    },
                ),
            )
            .with_state(captured.clone());

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let client = NtfyClient::new(format!("http://{addr}/"), "tk_secret123".into());
        client
            .send_notification(
                "routine-p2-secret",
                "⏰ Em 15 min: Revisão de Cálculo",
                "Prepare o caderno",
                Some(4),
                &["alarm_clock", "books"],
            )
            .await
            .unwrap();

        server_task.abort();

        let guard = captured.lock().unwrap();
        assert_eq!(guard.auth.as_deref(), Some("Bearer tk_secret123"));
        let body = guard.body.as_ref().expect("expected JSON payload");
        assert_eq!(body["topic"], "routine-p2-secret");
        assert_eq!(body["title"], "⏰ Em 15 min: Revisão de Cálculo");
        assert_eq!(body["message"], "Prepare o caderno");
        assert_eq!(body["priority"], 4);
        assert_eq!(body["tags"], serde_json::json!(["alarm_clock", "books"]));
    }

    #[tokio::test]
    async fn skips_publish_when_topic_is_empty() {
        let client = NtfyClient::new("http://127.0.0.1:1".into(), String::new());
        client
            .send_notification("   ", "Title", "Body", Some(3), &[])
            .await
            .unwrap();
    }
}
