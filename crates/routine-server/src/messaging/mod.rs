pub mod waha;

use anyhow::Result;
use async_trait::async_trait;

#[async_trait]
pub trait MessagingChannel: Send + Sync {
    async fn send_text(&self, chat_id: &str, text: &str) -> Result<()>;
    async fn download_media(&self, media_url: &str) -> Result<Vec<u8>>;
}
