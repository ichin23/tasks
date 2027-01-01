use std::sync::Arc;

use anyhow::Result;
use chrono::{DateTime, Datelike, Duration, FixedOffset, NaiveDate, NaiveTime, TimeZone, Utc};
use routine_core::api::ChatResponse;
use routine_core::media::{
    CreateMediaItemRequest, MediaKind, MediaStatus, MediaStatusFilter, UpdateMediaItemRequest,
};
use routine_core::{
    BlockKind, BlockStatus, CourseSession, FixedRoutine, FixedRoutineKind, ParsedTimetable,
    Priority, Project, ProjectStatus, RecurringHabit, Task, TaskStatus, TimeBlock, TimeWindow,
    format_hhmm, parse_hhmm,
};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::google_calendar::GoogleCalendarSyncer;
use crate::llm::{LlmMessage, LlmProvider, LlmTurn, ToolCall, ToolSpec};
use crate::service::RoutineService;

#[derive(Clone)]
pub struct PersonalAgent {
    service: RoutineService,
    llm: Arc<dyn LlmProvider>,
    google_sync: Option<GoogleCalendarSyncer>,
}

impl PersonalAgent {
    pub fn new(service: RoutineService, llm: Arc<dyn LlmProvider>) -> Self {
        Self {
            service,
            llm,
            google_sync: None,
        }
    }

    pub fn with_google_sync(mut self, google_sync: GoogleCalendarSyncer) -> Self {
        self.google_sync = Some(google_sync);
        self
    }

