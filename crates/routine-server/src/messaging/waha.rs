use anyhow::{Context, Result, bail};
use async_trait::async_trait;
use serde::Deserialize;
use serde_json::json;

use super::MessagingChannel;

#[derive(Clone)]
pub struct WahaClient {
    client: reqwest::Client,
    base_url: String,
    session: String,
    api_key: String,
}

impl WahaClient {
    pub fn new(base_url: String, session: String, api_key: String) -> Self {
        Self {
            client: reqwest::Client::new(),
            base_url: base_url.trim_end_matches('/').to_string(),
            session,
            api_key,
        }
    }
}

#[async_trait]
impl MessagingChannel for WahaClient {
    async fn send_text(&self, chat_id: &str, text: &str) -> Result<()> {
        if chat_id.trim().is_empty() {
            return Ok(());
        }
        let url = format!("{}/api/sendText", self.base_url);
        let mut req = self.client.post(&url).json(&json!({
            "session": self.session,
            "chatId": chat_id,
            "text": text
        }));
        if !self.api_key.is_empty() {
            req = req.header("X-Api-Key", &self.api_key);
        }
        let resp = req.send().await.context("falha ao enviar mensagem via WAHA")?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            bail!("WAHA sendText HTTP {status}: {body}");
        }
        Ok(())
    }

    async fn download_media(&self, media_url: &str) -> Result<Vec<u8>> {
        let resolved = if media_url.starts_with("http://") || media_url.starts_with("https://") {
            media_url.to_string()
        } else {
            format!("{}/{}", self.base_url, media_url.trim_start_matches('/'))
        };
        let mut req = self.client.get(&resolved);
        if !self.api_key.is_empty() {
            req = req.header("X-Api-Key", &self.api_key);
        }
        let resp = req.send().await.context("falha ao baixar mídia do WAHA")?;
        if !resp.status().is_success() {
            bail!("WAHA download_media HTTP {}", resp.status());
        }
        Ok(resp.bytes().await?.to_vec())
    }
}

#[derive(Debug, Deserialize)]
pub struct WahaWebhookEvent {
    pub event: String,
    #[serde(default)]
    pub payload: WahaMessagePayload,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WahaMessagePayload {
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub from_me: bool,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub has_media: bool,
    pub media: Option<WahaMedia>,
}

#[derive(Debug, Deserialize)]
pub struct WahaMedia {
    pub url: Option<String>,
    pub mimetype: Option<String>,
    pub filename: Option<String>,
}
