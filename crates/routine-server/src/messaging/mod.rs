pub mod ntfy;
pub mod unifiedpush;
pub mod waha;

use std::sync::Arc;

use anyhow::{Result, bail};
use async_trait::async_trait;

use crate::config::AppConfig;

#[async_trait]
pub trait MessagingChannel: Send + Sync {
    async fn send_text(&self, chat_id: &str, text: &str) -> Result<()>;

    async fn send_notification(
        &self,
        target: &str,
        _title: &str,
        body: &str,
        _priority: Option<u8>,
        _tags: &[&str],
    ) -> Result<()> {
        self.send_text(target, body).await
    }

    async fn download_media(&self, media_url: &str) -> Result<Vec<u8>>;
}

pub struct NoopMessenger;

#[async_trait]
impl MessagingChannel for NoopMessenger {
    async fn send_text(&self, _chat_id: &str, _text: &str) -> Result<()> {
        Ok(())
    }

    async fn download_media(&self, _media_url: &str) -> Result<Vec<u8>> {
        bail!("canal de mensagens desativado (NOTIFICATION_PROVIDER=none)")
    }
}

pub fn build_messaging_channel(config: &AppConfig) -> Arc<dyn MessagingChannel> {
    match config.notification_provider.trim().to_ascii_lowercase().as_str() {
        "waha" => Arc::new(waha::WahaClient::new(
            config.waha_base_url.clone(),
            config.waha_session.clone(),
            config.waha_api_key.clone(),
        )),
        "none" | "disabled" => Arc::new(NoopMessenger),
        _ => Arc::new(ntfy::NtfyClient::new(
            config.ntfy_base_url.clone(),
            config.ntfy_token.clone(),
        )),
    }
}
