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

        let mut system_parts = Vec::new();
        let mut contents = Vec::new();

        for m in messages {
            match m {
                LlmMessage::System(s) => system_parts.push(json!({ "text": s })),
                LlmMessage::User(u) => contents.push(json!({
                    "role": "user",
                    "parts": [{ "text": u }]
                })),
                LlmMessage::AssistantText(t) => contents.push(json!({
                    "role": "model",
                    "parts": [{ "text": t }]
                })),
                LlmMessage::AssistantToolCalls(calls) => {
                    let parts: Vec<Value> = calls
                        .iter()
                        .map(|c| {
                            json!({
                                "functionCall": {
                                    "name": c.name,
                                    "args": c.arguments
                                }
                            })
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
                    contents.push(json!({
                        "role": "user",
                        "parts": [{
                            "functionResponse": {
                                "name": name,
                                "response": { "output": parsed }
                            }
                        }]
                    }));
                }
            }
        }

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
                tool_calls.push(ToolCall {
                    id: Uuid::new_v4().to_string(),
                    name,
                    arguments: args,
                });
            } else if let Some(t) = part.get("text").and_then(|v| v.as_str()) {
                text_chunks.push(t.to_string());
            }
        }

        if !tool_calls.is_empty() {
            Ok(LlmTurn::ToolCalls(tool_calls))
        } else {
            Ok(LlmTurn::Text(text_chunks.join("\n").trim().to_string()))
        }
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
