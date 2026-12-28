use std::sync::Arc;

use anyhow::Result;
use chrono::{DateTime, FixedOffset, Utc};
use routine_core::api::ChatResponse;
use routine_core::{
    FixedRoutine, FixedRoutineKind, Priority, Project, ProjectStatus, RecurringHabit, Task,
    TaskStatus, TimeWindow, parse_hhmm,
};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::llm::{LlmMessage, LlmProvider, LlmTurn, ToolCall, ToolSpec};
use crate::service::RoutineService;

#[derive(Clone)]
pub struct PersonalAgent {
    service: RoutineService,
    llm: Arc<dyn LlmProvider>,
}

impl PersonalAgent {
    pub fn new(service: RoutineService, llm: Arc<dyn LlmProvider>) -> Self {
        Self { service, llm }
    }

    pub async fn handle_message(&self, source: &str, user_text: &str) -> Result<ChatResponse> {
        let trimmed = user_text.trim();
        self.service
            .db
            .append_chat_message(source, "user", trimmed)
            .await?;

        // 1. Fast deterministic shortcuts for undo & pending proposal confirmation
        let lower = trimmed.to_lowercase();
        if matches!(lower.as_str(), "desfazer" | "undo" | "/desfazer") {
            let reply = match self.service.undo_last(None).await? {
                Some(cs) => format!("Pronto, desfiz a última alteração: \"{}\".", cs.summary_pt),
                None => "Não há nenhuma alteração recente para desfazer.".to_string(),
            };
            self.service
                .db
                .append_chat_message(source, "assistant", &reply)
                .await?;
            return Ok(ChatResponse {
                reply,
                changeset_id: None,
                pending_proposals: self.service.db.list_pending_proposals().await?,
            });
        }

        let pending = self.service.db.list_pending_proposals().await?;
        if pending.len() == 1 {
            let p = &pending[0];
            if matches!(lower.as_str(), "sim" | "aprovar" | "pode" | "confirmo" | "ok") {
                let reply = self.service.approve_proposal(p.id, source, None).await?;
                self.service
                    .db
                    .append_chat_message(source, "assistant", &reply)
                    .await?;
                return Ok(ChatResponse {
                    reply,
                    changeset_id: None,
                    pending_proposals: self.service.db.list_pending_proposals().await?,
                });
            }
            if matches!(lower.as_str(), "nao" | "não" | "rejeitar" | "cancelar") {
                let reply = self.service.reject_proposal(p.id).await?;
                self.service
                    .db
                    .append_chat_message(source, "assistant", &reply)
                    .await?;
                return Ok(ChatResponse {
                    reply,
                    changeset_id: None,
                    pending_proposals: self.service.db.list_pending_proposals().await?,
                });
            }
        }

        // 2. Build context-rich system prompt + conversation history
        let system_prompt = self.build_system_prompt().await?;
        let history = self.service.db.recent_chat_history(12).await?;

        let mut messages = vec![LlmMessage::System(system_prompt)];
        for (role, content) in history {
            if role == "assistant" {
                messages.push(LlmMessage::AssistantText(content));
            } else {
                messages.push(LlmMessage::User(content));
            }
        }

        let tools = build_tool_specs();
        let mut last_changeset_id: Option<Uuid> = None;

        // 3. Tool-calling loop (max 6 steps)
        for _ in 0..6 {
            match self.llm.chat_with_tools(&messages, &tools).await? {
                LlmTurn::Text(reply) => {
                    let final_reply = if reply.is_empty() {
                        "Pronto! Atualizei sua rotina conforme solicitado.".to_string()
                    } else {
                        reply
                    };
                    self.service
                        .db
                        .append_chat_message(source, "assistant", &final_reply)
                        .await?;
                    return Ok(ChatResponse {
                        reply: final_reply,
                        changeset_id: last_changeset_id,
                        pending_proposals: self.service.db.list_pending_proposals().await?,
                    });
                }
                LlmTurn::ToolCalls(calls) => {
                    messages.push(LlmMessage::AssistantToolCalls(calls.clone()));
                    for call in calls {
                        let (result_json, maybe_cs) = self.execute_tool(source, &call).await;
                        if let Some(cs_id) = maybe_cs {
                            last_changeset_id = Some(cs_id);
                        }
                        messages.push(LlmMessage::ToolResult {
                            call_id: call.id,
                            name: call.name,
                            content: result_json,
                        });
                    }
                }
            }
        }

        let fallback = "Executei os ajustes solicitados na sua agenda. Me diga se quiser revisar algum horário.".to_string();
        self.service
            .db
            .append_chat_message(source, "assistant", &fallback)
            .await?;

        Ok(ChatResponse {
            reply: fallback,
            changeset_id: last_changeset_id,
            pending_proposals: self.service.db.list_pending_proposals().await?,
        })
    }

