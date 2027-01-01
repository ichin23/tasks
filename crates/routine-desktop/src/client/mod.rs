use anyhow::{Context, Result, anyhow};
use futures_util::StreamExt;
use reqwest::multipart::{Form, Part};
use routine_core::api::{
    ChatMessageDto, ChatRequest, ChatResponse, CreateProjectRequest, CreateTaskRequest,
    ScheduleOverview, SseEvent, UpsertHabitRequest,
};
use routine_core::settings::AppSettings;
use routine_core::{
    BlockStatus, ParsedTimetable, PendingProposal, Priority, Project, RecurringHabit, Task,
};
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct RoutineClient {
    base_url: String,
    token: String,
    http: reqwest::Client,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HealthResponse {
    pub llm_provider: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RescheduleResponse {
    pub summary_pt: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UndoResponse {
    pub reverted: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProposalActionResponse {
    pub message: String,
}

impl RoutineClient {
    pub fn new(base_url: impl Into<String>, token: impl Into<String>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .expect("failed to build reqwest client");
        Self {
            base_url: base_url.into().trim().trim_end_matches('/').to_string(),
            token: token.into().trim().to_string(),
            http,
        }
    }

    fn auth_header(&self) -> String {
        format!("Bearer {}", self.token)
    }

    pub async fn health(&self) -> Result<HealthResponse> {
        let url = format!("{}/health", self.base_url);
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .with_context(|| format!("não foi possível conectar em {url}"))?;
        parse_json(resp).await
    }

    pub async fn overview(&self) -> Result<ScheduleOverview> {
        let url = format!("{}/api/v1/overview", self.base_url);
        let resp = self
            .http
            .get(&url)
            .header("authorization", self.auth_header())
            .send()
            .await
            .context("falha ao buscar agenda do servidor")?;
        parse_json(resp).await
    }

    pub async fn app_settings(&self) -> Result<AppSettings> {
        let url = format!("{}/api/v1/settings", self.base_url);
        let resp = self
            .http
            .get(&url)
            .header("authorization", self.auth_header())
            .send()
            .await
            .context("falha ao buscar configurações do servidor")?;
        parse_json(resp).await
    }

    pub async fn chat_history(&self, limit: u32) -> Result<Vec<ChatMessageDto>> {
        let url = format!("{}/api/v1/chat/history?limit={limit}", self.base_url);
        let resp = self
            .http
            .get(&url)
            .header("authorization", self.auth_header())
            .send()
            .await
            .context("falha ao buscar histórico de conversa")?;
        parse_json(resp).await
    }

    pub async fn send_chat(&self, message: String) -> Result<ChatResponse> {
        let url = format!("{}/api/v1/chat", self.base_url);
        let req = ChatRequest {
            message,
            source: "agent_desktop".to_string(),
        };
        let resp = self
            .http
            .post(&url)
            .header("authorization", self.auth_header())
            .json(&req)
            .send()
            .await
            .context("falha ao enviar mensagem para o agente")?;
        parse_json(resp).await
    }

    pub async fn reschedule(&self, horizon_days: u32) -> Result<RescheduleResponse> {
        let url = format!("{}/api/v1/reschedule", self.base_url);
        let resp = self
            .http
            .post(&url)
            .header("authorization", self.auth_header())
            .json(&json!({ "horizon_days": horizon_days }))
            .send()
            .await
            .context("falha ao replanejar agenda")?;
        parse_json(resp).await
    }

    pub async fn undo(&self, changeset_id: Option<Uuid>) -> Result<UndoResponse> {
        let url = format!("{}/api/v1/undo", self.base_url);
        let resp = self
            .http
            .post(&url)
            .header("authorization", self.auth_header())
            .json(&json!({ "changeset_id": changeset_id }))
            .send()
            .await
            .context("falha ao desfazer alteração")?;
        parse_json(resp).await
    }

    pub async fn create_project(&self, req: CreateProjectRequest) -> Result<Project> {
        let url = format!("{}/api/v1/projects", self.base_url);
        let resp = self
            .http
            .post(&url)
            .header("authorization", self.auth_header())
            .json(&req)
            .send()
            .await
            .context("falha ao criar projeto")?;
        parse_json(resp).await
    }

    pub async fn update_project_priority(&self, id: Uuid, priority: Priority) -> Result<()> {
        let url = format!("{}/api/v1/projects/{id}/priority", self.base_url);
        let resp = self
            .http
            .patch(&url)
            .header("authorization", self.auth_header())
            .json(&json!({ "priority": priority }))
            .send()
            .await
            .context("falha ao atualizar prioridade do projeto")?;
        ensure_ok(resp).await
    }

    pub async fn create_task(&self, req: CreateTaskRequest) -> Result<Task> {
        let url = format!("{}/api/v1/tasks", self.base_url);
        let resp = self
            .http
            .post(&url)
            .header("authorization", self.auth_header())
            .json(&req)
            .send()
            .await
            .context("falha ao criar tarefa")?;
        parse_json(resp).await
    }

    pub async fn report_task_progress(
        &self,
        task_id: Uuid,
        add_actual_minutes: u32,
        delay_extra_minutes: Option<u32>,
        mark_done: bool,
    ) -> Result<()> {
        let url = format!("{}/api/v1/tasks/{task_id}/progress", self.base_url);
        let resp = self
            .http
            .post(&url)
            .header("authorization", self.auth_header())
            .json(&json!({
                "add_actual_minutes": add_actual_minutes,
                "delay_extra_minutes": delay_extra_minutes,
                "mark_done": mark_done,
                "auto_reschedule": true
            }))
            .send()
            .await
            .context("falha ao registrar progresso da tarefa")?;
        ensure_ok(resp).await
    }

    pub async fn upsert_habit(&self, req: UpsertHabitRequest) -> Result<RecurringHabit> {
        let url = format!("{}/api/v1/habits", self.base_url);
        let resp = self
            .http
            .post(&url)
            .header("authorization", self.auth_header())
            .json(&req)
            .send()
            .await
            .context("falha ao salvar hábito")?;
        parse_json(resp).await
    }

    pub async fn set_block_locked(&self, block_id: Uuid, is_locked: bool) -> Result<()> {
        let url = format!("{}/api/v1/blocks/{block_id}/lock", self.base_url);
        let resp = self
            .http
            .patch(&url)
            .header("authorization", self.auth_header())
            .json(&json!({ "is_locked": is_locked }))
            .send()
            .await
            .context("falha ao travar/destravar bloco")?;
        ensure_ok(resp).await
    }

    pub async fn set_block_status(&self, block_id: Uuid, status: BlockStatus) -> Result<()> {
        let url = format!("{}/api/v1/blocks/{block_id}/status", self.base_url);
        let resp = self
            .http
            .patch(&url)
            .header("authorization", self.auth_header())
            .json(&json!({ "status": status }))
            .send()
            .await
            .context("falha ao atualizar status do bloco")?;
        ensure_ok(resp).await
    }

    pub async fn import_pdf(
        &self,
        pdf_bytes: Vec<u8>,
        filename: String,
        hint: Option<String>,
    ) -> Result<PendingProposal> {
        let url = format!("{}/api/v1/schedule/import-pdf", self.base_url);
        let file_part = Part::bytes(pdf_bytes)
            .file_name(filename)
            .mime_str("application/pdf")?;
        let mut form = Form::new().part("file", file_part);
        if let Some(h) = hint
            && !h.trim().is_empty()
        {
            form = form.text("hint", h);
        }
        let resp = self
            .http
            .post(&url)
            .header("authorization", self.auth_header())
            .multipart(form)
            .send()
            .await
            .context("falha ao enviar PDF para análise")?;
        parse_json(resp).await
    }

    pub async fn approve_proposal(
        &self,
        id: Uuid,
        timetable: Option<ParsedTimetable>,
    ) -> Result<ProposalActionResponse> {
        let url = format!("{}/api/v1/proposals/{id}/approve", self.base_url);
        let mut req = self
            .http
            .post(&url)
            .header("authorization", self.auth_header());
        if let Some(tt) = timetable {
            req = req.json(&json!({ "timetable": tt }));
        }
        let resp = req.send().await.context("falha ao aprovar proposta")?;
        parse_json(resp).await
    }

    pub async fn reject_proposal(&self, id: Uuid) -> Result<ProposalActionResponse> {
        let url = format!("{}/api/v1/proposals/{id}/reject", self.base_url);
        let resp = self
            .http
            .post(&url)
            .header("authorization", self.auth_header())
            .send()
            .await
            .context("falha ao rejeitar proposta")?;
        parse_json(resp).await
    }
}

#[derive(Debug, Clone)]
pub enum SseStreamMessage {
    Connected,
    Event(SseEvent),
    Disconnected(String),
}

/// Opens a resilient SSE stream against `/api/v1/events` and yields parsed `SseEvent`s.
pub async fn run_sse_loop(
    base_url: String,
    token: String,
    mut on_message: impl FnMut(SseStreamMessage),
) {
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .build()
        .expect("sse client build");

    let url = format!("{}/api/v1/events", base_url.trim().trim_end_matches('/'));
    let auth = format!("Bearer {}", token.trim());

    loop {
        match client.get(&url).header("authorization", &auth).send().await {
            Ok(resp) if resp.status().is_success() => {
                on_message(SseStreamMessage::Connected);
                let mut stream = resp.bytes_stream();
                let mut buffer = String::new();

                while let Some(chunk) = stream.next().await {
                    match chunk {
                        Ok(bytes) => {
                            buffer.push_str(&String::from_utf8_lossy(&bytes));
                            while let Some(pos) = buffer.find("\n\n") {
                                let raw_event = buffer[..pos].to_string();
                                buffer.drain(..pos + 2);
                                if let Some(ev) = parse_sse_frame(&raw_event) {
                                    on_message(SseStreamMessage::Event(ev));
                                }
                            }
                        }
                        Err(e) => {
                            on_message(SseStreamMessage::Disconnected(e.to_string()));
                            break;
                        }
                    }
                }
            }
            Ok(resp) => {
                let status = resp.status();
                on_message(SseStreamMessage::Disconnected(format!(
                    "HTTP {status} ao conectar SSE"
                )));
            }
            Err(e) => {
                on_message(SseStreamMessage::Disconnected(e.to_string()));
            }
        }

        tokio::time::sleep(Duration::from_secs(4)).await;
    }
}

pub fn parse_sse_frame(frame: &str) -> Option<SseEvent> {
    let mut data_lines = Vec::new();
    for line in frame.lines() {
        let trimmed = line.trim_end_matches('\r');
        if let Some(rest) = trimmed.strip_prefix("data:") {
            data_lines.push(rest.trim_start());
        }
    }
    if data_lines.is_empty() {
        return None;
    }
    let payload = data_lines.join("\n");
    serde_json::from_str::<SseEvent>(&payload).ok()
}

async fn parse_json<T: for<'de> Deserialize<'de>>(resp: reqwest::Response) -> Result<T> {
    let status = resp.status();
    let text = resp.text().await?;
    if !status.is_success() {
        return Err(anyhow!("Servidor retornou HTTP {status}: {text}"));
    }
    serde_json::from_str(&text)
        .with_context(|| format!("erro ao desserializar resposta do servidor: {text}"))
}

async fn ensure_ok(resp: reqwest::Response) -> Result<()> {
    let status = resp.status();
    if status.is_success() {
        Ok(())
    } else {
        let text = resp.text().await.unwrap_or_default();
        Err(anyhow!("Servidor retornou HTTP {status}: {text}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sse_schedule_updated_frame() {
        let frame = r#"data: {"event":"schedule_updated","data":{"changeset_id":null,"summary_pt":"Agenda atualizada"}}"#;
        let ev = parse_sse_frame(frame).expect("should parse SSE event");
        match ev {
            SseEvent::ScheduleUpdated { summary_pt, .. } => {
                assert_eq!(summary_pt, "Agenda atualizada");
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }

    #[test]
    fn ignores_keepalive_comments() {
        let frame = ": keep-alive";
        assert!(parse_sse_frame(frame).is_none());
    }
}