    pub async fn handle_message(&self, source: &str, user_text: &str) -> Result<ChatResponse> {
        let trimmed = user_text.trim();
        self.service
            .db
            .append_chat_message(source, "user", trimmed)
            .await?;

        // 1. Fast deterministic zero-LLM command router (R$ 0 API cost)
        if let Some((reply, changeset_id)) = self.try_handle_deterministic_command(source, trimmed).await? {
            self.service
                .db
                .append_chat_message(source, "assistant", &reply)
                .await?;
            return Ok(ChatResponse {
                reply,
                changeset_id,
                pending_proposals: self.service.db.list_pending_proposals().await?,
            });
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

    async fn try_handle_deterministic_command(
        &self,
        source: &str,
        trimmed: &str,
    ) -> Result<Option<(String, Option<Uuid>)>> {
        let lower = trimmed.to_lowercase();
        let offset = FixedOffset::east_opt(self.service.config.local_tz_offset_minutes * 60)
            .unwrap_or_else(|| FixedOffset::east_opt(-180 * 60).unwrap());
        let local_now = Utc::now().with_timezone(&offset);

        if matches!(lower.as_str(), "desfazer" | "undo" | "/desfazer") {
            let reply = match self.service.undo_last(None).await? {
                Some(cs) => format!("Pronto, desfiz a última alteração: \"{}\".", cs.summary_pt),
                None => "Não há nenhuma alteração recente para desfazer.".to_string(),
            };
            return Ok(Some((reply, None)));
        }

        let pending = self.service.db.list_pending_proposals().await?;
        if pending.len() == 1 {
            let p = &pending[0];
            if matches!(lower.as_str(), "sim" | "aprovar" | "pode" | "confirmo" | "ok") {
                let reply = self.service.approve_proposal(p.id, source, None).await?;
                return Ok(Some((reply, None)));
            }
            if matches!(lower.as_str(), "nao" | "não" | "rejeitar" | "cancelar") {
                let reply = self.service.reject_proposal(p.id).await?;
                return Ok(Some((reply, None)));
            }
        }

        if matches!(lower.as_str(), "hoje" | "/hoje" | "agenda" | "/agenda") {
            let blocks = self.service.db.list_time_blocks().await?;
            let today = local_now.date_naive();
            let lines: Vec<String> = blocks
                .iter()
                .filter(|b| {
                    !b.is_skipped
                        && b.kind != BlockKind::Sleep
                        && b.start_at.with_timezone(&offset).date_naive() == today
                })
                .map(|b| {
                    let s = b.start_at.with_timezone(&offset).format("%H:%M");
                    let e = b.end_at.with_timezone(&offset).format("%H:%M");
                    format!("• {s}–{e}: {}", b.title)
                })
                .collect();
            let reply = if lines.is_empty() {
                format!("📅 Agenda de hoje ({}): nenhum bloco agendado.", today.format("%d/%m"))
            } else {
                format!("📅 Agenda de hoje ({}):\n{}", today.format("%d/%m"), lines.join("\n"))
            };
            return Ok(Some((reply, None)));
        }

        if matches!(lower.as_str(), "semana" | "/semana") {
            let blocks = self.service.db.list_time_blocks().await?;
            let start_date = local_now.date_naive();
            let end_date = start_date + Duration::days(6);
            let lines: Vec<String> = blocks
                .iter()
                .filter(|b| {
                    if b.is_skipped || b.kind == BlockKind::Sleep {
                        return false;
                    }
                    let d = b.start_at.with_timezone(&offset).date_naive();
                    d >= start_date && d <= end_date
                })
                .map(|b| {
                    let ls = b.start_at.with_timezone(&offset);
                    let le = b.end_at.with_timezone(&offset);
                    format!(
                        "• {} {} {}–{}: {}",
                        weekday_short_pt(ls.weekday().num_days_from_monday() as u8),
                        ls.format("%d/%m"),
                        ls.format("%H:%M"),
                        le.format("%H:%M"),
                        b.title
                    )
                })
                .collect();
            let reply = if lines.is_empty() {
                "🗓️ Nenhum bloco agendado nos próximos 7 dias.".to_string()
            } else {
                format!("🗓️ Próximos 7 dias:\n{}", lines.join("\n"))
            };
            return Ok(Some((reply, None)));
        }

        if matches!(lower.as_str(), "faltas" | "/faltas" | "aulas" | "/aulas") {
            let courses = self.service.db.list_courses_with_budgets().await?;
            let reply = if courses.is_empty() {
                "📚 Nenhuma disciplina cadastrada ainda. Envie o PDF da sua grade aqui ou via MCP.".to_string()
            } else {
                let lines: Vec<String> = courses
                    .iter()
                    .map(|c| {
                        format!(
                            "• {} ({}): {}/{} faltas usadas | {} segura(s) restante(s)",
                            c.course.name,
                            c.course.code,
                            c.budget.used,
                            c.budget.max_absences,
                            c.budget.remaining_safe
                        )
                    })
                    .collect();
                format!("📚 Saldo de faltas:\n{}", lines.join("\n"))
            };
            return Ok(Some((reply, None)));
        }

        if matches!(lower.as_str(), "projetos" | "/projetos" | "habitos" | "hábitos" | "/habitos") {
            let projects = self.service.db.list_projects().await?;
            let tasks = self.service.db.list_tasks().await?;
            let habits = self.service.db.list_habits().await?;

            let mut parts = Vec::new();
            if projects.is_empty() {
                parts.push("📁 Projetos: nenhum cadastrado.".to_string());
            } else {
                let plines: Vec<String> = projects
                    .iter()
                    .map(|p| {
                        let open = tasks
                            .iter()
                            .filter(|t| t.project_id == p.id && t.status != TaskStatus::Done)
                            .count();
                        format!(
                            "• {} [P{}/5 - {}] — {} tarefa(s) aberta(s)",
                            p.name,
                            p.priority.as_u8(),
                            p.priority.label_pt(),
                            open
                        )
                    })
                    .collect();
                parts.push(format!("📁 Projetos:\n{}", plines.join("\n")));
            }
            if !habits.is_empty() {
                let hlines: Vec<String> = habits
                    .iter()
                    .map(|h| {
                        format!(
                            "• {} [P{}/5] — {} min, {}/sem (piso {}/sem)",
                            h.name,
                            h.priority.as_u8(),
                            h.duration_minutes,
                            h.target_per_week,
                            h.min_per_week
                        )
                    })
                    .collect();
                parts.push(format!("🏃 Hábitos flexíveis:\n{}", hlines.join("\n")));
            }
            return Ok(Some((parts.join("\n\n"), None)));
        }

        if matches!(lower.as_str(), "replanejar" | "/replanejar") {
            let (cs, proposal, out) = self.service.reschedule(source, 14).await?;
            let mut reply = format!("{} (Responda 'desfazer' para reverter.)", out.summary_pt);
            if let Some(p) = proposal {
                reply.push_str("\n\n");
                reply.push_str(&p.summary_pt);
            }
            return Ok(Some((reply, Some(cs.id))));
        }

        if matches!(
            lower.as_str(),
            "listas" | "/listas" | "lista" | "/lista" | "fila" | "/fila"
        ) {
            let list = self
                .service
                .list_media_items(None, MediaStatusFilter::Active, None, None)
                .await?;
            let reply = if list.items.is_empty() {
                "🔖 Nenhum item ativo na sua lista de Ler/Ouvir/Assistir ainda. Mande algo como \"salva o livro X porque Y\" para adicionar.".to_string()
            } else {
                const MAX_SHOWN: usize = 20;
                let shown = list.items.len().min(MAX_SHOWN);
                let lines: Vec<String> = list
                    .items
                    .iter()
                    .take(MAX_SHOWN)
                    .map(|item| {
                        let status_tag = if item.status == MediaStatus::InProgress {
                            format!("{} · Em andamento", item.kind.label_pt())
                        } else {
                            item.kind.label_pt().to_string()
                        };
                        let snippet: String = if item.reason.chars().count() > 90 {
                            let s: String = item.reason.chars().take(89).collect();
                            format!("{s}…")
                        } else {
                            item.reason.clone()
                        };
                        format!("• [{status_tag}] {} — {snippet}", item.title)
                    })
                    .collect();
                let mut text = format!(
                    "🔖 Listas ({} ativos — Ler: {}, Ouvir: {}, Assistir: {}):\n{}",
                    list.counts.total_active,
                    list.counts.active_read,
                    list.counts.active_listen,
                    list.counts.active_watch,
                    lines.join("\n")
                );
                if list.items.len() > shown {
                    let remaining = list.items.len() - shown;
                    text.push_str(&format!("\n... e mais {remaining} item(ns) no app."));
                }
                text
            };
            return Ok(Some((reply, None)));
        }

        if matches!(lower.as_str(), "agua" | "água" | "/agua" | "/água") {
            let status = self.service.hydration_status().await?;
            let pct = (status.progress_fraction * 100.0).round() as u32;
            let streak_note = if status.current_streak_days > 0 {
                format!(" · sequência de {} dia(s)", status.current_streak_days)
            } else {
                String::new()
            };
            let reply = if status.goal_reached {
                format!(
                    "💧 Meta de hidratação batida! {} / {} ml ({}%){streak_note}.",
                    status.today_total_ml, status.settings.daily_goal_ml, pct
                )
            } else {
                format!(
                    "💧 Hidratação hoje: {} / {} ml ({}%) — faltam {} ml{streak_note}.",
                    status.today_total_ml,
                    status.settings.daily_goal_ml,
                    pct,
                    status.remaining_ml
                )
            };
            return Ok(Some((reply, None)));
        }

        if matches!(lower.as_str(), "ajuda" | "help" | "/ajuda" | "/help") {
            let reply = "⚡ Comandos rápidos (custo zero, sem IA):\n• hoje — agenda do dia\n• semana — próximos 7 dias\n• faltas — saldo de faltas por matéria\n• projetos — projetos e hábitos flexíveis\n• listas — fila de itens para ler, ouvir e assistir\n• replanejar — recalcula sua agenda agora\n• desfazer — reverte o último replanejamento\n• sim / não — aprova ou rejeita proposta pendente\n\nPara pedidos livres, recomendações da sua lista ou quebrar projetos, mande uma frase normal ou conecte o Claude / ChatGPT / Gemini via MCP.";
            return Ok(Some((reply.to_string(), None)));
        }

        Ok(None)
    }

    async fn build_system_prompt(&self) -> Result<String> {
        let overview = self.service.overview().await?;
        let media_counts = self.service.media_counts().await.unwrap_or_default();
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
                let sess = c
                    .sessions
                    .iter()
                    .map(|s| {
                        format!(
                            "{} {}–{}",
                            weekday_short_pt(s.weekday),
                            format_hhmm(s.start_minute),
                            format_hhmm(s.end_minute)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    "- id={} | {} ({}) [{}]: faltas {}/{} (seguras restantes: {})",
                    c.course.id,
                    c.course.name,
                    c.course.code,
                    sess,
                    c.budget.used,
                    c.budget.max_absences,
                    c.budget.remaining_safe
                )
            })
            .collect();

        let routines_summary: Vec<String> = overview
            .fixed_routines
            .iter()
            .map(|r| {
                let days = r
                    .weekdays
                    .iter()
                    .map(|&d| weekday_short_pt(d))
                    .collect::<Vec<_>>()
                    .join(",");
                format!(
                    "- id={} | {} ({}) | dias=[{}] ({:?}) | {}–{} | ativa={}",
                    r.id,
                    r.name,
                    r.kind.as_str(),
                    days,
                    r.weekdays,
                    format_hhmm(r.start_minute),
                    format_hhmm(r.end_minute),
                    r.active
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

        let upcoming_blocks_summary: Vec<String> = {
            let today = local_now.date_naive();
            let end_day = today + Duration::days(6);
            overview
                .blocks
                .iter()
                .filter(|b| {
                    if b.is_skipped || b.kind == BlockKind::Sleep {
                        return false;
                    }
                    let d = b.start_at.with_timezone(&offset).date_naive();
                    d >= today && d <= end_day
                })
                .take(40)
                .map(|b| {
                    let ls = b.start_at.with_timezone(&offset);
                    let le = b.end_at.with_timezone(&offset);
                    let lock_tag = if b.is_locked { " [FIXO]" } else { "" };
                    format!(
                        "- id={} | {} {} {}–{} | {} [{}]{}",
                        b.id,
                        weekday_short_pt(ls.weekday().num_days_from_monday() as u8),
                        ls.format("%d/%m"),
                        ls.format("%H:%M"),
                        le.format("%H:%M"),
                        b.title,
                        b.kind.as_str(),
                        lock_tag
                    )
                })
                .collect()
        };

        let proposals_summary: Vec<String> = overview
            .pending_proposals
            .iter()
            .map(|p| {
                let extra = serde_json::to_string(&p.payload).unwrap_or_default();
                format!(
                    "- id={} | {}: {}\n  payload_json={}",
                    p.id,
                    p.kind.as_str(),
                    p.summary_pt,
                    extra
                )
            })
            .collect();

        let app_settings = self.service.app_settings().await.unwrap_or_default();
        let auto_reschedule_note = if app_settings.auto_reschedule_enabled {
            "Reorganização automática da agenda: ATIVADA (você pode chamar `reschedule_horizon` após mutações flexíveis)."
        } else {
            "Reorganização automática da agenda: DESATIVADA pelo usuário. NÃO chame `reschedule_horizon` automaticamente após criar/editar tarefas, hábitos ou eventos — só chame se o usuário pedir explicitamente para reorganizar/replanejar a agenda."
        };
        let rule1_tail = if app_settings.auto_reschedule_enabled {
            "progresso/atrasos e recalcular a agenda (`reschedule_horizon`)."
        } else {
            "e progresso/atrasos (só chame `reschedule_horizon` se o usuário pedir explicitamente para replanejar)."
        };
        let rule5_tail = if app_settings.auto_reschedule_enabled {
            "usando `create_tasks_batch`, e chame `reschedule_horizon`."
        } else {
            "usando `create_tasks_batch` (não chame `reschedule_horizon` sem pedido explícito)."
        };
        let rule7_text = if app_settings.auto_reschedule_enabled {
            "Reajustes normais de tarefas flexíveis são aplicados automaticamente via `reschedule_horizon` (sempre respeitando blocos fixos/travados). Informe brevemente o que mudou e lembre que ele pode responder \"desfazer\" para reverter."
        } else {
            "A reorganização automática está desativada: salve as alterações pedidas sem chamar `reschedule_horizon` e só reorganize a agenda quando o usuário pedir explicitamente."
        };
        let disabled_modules = app_settings.modules.disabled_labels_pt();
        let disabled_modules_note = if disabled_modules.is_empty() {
            "Módulos desativados: nenhum (todos ativos).".to_string()
        } else {
            format!(
                "Módulos desativados pelo usuário no app: {} (evite sugerir ou cobrar uso dessas funções, salvo pedido explícito).",
                disabled_modules.join(", ")
            )
        };

        Ok(format!(
            r#"Você é o agente pessoal de rotina, agenda e projetos do Pedro.
Responda sempre em português do Brasil, de forma direta, objetiva e amigável (adequada tanto para WhatsApp quanto para o app desktop/mobile).

Data/hora local atual: {} (UTC offset: {} minutos).

PREFERÊNCIAS DO USUÁRIO:
- {}
- {}

REGRAS DE AUTONOMIA E COMPORTAMENTO:
1. Sempre use as ferramentas (tools) para criar/alterar projetos, tarefas, hábitos (como academia), rotinas fixas (trabalho/sono/almoço), {}
2. ATENÇÃO À CONVENÇÃO DE DIAS DA SEMANA (`weekday` / `weekdays`) em TODAS as ferramentas:
   0 = Segunda-feira, 1 = Terça-feira, 2 = Quarta-feira, 3 = Quinta-feira, 4 = Sexta-feira, 5 = Sábado, 6 = Domingo.
   Exemplo: Segunda a Sexta é SEMPRE [0, 1, 2, 3, 4] (NUNCA [1, 2, 3, 4, 5]). Domingo é 6 (NUNCA 0).
3. NUNCA calcule dias da semana de cabeça nem exiba horários em UTC (`Z`). Use SEMPRE os campos `weekday_pt`, `date_local`, `start_local` e `end_local` retornados por `get_schedule_overview` e pelo bloco "Agenda real" abaixo.
4. DISTINÇÃO CRÍTICA ENTRE COMPROMISSO FIXO E TAREFA FLEXÍVEL:
   - Se o usuário marcar um compromisso com DATA E HORA ESPECÍFICAS que NÃO pode ser movido nem recalculado (ex.: reunião amanhã às 14h, consulta médica, entrevista, apresentação, prova, evento, ou "fazer X na quarta das 15h às 16h"), use OBRIGATORIAMENTE `schedule_fixed_event` (NUNCA `create_tasks_batch`!). `schedule_fixed_event` cria um bloco travado (`is_locked=true`) na data e horário exatos que o motor NUNCA move.
   - Use `create_tasks_batch` APENAS para tarefas flexíveis que têm estimativa e prazo limite (`deadline_at`) e podem ser encaixadas automaticamente pelo motor nos melhores horários livres (ex.: etapas do TCC).
   - Se uma reunião/evento tiver sido criado por engano como tarefa flexível, remova a tarefa com `delete_task` e recrie com `schedule_fixed_event`.
5. Quando o usuário pedir para dividir um projeto grande (ex: TCC), crie o projeto se não existir, quebre em etapas concretas com estimativas realistas em minutos e dependências lógicas {}
6. Para atividades recorrentes sem data de término (como academia, leitura, inglês), use `upsert_recurring_habit` (NÃO crie um projeto finito).
7. {}
8. NUNCA marque falta em aula sozinho. Se `reschedule_horizon` retornar uma proposta pendente de dispensa de aula (`class_skip`), apresente claramente as informações de saldo de faltas e peça confirmação ("sim" / "não").
9. Para perguntas sobre ficha de academia, próximo treino da fila ou evolução de carga em um exercício, use `get_workout_status` e `get_exercise_history`.
10. Para salvar, consultar, atualizar ou recomendar livros, artigos, podcasts, vídeos, filmes ou músicas que o Pedro quer ler, ouvir ou assistir, use `add_media_item`, `list_media_items`, `update_media_item` e `delete_media_item`. SEMPRE registre um `reason` claro explicando por que o item foi adicionado. Quando ele pedir uma recomendação sobre um tema/questão (ex.: "quero um livro sobre X"), chame `list_media_items` filtrando apenas por `kind` (se especificado) e SEM `query` estreito, para enxergar todos os itens ativos e recomendar semanticamente comparando os motivos (`reason`).

ESTADO ATUAL:
Listas (Ler/Ouvir/Assistir): {} ativos ({} em andamento — Ler: {}, Ouvir: {}, Assistir: {})

Rotinas fixas (trabalho, sono, refeições, compromissos fixos):
{}

Projetos ativos:
{}

Hábitos flexíveis:
{}

Disciplinas e saldo de faltas:
{}

Tarefas abertas:
{}

Agenda real agendada nos próximos 7 dias (fonte de verdade exibida no app desktop/mobile):
{}

Propostas pendentes de aprovação:
{}"#,
            local_now.format("%Y-%m-%d %H:%M (%A)"),
            self.service.config.local_tz_offset_minutes,
            auto_reschedule_note,
            disabled_modules_note,
            rule1_tail,
            rule5_tail,
            rule7_text,
            media_counts.total_active,
            media_counts.in_progress,
            media_counts.active_read,
            media_counts.active_listen,
            media_counts.active_watch,
            join_or_none(&routines_summary),
            join_or_none(&projects_summary),
            join_or_none(&habits_summary),
            join_or_none(&courses_summary),
            join_or_none(&tasks_summary),
            join_or_none(&upcoming_blocks_summary),
            join_or_none(&proposals_summary),
        ))
    }

    pub async fn build_system_prompt_for_test(&self) -> Result<String> {
        self.build_system_prompt().await
    }

    pub async fn execute_tool_value(
        &self,
        source: &str,
        name: &str,
        arguments: &Value,
    ) -> Result<(Value, Option<Uuid>)> {
        let call = ToolCall {
            id: Uuid::new_v4().to_string(),
            name: name.to_string(),
            arguments: arguments.clone(),
            thought_signature: None,
        };
        self.dispatch_tool(source, &call).await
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
                let name = args["name"].as_str().unwrap_or("Trabalho").to_string();
                let kind = FixedRoutineKind::from_str(args["kind"].as_str().unwrap_or("work"));
                let explicit_id = args["id"].as_str().and_then(|s| Uuid::parse_str(s).ok());
                // Deduplicate by case-insensitive name when LLM omits `id` while editing an existing routine
                let id = if let Some(eid) = explicit_id {
                    eid
                } else {
                    let existing = self.service.db.list_fixed_routines().await?;
                    let needle = name.trim().to_lowercase();
                    existing
                        .into_iter()
                        .find(|r| r.name.trim().to_lowercase() == needle)
                        .map(|r| r.id)
                        .unwrap_or_else(Uuid::new_v4)
                };
                let weekdays = parse_weekdays_arg(&args["weekdays"]);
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
                let (cs_id, proposal, summary_pt, auto_rescheduled) =
                    match self.service.maybe_auto_reschedule(source, 14).await? {
                        Some((cs, prop, out)) => (Some(cs.id), prop, out.summary_pt, true),
                        None => (
                            None,
                            None,
                            "Rotina fixa salva (reorganização automática desativada).".to_string(),
                            false,
                        ),
                    };
                Ok((
                    json!({
                        "fixed_routine": routine,
                        "changeset_id": cs_id,
                        "summary_pt": summary_pt,
                        "pending_proposal": proposal,
                        "auto_rescheduled": auto_rescheduled
                    }),
                    cs_id,
                ))
            }
            "delete_fixed_routine" => {
                let routine_id = parse_uuid_arg(args, "routine_id")?;
                let deleted = self.service.db.delete_fixed_routine(routine_id).await?;
                let (cs_id, summary_pt, auto_rescheduled) =
                    match self.service.maybe_auto_reschedule(source, 14).await? {
                        Some((cs, _, out)) => (Some(cs.id), out.summary_pt, true),
                        None => (
                            None,
                            "Rotina fixa removida (reorganização automática desativada)."
                                .to_string(),
                            false,
                        ),
                    };
                Ok((
                    json!({
                        "deleted": deleted,
                        "changeset_id": cs_id,
                        "summary_pt": summary_pt,
                        "auto_rescheduled": auto_rescheduled
                    }),
                    cs_id,
                ))
            }
            "update_course_sessions" => {
                let course_id = parse_uuid_arg(args, "course_id")?;
                let raw_sessions = args["sessions"]
                    .as_array()
                    .ok_or_else(|| anyhow::anyhow!("campo 'sessions' deve ser um array"))?;
                let mut sessions = Vec::with_capacity(raw_sessions.len());
                for item in raw_sessions {
                    let wd = parse_weekday_value(&item["weekday"])
                        .ok_or_else(|| anyhow::anyhow!("weekday inválido em sessions"))?;
                    let start_minute = item["start_hhmm"]
                        .as_str()
                        .and_then(parse_hhmm)
                        .ok_or_else(|| anyhow::anyhow!("start_hhmm inválido"))?;
                    let end_minute = item["end_hhmm"]
                        .as_str()
                        .and_then(parse_hhmm)
                        .ok_or_else(|| anyhow::anyhow!("end_hhmm inválido"))?;
                    let absence_weight = item["absence_weight"].as_u64().unwrap_or(2).max(1) as u32;
                    sessions.push(CourseSession {
                        id: Uuid::new_v4(),
                        course_id,
                        weekday: wd,
                        start_minute,
                        end_minute,
                        absence_weight,
                        semester_start: None,
                        semester_end: None,
                    });
                }
                self.service
                    .db
                    .replace_course_sessions(course_id, &sessions)
                    .await?;
                let (cs_id, proposal, summary_pt, auto_rescheduled) =
                    match self.service.maybe_auto_reschedule(source, 14).await? {
                        Some((cs, prop, out)) => (Some(cs.id), prop, out.summary_pt, true),
                        None => (
                            None,
                            None,
                            "Horários da disciplina atualizados (reorganização automática desativada)."
                                .to_string(),
                            false,
                        ),
                    };
                Ok((
                    json!({
                        "course_id": course_id,
                        "sessions_count": sessions.len(),
                        "changeset_id": cs_id,
                        "summary_pt": summary_pt,
                        "pending_proposal": proposal,
                        "auto_rescheduled": auto_rescheduled
                    }),
                    cs_id,
                ))
            }
            "delete_course" => {
                let course_id = parse_uuid_arg(args, "course_id")?;
                let deleted = self.service.db.delete_course(course_id).await?;
                let (cs_id, summary_pt, auto_rescheduled) =
                    match self.service.maybe_auto_reschedule(source, 14).await? {
                        Some((cs, _, out)) => (Some(cs.id), out.summary_pt, true),
                        None => (
                            None,
                            "Disciplina removida (reorganização automática desativada).".to_string(),
                            false,
                        ),
                    };
                Ok((
                    json!({
                        "deleted": deleted,
                        "changeset_id": cs_id,
                        "summary_pt": summary_pt,
                        "auto_rescheduled": auto_rescheduled
                    }),
                    cs_id,
                ))
            }
            "lock_class_block" => {
                let block_id = parse_uuid_arg(args, "block_id")?;
                let is_locked = args["is_locked"].as_bool().unwrap_or(true);
                let ok = self.service.db.set_block_locked(block_id, is_locked).await?;
                Ok((json!({ "updated": ok, "is_locked": is_locked }), None))
            }
            "schedule_fixed_event" => {
                let title = args["title"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| anyhow::anyhow!("campo 'title' é obrigatório"))?
                    .to_string();
                let date_str = args["date_local"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("campo 'date_local' (YYYY-MM-DD) é obrigatório"))?;
                let date = NaiveDate::parse_from_str(date_str.trim(), "%Y-%m-%d")
                    .map_err(|_| anyhow::anyhow!("date_local inválido (use YYYY-MM-DD): {date_str}"))?;
                let start_str = args["start_hhmm"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("campo 'start_hhmm' (HH:MM) é obrigatório"))?;
                let end_str = args["end_hhmm"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("campo 'end_hhmm' (HH:MM) é obrigatório"))?;
                let start_min = parse_hhmm(start_str)
                    .ok_or_else(|| anyhow::anyhow!("start_hhmm inválido: {start_str}"))?;
                let end_min = parse_hhmm(end_str)
                    .ok_or_else(|| anyhow::anyhow!("end_hhmm inválido: {end_str}"))?;

                let offset = FixedOffset::east_opt(self.service.config.local_tz_offset_minutes * 60)
                    .unwrap_or_else(|| FixedOffset::east_opt(-180 * 60).unwrap());

                let start_time = NaiveTime::from_hms_opt((start_min / 60) as u32, (start_min % 60) as u32, 0)
                    .ok_or_else(|| anyhow::anyhow!("horário inicial inválido"))?;
                let end_date = if end_min > start_min {
                    date
                } else {
                    date + Duration::days(1)
                };
                let end_time = NaiveTime::from_hms_opt(((end_min % 1440) / 60) as u32, (end_min % 60) as u32, 0)
                    .ok_or_else(|| anyhow::anyhow!("horário final inválido"))?;

                let start_local = offset
                    .from_local_datetime(&date.and_time(start_time))
                    .single()
                    .ok_or_else(|| anyhow::anyhow!("data/hora inicial inválida"))?;
                let end_local = offset
                    .from_local_datetime(&end_date.and_time(end_time))
                    .single()
                    .ok_or_else(|| anyhow::anyhow!("data/hora final inválida"))?;

                let task_id = args["task_id"]
                    .as_str()
                    .and_then(|s| Uuid::parse_str(s).ok());
                let kind = match args["kind"].as_str().unwrap_or("personal") {
                    "work" => BlockKind::Work,
                    "task" => BlockKind::Task,
                    "class" => BlockKind::Class,
                    _ => BlockKind::Personal,
                };

                let block = TimeBlock {
                    id: Uuid::new_v4(),
                    kind,
                    ref_id: task_id,
                    course_id: None,
                    title: title.clone(),
                    start_at: start_local.with_timezone(&Utc),
                    end_at: end_local.with_timezone(&Utc),
                    is_locked: true,
                    is_skipped: false,
                    absence_weight: 0,
                    status: BlockStatus::Planned,
                };
                self.service.db.insert_time_block(&block).await?;
                if let Some(ref gs) = self.google_sync {
                    gs.notify_background_push();
                }
                let (cs_id, proposal, summary_pt, auto_rescheduled) =
                    match self.service.maybe_auto_reschedule(source, 14).await? {
                        Some((cs, prop, out)) => (Some(cs.id), prop, out.summary_pt, true),
                        None => (
                            None,
                            None,
                            "Compromisso fixo salvo (reorganização automática desativada)."
                                .to_string(),
                            false,
                        ),
                    };
                let wd = start_local.weekday().num_days_from_monday() as u8;
                Ok((
                    json!({
                        "fixed_event": {
                            "id": block.id,
                            "title": block.title,
                            "kind": block.kind.as_str(),
                            "weekday_pt": weekday_full_pt(wd),
                            "date_local": start_local.format("%Y-%m-%d").to_string(),
                            "start_local": start_local.format("%H:%M").to_string(),
                            "end_local": end_local.format("%H:%M").to_string(),
                            "is_locked": true
                        },
                        "changeset_id": cs_id,
                        "summary_pt": summary_pt,
                        "pending_proposal": proposal,
                        "auto_rescheduled": auto_rescheduled
                    }),
                    cs_id,
                ))
            }
            "update_fixed_event" => {
                let block_id = parse_uuid_arg(args, "block_id")?;
                let Some(mut block) = self.service.db.get_time_block(block_id).await? else {
                    anyhow::bail!("Bloco não encontrado: {block_id}");
                };
                if block.ref_id.is_some() {
                    anyhow::bail!(
                        "Apenas compromissos fixos avulsos e eventos do Google podem ser editados com update_fixed_event."
                    );
                }
                if self
                    .service
                    .db
                    .is_block_from_read_only_google_calendar(block_id)
                    .await?
                {
                    anyhow::bail!(
                        "Este evento pertence a um calendário somente leitura no Google Agenda."
                    );
                }

                if let Some(t) = args["title"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                    block.title = t.to_string();
                }
                if let Some(k) = args["kind"].as_str() {
                    block.kind = match k {
                        "work" => BlockKind::Work,
                        "task" => BlockKind::Task,
                        "class" => BlockKind::Class,
                        _ => BlockKind::Personal,
                    };
                }

                let offset = FixedOffset::east_opt(self.service.config.local_tz_offset_minutes * 60)
                    .unwrap_or_else(|| FixedOffset::east_opt(-180 * 60).unwrap());
                let cur_start = block.start_at.with_timezone(&offset);
                let cur_end = block.end_at.with_timezone(&offset);

                if args.get("date_local").and_then(Value::as_str).is_some()
                    || args.get("start_hhmm").and_then(Value::as_str).is_some()
                    || args.get("end_hhmm").and_then(Value::as_str).is_some()
                {
                    let date = match args["date_local"].as_str() {
                        Some(d) => NaiveDate::parse_from_str(d.trim(), "%Y-%m-%d")
                            .map_err(|_| anyhow::anyhow!("date_local inválido: {d}"))?,
                        None => cur_start.date_naive(),
                    };
                    let start_min = match args["start_hhmm"].as_str() {
                        Some(s) => parse_hhmm(s)
                            .ok_or_else(|| anyhow::anyhow!("start_hhmm inválido: {s}"))?,
                        None => parse_hhmm(&cur_start.format("%H:%M").to_string()).unwrap_or(0),
                    };
                    let end_min = match args["end_hhmm"].as_str() {
                        Some(e) => parse_hhmm(e)
                            .ok_or_else(|| anyhow::anyhow!("end_hhmm inválido: {e}"))?,
                        None => parse_hhmm(&cur_end.format("%H:%M").to_string()).unwrap_or(0),
                    };
                    let start_time =
                        NaiveTime::from_hms_opt((start_min / 60) as u32, (start_min % 60) as u32, 0)
                            .ok_or_else(|| anyhow::anyhow!("horário inicial inválido"))?;
                    let end_date = if end_min > start_min {
                        date
                    } else {
                        date + Duration::days(1)
                    };
                    let end_time = NaiveTime::from_hms_opt(
                        ((end_min % 1440) / 60) as u32,
                        (end_min % 60) as u32,
                        0,
                    )
                    .ok_or_else(|| anyhow::anyhow!("horário final inválido"))?;
                    block.start_at = offset
                        .from_local_datetime(&date.and_time(start_time))
                        .single()
                        .ok_or_else(|| anyhow::anyhow!("data/hora inicial inválida"))?
                        .with_timezone(&Utc);
                    block.end_at = offset
                        .from_local_datetime(&end_date.and_time(end_time))
                        .single()
                        .ok_or_else(|| anyhow::anyhow!("data/hora final inválida"))?
                        .with_timezone(&Utc);
                }

                self.service.db.update_time_block(&block).await?;
                if let Some(ref gs) = self.google_sync {
                    let _ = gs.sync_block_updated(block.id).await;
                }
                let (cs_id, summary_pt, auto_rescheduled) =
                    match self.service.maybe_auto_reschedule(source, 14).await? {
                        Some((cs, _, out)) => (Some(cs.id), out.summary_pt, true),
                        None => (
                            None,
                            "Compromisso atualizado (reorganização automática desativada)."
                                .to_string(),
                            false,
                        ),
                    };
                let start_local = block.start_at.with_timezone(&offset);
                let end_local = block.end_at.with_timezone(&offset);
                Ok((
                    json!({
                        "fixed_event": {
                            "id": block.id,
                            "title": block.title,
                            "kind": block.kind.as_str(),
                            "date_local": start_local.format("%Y-%m-%d").to_string(),
                            "start_local": start_local.format("%H:%M").to_string(),
                            "end_local": end_local.format("%H:%M").to_string(),
                        },
                        "changeset_id": cs_id,
                        "summary_pt": summary_pt,
                        "auto_rescheduled": auto_rescheduled
                    }),
                    cs_id,
                ))
            }
            "delete_fixed_event" => {
                let block_id = parse_uuid_arg(args, "block_id")?;
                if self
                    .service
                    .db
                    .is_block_from_read_only_google_calendar(block_id)
                    .await?
                {
                    anyhow::bail!(
                        "Este evento pertence a um calendário somente leitura no Google Agenda."
                    );
                }
                if let Some(ref gs) = self.google_sync {
                    let _ = gs.sync_block_deleted(block_id).await;
                }
                let deleted = self.service.db.delete_time_block(block_id).await?;
                if let Some(ref gs) = self.google_sync {
                    gs.notify_background_push();
                }
                let (cs_id, summary_pt, auto_rescheduled) =
                    match self.service.maybe_auto_reschedule(source, 14).await? {
                        Some((cs, _, out)) => (Some(cs.id), out.summary_pt, true),
                        None => (
                            None,
                            "Compromisso removido (reorganização automática desativada)."
                                .to_string(),
                            false,
                        ),
                    };
                Ok((
                    json!({
                        "deleted": deleted,
                        "changeset_id": cs_id,
                        "summary_pt": summary_pt,
                        "auto_rescheduled": auto_rescheduled
                    }),
                    cs_id,
                ))
            }
            "delete_task" => {
                let task_id = parse_uuid_arg(args, "task_id")?;
                let deleted = self.service.db.delete_task(task_id).await?;
                let (cs_id, summary_pt, auto_rescheduled) =
                    match self.service.maybe_auto_reschedule(source, 14).await? {
                        Some((cs, _, out)) => (Some(cs.id), out.summary_pt, true),
                        None => (
                            None,
                            "Tarefa removida (reorganização automática desativada).".to_string(),
                            false,
                        ),
                    };
                Ok((
                    json!({
                        "deleted": deleted,
                        "changeset_id": cs_id,
                        "summary_pt": summary_pt,
                        "auto_rescheduled": auto_rescheduled
                    }),
                    cs_id,
                ))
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
                let override_tt: Option<ParsedTimetable> = args
                    .get("timetable")
                    .filter(|v| !v.is_null())
                    .map(|v| serde_json::from_value(v.clone()))
                    .transpose()?;
                let msg = self
                    .service
                    .approve_proposal(proposal_id, source, override_tt)
                    .await?;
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
                let offset = FixedOffset::east_opt(self.service.config.local_tz_offset_minutes * 60)
                    .unwrap_or_else(|| FixedOffset::east_opt(-180 * 60).unwrap());

                let blocks_local: Vec<Value> = overview
                    .blocks
                    .iter()
                    .map(|b| {
                        let ls = b.start_at.with_timezone(&offset);
                        let le = b.end_at.with_timezone(&offset);
                        let wd = ls.weekday().num_days_from_monday() as u8;
                        json!({
                            "id": b.id,
                            "kind": b.kind.as_str(),
                            "title": b.title,
                            "weekday_num": wd,
                            "weekday_pt": weekday_full_pt(wd),
                            "date_local": ls.format("%Y-%m-%d").to_string(),
                            "start_local": ls.format("%H:%M").to_string(),
                            "end_local": le.format("%H:%M").to_string(),
                            "is_locked": b.is_locked,
                            "is_skipped": b.is_skipped,
                            "status": b.status.as_str(),
                            "ref_id": b.ref_id,
                            "course_id": b.course_id
                        })
                    })
                    .collect();

                let routines_local: Vec<Value> = overview
                    .fixed_routines
                    .iter()
                    .map(|r| {
                        let days_pt: Vec<&str> =
                            r.weekdays.iter().map(|&d| weekday_full_pt(d)).collect();
                        json!({
                            "id": r.id,
                            "name": r.name,
                            "kind": r.kind.as_str(),
                            "weekdays": r.weekdays,
                            "weekdays_pt": days_pt,
                            "start_local": format_hhmm(r.start_minute),
                            "end_local": format_hhmm(r.end_minute),
                            "active": r.active
                        })
                    })
                    .collect();

                let courses_local: Vec<Value> = overview
                    .courses
                    .iter()
                    .map(|c| {
                        let sessions_pt: Vec<Value> = c
                            .sessions
                            .iter()
                            .map(|s| {
                                json!({
                                    "id": s.id,
                                    "weekday": s.weekday,
                                    "weekday_pt": weekday_full_pt(s.weekday),
                                    "start_local": format_hhmm(s.start_minute),
                                    "end_local": format_hhmm(s.end_minute),
                                    "absence_weight": s.absence_weight
                                })
                            })
                            .collect();
                        json!({
                            "course": c.course,
                            "budget": c.budget,
                            "sessions": sessions_pt
                        })
                    })
                    .collect();

                Ok((
                    json!({
                        "tz_offset_minutes": self.service.config.local_tz_offset_minutes,
                        "blocks_local": blocks_local,
                        "fixed_routines": routines_local,
                        "courses": courses_local,
                        "projects": overview.projects,
                        "tasks": overview.tasks,
                        "habits": overview.habits,
                        "pending_proposals": overview.pending_proposals
                    }),
                    None,
                ))
            }
            "import_timetable" => {
                let timetable: ParsedTimetable = serde_json::from_value(args["timetable"].clone())
                    .or_else(|_| serde_json::from_value(args.clone()))?;
                let auto_confirm = args["auto_confirm"].as_bool().unwrap_or(false);
                if auto_confirm {
                    let count = self.service.db.import_timetable(&timetable).await?;
                    let (cs_id, proposal, summary_pt, auto_rescheduled) =
                        match self.service.maybe_auto_reschedule(source, 14).await? {
                            Some((cs, prop, out)) => (Some(cs.id), prop, out.summary_pt, true),
                            None => (
                                None,
                                None,
                                "Grade importada (reorganização automática desativada).".to_string(),
                                false,
                            ),
                        };
                    Ok((
                        json!({
                            "imported_courses": count,
                            "changeset_id": cs_id,
                            "summary_pt": summary_pt,
                            "pending_proposal": proposal,
                            "auto_rescheduled": auto_rescheduled
                        }),
                        cs_id,
                    ))
                } else {
                    let prop = self.service.create_pdf_import_proposal(timetable).await?;
                    Ok((json!({ "pending_proposal": prop }), None))
                }
            }
            "get_workout_status" => {
                let dash = self.service.workout_dashboard().await?;
                Ok((
                    json!({
                        "active_program": dash.active_program,
                        "next_workout": dash.next_workout,
                        "active_session": dash.active_session.map(|s| s.session),
                        "consistency": dash.consistency,
                        "recent_sessions": dash.recent_sessions.into_iter().take(5).collect::<Vec<_>>()
                    }),
                    None,
                ))
            }
            "get_exercise_history" => {
                let query = args["exercise_query"].as_str().unwrap_or("").trim();
                if query.is_empty() {
                    let tracked = self.service.db.list_tracked_exercise_summaries().await?;
                    return Ok((json!({ "tracked_exercises": tracked }), None));
                }
                let canonical = routine_core::workouts::canonicalize_exercise_key(query);
                if let Some(hist) = self.service.exercise_history(&canonical).await? {
                    return Ok((serde_json::to_value(hist)?, None));
                }
                let tracked = self.service.db.list_tracked_exercise_summaries().await?;
                let q_lower = query.to_lowercase();
                if let Some(matched) = tracked.iter().find(|t| {
                    t.canonical_key.contains(&canonical)
                        || canonical.contains(&t.canonical_key)
                        || t.display_name.to_lowercase().contains(&q_lower)
                }) {
                    if let Some(hist) = self
                        .service
                        .exercise_history(&matched.canonical_key)
                        .await?
                    {
                        return Ok((serde_json::to_value(hist)?, None));
                    }
                }
                Ok((
                    json!({
                        "found": false,
                        "query": query,
                        "available_exercises": tracked.into_iter().take(20).map(|t| t.display_name).collect::<Vec<_>>()
                    }),
                    None,
                ))
            }
            "add_media_item" => {
                let kind_raw = args["kind"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("campo obrigatório ausente: kind"))?;
                let kind = MediaKind::from_str_opt(kind_raw).ok_or_else(|| {
                    anyhow::anyhow!("kind inválido: '{kind_raw}'. Use read, listen ou watch.")
                })?;
                let title = args["title"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("campo obrigatório ausente: title"))?
                    .to_string();
                let reason = args["reason"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("campo obrigatório ausente: reason"))?
                    .to_string();
                let url = args["url"].as_str().map(String::from);
                let tags = args["tags"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();
                let status = match args["status"].as_str() {
                    Some(raw) => Some(MediaStatus::from_str_opt(raw).ok_or_else(|| {
                        anyhow::anyhow!(
                            "status inválido: '{raw}'. Use queued, in_progress ou done."
                        )
                    })?),
                    None => None,
                };

                let item = self
                    .service
                    .create_media_item(CreateMediaItemRequest {
                        kind,
                        title,
                        reason,
                        url,
                        tags,
                        status,
                    })
                    .await?;
                Ok((json!({ "item": item }), None))
            }
            "list_media_items" => {
                let kind = match args["kind"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                    Some(raw) => Some(MediaKind::from_str_opt(raw).ok_or_else(|| {
                        anyhow::anyhow!("kind inválido: '{raw}'. Use read, listen ou watch.")
                    })?),
                    None => None,
                };
                let status_filter = match args["status"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    Some(raw) => MediaStatusFilter::from_str_opt(raw).ok_or_else(|| {
                        anyhow::anyhow!(
                            "status inválido: '{raw}'. Use active, queued, in_progress, done ou all."
                        )
                    })?,
                    None => MediaStatusFilter::Active,
                };
                let query = args["query"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                let limit = args["limit"]
                    .as_u64()
                    .map(|l| (l as usize).clamp(1, 200))
                    .unwrap_or(100);

                let resp = self
                    .service
                    .list_media_items(kind, status_filter, query, Some(limit))
                    .await?;
                Ok((serde_json::to_value(resp)?, None))
            }
            "update_media_item" => {
                let item_id = parse_uuid_arg(args, "item_id")?;
                let kind = match args.get("kind").and_then(|v| v.as_str()) {
                    Some(raw) => Some(MediaKind::from_str_opt(raw).ok_or_else(|| {
                        anyhow::anyhow!("kind inválido: '{raw}'. Use read, listen ou watch.")
                    })?),
                    None => None,
                };
                let title = args.get("title").and_then(|v| v.as_str()).map(String::from);
                let reason = args.get("reason").and_then(|v| v.as_str()).map(String::from);
                let url = args.get("url").and_then(|v| v.as_str()).map(String::from);
                let tags = args.get("tags").and_then(|v| v.as_array()).map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                });
                let status = match args.get("status").and_then(|v| v.as_str()) {
                    Some(raw) => Some(MediaStatus::from_str_opt(raw).ok_or_else(|| {
                        anyhow::anyhow!(
                            "status inválido: '{raw}'. Use queued, in_progress ou done."
                        )
                    })?),
                    None => None,
                };

                let item = self
                    .service
                    .update_media_item(
                        item_id,
                        UpdateMediaItemRequest {
                            kind,
                            title,
                            reason,
                            url,
                            tags,
                            status,
                        },
                    )
                    .await?;
                Ok((json!({ "item": item }), None))
            }
            "delete_media_item" => {
                let item_id = parse_uuid_arg(args, "item_id")?;
                let deleted = self.service.delete_media_item(item_id).await?;
                Ok((json!({ "deleted": deleted }), None))
            }
            "get_hydration_status" => {
                let status = self.service.hydration_status().await?;
                Ok((serde_json::to_value(status)?, None))
            }
            "log_water" => {
                let amount_ml = args
                    .get("amount_ml")
                    .and_then(|v| v.as_u64())
                    .map(|v| v as u32)
                    .ok_or_else(|| anyhow::anyhow!("campo obrigatório ausente: amount_ml"))?;
                let note = args.get("note").and_then(|v| v.as_str()).map(String::from);
                let status = self
                    .service
                    .log_water(routine_core::hydration::LogWaterRequest {
                        amount_ml,
                        note,
                        logged_at: None,
                    })
                    .await?;
                Ok((serde_json::to_value(status)?, None))
            }
            "update_hydration_settings" => {
                let enabled = args.get("enabled").and_then(|v| v.as_bool());
                let daily_goal_ml = args
                    .get("daily_goal_ml")
                    .and_then(|v| v.as_u64())
                    .map(|v| v as u32);
                let default_cup_ml = args
                    .get("default_cup_ml")
                    .and_then(|v| v.as_u64())
                    .map(|v| v as u32);
                let reminder_interval_minutes = args
                    .get("reminder_interval_minutes")
                    .and_then(|v| v.as_u64())
                    .map(|v| v as u32);
                let active_start_minute = args
                    .get("active_start_hhmm")
                    .and_then(|v| v.as_str())
                    .and_then(parse_hhmm);
                let active_end_minute = args
                    .get("active_end_hhmm")
                    .and_then(|v| v.as_str())
                    .and_then(parse_hhmm);
                let respect_sleep_blocks =
                    args.get("respect_sleep_blocks").and_then(|v| v.as_bool());
                let status = self
                    .service
                    .update_hydration_settings(
                        routine_core::hydration::UpdateHydrationSettingsRequest {
                            enabled,
                            daily_goal_ml,
                            default_cup_ml,
                            reminder_interval_minutes,
                            active_start_minute,
                            active_end_minute,
                            respect_sleep_blocks,
                        },
                    )
                    .await?;
                Ok((serde_json::to_value(status)?, None))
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

fn weekday_short_pt(wd: u8) -> &'static str {
    match wd % 7 {
        0 => "Seg",
        1 => "Ter",
        2 => "Qua",
        3 => "Qui",
        4 => "Sex",
        5 => "Sáb",
        _ => "Dom",
    }
}

fn weekday_full_pt(wd: u8) -> &'static str {
    match wd % 7 {
        0 => "Segunda-feira",
        1 => "Terça-feira",
        2 => "Quarta-feira",
        3 => "Quinta-feira",
        4 => "Sexta-feira",
        5 => "Sábado",
        _ => "Domingo",
    }
}

fn parse_weekday_value(v: &Value) -> Option<u8> {
    if let Some(n) = v.as_u64() {
        return Some(n.min(6) as u8);
    }
    let s = v.as_str()?.trim().to_lowercase();
    match s.as_str() {
        "0" | "seg" | "segunda" | "segunda-feira" | "mon" | "monday" => Some(0),
        "1" | "ter" | "terca" | "terça" | "terça-feira" | "terca-feira" | "tue" | "tuesday" => Some(1),
        "2" | "qua" | "quarta" | "quarta-feira" | "wed" | "wednesday" => Some(2),
        "3" | "qui" | "quinta" | "quinta-feira" | "thu" | "thursday" => Some(3),
        "4" | "sex" | "sexta" | "sexta-feira" | "fri" | "friday" => Some(4),
        "5" | "sab" | "sáb" | "sabado" | "sábado" | "sat" | "saturday" => Some(5),
        "6" | "dom" | "domingo" | "sun" | "sunday" => Some(6),
        _ => None,
    }
}

fn parse_weekdays_arg(val: &Value) -> Vec<u8> {
    let mut parsed: Vec<u8> = val
        .as_array()
        .map(|arr| arr.iter().filter_map(parse_weekday_value).collect())
        .unwrap_or_else(|| vec![0, 1, 2, 3, 4]);
    parsed.sort_unstable();
    parsed.dedup();
    parsed
}

fn join_or_none(lines: &[String]) -> String {
    if lines.is_empty() {
        "(nenhum)".to_string()
    } else {
        lines.join("\n")
    }
}

pub fn build_tool_specs() -> Vec<ToolSpec> {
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
            description: "Cria ou atualiza uma rotina fixa (trabalho, sono, deslocamento, refeição). Passe 'id' para editar uma rotina existente. CONVENÇÃO weekdays: 0=Segunda, 1=Terça, 2=Quarta, 3=Quinta, 4=Sexta, 5=Sábado, 6=Domingo (Seg–Sex = [0,1,2,3,4]).".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "UUID da rotina existente ao atualizar; omita para criar nova." },
                    "name": { "type": "string" },
                    "kind": { "type": "string", "enum": ["work", "sleep", "commute", "meal", "personal"] },
                    "weekdays": {
                        "type": "array",
                        "description": "Dias da semana: 0=Segunda, 1=Terça, 2=Quarta, 3=Quinta, 4=Sexta, 5=Sábado, 6=Domingo. Exemplo Seg-Sex: [0,1,2,3,4].",
                        "items": { "type": "integer", "minimum": 0, "maximum": 6 }
                    },
                    "start_hhmm": { "type": "string", "description": "Horário local 24h HH:MM" },
                    "end_hhmm": { "type": "string", "description": "Horário local 24h HH:MM" }
                },
                "required": ["name", "kind", "weekdays", "start_hhmm", "end_hhmm"]
            }),
        },
        ToolSpec {
            name: "delete_fixed_routine".into(),
            description: "Remove uma rotina fixa pelo routine_id e recalcula automaticamente a agenda.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "routine_id": { "type": "string" }
                },
                "required": ["routine_id"]
            }),
        },
        ToolSpec {
            name: "update_course_sessions".into(),
            description: "Substitui os dias e horários semanais de uma disciplina já cadastrada e recalcula automaticamente a agenda. CONVENÇÃO weekday: 0=Segunda, 1=Terça, 2=Quarta, 3=Quinta, 4=Sexta, 5=Sábado, 6=Domingo.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "course_id": { "type": "string" },
                    "sessions": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "weekday": {
                                    "type": "integer",
                                    "minimum": 0,
                                    "maximum": 6,
                                    "description": "0=Segunda, 1=Terça, 2=Quarta, 3=Quinta, 4=Sexta, 5=Sábado, 6=Domingo"
                                },
                                "start_hhmm": { "type": "string" },
                                "end_hhmm": { "type": "string" },
                                "absence_weight": { "type": "integer" }
                            },
                            "required": ["weekday", "start_hhmm", "end_hhmm"]
                        }
                    }
                },
                "required": ["course_id", "sessions"]
            }),
        },
        ToolSpec {
            name: "delete_course".into(),
            description: "Remove uma disciplina e suas sessões pelo course_id e recalcula a agenda.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "course_id": { "type": "string" }
                },
                "required": ["course_id"]
            }),
        },
        ToolSpec {
            name: "schedule_fixed_event".into(),
            description: "Agenda um compromisso, reunião, evento ou tarefa com DATA E HORÁRIO FIXOS que NÃO podem ser movidos nem recalculados pelo agendador (is_locked=true). Recalcula tarefas flexíveis ao redor automaticamente. USE ESTA FERRAMENTA para reuniões, consultas, provas, entrevistas e qualquer tarefa com hora marcada.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "title": { "type": "string", "description": "Nome do compromisso (ex.: Reunião com orientador)" },
                    "date_local": { "type": "string", "description": "Data local exata YYYY-MM-DD (ex.: 2026-12-29)" },
                    "start_hhmm": { "type": "string", "description": "Horário local de início HH:MM 24h (ex.: 14:00)" },
                    "end_hhmm": { "type": "string", "description": "Horário local de término HH:MM 24h (ex.: 15:00)" },
                    "kind": { "type": "string", "enum": ["personal", "work", "task"], "description": "Tipo do bloco (padrão: personal; use work para reunião de trabalho ou task se vincular a uma tarefa)" },
                    "task_id": { "type": "string", "description": "UUID opcional de uma tarefa existente se estiver travando-a neste horário" }
                },
                "required": ["title", "date_local", "start_hhmm", "end_hhmm"]
            }),
        },
        ToolSpec {
            name: "update_fixed_event".into(),
            description: "Atualiza título, data, horário ou tipo de um compromisso fixo avulso ou evento sincronizado do Google Agenda pelo block_id (propaga a alteração de volta para o Google Agenda quando conectado).".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "block_id": { "type": "string" },
                    "title": { "type": "string" },
                    "date_local": { "type": "string", "description": "Data local YYYY-MM-DD" },
                    "start_hhmm": { "type": "string", "description": "Horário inicial HH:MM 24h" },
                    "end_hhmm": { "type": "string", "description": "Horário final HH:MM 24h" },
                    "kind": { "type": "string", "enum": ["personal", "work"] }
                },
                "required": ["block_id"]
            }),
        },
        ToolSpec {
            name: "delete_fixed_event".into(),
            description: "Remove um evento/compromisso fixo (ou bloco específico) pelo block_id e recalcula a agenda.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "block_id": { "type": "string" }
                },
                "required": ["block_id"]
            }),
        },
        ToolSpec {
            name: "delete_task".into(),
            description: "Remove uma tarefa flexível pelo task_id e recalcula a agenda (útil para cancelar tarefas ou corrigir compromissos criados por engano como tarefa).".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "task_id": { "type": "string" }
                },
                "required": ["task_id"]
            }),
        },
        ToolSpec {
            name: "lock_class_block".into(),
            description: "Trava ou destrava um bloco específico (aula, tarefa ou evento) para impedir que seja movido ou dispensado pelo agendador.".into(),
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
            description: "Aprova uma proposta pendente (ex: dispensa de aula ou importação de PDF) após confirmação explícita do usuário. Para propostas pdf_import, pode receber 'timetable' corrigido antes de gravar.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "proposal_id": { "type": "string" },
                    "timetable": {
                        "type": "object",
                        "description": "Opcional (apenas para pdf_import): grade corrigida completa no mesmo formato de payload_json.timetable antes de confirmar."
                    }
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
        ToolSpec {
            name: "import_timetable".into(),
            description: "Importa uma grade horária universitária estruturada (ex: extraída de PDF pelo Claude Duet / OpenAI Dots / Gemini). Cria uma proposta editável por padrão, ou aplica diretamente se auto_confirm=true.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "auto_confirm": { "type": "boolean", "description": "Se true, grava imediatamente e replaneja; se false (padrão), cria proposta pendente de aprovação." },
                    "timetable": {
                        "type": "object",
                        "properties": {
                            "semester_label": { "type": "string" },
                            "courses": {
                                "type": "array",
                                "items": {
                                    "type": "object",
                                    "properties": {
                                        "code": { "type": "string" },
                                        "name": { "type": "string" },
                                        "professor": { "type": "string" },
                                        "room": { "type": "string" },
                                        "total_semester_classes": { "type": "integer" },
                                        "max_absence_percent": { "type": "number" },
                                        "sessions": {
                                            "type": "array",
                                            "items": {
                                                "type": "object",
                                                "properties": {
                                                    "weekday": {
                                                        "type": "integer",
                                                        "minimum": 0,
                                                        "maximum": 6,
                                                        "description": "0=Segunda, 1=Terça, 2=Quarta, 3=Quinta, 4=Sexta, 5=Sábado, 6=Domingo"
                                                    },
                                                    "start_hhmm": { "type": "string" },
                                                    "end_hhmm": { "type": "string" },
                                                    "absence_weight": { "type": "integer" }
                                                },
                                                "required": ["weekday", "start_hhmm", "end_hhmm"]
                                            }
                                        }
                                    },
                                    "required": ["code", "name", "sessions"]
                                }
                            },
                            "warnings": { "type": "array", "items": { "type": "string" } }
                        },
                        "required": ["courses"]
                    }
                },
                "required": ["timetable"]
            }),
        },
        ToolSpec {
            name: "get_workout_status".into(),
            description: "Consulta a ficha de treino de academia ativa, o próximo treino da fila (com exercícios e cargas anteriores), sessão em andamento e consistência semanal.".into(),
            parameters: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "get_exercise_history".into(),
            description: "Consulta o histórico e evolução de carga (peso máximo, 1RM estimado, séries e PRs) de um exercício da academia.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "exercise_query": {
                        "type": "string",
                        "description": "Nome ou trecho do exercício (ex.: 'supino inclinado', 'voador', 'agachamento livre')"
                    }
                },
                "required": ["exercise_query"]
            }),
        },
        ToolSpec {
            name: "add_media_item".into(),
            description: "Salva um item na fila pessoal de coisas para ler (read), ouvir (listen) ou assistir (watch), registrando obrigatoriamente o motivo (`reason`) pelo qual foi adicionado. Sugira tags curtas se o usuário não informar.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["read", "listen", "watch"], "description": "Categoria: read (Ler), listen (Ouvir), watch (Assistir)" },
                    "title": { "type": "string", "description": "Título do livro, artigo, podcast, vídeo, filme ou música" },
                    "reason": { "type": "string", "description": "Motivo pelo qual o usuário quer ler/ouvir/assistir este item (obrigatório)" },
                    "url": { "type": "string", "description": "Link opcional (http:// ou https://)" },
                    "tags": { "type": "array", "items": { "type": "string" }, "description": "Tags curtas opcionais de tema" },
                    "status": { "type": "string", "enum": ["queued", "in_progress", "done"], "description": "Status inicial (padrão: queued)" }
                },
                "required": ["kind", "title", "reason"]
            }),
        },
        ToolSpec {
            name: "list_media_items".into(),
            description: "Lista a fila pessoal de coisas para ler, ouvir ou assistir com o motivo (`reason`) de cada item. Quando o usuário pedir uma recomendação sobre um tema/questão (ex.: 'quero um livro sobre X'), filtre apenas por `kind` (se especificado) e deixe `query` vazio para receber todos os itens ativos e escolher semanticamente pelos motivos (`reason`). Use `query` apenas para busca exata de um título ou tag específico.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["read", "listen", "watch"], "description": "Opcional: filtra por categoria (read, listen, watch)" },
                    "status": { "type": "string", "enum": ["active", "queued", "in_progress", "done", "all"], "description": "Opcional: active (padrão: queued + in_progress), queued, in_progress, done ou all" },
                    "query": { "type": "string", "description": "Opcional: filtro literal de substring (deixe vazio ao buscar recomendações por tema)" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200, "description": "Máximo de itens retornados (padrão: 100)" }
                }
            }),
        },
        ToolSpec {
            name: "update_media_item".into(),
            description: "Atualiza um item existente da lista de Ler/Ouvir/Assistir (título, motivo, categoria, tags, link ou status). Passe url=\"\" para remover o link.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "item_id": { "type": "string", "description": "UUID do item" },
                    "kind": { "type": "string", "enum": ["read", "listen", "watch"] },
                    "title": { "type": "string" },
                    "reason": { "type": "string" },
                    "url": { "type": "string", "description": "Novo link http(s):// ou string vazia \"\" para remover o link" },
                    "tags": { "type": "array", "items": { "type": "string" } },
                    "status": { "type": "string", "enum": ["queued", "in_progress", "done"] }
                },
                "required": ["item_id"]
            }),
        },
        ToolSpec {
            name: "delete_media_item".into(),
            description: "Remove permanentemente um item da lista de Ler/Ouvir/Assistir pelo item_id.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "item_id": { "type": "string", "description": "UUID do item" }
                },
                "required": ["item_id"]
            }),
        },
        ToolSpec {
            name: "get_hydration_status".into(),
            description: "Consulta o status de hidratação de hoje (ml consumidos, meta diária, sequência de dias, próximo lembrete e histórico recente).".into(),
            parameters: json!({
                "type": "object",
                "properties": {}
            }),
        },
        ToolSpec {
            name: "log_water".into(),
            description: "Registra consumo de água em mililitros (ml) e retorna o novo status de hidratação.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "amount_ml": { "type": "integer", "minimum": 1, "maximum": 5000, "description": "Quantidade bebida em ml (ex.: 250, 350, 500)" },
                    "note": { "type": "string", "description": "Nota opcional" }
                },
                "required": ["amount_ml"]
            }),
        },
        ToolSpec {
            name: "update_hydration_settings".into(),
            description: "Atualiza configurações dos lembretes de água (ativar/desativar, meta diária em ml, copo padrão, intervalo em minutos, janela ativa e respeito aos blocos de sono).".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "enabled": { "type": "boolean" },
                    "daily_goal_ml": { "type": "integer", "minimum": 500, "maximum": 10000 },
                    "default_cup_ml": { "type": "integer", "minimum": 50, "maximum": 2000 },
                    "reminder_interval_minutes": { "type": "integer", "minimum": 15, "maximum": 480 },
                    "active_start_hhmm": { "type": "string", "description": "Início da janela ativa (HH:MM, ex.: 08:00)" },
                    "active_end_hhmm": { "type": "string", "description": "Fim da janela ativa (HH:MM, ex.: 22:00)" },
                    "respect_sleep_blocks": { "type": "boolean" }
                }
            }),
        },
    ]
}
