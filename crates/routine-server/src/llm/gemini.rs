use anyhow::{Context, Result, bail};
use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use routine_core::ParsedTimetable;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{LlmMessage, LlmProvider, LlmTurn, ToolCall, ToolSpec};

pub struct GeminiProvider {
    client: reqwest::Client,
    api_key: String,
    model: String,
}

impl GeminiProvider {
    pub fn new(api_key: String, model: String) -> Self {
        Self {
            client: reqwest::Client::new(),
            api_key,
            model,
        }
    }

    fn endpoint(&self) -> String {
        format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
            self.model, self.api_key
        )
    }
}

#[async_trait]
impl LlmProvider for GeminiProvider {
    fn provider_name(&self) -> &'static str {
        "gemini"
    }

    async fn chat_with_tools(
        &self,
        messages: &[LlmMessage],
        tools: &[ToolSpec],
    ) -> Result<LlmTurn> {
        if self.api_key.trim().is_empty() {
            bail!("GEMINI_API_KEY não configurada no ambiente (.env)");
        }

        let (system_parts, contents) = build_gemini_contents(messages);

        let declarations: Vec<Value> = tools
            .iter()
            .map(|t| {
                json!({
                    "name": t.name,
                    "description": t.description,
                    "parameters": t.parameters
                })
            })
            .collect();

        let mut body = json!({
            "contents": contents,
            "generationConfig": {
                "temperature": 0.2
            }
        });

        if !system_parts.is_empty() {
            body["systemInstruction"] = json!({ "parts": system_parts });
        }
        if !declarations.is_empty() {
            body["tools"] = json!([{ "functionDeclarations": declarations }]);
        }

        let resp = self
            .client
            .post(self.endpoint())
            .json(&body)
            .send()
            .await
            .context("falha ao chamar Gemini API")?;

        let status = resp.status();
        let payload: Value = resp.json().await.context("resposta inválida do Gemini")?;
        if !status.is_success() {
            bail!("Gemini HTTP {}: {}", status, payload);
        }

        Ok(parse_gemini_turn(&payload))
    }

    async fn extract_schedule_from_pdf(
        &self,
        pdf_bytes: &[u8],
        hint: Option<&str>,
    ) -> Result<ParsedTimetable> {
        if self.api_key.trim().is_empty() {
            bail!("GEMINI_API_KEY não configurada no ambiente (.env)");
        }

        let encoded = STANDARD.encode(pdf_bytes);
        let extra = hint.unwrap_or("Nenhum contexto adicional.");
        let prompt = format!(
            r#"Você é um extrator preciso de grades horárias universitárias brasileiras.
Analise o PDF em anexo e retorne EXCLUSIVAMENTE um JSON válido seguindo exatamente esta estrutura:
{{
  "semester_label": "string opcional (ex: 2026/1)",
  "courses": [
    {{
      "code": "código da disciplina (ex: COMP401)",
      "name": "nome completo da disciplina",
      "professor": "nome do professor se constar, senão string vazia",
      "room": "sala/bloco se constar, senão string vazia",
      "total_semester_classes": 60,
      "max_absence_percent": 0.25,
      "sessions": [
        {{
          "weekday": 0,
          "start_hhmm": "19:00",
          "end_hhmm": "21:00",
          "absence_weight": 2
        }}
      ]
    }}
  ],
  "warnings": ["avisos sobre campos ambíguos ou estimados"]
}}
Regras:
- weekday: 0=Segunda, 1=Terça, 2=Quarta, 3=Quinta, 4=Sexta, 5=Sábado, 6=Domingo.
- start_hhmm e end_hhmm sempre no formato 24h "HH:MM".
- Se a carga horária (ex: 60h ou 30h) aparecer no PDF, use-a em total_semester_classes; caso contrário estime 60 para 4h/semana ou 30 para 2h/semana e registre em warnings.
- Contexto adicional do usuário: {extra}"#
        );

        let body = json!({
            "contents": [{
                "role": "user",
                "parts": [
                    { "text": prompt },
                    {
                        "inlineData": {
                            "mimeType": "application/pdf",
                            "data": encoded
                        }
                    }
                ]
            }],
            "generationConfig": {
                "temperature": 0.1,
                "responseMimeType": "application/json"
            }
        });

        let resp = self
            .client
            .post(self.endpoint())
            .json(&body)
            .send()
            .await
            .context("falha ao enviar PDF ao Gemini")?;

        let status = resp.status();
        let payload: Value = resp.json().await.context("resposta JSON inválida do Gemini")?;
        if !status.is_success() {
            bail!("Gemini PDF HTTP {}: {}", status, payload);
        }

        let raw_json = payload["candidates"][0]["content"]["parts"][0]["text"]
            .as_str()
            .context("Gemini não retornou texto JSON para o PDF")?;

        let cleaned = strip_markdown_fences(raw_json);
        let parsed: ParsedTimetable = serde_json::from_str(cleaned)
            .with_context(|| format!("falha ao desserializar ParsedTimetable: {cleaned}"))?;
        Ok(parsed)
    }
}

