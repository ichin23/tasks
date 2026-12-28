use std::time::{Duration, Instant};

use chrono::{DateTime, Local, Utc};
use iced::widget::{button, column, container, row, text, Space};
use iced::{Alignment, Element, Length, Subscription, Task, Theme, time};
use routine_core::api::{
    ChatMessageDto, ChatResponse, CreateProjectRequest, CreateTaskRequest, ScheduleOverview,
    SseEvent, UpsertHabitRequest,
};
use routine_core::{
    BlockStatus, ParsedCourseEntry, ParsedCourseSession, ParsedTimetable, PendingProposal,
    Priority, ProposalPayload, TimeBlock, TimeWindow,
};
use uuid::Uuid;

use crate::client::{RoutineClient, SseStreamMessage, run_sse_loop};
use crate::config::DesktopConfig;
use crate::theme::neumorphic;
use crate::theme::spring::{SpringSpec, SpringValue};
use crate::theme::{Palette, TypeScale};
use crate::views;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavSection {
    Today,
    Week,
    Projects,
    Courses,
    Settings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionState {
    Connecting,
    Connected,
    Disconnected(String),
}

#[derive(Debug, Clone)]
pub struct PdfDraft {
    pub proposal_id: Uuid,
    pub timetable: ParsedTimetable,
}

#[derive(Debug, Clone, Default)]
pub struct ProjectForm {
    pub expanded: bool,
    pub name: String,
    pub description: String,
    pub priority: Option<Priority>,
}

#[derive(Debug, Clone, Default)]
pub struct TaskForm {
    pub project_id: Option<Uuid>,
    pub title: String,
    pub estimated_minutes: String,
}

#[derive(Debug, Clone)]
pub struct HabitForm {
    pub expanded: bool,
    pub name: String,
    pub duration_minutes: String,
    pub target_per_week: String,
    pub min_per_week: String,
    pub allowed_start: String,
    pub allowed_end: String,
    pub priority: Priority,
}

impl Default for HabitForm {
    fn default() -> Self {
        Self {
            expanded: false,
            name: String::new(),
            duration_minutes: "75".to_string(),
            target_per_week: "4".to_string(),
            min_per_week: "2".to_string(),
            allowed_start: "06:00".to_string(),
            allowed_end: "22:00".to_string(),
            priority: Priority::High,
        }
    }
}

pub struct RoutineApp {
    pub config: DesktopConfig,
    pub client: RoutineClient,
    pub section: NavSection,
    pub connection: ConnectionState,
    pub overview: Option<ScheduleOverview>,
    pub chat_messages: Vec<ChatMessageDto>,
    pub chat_input: String,
    pub chat_busy: bool,
    pub status_banner: Option<(String, bool)>,
    pub busy: bool,
    pub show_sleep_in_week: bool,

    // Drawer + expressive spring physics
    pub drawer_open: bool,
    pub drawer_spring: SpringValue,
    pub last_tick: Instant,
    pub wave_phase: f32,
    pub now_utc: DateTime<Utc>,

    // Inline forms
    pub project_form: ProjectForm,
    pub task_form: TaskForm,
    pub habit_form: HabitForm,

    // PDF Import & inline timetable editor
    pub pdf_hint: String,
    pub pdf_uploading: bool,
    pub pdf_draft: Option<PdfDraft>,

    // Settings form buffers
    pub settings_url: String,
    pub settings_token: String,
}

#[derive(Debug, Clone)]
pub enum Message {
    Navigate(NavSection),
    ToggleDrawer,
    ToggleTheme,
    ToggleNotifications,
    ToggleShowSleep,
    RefreshAll,

    // Async API responses
    OverviewLoaded(Result<ScheduleOverview, String>),
    ChatHistoryLoaded(Result<Vec<ChatMessageDto>, String>),
    ChatReplied(Result<ChatResponse, String>),
    ActionFinished(Result<String, String>),
    HealthChecked(Result<String, String>),

    // Chat / Agent drawer
    ChatInputChanged(String),
    SendChat,
    SendQuickPrompt(String),

    // Quick schedule actions
    TriggerReschedule,
    TriggerUndo,
    CompleteBlock(Uuid, Option<Uuid>),
    DelayTask(Uuid, u32),
    ToggleBlockLock(Uuid, bool),
    ApproveProposal(Uuid, Option<ParsedTimetable>),
    RejectProposal(Uuid),

    // Projects / Tasks / Habits
    ToggleProjectForm,
    ProjectNameChanged(String),
    ProjectDescChanged(String),
    ProjectPrioritySelected(Priority),
    SubmitProject,
    UpdateProjectPriority(Uuid, Priority),
    OpenTaskForm(Uuid),
    CancelTaskForm,
    TaskTitleChanged(String),
    TaskMinutesChanged(String),
    SubmitTask,
    BreakProjectWithAi(String),

    ToggleHabitForm,
    HabitNameChanged(String),
    HabitDurationChanged(String),
    HabitTargetChanged(String),
    HabitMinChanged(String),
    HabitStartChanged(String),
    HabitEndChanged(String),
    HabitPrioritySelected(Priority),
    SubmitHabit,

    // PDF import & preview editing
    PdfHintChanged(String),
    PickPdfFile,
    PdfFilePicked(Option<(String, Vec<u8>)>),
    PdfImportCreated(Result<PendingProposal, String>),
    OpenPdfProposalEditor(Uuid),
    PdfDraftCourseName(usize, String),
    PdfDraftCourseCode(usize, String),
    PdfDraftCourseRoom(usize, String),
    PdfDraftCourseClasses(usize, String),
    PdfDraftSessionWeekday(usize, usize, u8),
    PdfDraftSessionStart(usize, usize, String),
    PdfDraftSessionEnd(usize, usize, String),
    PdfDraftRemoveCourse(usize),
    PdfDraftAddCourse,
    PdfDraftApprove,
    PdfDraftDiscard,

    // Settings
    SettingsUrlChanged(String),
    SettingsTokenChanged(String),
    SaveSettings,
    TestConnection,

    // Subscriptions
    SseReceived(SseStreamMessage),
    AnimationTick(Instant),
    ClockTick,
    DismissBanner,
}

impl RoutineApp {
    pub fn boot() -> (Self, Task<Message>) {
        let config = DesktopConfig::load();
        let client = RoutineClient::new(&config.server_url, &config.api_token);
        let drawer_open = config.agent_drawer_open;
        let initial_drawer = if drawer_open { 1.0 } else { 0.0 };

        let app = Self {
            settings_url: config.server_url.clone(),
            settings_token: config.api_token.clone(),
            drawer_open,
            drawer_spring: SpringValue::new(initial_drawer, SpringSpec::DEFAULT_SPATIAL),
            last_tick: Instant::now(),
            wave_phase: 0.0,
            now_utc: Utc::now(),
            config,
            client: client.clone(),
            section: NavSection::Today,
            connection: ConnectionState::Connecting,
            overview: None,
            chat_messages: Vec::new(),
            chat_input: String::new(),
            chat_busy: false,
            status_banner: None,
            busy: true,
            show_sleep_in_week: false,
            project_form: ProjectForm::default(),
            task_form: TaskForm::default(),
            habit_form: HabitForm::default(),
            pdf_hint: String::new(),
            pdf_uploading: false,
            pdf_draft: None,
        };

        let init_tasks = Task::batch([
            fetch_overview_task(client.clone()),
            fetch_history_task(client),
        ]);
        (app, init_tasks)
    }

    pub fn title(&self) -> String {
        let section_name = match self.section {
            NavSection::Today => "Hoje",
            NavSection::Week => "Semana",
            NavSection::Projects => "Projetos & Hábitos",
            NavSection::Courses => "Aulas & Faltas",
            NavSection::Settings => "Configurações",
        };
        format!("Routine — {section_name}")
    }

    pub fn theme(&self) -> Theme {
        self.palette().iced_theme()
    }

    pub fn palette(&self) -> Palette {
        Palette::for_mode(self.config.dark_mode)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Navigate(section) => {
                self.section = section;
                Task::none()
            }
            Message::ToggleDrawer => {
                self.drawer_open = !self.drawer_open;
                self.config.agent_drawer_open = self.drawer_open;
                self.drawer_spring
                    .set_target(if self.drawer_open { 1.0 } else { 0.0 });
                self.last_tick = Instant::now();
                let _ = self.config.save();
                Task::none()
            }
            Message::ToggleTheme => {
                self.config.dark_mode = !self.config.dark_mode;
                let _ = self.config.save();
                Task::none()
            }
            Message::ToggleNotifications => {
                self.config.notifications_enabled = !self.config.notifications_enabled;
                let _ = self.config.save();
                Task::none()
            }
            Message::ToggleShowSleep => {
                self.show_sleep_in_week = !self.show_sleep_in_week;
                Task::none()
            }
            Message::RefreshAll => {
                self.busy = true;
                Task::batch([
                    fetch_overview_task(self.client.clone()),
                    fetch_history_task(self.client.clone()),
                ])
            }
            Message::OverviewLoaded(res) => {
                self.busy = false;
                match res {
                    Ok(ov) => {
                        self.connection = ConnectionState::Connected;
                        // Keep pdf_draft synced if a pending PDF proposal disappeared
                        if let Some(draft) = &self.pdf_draft
                            && !ov.pending_proposals.iter().any(|p| p.id == draft.proposal_id)
                        {
                            self.pdf_draft = None;
                        }
                        self.overview = Some(ov);
                    }
                    Err(err) => {
                        self.connection = ConnectionState::Disconnected(err.clone());
                        self.status_banner = Some((err, true));
                    }
                }
                Task::none()
            }
            Message::ChatHistoryLoaded(res) => {
                if let Ok(msgs) = res {
                    self.chat_messages = msgs;
                }
                Task::none()
            }
            Message::ChatInputChanged(val) => {
                self.chat_input = val;
                Task::none()
            }
            Message::SendChat => {
                let msg = self.chat_input.trim().to_string();
                if msg.is_empty() || self.chat_busy {
                    return Task::none();
                }
                self.chat_input.clear();
                self.dispatch_chat(msg)
            }
            Message::SendQuickPrompt(msg) => {
                if self.chat_busy {
                    return Task::none();
                }
                if !self.drawer_open {
                    self.drawer_open = true;
                    self.drawer_spring.set_target(1.0);
                    self.last_tick = Instant::now();
                }
                self.dispatch_chat(msg)
            }
            Message::ChatReplied(res) => {
                self.chat_busy = false;
                match res {
                    Ok(resp) => {
                        self.chat_messages.push(ChatMessageDto {
                            id: Uuid::new_v4(),
                            source: "agent_desktop".to_string(),
                            role: "assistant".to_string(),
                            content: resp.reply,
                            created_at: Utc::now(),
                        });
                        Task::batch([
                            fetch_overview_task(self.client.clone()),
                            fetch_history_task(self.client.clone()),
                        ])
                    }
                    Err(err) => {
                        self.status_banner = Some((err.clone(), true));
                        self.chat_messages.push(ChatMessageDto {
                            id: Uuid::new_v4(),
                            source: "system".to_string(),
                            role: "assistant".to_string(),
                            content: format!("Erro ao falar com o agente: {err}"),
                            created_at: Utc::now(),
                        });
                        Task::none()
                    }
                }
            }
            Message::TriggerReschedule => {
                self.busy = true;
                let client = self.client.clone();
                Task::perform(
                    async move {
                        client
                            .reschedule(14)
                            .await
                            .map(|r| r.summary_pt)
                            .map_err(|e| e.to_string())
                    },
                    Message::ActionFinished,
                )
            }
            Message::TriggerUndo => {
                self.busy = true;
                let client = self.client.clone();
                Task::perform(
                    async move {
                        client
                            .undo(None)
                            .await
                            .map(|r| {
                                if r.reverted {
                                    "Última alteração desfeita com sucesso.".to_string()
                                } else {
                                    "Nenhuma alteração recente para desfazer.".to_string()
                                }
                            })
                            .map_err(|e| e.to_string())
                    },
                    Message::ActionFinished,
                )
            }
            Message::CompleteBlock(block_id, task_id) => {
                self.busy = true;
                let client = self.client.clone();
                Task::perform(
                    async move {
                        client
                            .set_block_status(block_id, BlockStatus::Completed)
                            .await
                            .map_err(|e| e.to_string())?;
                        if let Some(tid) = task_id {
                            client
                                .report_task_progress(tid, 0, None, true)
                                .await
                                .map_err(|e| e.to_string())?;
                        }
                        Ok("Bloco concluído e agenda atualizada.".to_string())
                    },
                    Message::ActionFinished,
                )
            }
            Message::DelayTask(task_id, extra_mins) => {
                self.busy = true;
                let client = self.client.clone();
                Task::perform(
                    async move {
                        client
                            .report_task_progress(task_id, 0, Some(extra_mins), false)
                            .await
                            .map_err(|e| e.to_string())?;
                        Ok(format!(
                            "Adicionados +{extra_mins} min à tarefa e semana replanejada."
                        ))
                    },
                    Message::ActionFinished,
                )
            }
            Message::ToggleBlockLock(block_id, new_locked) => {
                self.busy = true;
                let client = self.client.clone();
                Task::perform(
                    async move {
                        client
                            .set_block_locked(block_id, new_locked)
                            .await
                            .map_err(|e| e.to_string())?;
                        Ok(if new_locked {
                            "Bloco travado (prova / obrigatório). O agente não sugerirá falta."
                                .to_string()
                        } else {
                            "Bloco destravado.".to_string()
                        })
                    },
                    Message::ActionFinished,
                )
            }
            Message::ApproveProposal(id, timetable) => {
                self.busy = true;
                let client = self.client.clone();
                Task::perform(
                    async move {
                        client
                            .approve_proposal(id, timetable)
                            .await
                            .map(|r| r.message)
                            .map_err(|e| e.to_string())
                    },
                    Message::ActionFinished,
                )
            }
            Message::RejectProposal(id) => {
                self.busy = true;
                if self.pdf_draft.as_ref().is_some_and(|d| d.proposal_id == id) {
                    self.pdf_draft = None;
                }
                let client = self.client.clone();
                Task::perform(
                    async move {
                        client
                            .reject_proposal(id)
                            .await
                            .map(|r| r.message)
                            .map_err(|e| e.to_string())
                    },
                    Message::ActionFinished,
                )
            }
            Message::ActionFinished(res) => {
                self.busy = false;
                match res {
                    Ok(msg) => {
                        self.status_banner = Some((msg, false));
                        fetch_overview_task(self.client.clone())
                    }
                    Err(err) => {
                        self.status_banner = Some((err, true));
                        Task::none()
                    }
                }
            }

            // -------- Projects / Tasks / Habits --------
            Message::ToggleProjectForm => {
                self.project_form.expanded = !self.project_form.expanded;
                Task::none()
            }
            Message::ProjectNameChanged(v) => {
                self.project_form.name = v;
                Task::none()
            }
            Message::ProjectDescChanged(v) => {
                self.project_form.description = v;
                Task::none()
            }
            Message::ProjectPrioritySelected(p) => {
                self.project_form.priority = Some(p);
                Task::none()
            }
            Message::SubmitProject => {
                let name = self.project_form.name.trim().to_string();
                if name.is_empty() {
                    self.status_banner = Some(("Informe o nome do projeto.".to_string(), true));
                    return Task::none();
                }
                let req = CreateProjectRequest {
                    name: name.clone(),
                    description: self.project_form.description.trim().to_string(),
                    priority: self.project_form.priority.unwrap_or(Priority::High),
                    color_token: "primary".to_string(),
                    deadline_at: None,
                };
                self.project_form = ProjectForm::default();
                self.busy = true;
                let client = self.client.clone();
                Task::perform(
                    async move {
                        client
                            .create_project(req)
                            .await
                            .map(|_| format!("Projeto '{name}' criado."))
                            .map_err(|e| e.to_string())
                    },
                    Message::ActionFinished,
                )
            }
            Message::UpdateProjectPriority(id, prio) => {
                self.busy = true;
                let client = self.client.clone();
                Task::perform(
                    async move {
                        client
                            .update_project_priority(id, prio)
                            .await
                            .map_err(|e| e.to_string())?;
                        let _ = client.reschedule(14).await;
                        Ok(format!(
                            "Prioridade atualizada para {} e semana recalculada.",
                            prio.label_pt()
                        ))
                    },
                    Message::ActionFinished,
                )
            }
            Message::OpenTaskForm(project_id) => {
                self.task_form = TaskForm {
                    project_id: Some(project_id),
                    title: String::new(),
                    estimated_minutes: "90".to_string(),
                };
                Task::none()
            }
            Message::CancelTaskForm => {
                self.task_form = TaskForm::default();
                Task::none()
            }
            Message::TaskTitleChanged(v) => {
                self.task_form.title = v;
                Task::none()
            }
            Message::TaskMinutesChanged(v) => {
                self.task_form.estimated_minutes = v;
                Task::none()
            }
            Message::SubmitTask => {
                let Some(project_id) = self.task_form.project_id else {
                    return Task::none();
                };
                let title = self.task_form.title.trim().to_string();
                if title.is_empty() {
                    return Task::none();
                }
                let mins = self
                    .task_form
                    .estimated_minutes
                    .trim()
                    .parse::<u32>()
                    .unwrap_or(60)
                    .max(15);
                let req = CreateTaskRequest {
                    project_id,
                    parent_task_id: None,
                    title: title.clone(),
                    notes: String::new(),
                    estimated_minutes: mins,
                    deadline_at: None,
                    priority_override: None,
                    min_chunk_minutes: 30,
                    max_chunk_minutes: 120,
                    depends_on: Vec::new(),
                };
                self.task_form = TaskForm::default();
                self.busy = true;
                let client = self.client.clone();
                Task::perform(
                    async move {
                        client
                            .create_task(req)
                            .await
                            .map_err(|e| e.to_string())?;
                        let _ = client.reschedule(14).await;
                        Ok(format!("Tarefa '{title}' adicionada e encaixada na agenda."))
                    },
                    Message::ActionFinished,
                )
            }
            Message::BreakProjectWithAi(project_name) => {
                let prompt = format!(
                    "Quebre o projeto '{project_name}' em subtarefas práticas com estimativas realistas e dependências, e já encaixe na minha semana."
                );
                if !self.drawer_open {
                    self.drawer_open = true;
                    self.drawer_spring.set_target(1.0);
                    self.last_tick = Instant::now();
                }
                self.dispatch_chat(prompt)
            }
            Message::ToggleHabitForm => {
                self.habit_form.expanded = !self.habit_form.expanded;
                Task::none()
            }
            Message::HabitNameChanged(v) => {
                self.habit_form.name = v;
                Task::none()
            }
            Message::HabitDurationChanged(v) => {
                self.habit_form.duration_minutes = v;
                Task::none()
            }
            Message::HabitTargetChanged(v) => {
                self.habit_form.target_per_week = v;
                Task::none()
            }
            Message::HabitMinChanged(v) => {
                self.habit_form.min_per_week = v;
                Task::none()
            }
            Message::HabitStartChanged(v) => {
                self.habit_form.allowed_start = v;
                Task::none()
            }
            Message::HabitEndChanged(v) => {
                self.habit_form.allowed_end = v;
                Task::none()
            }
            Message::HabitPrioritySelected(p) => {
                self.habit_form.priority = p;
                Task::none()
            }
            Message::SubmitHabit => {
                let name = self.habit_form.name.trim().to_string();
                if name.is_empty() {
                    self.status_banner = Some(("Informe o nome do hábito.".to_string(), true));
                    return Task::none();
                }
                let duration_minutes = self
                    .habit_form
                    .duration_minutes
                    .trim()
                    .parse::<u32>()
                    .unwrap_or(75)
                    .max(15);
                let target_per_week = self
                    .habit_form
                    .target_per_week
                    .trim()
                    .parse::<u8>()
                    .unwrap_or(4)
                    .clamp(1, 7);
                let min_per_week = self
                    .habit_form
                    .min_per_week
                    .trim()
                    .parse::<u8>()
                    .unwrap_or(2)
                    .min(target_per_week);
                let window = TimeWindow::from_hhmm(
                    &self.habit_form.allowed_start,
                    &self.habit_form.allowed_end,
                )
                .unwrap_or_else(|| TimeWindow::new(6 * 60, 22 * 60));

                let req = UpsertHabitRequest {
                    id: None,
                    name: name.clone(),
                    priority: self.habit_form.priority,
                    duration_minutes,
                    target_per_week,
                    min_per_week,
                    max_per_day: 1,
                    allowed_windows: vec![window],
                    preferred_windows: vec![],
                    color_token: "secondary".to_string(),
                };
                self.habit_form = HabitForm::default();
                self.busy = true;
                let client = self.client.clone();
                Task::perform(
                    async move {
                        client
                            .upsert_habit(req)
                            .await
                            .map_err(|e| e.to_string())?;
                        let _ = client.reschedule(14).await;
                        Ok(format!("Hábito '{name}' salvo e encaixado na semana."))
                    },
                    Message::ActionFinished,
                )
            }

            // -------- PDF Import & Editor --------
            Message::PdfHintChanged(v) => {
                self.pdf_hint = v;
                Task::none()
            }
            Message::PickPdfFile => {
                if self.pdf_uploading {
                    return Task::none();
                }
                Task::perform(
                    async move {
                        let handle = rfd::AsyncFileDialog::new()
                            .set_title("Selecionar PDF da Grade Horária")
                            .add_filter("PDF", &["pdf"])
                            .pick_file()
                            .await?;
                        let name = handle.file_name();
                        let bytes = handle.read().await;
                        Some((name, bytes))
                    },
                    Message::PdfFilePicked,
                )
            }
            Message::PdfFilePicked(Some((filename, bytes))) => {
                self.pdf_uploading = true;
                self.status_banner = Some((
                    format!("Enviando '{filename}' para leitura multimodal..."),
                    false,
                ));
                let client = self.client.clone();
                let hint = if self.pdf_hint.trim().is_empty() {
                    None
                } else {
                    Some(self.pdf_hint.clone())
                };
                Task::perform(
                    async move {
                        client
                            .import_pdf(bytes, filename, hint)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::PdfImportCreated,
                )
            }
            Message::PdfFilePicked(None) => Task::none(),
            Message::PdfImportCreated(res) => {
                self.pdf_uploading = false;
                match res {
                    Ok(prop) => {
                        if let ProposalPayload::PdfImport { timetable } = prop.payload {
                            self.pdf_draft = Some(PdfDraft {
                                proposal_id: prop.id,
                                timetable,
                            });
                            self.section = NavSection::Courses;
                        }
                        self.status_banner = Some((
                            "PDF lido! Revise e ajuste as disciplinas abaixo antes de confirmar."
                                .to_string(),
                            false,
                        ));
                        fetch_overview_task(self.client.clone())
                    }
                    Err(err) => {
                        self.status_banner = Some((err, true));
                        Task::none()
                    }
                }
            }
            Message::OpenPdfProposalEditor(proposal_id) => {
                if let Some(ov) = &self.overview
                    && let Some(prop) = ov.pending_proposals.iter().find(|p| p.id == proposal_id)
                    && let ProposalPayload::PdfImport { timetable } = &prop.payload
                {
                    self.pdf_draft = Some(PdfDraft {
                        proposal_id,
                        timetable: timetable.clone(),
                    });
                    self.section = NavSection::Courses;
                }
                Task::none()
            }
            Message::PdfDraftCourseName(idx, val) => {
                if let Some(d) = &mut self.pdf_draft
                    && let Some(c) = d.timetable.courses.get_mut(idx)
                {
                    c.name = val;
                }
                Task::none()
            }
            Message::PdfDraftCourseCode(idx, val) => {
                if let Some(d) = &mut self.pdf_draft
                    && let Some(c) = d.timetable.courses.get_mut(idx)
                {
                    c.code = val;
                }
                Task::none()
            }
            Message::PdfDraftCourseRoom(idx, val) => {
                if let Some(d) = &mut self.pdf_draft
                    && let Some(c) = d.timetable.courses.get_mut(idx)
                {
                    c.room = val;
                }
                Task::none()
            }
            Message::PdfDraftCourseClasses(idx, val) => {
                if let Some(d) = &mut self.pdf_draft
                    && let Some(c) = d.timetable.courses.get_mut(idx)
                    && let Ok(n) = val.trim().parse::<u32>()
                {
                    c.total_semester_classes = n;
                }
                Task::none()
            }
            Message::PdfDraftSessionWeekday(cidx, sidx, wd) => {
                if let Some(d) = &mut self.pdf_draft
                    && let Some(c) = d.timetable.courses.get_mut(cidx)
                    && let Some(s) = c.sessions.get_mut(sidx)
                {
                    s.weekday = wd.min(6);
                }
                Task::none()
            }
            Message::PdfDraftSessionStart(cidx, sidx, val) => {
                if let Some(d) = &mut self.pdf_draft
                    && let Some(c) = d.timetable.courses.get_mut(cidx)
                    && let Some(s) = c.sessions.get_mut(sidx)
                {
                    s.start_hhmm = val;
                }
                Task::none()
            }
            Message::PdfDraftSessionEnd(cidx, sidx, val) => {
                if let Some(d) = &mut self.pdf_draft
                    && let Some(c) = d.timetable.courses.get_mut(cidx)
                    && let Some(s) = c.sessions.get_mut(sidx)
                {
                    s.end_hhmm = val;
                }
                Task::none()
            }
            Message::PdfDraftRemoveCourse(idx) => {
                if let Some(d) = &mut self.pdf_draft
                    && idx < d.timetable.courses.len()
                {
                    d.timetable.courses.remove(idx);
                }
                Task::none()
            }
            Message::PdfDraftAddCourse => {
                if let Some(d) = &mut self.pdf_draft {
                    d.timetable.courses.push(ParsedCourseEntry {
                        code: "NOVA".to_string(),
                        name: "Nova Disciplina".to_string(),
                        professor: String::new(),
                        room: String::new(),
                        total_semester_classes: 60,
                        max_absence_percent: 0.25,
                        sessions: vec![ParsedCourseSession {
                            weekday: 0,
                            start_hhmm: "08:00".to_string(),
                            end_hhmm: "10:00".to_string(),
                            absence_weight: 2,
                        }],
                    });
                }
                Task::none()
            }
            Message::PdfDraftApprove => {
                if let Some(draft) = self.pdf_draft.take() {
                    return self.update(Message::ApproveProposal(
                        draft.proposal_id,
                        Some(draft.timetable),
                    ));
                }
                Task::none()
            }
            Message::PdfDraftDiscard => {
                if let Some(draft) = self.pdf_draft.take() {
                    return self.update(Message::RejectProposal(draft.proposal_id));
                }
                Task::none()
            }

            // -------- Settings --------
            Message::SettingsUrlChanged(v) => {
                self.settings_url = v;
                Task::none()
            }
            Message::SettingsTokenChanged(v) => {
                self.settings_token = v;
                Task::none()
            }
            Message::SaveSettings => {
                self.config.server_url = self.settings_url.trim().trim_end_matches('/').to_string();
                self.config.api_token = self.settings_token.trim().to_string();
                self.client = RoutineClient::new(&self.config.server_url, &self.config.api_token);
                let save_msg = match self.config.save() {
                    Ok(()) => "Configurações salvas. Reconectando ao servidor...".to_string(),
                    Err(e) => format!("Configurações aplicadas, mas erro ao salvar arquivo: {e}"),
                };
                self.status_banner = Some((save_msg, false));
                self.connection = ConnectionState::Connecting;
                Task::batch([
                    fetch_overview_task(self.client.clone()),
                    fetch_history_task(self.client.clone()),
                ])
            }
            Message::TestConnection => {
                let client = RoutineClient::new(
                    self.settings_url.trim().trim_end_matches('/'),
                    self.settings_token.trim(),
                );
                Task::perform(
                    async move {
                        let h = client.health().await.map_err(|e| e.to_string())?;
                        let _ = client.overview().await.map_err(|e| e.to_string())?;
                        Ok(format!(
                            "Conexão OK! Servidor ativo (LLM: {}).",
                            h.llm_provider
                        ))
                    },
                    Message::HealthChecked,
                )
            }
            Message::HealthChecked(res) => {
                match res {
                    Ok(msg) => {
                        self.connection = ConnectionState::Connected;
                        self.status_banner = Some((msg, false));
                    }
                    Err(err) => {
                        self.connection = ConnectionState::Disconnected(err.clone());
                        self.status_banner = Some((err, true));
                    }
                }
                Task::none()
            }

            // -------- Real-time SSE & Animations --------
            Message::SseReceived(msg) => match msg {
                SseStreamMessage::Connected => {
                    self.connection = ConnectionState::Connected;
                    Task::none()
                }
                SseStreamMessage::Disconnected(reason) => {
                    self.connection = ConnectionState::Disconnected(reason);
                    Task::none()
                }
                SseStreamMessage::Event(ev) => {
                    match &ev {
                        SseEvent::ScheduleUpdated { summary_pt, .. } => {
                            self.status_banner = Some((summary_pt.clone(), false));
                        }
                        SseEvent::ProposalCreated { proposal } => {
                            self.status_banner = Some((
                                "Nova proposta do agente aguardando sua aprovação.".to_string(),
                                false,
                            ));
                            if self.config.notifications_enabled {
                                send_desktop_notification(
                                    "Routine — Aprovação necessária",
                                    &proposal.summary_pt,
                                );
                            }
                        }
                        SseEvent::ProposalResolved { approved, .. } => {
                            let label = if *approved {
                                "Proposta aprovada."
                            } else {
                                "Proposta rejeitada."
                            };
                            self.status_banner = Some((label.to_string(), false));
                        }
                        SseEvent::Reminder {
                            title,
                            starts_in_minutes,
                            ..
                        } => {
                            let body = format!("{title} começa em {starts_in_minutes} min.");
                            self.status_banner = Some((body.clone(), false));
                            if self.config.notifications_enabled {
                                send_desktop_notification("Routine — Lembrete", &body);
                            }
                        }
                    }
                    Task::batch([
                        fetch_overview_task(self.client.clone()),
                        fetch_history_task(self.client.clone()),
                    ])
                }
            },
            Message::AnimationTick(now) => {
                let dt = now.saturating_duration_since(self.last_tick).as_secs_f32();
                self.last_tick = now;
                self.drawer_spring.step(dt);
                self.wave_phase = (self.wave_phase + dt * 2.2) % std::f32::consts::TAU;
                Task::none()
            }
            Message::ClockTick => {
                self.now_utc = Utc::now();
                Task::none()
            }
            Message::DismissBanner => {
                self.status_banner = None;
                Task::none()
            }
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let sse_key = (
            self.config.normalized_base_url(),
            self.config.api_token.clone(),
        );
        let sse = Subscription::run_with(sse_key, sse_stream_builder).map(Message::SseReceived);

        let clock = time::every(Duration::from_secs(30)).map(|_| Message::ClockTick);

        let anim = if !self.drawer_spring.is_settled() || self.section == NavSection::Today {
            time::every(Duration::from_millis(33)).map(Message::AnimationTick)
        } else {
            Subscription::none()
        };

        Subscription::batch([sse, clock, anim])
    }

    pub fn view(&self) -> Element<'_, Message> {
        let p = self.palette();

        let rail = self.view_nav_rail(p);

        let main_content = match self.section {
            NavSection::Today => views::today::view(self, p),
            NavSection::Week => views::week::view(self, p),
            NavSection::Projects => views::projects::view(self, p),
            NavSection::Courses => views::courses::view(self, p),
            NavSection::Settings => views::settings::view(self, p),
        };

        let mut center_col = column![].spacing(12).height(Length::Fill).width(Length::Fill);

        if let Some((banner_text, is_error)) = &self.status_banner {
            let (bg, fg, accent) = if *is_error {
                (p.error_container, p.on_error_container, p.error)
            } else {
                (p.secondary_container, p.on_secondary_container, p.secondary)
            };
            let banner = container(
                row![
                    text(banner_text.as_str()).size(TypeScale::BODY_MEDIUM).color(fg),
                    Space::new().width(Length::Fill),
                    button(text("Fechar").size(TypeScale::LABEL_MEDIUM))
                        .padding([4, 12])
                        .style(neumorphic::tonal_button(p))
                        .on_press(Message::DismissBanner),
                ]
                .align_y(Alignment::Center)
                .spacing(12),
            )
            .padding([10, 16])
            .width(Length::Fill)
            .style(neumorphic::block_tile(bg, fg, accent, 16.0));

            center_col = center_col.push(banner);
        }

        center_col = center_col.push(main_content);

        let center_pane = container(center_col)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([20, 24])
            .style(neumorphic::canvas_surface(p));

        let mut root = row![rail, center_pane].height(Length::Fill).width(Length::Fill);

        let drawer_factor = self.drawer_spring.value.clamp(0.0, 1.08);
        if drawer_factor > 0.02 {
            let width = (360.0 * drawer_factor).clamp(24.0, 390.0);
            root = root.push(views::agent_drawer::view(self, p, width));
        }

        root.into()
    }

    fn view_nav_rail(&self, p: Palette) -> Element<'_, Message> {
        let pending_count = self
            .overview
            .as_ref()
            .map(|o| o.pending_proposals.len())
            .unwrap_or(0);

        let conn_dot_color = match &self.connection {
            ConnectionState::Connected => p.success,
            ConnectionState::Connecting => p.tertiary,
            ConnectionState::Disconnected(_) => p.error,
        };
        let conn_label = match &self.connection {
            ConnectionState::Connected => "Online",
            ConnectionState::Connecting => "Conectando",
            ConnectionState::Disconnected(_) => "Offline",
        };

        let nav_btn = |label: &'static str, section: NavSection, badge: Option<usize>| {
            let active = self.section == section;
            let mut label_row = row![text(label)
                .size(TypeScale::LABEL_LARGE)
                .font(if active {
                    TypeScale::bold_font()
                } else {
                    TypeScale::medium_font()
                })]
            .spacing(8)
            .align_y(Alignment::Center);

            if let Some(count) = badge
                && count > 0
            {
                label_row = label_row.push(
                    container(
                        text(count.to_string())
                            .size(TypeScale::LABEL_SMALL)
                            .font(TypeScale::bold_font()),
                    )
                    .padding([2, 7])
                    .style(neumorphic::pill_badge(p.tertiary, p.on_tertiary)),
                );
            }

            button(label_row)
                .width(Length::Fill)
                .padding([12, 16])
                .style(neumorphic::nav_item_button(p, active))
                .on_press(Message::Navigate(section))
        };

        let brand = column![
            text("Routine")
                .size(TypeScale::TITLE_LARGE)
                .font(TypeScale::bold_font())
                .color(p.primary),
            row![
                container(Space::new().width(8).height(8))
                    .style(neumorphic::pill_badge(conn_dot_color, conn_dot_color)),
                text(conn_label)
                    .size(TypeScale::LABEL_SMALL)
                    .color(p.on_surface_variant),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(4);

        let theme_label = if self.config.dark_mode {
            "Tema Claro"
        } else {
            "Tema Escuro"
        };
        let drawer_label = if self.drawer_open {
            "Ocultar Agente"
        } else {
            "Abrir Agente"
        };

        let rail_content = column![
            brand,
            Space::new().height(16),
            nav_btn("Hoje", NavSection::Today, Some(pending_count)),
            nav_btn("Semana", NavSection::Week, None),
            nav_btn("Projetos", NavSection::Projects, None),
            nav_btn("Aulas & Faltas", NavSection::Courses, None),
            nav_btn("Configurações", NavSection::Settings, None),
            Space::new().height(Length::Fill),
            button(
                text(drawer_label)
                    .size(TypeScale::LABEL_LARGE)
                    .font(TypeScale::bold_font())
            )
            .width(Length::Fill)
            .padding([10, 14])
            .style(neumorphic::primary_button(p))
            .on_press(Message::ToggleDrawer),
            button(text("Sincronizar").size(TypeScale::LABEL_MEDIUM))
                .width(Length::Fill)
                .padding([8, 14])
                .style(neumorphic::tonal_button(p))
                .on_press(Message::RefreshAll),
            button(text(theme_label).size(TypeScale::LABEL_MEDIUM))
                .width(Length::Fill)
                .padding([8, 14])
                .style(neumorphic::tonal_button(p))
                .on_press(Message::ToggleTheme),
        ]
        .spacing(8)
        .height(Length::Fill);

        container(rail_content)
            .width(Length::Fixed(196.0))
            .height(Length::Fill)
            .padding([20, 14])
            .style(neumorphic::rail_surface(p))
            .into()
    }

    fn dispatch_chat(&mut self, msg: String) -> Task<Message> {
        self.chat_busy = true;
        self.chat_messages.push(ChatMessageDto {
            id: Uuid::new_v4(),
            source: "agent_desktop".to_string(),
            role: "user".to_string(),
            content: msg.clone(),
            created_at: Utc::now(),
        });
        let client = self.client.clone();
        Task::perform(
            async move { client.send_chat(msg).await.map_err(|e| e.to_string()) },
            Message::ChatReplied,
        )
    }

    /// Returns the currently active block or the next upcoming planned block today.
    pub fn focus_block(&self) -> Option<(&TimeBlock, bool)> {
        let ov = self.overview.as_ref()?;
        let now = self.now_utc;
        if let Some(active) = ov.blocks.iter().find(|b| {
            !b.is_skipped
                && b.status != BlockStatus::Completed
                && b.start_at <= now
                && b.end_at > now
        }) {
            return Some((active, true));
        }
        ov.blocks
            .iter()
            .filter(|b| !b.is_skipped && b.status != BlockStatus::Completed && b.start_at > now)
            .min_by_key(|b| b.start_at)
            .map(|b| (b, false))
    }

    pub fn format_local_range(start: DateTime<Utc>, end: DateTime<Utc>) -> String {
        let s = start.with_timezone(&Local);
        let e = end.with_timezone(&Local);
        format!("{}–{}", s.format("%H:%M"), e.format("%H:%M"))
    }
}

fn fetch_overview_task(client: RoutineClient) -> Task<Message> {
    Task::perform(
        async move { client.overview().await.map_err(|e| e.to_string()) },
        Message::OverviewLoaded,
    )
}

fn fetch_history_task(client: RoutineClient) -> Task<Message> {
    Task::perform(
        async move { client.chat_history(60).await.map_err(|e| e.to_string()) },
        Message::ChatHistoryLoaded,
    )
}

fn sse_stream_builder(
    key: &(String, String),
) -> std::pin::Pin<Box<dyn futures_util::Stream<Item = SseStreamMessage> + Send>> {
    let base_url = key.0.clone();
    let token = key.1.clone();
    Box::pin(iced::stream::channel(
        32,
        move |mut output: iced::futures::channel::mpsc::Sender<SseStreamMessage>| async move {
            run_sse_loop(base_url, token, |ev| {
                let _ = output.try_send(ev);
            })
            .await;
        },
    ))
}

fn send_desktop_notification(summary: &str, body: &str) {
    let summary = summary.to_string();
    let body = body.to_string();
    std::thread::spawn(move || {
        let _ = notify_rust::Notification::new()
            .summary(&summary)
            .body(&body)
            .appname("Routine")
            .show();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration as ChronoDuration;
    use routine_core::BlockKind;

    fn sample_app() -> RoutineApp {
        let config = DesktopConfig {
            server_url: "http://127.0.0.1:9".to_string(),
            api_token: "test".to_string(),
            dark_mode: true,
            notifications_enabled: false,
            agent_drawer_open: true,
        };
        let client = RoutineClient::new(&config.server_url, &config.api_token);
        RoutineApp {
            settings_url: config.server_url.clone(),
            settings_token: config.api_token.clone(),
            drawer_open: true,
            drawer_spring: SpringValue::new(1.0, SpringSpec::DEFAULT_SPATIAL),
            last_tick: Instant::now(),
            wave_phase: 0.0,
            now_utc: Utc::now(),
            config,
            client,
            section: NavSection::Today,
            connection: ConnectionState::Connecting,
            overview: None,
            chat_messages: Vec::new(),
            chat_input: String::new(),
            chat_busy: false,
            status_banner: None,
            busy: false,
            show_sleep_in_week: false,
            project_form: ProjectForm::default(),
            task_form: TaskForm::default(),
            habit_form: HabitForm::default(),
            pdf_hint: String::new(),
            pdf_uploading: false,
            pdf_draft: None,
        }
    }

    #[test]
    fn navigates_and_animates_drawer_spring() {
        let mut app = sample_app();
        let _ = app.update(Message::Navigate(NavSection::Week));
        assert_eq!(app.section, NavSection::Week);

        let _ = app.update(Message::ToggleDrawer);
        assert!(!app.drawer_open);
        assert_eq!(app.drawer_spring.target, 0.0);

        for _ in 0..80 {
            app.drawer_spring.step(1.0 / 60.0);
        }
        assert!(app.drawer_spring.value < 0.01);
    }

    #[test]
    fn sse_events_update_connection_and_banner() {
        let mut app = sample_app();
        let _ = app.update(Message::SseReceived(SseStreamMessage::Connected));
        assert_eq!(app.connection, ConnectionState::Connected);

        let _ = app.update(Message::SseReceived(SseStreamMessage::Event(
            SseEvent::ScheduleUpdated {
                changeset_id: None,
                summary_pt: "Semana atualizada pelo WhatsApp".to_string(),
            },
        )));
        assert_eq!(
            app.status_banner,
            Some(("Semana atualizada pelo WhatsApp".to_string(), false))
        );
    }

    #[test]
    fn focus_block_picks_active_over_future() {
        let mut app = sample_app();
        let now = app.now_utc;
        let active = TimeBlock {
            id: Uuid::new_v4(),
            kind: BlockKind::Task,
            ref_id: None,
            course_id: None,
            title: "TCC — Revisão".to_string(),
            start_at: now - ChronoDuration::minutes(15),
            end_at: now + ChronoDuration::minutes(45),
            is_locked: false,
            is_skipped: false,
            absence_weight: 0,
            status: BlockStatus::Planned,
        };
        let next = TimeBlock {
            id: Uuid::new_v4(),
            kind: BlockKind::Habit,
            ref_id: None,
            course_id: None,
            title: "Academia".to_string(),
            start_at: now + ChronoDuration::hours(2),
            end_at: now + ChronoDuration::hours(3),
            is_locked: false,
            is_skipped: false,
            absence_weight: 0,
            status: BlockStatus::Planned,
        };
        app.overview = Some(ScheduleOverview {
            generated_at: now,
            blocks: vec![next, active.clone()],
            projects: vec![],
            tasks: vec![],
            habits: vec![],
            courses: vec![],
            fixed_routines: vec![],
            pending_proposals: vec![],
            recent_changesets: vec![],
        });

        let (blk, is_now) = app.focus_block().expect("should find active block");
        assert!(is_now);
        assert_eq!(blk.id, active.id);
    }
}
