use anyhow::{Context, Result, bail};
use async_trait::async_trait;
use serde::{Deserialize, Deserializer};
use serde_json::json;

fn deserialize_null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    T: Default + Deserialize<'de>,
    D: Deserializer<'de>,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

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
        let resolved = resolve_media_url(&self.base_url, media_url);
        let mut req = self.client.get(&resolved);
        if !self.api_key.is_empty() {
            req = req.header("X-Api-Key", &self.api_key);
        }
        let resp = req
            .send()
            .await
            .with_context(|| format!("falha ao baixar mídia do WAHA ({resolved})"))?;
        if !resp.status().is_success() {
            bail!("WAHA download_media HTTP {} ({resolved})", resp.status());
        }
        Ok(resp.bytes().await?.to_vec())
    }
}

/// Rewrites loopback media URLs emitted by WAHA (e.g. `http://localhost:3000/api/files/...`)
/// to `self.base_url` (e.g. `http://waha:3000/api/files/...`) so container-to-container downloads work.
pub fn resolve_media_url(base_url: &str, media_url: &str) -> String {
    let base = base_url.trim_end_matches('/');
    let trimmed = media_url.trim();
    if let Some(after_scheme) = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
    {
        let (host_port, rest) = match after_scheme.find('/') {
            Some(idx) => (&after_scheme[..idx], &after_scheme[idx..]),
            None => (after_scheme, ""),
        };
        let host = host_port.split(':').next().unwrap_or("");
        if matches!(host, "localhost" | "127.0.0.1" | "0.0.0.0") {
            return format!("{base}{rest}");
        }
        return trimmed.to_string();
    }
    format!("{base}/{}", trimmed.trim_start_matches('/'))
}

#[derive(Debug, Deserialize)]
pub struct WahaWebhookEvent {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub event: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub session: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub payload: WahaMessagePayload,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WahaMessagePayload {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub from: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub from_me: bool,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub body: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub has_media: bool,
    #[serde(default)]
    pub media: Option<WahaMedia>,
}

#[derive(Debug, Deserialize)]
pub struct WahaMedia {
    pub url: Option<String>,
    pub mimetype: Option<String>,
    pub filename: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::resolve_media_url;

    #[test]
    fn rewrites_loopback_waha_media_url_to_configured_base_url() {
        assert_eq!(
            resolve_media_url(
                "http://waha:3000",
                "http://localhost:3000/api/files/wpp/A5B6.pdf"
            ),
            "http://waha:3000/api/files/wpp/A5B6.pdf"
        );
        assert_eq!(
            resolve_media_url("http://waha:3000/", "/api/files/wpp/A5B6.pdf"),
            "http://waha:3000/api/files/wpp/A5B6.pdf"
        );
        assert_eq!(
            resolve_media_url(
                "http://waha:3000",
                "https://cdn.example.com/files/doc.pdf"
            ),
            "https://cdn.example.com/files/doc.pdf"
        );
    }
}