fn build_gemini_contents(messages: &[LlmMessage]) -> (Vec<Value>, Vec<Value>) {
    let mut system_parts = Vec::new();
    let mut contents: Vec<Value> = Vec::new();
    let mut pending_tool_responses: Vec<Value> = Vec::new();

    let flush_tool_responses = |pending: &mut Vec<Value>, contents: &mut Vec<Value>| {
        if !pending.is_empty() {
            contents.push(json!({
                "role": "user",
                "parts": std::mem::take(pending)
            }));
        }
    };

    for m in messages {
        match m {
            LlmMessage::System(s) => system_parts.push(json!({ "text": s })),
            LlmMessage::User(u) => {
                flush_tool_responses(&mut pending_tool_responses, &mut contents);
                contents.push(json!({
                    "role": "user",
                    "parts": [{ "text": u }]
                }));
            }
            LlmMessage::AssistantText(t) => {
                flush_tool_responses(&mut pending_tool_responses, &mut contents);
                contents.push(json!({
                    "role": "model",
                    "parts": [{ "text": t }]
                }));
            }
            LlmMessage::AssistantToolCalls(calls) => {
                flush_tool_responses(&mut pending_tool_responses, &mut contents);
                let parts: Vec<Value> = calls
                    .iter()
                    .enumerate()
                    .map(|(idx, c)| {
                        let mut part = json!({
                            "functionCall": {
                                "name": c.name,
                                "args": c.arguments
                            }
                        });
                        if let Some(sig) = &c.thought_signature {
                            part["thoughtSignature"] = json!(sig);
                        } else if idx == 0 {
                            part["thoughtSignature"] = json!("skip_thought_signature_validator");
                        }
                        part
                    })
                    .collect();
                contents.push(json!({
                    "role": "model",
                    "parts": parts
                }));
            }
            LlmMessage::ToolResult { name, content, .. } => {
                let parsed: Value = serde_json::from_str(content)
                    .unwrap_or_else(|_| json!({ "result": content }));
                pending_tool_responses.push(json!({
                    "functionResponse": {
                        "name": name,
                        "response": { "output": parsed }
                    }
                }));
            }
        }
    }

    flush_tool_responses(&mut pending_tool_responses, &mut contents);
    (system_parts, contents)
}

fn parse_gemini_turn(payload: &Value) -> LlmTurn {
    let parts = payload["candidates"][0]["content"]["parts"]
        .as_array()
        .cloned()
        .unwrap_or_default();

    let mut tool_calls = Vec::new();
    let mut text_chunks = Vec::new();

    for part in parts {
        if let Some(fc) = part.get("functionCall") {
            let name = fc["name"].as_str().unwrap_or_default().to_string();
            let args = fc.get("args").cloned().unwrap_or_else(|| json!({}));
            let thought_signature = part
                .get("thoughtSignature")
                .or_else(|| part.get("thought_signature"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            tool_calls.push(ToolCall {
                id: Uuid::new_v4().to_string(),
                name,
                arguments: args,
                thought_signature,
            });
        } else if let Some(t) = part.get("text").and_then(|v| v.as_str()) {
            // Skip internal thought text parts (`thought: true`) if returned
            if !part.get("thought").and_then(|v| v.as_bool()).unwrap_or(false) {
                text_chunks.push(t.to_string());
            }
        }
    }

    if !tool_calls.is_empty() {
        LlmTurn::ToolCalls(tool_calls)
    } else {
        LlmTurn::Text(text_chunks.join("\n").trim().to_string())
    }
}

fn strip_markdown_fences(s: &str) -> &str {
    let trimmed = s.trim();
    if let Some(rest) = trimmed.strip_prefix("```json") {
        rest.trim().strip_suffix("```").unwrap_or(rest).trim()
    } else if let Some(rest) = trimmed.strip_prefix("```") {
        rest.trim().strip_suffix("```").unwrap_or(rest).trim()
    } else {
        trimmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_thought_signature_and_groups_parallel_function_responses() {
        let raw_resp = json!({
            "candidates": [{
                "content": {
                    "role": "model",
                    "parts": [
                        {
                            "thoughtSignature": "SIG_ABC_123==",
                            "functionCall": { "name": "approve_proposal", "args": { "proposal_id": "1" } }
                        },
                        {
                            "functionCall": { "name": "reschedule_horizon", "args": { "horizon_days": 7 } }
                        }
                    ]
                }
            }]
        });

        let turn = parse_gemini_turn(&raw_resp);
        let LlmTurn::ToolCalls(calls) = turn else {
            panic!("expected tool calls");
        };
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].thought_signature.as_deref(), Some("SIG_ABC_123=="));
        assert_eq!(calls[1].thought_signature, None);

        let msgs = vec![
            LlmMessage::User("pode aprovar".into()),
            LlmMessage::AssistantToolCalls(calls.clone()),
            LlmMessage::ToolResult {
                call_id: calls[0].id.clone(),
                name: calls[0].name.clone(),
                content: "{\"ok\":true}".into(),
            },
            LlmMessage::ToolResult {
                call_id: calls[1].id.clone(),
                name: calls[1].name.clone(),
                content: "{\"ok\":true}".into(),
            },
        ];

        let (_sys, contents) = build_gemini_contents(&msgs);
        assert_eq!(contents.len(), 3);
        assert_eq!(contents[1]["parts"][0]["thoughtSignature"], "SIG_ABC_123==");
        assert!(contents[1]["parts"][1].get("thoughtSignature").is_none());
        // Both functionResponse parts coalesced into a single user turn
        assert_eq!(contents[2]["parts"].as_array().unwrap().len(), 2);
    }
}