    async fn build_system_prompt(&self) -> Result<String> {
        let overview = self.service.overview().await?;
        let offset = FixedOffset::east_opt(self.service.config.local_tz_offset_minutes * 60)
            .unwrap_or_else(|| FixedOffset::east_opt(-180 * 60).unwrap());
        let local_now = Utc::now().with_timezone(&offset);

        let projects_summary: Vec<String> = overview
            .projects
            .iter()
            .map(|p| {
                format!(
                    "- id={} | {} (prioridade={}/5 {}, prazo={:?})",
                    p.id,
                    p.name,
                    p.priority.as_u8(),
                    p.priority.label_pt(),
                    p.deadline_at
                )
            })
            .collect();

        let habits_summary: Vec<String> = overview
            .habits
            .iter()
            .map(|h| {
                format!(
                    "- id={} | {} (prioridade={}/5, {}min, meta={}/sem, piso={}/sem)",
                    h.id,
                    h.name,
                    h.priority.as_u8(),
                    h.duration_minutes,
                    h.target_per_week,
                    h.min_per_week
                )
            })
            .collect();

        let courses_summary: Vec<String> = overview
            .courses
            .iter()
            .map(|c| {
                format!(
                    "- id={} | {} ({}): faltas {}/{} (seguras restantes: {})",
                    c.course.id,
                    c.course.name,
                    c.course.code,
                    c.budget.used,
                    c.budget.max_absences,
                    c.budget.remaining_safe
                )
            })
            .collect();

        let tasks_summary: Vec<String> = overview
            .tasks
            .iter()
            .filter(|t| t.status != TaskStatus::Done)
            .take(30)
            .map(|t| {
                format!(
                    "- id={} | proj={} | \"{}\" | restante={}min | prazo={:?} | status={}",
                    t.id,
                    t.project_id,
                    t.title,
                    t.remaining_minutes,
                    t.deadline_at,
                    t.status.as_str()
                )
            })
            .collect();

        let proposals_summary: Vec<String> = overview
            .pending_proposals
            .iter()
            .map(|p| format!("- id={} | {}: {}", p.id, p.kind.as_str(), p.summary_pt))
            .collect();

        Ok(format!(
            r#"Você é o agente pessoal de rotina, agenda e projetos do Pedro.
Responda sempre em português do Brasil, de forma direta, objetiva e amigável (adequada tanto para WhatsApp quanto para o app desktop/mobile).

Data/hora local atual: {} (UTC offset: {} minutos).

REGRAS DE AUTONOMIA E COMPORTAMENTO:
1. Sempre use as ferramentas (tools) para criar/alterar projetos, tarefas, hábitos (como academia), rotinas fixas (trabalho/sono), progresso/atrasos e recalcular a agenda (`reschedule_horizon`).
2. Quando o usuário pedir para dividir um projeto grande (ex: TCC), crie o projeto se não existir, quebre em etapas concretas com estimativas realistas em minutos e dependências lógicas usando `create_tasks_batch`, e chame `reschedule_horizon`.
3. Para atividades recorrentes sem data de término (como academia, leitura, inglês), use `upsert_recurring_habit` (NÃO crie um projeto finito).
4. Reajustes normais de tarefas e horários são aplicados automaticamente via `reschedule_horizon`. Sempre informe brevemente o que mudou e lembre que ele pode responder "desfazer" para reverter.
5. NUNCA marque falta em aula sozinho. Se `reschedule_horizon` retornar uma proposta pendente de dispensa de aula (`class_skip`), apresente claramente as informações de saldo de faltas e peça confirmação ("sim" / "não").

ESTADO ATUAL:
Projetos ativos:
{}

Hábitos flexíveis:
{}

Disciplinas e saldo de faltas:
{}

Tarefas abertas:
{}

Propostas pendentes de aprovação:
{}"#,
            local_now.format("%Y-%m-%d %H:%M (%A)"),
            self.service.config.local_tz_offset_minutes,
            join_or_none(&projects_summary),
            join_or_none(&habits_summary),
            join_or_none(&courses_summary),
            join_or_none(&tasks_summary),
            join_or_none(&proposals_summary),
        ))
    }

