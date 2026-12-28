pub mod gemini;
pub mod openai_compat;

use std::sync::Arc;

use anyhow::Result;
use async_trait::async_trait;
use routine_core::ParsedTimetable;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::AppConfig;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
    #[serde(default)]
    pub thought_signature: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LlmMessage {
    System(String),
    User(String),
    AssistantText(String),
    AssistantToolCalls(Vec<ToolCall>),
    ToolResult {
        call_id: String,
        name: String,
        content: String,
    },
}

#[derive(Debug, Clone)]
pub enum LlmTurn {
    Text(String),
    ToolCalls(Vec<ToolCall>),
}

#[async_trait]
pub trait LlmProvider: Send + Sync {
    fn provider_name(&self) -> &'static str;

    async fn chat_with_tools(
        &self,
        messages: &[LlmMessage],
        tools: &[ToolSpec],
    ) -> Result<LlmTurn>;

    async fn extract_schedule_from_pdf(
        &self,
        pdf_bytes: &[u8],
        hint: Option<&str>,
    ) -> Result<ParsedTimetable>;
}

pub fn build_llm_provider(config: &AppConfig) -> Arc<dyn LlmProvider> {
    match config.llm_provider.to_lowercase().as_str() {
        "openai_compat" | "openai" | "ollama" => {
            Arc::new(openai_compat::OpenAiCompatProvider::new(
                config.openai_compat_base_url.clone(),
                config.openai_compat_api_key.clone(),
                config.openai_compat_model.clone(),
            ))
        }
        _ => Arc::new(gemini::GeminiProvider::new(
            config.gemini_api_key.clone(),
            config.gemini_model.clone(),
        )),
    }
}
