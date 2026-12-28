use anyhow::{Context, Result, bail};
use async_trait::async_trait;
use routine_core::ParsedTimetable;
use serde_json::{Value, json};

use super::{LlmMessage, LlmProvider, LlmTurn, ToolCall, ToolSpec};

/// OpenAI-compatible provider (OpenAI, OpenRouter, DeepSeek, Groq, Ollama).
pub struct OpenAiCompatProvider {
    client: reqwest::Client,
    base_url: String,
    api_key: String,
    model: String,
}

impl OpenAiCompatProvider {
    pub fn new(base_url: String, api_key: String, model: String) -> Self {
        Self {
            client: reqwest::Client::new(),
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key,
            model,
        }
    }
}

#[async_trait]
impl LlmProvider for OpenAiCompatProvider {
    fn provider_name(&self) -> &'static str {
        "openai_compat"
    }

    async fn chat_with_tools(
        &self,
        messages: &[LlmMessage],
        tools: &[ToolSpec],
    ) -> Result<LlmTurn> {
        let mut api_messages = Vec::new();
        for m in messages {
            match m {
                LlmMessage::System(s) => api_messages.push(json!({"role": "system", "content": s})),
                LlmMessage::User(u) => api_messages.push(json!({"role": "user", "content": u})),
                LlmMessage::AssistantText(t) => {
                    api_messages.push(json!({"role": "assistant", "content": t}))
                }
                LlmMessage::AssistantToolCalls(calls) => {
                    let tc: Vec<Value> = calls
                        .iter()
                        .map(|c| {
                            json!({
                                "id": c.id,
                                "type": "function",
                                "function": {
                                    "name": c.name,
                                    "arguments": c.arguments.to_string()
                                }
                            })
                        })
                        .collect();
                    api_messages.push(json!({
                        "role": "assistant",
                        "content": Value::Null,
                        "tool_calls": tc
                    }));
                }
                LlmMessage::ToolResult {
                    call_id, content, ..
                } => {
                    api_messages.push(json!({
                        "role": "tool",
                        "tool_call_id": call_id,
                        "content": content
                    }));
                }
            }
        }

        let api_tools: Vec<Value> = tools
            .iter()
            .map(|t| {
                json!({
                    "type": "function",
                    "function": {
                        "name": t.name,
                        "description": t.description,
                        "parameters": t.parameters
                    }
                })
            })
            .collect();

        let mut body = json!({
            "model": self.model,
            "messages": api_messages,
            "temperature": 0.2
        });
        if !api_tools.is_empty() {
            body["tools"] = Value::Array(api_tools);
        }

        let mut req = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .json(&body);
        if !self.api_key.is_empty() {
            req = req.bearer_auth(&self.api_key);
        }

        let resp = req.send().await.context("falha ao chamar provider OpenAI-compat")?;
        let status = resp.status();
        let payload: Value = resp.json().await?;
        if !status.is_success() {
            bail!("OpenAI-compat HTTP {}: {}", status, payload);
        }

        let msg = &payload["choices"][0]["message"];
        if let Some(calls) = msg.get("tool_calls").and_then(|v| v.as_array())
            && !calls.is_empty()
        {
            let parsed_calls = calls
                .iter()
                .map(|c| {
                    let id = c["id"].as_str().unwrap_or_default().to_string();
                    let name = c["function"]["name"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string();
                    let args_str = c["function"]["arguments"].as_str().unwrap_or("{}");
                    let arguments = serde_json::from_str(args_str).unwrap_or_else(|_| json!({}));
                    ToolCall {
                        id,
                        name,
                        arguments,
                        thought_signature: None,
                    }
                })
                .collect();
            return Ok(LlmTurn::ToolCalls(parsed_calls));
        }

        let text = msg["content"].as_str().unwrap_or_default().to_string();
        Ok(LlmTurn::Text(text))
    }

    async fn extract_schedule_from_pdf(
        &self,
        _pdf_bytes: &[u8],
        _hint: Option<&str>,
    ) -> Result<ParsedTimetable> {
        bail!(
            "Extração multimodal de PDF nativa requer LLM_PROVIDER=gemini (ou pré-extração de texto para providers OpenAI-compat)."
        )
    }
}