    async fn execute_tool(&self, source: &str, call: &ToolCall) -> (String, Option<Uuid>) {
        match self.dispatch_tool(source, call).await {
            Ok((val, cs)) => (val.to_string(), cs),
            Err(e) => (json!({ "error": e.to_string() }).to_string(), None),
        }
    }

    async fn dispatch_tool(&self, source: &str, call: &ToolCall) -> Result<(Value, Option<Uuid>)> {
        let args = &call.arguments;
        match call.name.as_str() {
            "create_project" => {
                let name = args["name"].as_str().unwrap_or("Novo Projeto").to_string();
                let description = args["description"].as_str().unwrap_or("").to_string();
                let priority = Priority::from_u8(args["priority"].as_u64().unwrap_or(3) as u8);
                let deadline_at = parse_opt_rfc3339(args["deadline_at"].as_str());
                let color_token = args["color_token"]
                    .as_str()
                    .unwrap_or("primary")
                    .to_string();

                let project = Project {
                    id: Uuid::new_v4(),
                    name,
                    description,
                    priority,
                    color_token,
                    deadline_at,
                    status: ProjectStatus::Active,
                    created_at: Utc::now(),
                };
                self.service.db.insert_project(&project).await?;
                Ok((json!({ "project": project }), None))
            }
            "update_project_priority" => {
                let id = parse_uuid_arg(args, "project_id")?;
                let priority = Priority::from_u8(args["priority"].as_u64().unwrap_or(3) as u8);
                let updated = self.service.db.update_project_priority(id, priority).await?;
                Ok((json!({ "updated": updated }), None))
            }
            "create_tasks_batch" => {
                let project_id = parse_uuid_arg(args, "project_id")?;
                let items = args["tasks"].as_array().cloned().unwrap_or_default();
                let mut created: Vec<Task> = Vec::new();
                // Allow referencing earlier items in the same batch by 0-based index via depends_on_indices
                for item in &items {
                    let title = item["title"].as_str().unwrap_or("Tarefa").to_string();
                    let notes = item["notes"].as_str().unwrap_or("").to_string();
                    let estimated = item["estimated_minutes"].as_u64().unwrap_or(60).max(15) as u32;
                    let min_chunk = item["min_chunk_minutes"].as_u64().unwrap_or(30).max(15) as u32;
                    let max_chunk = item["max_chunk_minutes"]
                        .as_u64()
                        .unwrap_or(120)
                        .max(min_chunk as u64) as u32;
                    let deadline_at = parse_opt_rfc3339(item["deadline_at"].as_str());
                    let priority_override = item["priority_override"]
                        .as_u64()
                        .map(|v| Priority::from_u8(v as u8));

                    let mut depends_on: Vec<Uuid> = item["depends_on"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|v| v.as_str().and_then(|s| Uuid::parse_str(s).ok()))
                                .collect()
                        })
                        .unwrap_or_default();

                    if let Some(indices) = item["depends_on_indices"].as_array() {
                        for idx_val in indices {
                            if let Some(idx) = idx_val.as_u64()
                                && let Some(prev) = created.get(idx as usize)
                            {
                                depends_on.push(prev.id);
                            }
                        }
                    }

                    let task = Task {
                        id: Uuid::new_v4(),
                        project_id,
                        parent_task_id: None,
                        title,
                        notes,
                        estimated_minutes: estimated,
                        actual_minutes: 0,
                        remaining_minutes: estimated,
                        deadline_at,
                        priority_override,
                        min_chunk_minutes: min_chunk,
                        max_chunk_minutes: max_chunk,
                        status: TaskStatus::Todo,
                        depends_on,
                        created_at: Utc::now(),
                    };
                    self.service.db.insert_task(&task).await?;
                    created.push(task);
                }
                Ok((json!({ "created_count": created.len(), "tasks": created }), None))
            }
            "report_task_progress" => {
                let task_id = parse_uuid_arg(args, "task_id")?;
                let add_actual = args["add_actual_minutes"].as_u64().unwrap_or(0) as u32;
                let new_rem = args["new_remaining_minutes"].as_u64().map(|v| v as u32);
                let delay_extra = args["delay_extra_minutes"].as_u64().map(|v| v as u32);
                let mark_done = args["mark_done"].as_bool().unwrap_or(false);

                let updated = self
                    .service
                    .db
                    .update_task_progress(task_id, add_actual, new_rem, delay_extra, mark_done)
                    .await?;
                Ok((json!({ "task": updated }), None))
            }
            "upsert_recurring_habit" => {
                let id = args["id"]
                    .as_str()
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .unwrap_or_else(Uuid::new_v4);
                let name = args["name"].as_str().unwrap_or("Academia").to_string();
                let priority = Priority::from_u8(args["priority"].as_u64().unwrap_or(4) as u8);
                let duration_minutes = args["duration_minutes"].as_u64().unwrap_or(75).max(15) as u32;
                let target_per_week = args["target_per_week"].as_u64().unwrap_or(4).clamp(1, 7) as u8;
                let min_per_week = args["min_per_week"]
                    .as_u64()
                    .unwrap_or(target_per_week.saturating_sub(1).max(1) as u64)
                    .clamp(0, target_per_week as u64) as u8;
                let max_per_day = args["max_per_day"].as_u64().unwrap_or(1).clamp(1, 3) as u8;

                let allowed_windows = parse_windows_array(&args["allowed_windows"]);
                let preferred_windows = parse_windows_array(&args["preferred_windows"]);

                let habit = RecurringHabit {
                    id,
                    name,
                    priority,
                    duration_minutes,
                    target_per_week,
                    min_per_week,
                    max_per_day,
                    allowed_windows,
                    preferred_windows,
                    color_token: "secondary".to_string(),
                    active: true,
                    created_at: Utc::now(),
                };
                self.service.db.upsert_habit(&habit).await?;
                Ok((json!({ "habit": habit }), None))
            }
            "upsert_fixed_routine" => {
                let id = args["id"]
                    .as_str()
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .unwrap_or_else(Uuid::new_v4);
                let name = args["name"].as_str().unwrap_or("Trabalho").to_string();
                let kind = FixedRoutineKind::from_str(args["kind"].as_str().unwrap_or("work"));
                let weekdays: Vec<u8> = args["weekdays"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_u64().map(|n| n.min(6) as u8))
                            .collect()
                    })
                    .unwrap_or_else(|| vec![0, 1, 2, 3, 4]);
                let start_minute = parse_hhmm(args["start_hhmm"].as_str().unwrap_or("09:00"))
                    .unwrap_or(9 * 60);
                let end_minute =
                    parse_hhmm(args["end_hhmm"].as_str().unwrap_or("18:00")).unwrap_or(18 * 60);

                let routine = FixedRoutine {
                    id,
                    name,
                    kind,
                    weekdays,
                    start_minute,
                    end_minute,
                    active: true,
                };
                self.service.db.upsert_fixed_routine(&routine).await?;
                Ok((json!({ "fixed_routine": routine }), None))
            }
            "lock_class_block" => {
                let block_id = parse_uuid_arg(args, "block_id")?;
                let is_locked = args["is_locked"].as_bool().unwrap_or(true);
                let ok = self.service.db.set_block_locked(block_id, is_locked).await?;
                Ok((json!({ "updated": ok, "is_locked": is_locked }), None))
            }
            "reschedule_horizon" => {
                let horizon_days = args["horizon_days"].as_u64().unwrap_or(14).clamp(1, 30) as u32;
                let (cs, proposal, out) = self.service.reschedule(source, horizon_days).await?;
                Ok((
                    json!({
                        "changeset_id": cs.id,
                        "summary_pt": out.summary_pt,
                        "task_deficits": out.task_deficits,
                        "habit_deficits": out.habit_deficits,
                        "pending_proposal": proposal
                    }),
                    Some(cs.id),
                ))
            }
            "approve_proposal" => {
                let proposal_id = parse_uuid_arg(args, "proposal_id")?;
                let msg = self.service.approve_proposal(proposal_id, source, None).await?;
                Ok((json!({ "message": msg }), None))
            }
            "reject_proposal" => {
                let proposal_id = parse_uuid_arg(args, "proposal_id")?;
                let msg = self.service.reject_proposal(proposal_id).await?;
                Ok((json!({ "message": msg }), None))
            }
            "undo_last_changeset" => {
                let reverted = self.service.undo_last(None).await?;
                Ok((json!({ "reverted": reverted.is_some() }), None))
            }
            "get_schedule_overview" => {
                let overview = self.service.overview().await?;
                Ok((serde_json::to_value(overview)?, None))
            }
            other => anyhow::bail!("ferramenta desconhecida: {other}"),
        }
    }
}

fn parse_uuid_arg(args: &Value, key: &str) -> Result<Uuid> {
    let raw = args[key]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("campo obrigatório ausente: {key}"))?;
    Ok(Uuid::parse_str(raw)?)
}

fn parse_opt_rfc3339(raw: Option<&str>) -> Option<DateTime<Utc>> {
    raw.and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc))
}

fn parse_windows_array(val: &Value) -> Vec<TimeWindow> {
    val.as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let s = item["start_hhmm"].as_str()?;
                    let e = item["end_hhmm"].as_str()?;
                    TimeWindow::from_hhmm(s, e)
                })
                .collect()
        })
        .unwrap_or_default()
}

fn join_or_none(lines: &[String]) -> String {
    if lines.is_empty() {
        "(nenhum)".to_string()
    } else {
        lines.join("\n")
    }
}

fn build_tool_specs() -> Vec<ToolSpec> {
    vec![
        ToolSpec {
            name: "create_project".into(),
            description: "Cria um novo projeto finito com prioridade (1=Baixa a 5=Crítica) e prazo opcional.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string" },
                    "description": { "type": "string" },
                    "priority": { "type": "integer", "minimum": 1, "maximum": 5 },
                    "deadline_at": { "type": "string", "description": "ISO-8601 UTC opcional" }
                },
                "required": ["name", "priority"]
            }),
        },
        ToolSpec {
            name: "update_project_priority".into(),
            description: "Altera a prioridade (1..5) de um projeto existente.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" },
                    "priority": { "type": "integer", "minimum": 1, "maximum": 5 }
                },
                "required": ["project_id", "priority"]
            }),
        },
        ToolSpec {
            name: "create_tasks_batch".into(),
            description: "Cria uma ou mais tarefas para um projeto (ex: quebrar o TCC em etapas com estimativas e dependências).".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" },
                    "tasks": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "title": { "type": "string" },
                                "notes": { "type": "string" },
                                "estimated_minutes": { "type": "integer" },
                                "deadline_at": { "type": "string" },
                                "priority_override": { "type": "integer", "minimum": 1, "maximum": 5 },
                                "min_chunk_minutes": { "type": "integer" },
                                "max_chunk_minutes": { "type": "integer" },
                                "depends_on": { "type": "array", "items": { "type": "string" } },
                                "depends_on_indices": { "type": "array", "items": { "type": "integer" } }
                            },
                            "required": ["title", "estimated_minutes"]
                        }
                    }
                },
                "required": ["project_id", "tasks"]
            }),
        },
        ToolSpec {
            name: "report_task_progress".into(),
            description: "Registra progresso, conclusão antecipada ou atraso extra em uma tarefa.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "task_id": { "type": "string" },
                    "add_actual_minutes": { "type": "integer" },
                    "new_remaining_minutes": { "type": "integer" },
                    "delay_extra_minutes": { "type": "integer" },
                    "mark_done": { "type": "boolean" }
                },
                "required": ["task_id"]
            }),
        },
        ToolSpec {
            name: "upsert_recurring_habit".into(),
            description: "Cria ou atualiza um hábito flexível recorrente (ex: Academia 4x/semana, 75min indivisíveis, dentro de janelas de horário).".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "name": { "type": "string" },
                    "priority": { "type": "integer", "minimum": 1, "maximum": 5 },
                    "duration_minutes": { "type": "integer" },
                    "target_per_week": { "type": "integer", "minimum": 1, "maximum": 7 },
                    "min_per_week": { "type": "integer", "minimum": 0, "maximum": 7 },
                    "max_per_day": { "type": "integer", "minimum": 1, "maximum": 3 },
                    "allowed_windows": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "start_hhmm": { "type": "string" },
                                "end_hhmm": { "type": "string" }
                            },
                            "required": ["start_hhmm", "end_hhmm"]
                        }
                    },
                    "preferred_windows": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "start_hhmm": { "type": "string" },
                                "end_hhmm": { "type": "string" }
                            },
                            "required": ["start_hhmm", "end_hhmm"]
                        }
                    }
                },
                "required": ["name", "priority", "duration_minutes", "target_per_week"]
            }),
        },
        ToolSpec {
            name: "upsert_fixed_routine".into(),
            description: "Cria ou atualiza uma rotina fixa (trabalho, sono, deslocamento, refeição).".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "name": { "type": "string" },
                    "kind": { "type": "string", "enum": ["work", "sleep", "commute", "meal", "personal"] },
                    "weekdays": { "type": "array", "items": { "type": "integer", "minimum": 0, "maximum": 6 } },
                    "start_hhmm": { "type": "string" },
                    "end_hhmm": { "type": "string" }
                },
                "required": ["name", "kind", "weekdays", "start_hhmm", "end_hhmm"]
            }),
        },
        ToolSpec {
            name: "lock_class_block".into(),
            description: "Marca ou desmarca uma aula específica como intocável (ex: dia de prova ou apresentação).".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "block_id": { "type": "string" },
                    "is_locked": { "type": "boolean" }
                },
                "required": ["block_id", "is_locked"]
            }),
        },
        ToolSpec {
            name: "reschedule_horizon".into(),
            description: "Executa o motor determinístico de agendamento nos próximos dias, salva ChangeSet (Undo) e detecta necessidade de proposta de falta.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "horizon_days": { "type": "integer", "minimum": 1, "maximum": 30 }
                }
            }),
        },
        ToolSpec {
            name: "approve_proposal".into(),
            description: "Aprova uma proposta pendente (ex: dispensa de aula ou importação de PDF) após confirmação explícita do usuário.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "proposal_id": { "type": "string" }
                },
                "required": ["proposal_id"]
            }),
        },
        ToolSpec {
            name: "reject_proposal".into(),
            description: "Rejeita uma proposta pendente.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "proposal_id": { "type": "string" }
                },
                "required": ["proposal_id"]
            }),
        },
        ToolSpec {
            name: "undo_last_changeset".into(),
            description: "Desfaz o último replanejamento automático da agenda.".into(),
            parameters: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "get_schedule_overview".into(),
            description: "Consulta a agenda atual, projetos, tarefas, hábitos e saldo de faltas.".into(),
            parameters: json!({ "type": "object", "properties": {} }),
        },
    ]
}
