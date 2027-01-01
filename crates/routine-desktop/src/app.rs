use std::time::{Duration, Instant};

use chrono::{DateTime, Duration as ChronoDuration, Local, Timelike, Utc};
use iced::widget::{button, column, container, row, text, Space};
use iced::{Alignment, Element, Length, Subscription, Task, Theme, time};
use routine_core::absence::compute_budget;
use routine_core::api::{
    ChatMessageDto, ChatResponse, CourseWithBudget, CreateProjectRequest, CreateTaskRequest,
    ScheduleOverview, SseEvent, UpsertHabitRequest,
};
use routine_core::settings::AppSettings;
use routine_core::{
    BlockKind, BlockStatus, ClassSkipCandidate, Course, CourseSession, ParsedCourseEntry,
    ParsedCourseSession, ParsedTimetable, PendingProposal, Priority, Project, ProjectStatus,
    ProposalKind, ProposalPayload, ProposalStatus, RecurringHabit, Task as CoreTask, TaskStatus,
    TimeBlock, TimeWindow,
};
use uuid::Uuid;

use crate::client::{RoutineClient, SseStreamMessage, run_sse_loop};
use crate::config::DesktopConfig;
use crate::theme::neumorphic;
use crate::theme::spring::{SpringSpec, SpringValue};
use crate::theme::{Palette, TypeScale};
use crate::views;
use crate::widgets::icons::{IconKind, icon, icon_styled};

pub const CHAT_SCROLL_ID: &str = "agent-chat-feed";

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
    pub demo_mode: bool,
    pub section: NavSection,
    pub connection: ConnectionState,
    pub overview: Option<ScheduleOverview>,
    pub app_settings: AppSettings,
    pub chat_messages: Vec<ChatMessageDto>,
    pub chat_input: String,
    pub chat_busy: bool,
    pub status_banner: Option<(String, bool)>,
    pub busy: bool,
    pub show_sleep_in_week: bool,
    pub week_offset: i64,

    // Navigation rail + Agent drawer with M3 Expressive spring physics
    pub rail_expanded: bool,
    pub rail_spring: SpringValue,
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
    ToggleRail,
    ToggleDrawer,
    ToggleTheme,
    ToggleNotifications,
    ToggleShowSleep,
    ShiftWeek(i64),
    ResetWeek,
    RefreshAll,

    // Async API responses
    OverviewLoaded(Result<ScheduleOverview, String>),
    SettingsLoaded(Result<AppSettings, String>),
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
        let args: Vec<String> = std::env::args().collect();
        let demo_mode = args.iter().any(|a| a == "--demo");
        let start_section = if args.iter().any(|a| a == "--week") {
            NavSection::Week
        } else if args.iter().any(|a| a == "--projects") {
            NavSection::Projects
        } else if args.iter().any(|a| a == "--courses") {
            NavSection::Courses
        } else if args.iter().any(|a| a == "--settings") {
            NavSection::Settings
        } else {
            NavSection::Today
        };
        let force_light = args.iter().any(|a| a == "--light");

        let mut config = DesktopConfig::load();
        if force_light {
            config.dark_mode = false;
        }
        let client = RoutineClient::new(&config.server_url, &config.api_token);
        let drawer_open = config.agent_drawer_open;
        let initial_drawer = if drawer_open { 1.0 } else { 0.0 };
        let now_utc = Utc::now();

        let (overview, chat_messages, connection, busy) = if demo_mode {
            let (ov, msgs) = build_demo_state(now_utc);
            (Some(ov), msgs, ConnectionState::Connected, false)
        } else {
            (None, Vec::new(), ConnectionState::Connecting, true)
        };

        let app = Self {
            settings_url: config.server_url.clone(),
            settings_token: config.api_token.clone(),
            rail_expanded: false,
            rail_spring: SpringValue::new(0.0, SpringSpec::DEFAULT_SPATIAL),
            drawer_open,
            drawer_spring: SpringValue::new(initial_drawer, SpringSpec::DEFAULT_SPATIAL),
            last_tick: Instant::now(),
            wave_phase: 0.0,
            now_utc,
            config,
            client: client.clone(),
            demo_mode,
            section: start_section,
            connection,
            overview,
            app_settings: AppSettings::default(),
            chat_messages,
            chat_input: String::new(),
            chat_busy: false,
            status_banner: None,
            busy,
            show_sleep_in_week: false,
            week_offset: 0,
            project_form: ProjectForm::default(),
            task_form: TaskForm::default(),
            habit_form: HabitForm::default(),
            pdf_hint: String::new(),
            pdf_uploading: false,
            pdf_draft: None,
        };

        let init_tasks = if demo_mode {
            Task::none()
        } else {
            Task::batch([
                fetch_overview_task(client.clone()),
                fetch_settings_task(client.clone()),
                fetch_history_task(client),
            ])
        };
        (app, init_tasks)
    }

    pub fn title(&self) -> String {
        let section_name = match self.section {
            NavSection::Today => "Hoje",
            NavSection::Week => "Semana",
            NavSection::Projects => "Projetos",
            NavSection::Courses => "Aulas",
            NavSection::Settings => "Ajustes",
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
            Message::ToggleRail => {
                self.rail_expanded = !self.rail_expanded;
                self.rail_spring
                    .set_target(if self.rail_expanded { 1.0 } else { 0.0 });
                self.last_tick = Instant::now();
                Task::none()
            }
            Message::ToggleDrawer => {
                self.drawer_open = !self.drawer_open;
                self.config.agent_drawer_open = self.drawer_open;
                self.drawer_spring
                    .set_target(if self.drawer_open { 1.0 } else { 0.0 });
                self.last_tick = Instant::now();
                let _ = self.config.save();
                if self.drawer_open {
                    scroll_chat_to_bottom()
                } else {
                    Task::none()
                }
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
            Message::ShiftWeek(delta) => {
                self.week_offset += delta;
                Task::none()
            }
            Message::ResetWeek => {
                self.week_offset = 0;
                Task::none()
            }
            Message::RefreshAll => {
                if self.demo_mode {
                    return Task::none();
                }
                self.busy = true;
                Task::batch([
                    fetch_overview_task(self.client.clone()),
                    fetch_settings_task(self.client.clone()),
                    fetch_history_task(self.client.clone()),
                ])
            }
            Message::SettingsLoaded(res) => {
                if let Ok(settings) = res {
                    self.app_settings = settings;
                }
                Task::none()
            }
            Message::OverviewLoaded(res) => {
                self.busy = false;
                match res {
                    Ok(ov) => {
                        self.connection = ConnectionState::Connected;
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
                    return scroll_chat_to_bottom();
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
                            scroll_chat_to_bottom(),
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
                        scroll_chat_to_bottom()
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
                                    "Última alteração desfeita.".to_string()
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
                        Ok(format!("+{extra_mins} min adicionados e semana recalculada."))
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
                            "Aula travada como prova/obrigatória.".to_string()
                        } else {
                            "Aula destravada.".to_string()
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
                let auto_reschedule = self.app_settings.auto_reschedule_enabled;
                Task::perform(
                    async move {
                        client
                            .update_project_priority(id, prio)
                            .await
                            .map_err(|e| e.to_string())?;
                        if auto_reschedule {
                            let _ = client.reschedule(14).await;
                            Ok(format!(
                                "Prioridade alterada para {} e agenda recalculada.",
                                prio.label_pt()
                            ))
                        } else {
                            Ok(format!("Prioridade alterada para {}.", prio.label_pt()))
                        }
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
                let auto_reschedule = self.app_settings.auto_reschedule_enabled;
                Task::perform(
                    async move {
                        client
                            .create_task(req)
                            .await
                            .map_err(|e| e.to_string())?;
                        if auto_reschedule {
                            let _ = client.reschedule(14).await;
                            Ok(format!("Tarefa '{title}' adicionada e encaixada."))
                        } else {
                            Ok(format!("Tarefa '{title}' adicionada."))
                        }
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
                let auto_reschedule = self.app_settings.auto_reschedule_enabled;
                Task::perform(
                    async move {
                        client
                            .upsert_habit(req)
                            .await
                            .map_err(|e| e.to_string())?;
                        if auto_reschedule {
                            let _ = client.reschedule(14).await;
                            Ok(format!("Hábito '{name}' salvo e encaixado."))
                        } else {
                            Ok(format!("Hábito '{name}' salvo."))
                        }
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
                    format!("Analisando '{filename}'..."),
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
                            "PDF lido. Revise as disciplinas antes de confirmar.".to_string(),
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
                    Ok(()) => "Configurações salvas. Reconectando...".to_string(),
                    Err(e) => format!("Aplicado, mas falha ao salvar arquivo: {e}"),
                };
                self.status_banner = Some((save_msg, false));
                self.connection = ConnectionState::Connecting;
                Task::batch([
                    fetch_overview_task(self.client.clone()),
                    fetch_settings_task(self.client.clone()),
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
                        Ok(format!("Conexão ativa (LLM: {}).", h.llm_provider))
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
                        SseEvent::HydrationUpdated {
                            today_total_ml,
                            daily_goal_ml,
                            goal_reached,
                        } => {
                            let msg = if *goal_reached {
                                format!("💧 Meta de água batida: {today_total_ml} / {daily_goal_ml} ml!")
                            } else {
                                format!("💧 Hidratação: {today_total_ml} / {daily_goal_ml} ml")
                            };
                            self.status_banner = Some((msg, false));
                        }
                        SseEvent::SettingsUpdated { settings } => {
                            self.app_settings = settings.clone();
                            let mode = if settings.auto_reschedule_enabled {
                                "ativada"
                            } else {
                                "desativada"
                            };
                            self.status_banner = Some((
                                format!("Preferências sincronizadas (auto-reorganização {mode})."),
                                false,
                            ));
                        }
                        SseEvent::GoogleCalendarUpdated {
                            connected,
                            account_email,
                            last_sync_error,
                            ..
                        } => {
                            if let Some(err) = last_sync_error {
                                self.status_banner =
                                    Some((format!("Google Agenda: {err}"), true));
                            } else if *connected {
                                let label = account_email.as_deref().unwrap_or("conectado");
                                self.status_banner = Some((
                                    format!("Google Agenda sincronizado ({label})."),
                                    false,
                                ));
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
                self.rail_spring.step(dt);
                self.wave_phase = (self.wave_phase + dt * 1.9) % std::f32::consts::TAU;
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
        let sse = if self.demo_mode {
            Subscription::none()
        } else {
            let sse_key = (
                self.config.normalized_base_url(),
                self.config.api_token.clone(),
            );
            Subscription::run_with(sse_key, sse_stream_builder).map(Message::SseReceived)
        };

        let clock = time::every(Duration::from_secs(30)).map(|_| Message::ClockTick);

        let animating = !self.drawer_spring.is_settled()
            || !self.rail_spring.is_settled()
            || self.section == NavSection::Today;
        let anim = if animating {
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

        let mut center_col = column![]
            .spacing(16)
            .height(Length::Fill)
            .width(Length::Fill);

        if let Some((banner_text, is_error)) = &self.status_banner {
            let (bg, fg) = if *is_error {
                (p.error_container, p.on_error_container)
            } else {
                (p.secondary_container, p.on_secondary_container)
            };
            let banner = container(
                row![
                    icon(
                        if *is_error {
                            IconKind::Alert
                        } else {
                            IconKind::Check
                        },
                        18.0,
                        fg
                    ),
                    text(banner_text.as_str())
                        .size(TypeScale::BODY_SMALL)
                        .font(TypeScale::sans_medium())
                        .color(fg),
                    Space::new().width(Length::Fill),
                    button(icon(IconKind::Close, 16.0, fg))
                        .padding(6)
                        .style(neumorphic::icon_button(p, Some(fg)))
                        .on_press(Message::DismissBanner),
                ]
                .align_y(Alignment::Center)
                .spacing(10),
            )
            .padding([10, 16])
            .width(Length::Fill)
            .style(neumorphic::block_surface(bg, fg, 16.0));

            center_col = center_col.push(banner);
        }

        center_col = center_col.push(main_content);

        let center_pane = container(center_col)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([28, 32])
            .style(neumorphic::canvas_surface(p));

        let mut root = row![rail, center_pane]
            .height(Length::Fill)
            .width(Length::Fill);

        let drawer_factor = self.drawer_spring.value.clamp(0.0, 1.08);
        if drawer_factor > 0.02 {
            let width = (376.0 * drawer_factor).clamp(24.0, 405.0);
            root = root.push(views::agent_drawer::view(self, p, width));
        }

        root.into()
    }

    /// M3 Expressive Navigation Rail (collapsed 84px <-> expanded 216px via spring,
    /// top-aligned menu + Expressive FAB / Extended FAB, filled/outlined icons, secondaryContainer active pill).
    fn view_nav_rail(&self, p: Palette) -> Element<'_, Message> {
        let pending_count = self
            .overview
            .as_ref()
            .map(|o| o.pending_proposals.len())
            .unwrap_or(0);

        let expand_t = self.rail_spring.value.clamp(0.0, 1.08);
        let rail_width = (86.0 + 130.0 * expand_t).clamp(86.0, 224.0);
        let expanded = expand_t > 0.45;

        let conn_dot_color = match &self.connection {
            ConnectionState::Connected => p.success,
            ConnectionState::Connecting => p.tertiary,
            ConnectionState::Disconnected(_) => p.error,
        };

        // Top menu toggle
        let menu_row: Element<'_, Message> = if expanded {
            row![
                button(icon(IconKind::Menu, 20.0, p.on_surface_variant))
                    .padding(10)
                    .style(neumorphic::icon_button(p, None))
                    .on_press(Message::ToggleRail),
                text("Routine")
                    .size(TypeScale::TITLE_MEDIUM)
                    .font(TypeScale::sans_bold())
                    .color(p.on_surface),
                Space::new().width(Length::Fill),
                container(Space::new().width(8).height(8))
                    .style(neumorphic::pill_badge(conn_dot_color, conn_dot_color)),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        } else {
            column![
                button(icon(IconKind::Menu, 20.0, p.on_surface_variant))
                    .padding(10)
                    .style(neumorphic::icon_button(p, None))
                    .on_press(Message::ToggleRail),
            ]
            .align_x(Alignment::Center)
            .width(Length::Fill)
            .into()
        };

        // M3 Expressive FAB (transitions to Extended FAB when rail is expanded)
        let fab: Element<'_, Message> = if expanded {
            button(
                row![
                    icon_styled(IconKind::Sparkle, 20.0, p.on_primary_container, true),
                    text(if self.drawer_open {
                        "Ocultar agente"
                    } else {
                        "Falar com agente"
                    })
                    .size(TypeScale::LABEL_LARGE)
                    .font(TypeScale::sans_semibold())
                    .color(p.on_primary_container),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([14, 16])
            .style(neumorphic::fab_button(p))
            .on_press(Message::ToggleDrawer)
            .into()
        } else {
            container(
                button(icon_styled(
                    IconKind::Sparkle,
                    22.0,
                    p.on_primary_container,
                    true,
                ))
                .padding(15)
                .style(neumorphic::fab_button(p))
                .on_press(Message::ToggleDrawer),
            )
            .width(Length::Fill)
            .align_x(Alignment::Center)
            .into()
        };

        let nav_item = |label: &'static str,
                        kind: IconKind,
                        section: NavSection,
                        badge: usize|
         -> Element<'_, Message> {
            let active = self.section == section;
            let icon_color = if active {
                p.on_secondary_container
            } else {
                p.on_surface_variant
            };
            let label_color = if active {
                if expanded {
                    p.on_secondary_container
                } else {
                    p.secondary
                }
            } else {
                p.on_surface_variant
            };

            if expanded {
                let mut content = row![
                    icon_styled(kind, 20.0, icon_color, active),
                    text(label)
                        .size(TypeScale::LABEL_LARGE)
                        .font(if active {
                            TypeScale::sans_semibold()
                        } else {
                            TypeScale::sans_medium()
                        })
                        .color(label_color),
                    Space::new().width(Length::Fill),
                ]
                .spacing(12)
                .align_y(Alignment::Center);

                if badge > 0 {
                    content = content.push(
                        container(
                            text(badge.to_string())
                                .size(TypeScale::LABEL_SMALL)
                                .font(TypeScale::mono_semibold()),
                        )
                        .padding([2, 7])
                        .style(neumorphic::pill_badge(p.tertiary, p.on_tertiary)),
                    );
                }

                button(content)
                    .width(Length::Fill)
                    .padding([11, 14])
                    .style(neumorphic::rail_item_button(p, active))
                    .on_press(Message::Navigate(section))
                    .into()
            } else {
                let mut pill_row = row![icon_styled(kind, 20.0, icon_color, active)]
                    .spacing(4)
                    .align_y(Alignment::Center);
                if badge > 0 {
                    pill_row = pill_row.push(
                        container(
                            text(badge.to_string())
                                .size(10.0)
                                .font(TypeScale::mono_semibold()),
                        )
                        .padding([1, 5])
                        .style(neumorphic::pill_badge(p.tertiary, p.on_tertiary)),
                    );
                }

                let indicator = container(pill_row)
                    .padding([6, 16])
                    .style(if active {
                        neumorphic::pill_badge(p.secondary_container, p.on_secondary_container)
                    } else {
                        neumorphic::pill_badge(iced::Color::TRANSPARENT, p.on_surface_variant)
                    });

                button(
                    column![
                        indicator,
                        text(label)
                            .size(TypeScale::LABEL_SMALL)
                            .font(if active {
                                TypeScale::sans_bold()
                            } else {
                                TypeScale::sans_medium()
                            })
                            .color(label_color),
                    ]
                    .spacing(4)
                    .align_x(Alignment::Center)
                    .width(Length::Fill),
                )
                .width(Length::Fill)
                .padding([4, 0])
                .style(neumorphic::icon_button(p, None))
                .on_press(Message::Navigate(section))
                .into()
            }
        };

        let footer: Element<'_, Message> = if expanded {
            row![
                button(
                    row![
                        icon(
                            if self.config.dark_mode {
                                IconKind::Sun
                            } else {
                                IconKind::Moon
                            },
                            18.0,
                            p.on_surface_variant
                        ),
                        text(if self.config.dark_mode { "Claro" } else { "Escuro" })
                            .size(TypeScale::LABEL_MEDIUM)
                            .color(p.on_surface_variant),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([8, 12])
                .style(neumorphic::text_button(p, p.on_surface_variant))
                .on_press(Message::ToggleTheme),
                Space::new().width(Length::Fill),
                button(icon(IconKind::Refresh, 18.0, p.on_surface_variant))
                    .padding(8)
                    .style(neumorphic::icon_button(p, None))
                    .on_press(Message::RefreshAll),
            ]
            .align_y(Alignment::Center)
            .into()
        } else {
            column![
                container(Space::new().width(8).height(8))
                    .style(neumorphic::pill_badge(conn_dot_color, conn_dot_color)),
                button(icon(IconKind::Refresh, 18.0, p.on_surface_variant))
                    .padding(10)
                    .style(neumorphic::icon_button(p, None))
                    .on_press(Message::RefreshAll),
                button(icon(
                    if self.config.dark_mode {
                        IconKind::Sun
                    } else {
                        IconKind::Moon
                    },
                    18.0,
                    p.on_surface_variant
                ))
                .padding(10)
                .style(neumorphic::icon_button(p, None))
                .on_press(Message::ToggleTheme),
            ]
            .spacing(6)
            .align_x(Alignment::Center)
            .width(Length::Fill)
            .into()
        };

        let rail_content = column![
            menu_row,
            Space::new().height(12),
            fab,
            Space::new().height(18),
            nav_item("Hoje", IconKind::Today, NavSection::Today, pending_count),
            nav_item("Semana", IconKind::Week, NavSection::Week, 0),
            nav_item("Projetos", IconKind::Projects, NavSection::Projects, 0),
            nav_item("Aulas", IconKind::Courses, NavSection::Courses, 0),
            nav_item("Ajustes", IconKind::Settings, NavSection::Settings, 0),
            Space::new().height(Length::Fill),
            footer,
        ]
        .spacing(8)
        .height(Length::Fill);

        container(rail_content)
            .width(Length::Fixed(rail_width))
            .height(Length::Fill)
            .padding([18, 12])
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
        if self.demo_mode {
            self.chat_busy = false;
            self.chat_messages.push(ChatMessageDto {
                id: Uuid::new_v4(),
                source: "agent_desktop".to_string(),
                role: "assistant".to_string(),
                content: "Modo demonstração ativo — conecte ao servidor em Ajustes para executar comandos reais.".to_string(),
                created_at: Utc::now(),
            });
            return scroll_chat_to_bottom();
        }
        let client = self.client.clone();
        Task::batch([
            scroll_chat_to_bottom(),
            Task::perform(
                async move { client.send_chat(msg).await.map_err(|e| e.to_string()) },
                Message::ChatReplied,
            ),
        ])
    }

    /// Returns the currently active block or the next upcoming planned block.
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
        format!("{} – {}", s.format("%H:%M"), e.format("%H:%M"))
    }
}

fn scroll_chat_to_bottom() -> Task<Message> {
    iced::widget::operation::snap_to_end(CHAT_SCROLL_ID)
}

fn fetch_overview_task(client: RoutineClient) -> Task<Message> {
    Task::perform(
        async move { client.overview().await.map_err(|e| e.to_string()) },
        Message::OverviewLoaded,
    )
}

fn fetch_settings_task(client: RoutineClient) -> Task<Message> {
    Task::perform(
        async move { client.app_settings().await.map_err(|e| e.to_string()) },
        Message::SettingsLoaded,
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

/// Realistic preview data for `--demo` visual inspection without touching any server DB.
fn build_demo_state(now: DateTime<Utc>) -> (ScheduleOverview, Vec<ChatMessageDto>) {
    let tcc_id = Uuid::new_v4();
    let side_id = Uuid::new_v4();
    let task1_id = Uuid::new_v4();
    let task2_id = Uuid::new_v4();
    let habit_id = Uuid::new_v4();
    let course1_id = Uuid::new_v4();
    let course2_id = Uuid::new_v4();
    let skip_block_id = Uuid::new_v4();

    let today_start = now
        .with_timezone(&Local)
        .with_hour(8)
        .and_then(|d| d.with_minute(0))
        .and_then(|d| d.with_second(0))
        .unwrap_or_else(|| now.with_timezone(&Local))
        .with_timezone(&Utc);

    let course1 = Course {
        id: course1_id,
        code: "COMP402".to_string(),
        name: "Sistemas Distribuídos".to_string(),
        professor: "Prof. Helena Duarte".to_string(),
        total_semester_classes: 60,
        max_absence_percent: 0.25,
        absences_used: 4,
        safety_buffer_classes: 1,
        importance: 3,
        room: "B-204".to_string(),
    };
    let course2 = Course {
        id: course2_id,
        code: "MAT310".to_string(),
        name: "Otimização Combinatória".to_string(),
        professor: "Prof. Marcos Lima".to_string(),
        total_semester_classes: 60,
        max_absence_percent: 0.25,
        absences_used: 11,
        safety_buffer_classes: 1,
        importance: 4,
        room: "A-108".to_string(),
    };

    let ov = ScheduleOverview {
        generated_at: now,
        blocks: vec![
            TimeBlock {
                id: Uuid::new_v4(),
                kind: BlockKind::Work,
                ref_id: None,
                course_id: None,
                title: "Trabalho — Sprint Backend".to_string(),
                start_at: today_start,
                end_at: today_start + ChronoDuration::hours(4),
                is_locked: true,
                is_skipped: false,
                absence_weight: 0,
                status: BlockStatus::Completed,
            },
            TimeBlock {
                id: Uuid::new_v4(),
                kind: BlockKind::Class,
                ref_id: None,
                course_id: Some(course2_id),
                title: "Otimização Combinatória".to_string(),
                start_at: today_start + ChronoDuration::hours(6),
                end_at: today_start + ChronoDuration::hours(8),
                is_locked: true,
                is_skipped: false,
                absence_weight: 2,
                status: BlockStatus::Completed,
            },
            TimeBlock {
                id: Uuid::new_v4(),
                kind: BlockKind::Task,
                ref_id: Some(task1_id),
                course_id: None,
                title: "TCC — Revisão Bibliográfica Cap. 2".to_string(),
                start_at: now - ChronoDuration::minutes(25),
                end_at: now + ChronoDuration::minutes(65),
                is_locked: false,
                is_skipped: false,
                absence_weight: 0,
                status: BlockStatus::Planned,
            },
            TimeBlock {
                id: Uuid::new_v4(),
                kind: BlockKind::Habit,
                ref_id: Some(habit_id),
                course_id: None,
                title: "Academia — Treino A".to_string(),
                start_at: now + ChronoDuration::minutes(80),
                end_at: now + ChronoDuration::minutes(155),
                is_locked: false,
                is_skipped: false,
                absence_weight: 0,
                status: BlockStatus::Planned,
            },
            TimeBlock {
                id: skip_block_id,
                kind: BlockKind::Class,
                ref_id: None,
                course_id: Some(course1_id),
                title: "Sistemas Distribuídos".to_string(),
                start_at: today_start + ChronoDuration::days(1) + ChronoDuration::hours(6),
                end_at: today_start + ChronoDuration::days(1) + ChronoDuration::hours(8),
                is_locked: false,
                is_skipped: false,
                absence_weight: 2,
                status: BlockStatus::Planned,
            },
            TimeBlock {
                id: Uuid::new_v4(),
                kind: BlockKind::Task,
                ref_id: Some(task2_id),
                course_id: None,
                title: "TCC — Benchmark do Motor Rust".to_string(),
                start_at: today_start + ChronoDuration::days(2) + ChronoDuration::hours(10),
                end_at: today_start + ChronoDuration::days(2) + ChronoDuration::hours(12),
                is_locked: false,
                is_skipped: false,
                absence_weight: 0,
                status: BlockStatus::Planned,
            },
        ],
        projects: vec![
            Project {
                id: tcc_id,
                name: "TCC — Arquitetura de Agentes".to_string(),
                description: "Monografia e protótipo experimental de conclusão".to_string(),
                priority: Priority::Critical,
                color_token: "primary".to_string(),
                deadline_at: Some(now + ChronoDuration::days(18)),
                status: ProjectStatus::Active,
                created_at: now,
            },
            Project {
                id: side_id,
                name: "Portfólio & Artigo Técnico".to_string(),
                description: "Publicação de benchmark em Rust".to_string(),
                priority: Priority::Medium,
                color_token: "secondary".to_string(),
                deadline_at: Some(now + ChronoDuration::days(35)),
                status: ProjectStatus::Active,
                created_at: now,
            },
        ],
        tasks: vec![
            CoreTask {
                id: task1_id,
                project_id: tcc_id,
                parent_task_id: None,
                title: "Revisão bibliográfica — Capítulo 2".to_string(),
                notes: String::new(),
                estimated_minutes: 240,
                actual_minutes: 120,
                remaining_minutes: 120,
                deadline_at: Some(now + ChronoDuration::days(3)),
                priority_override: None,
                min_chunk_minutes: 45,
                max_chunk_minutes: 120,
                status: TaskStatus::InProgress,
                depends_on: vec![],
                created_at: now,
            },
            CoreTask {
                id: task2_id,
                project_id: tcc_id,
                parent_task_id: None,
                title: "Benchmark e coleta de métricas".to_string(),
                notes: String::new(),
                estimated_minutes: 180,
                actual_minutes: 0,
                remaining_minutes: 180,
                deadline_at: Some(now + ChronoDuration::days(6)),
                priority_override: None,
                min_chunk_minutes: 60,
                max_chunk_minutes: 120,
                status: TaskStatus::Todo,
                depends_on: vec![task1_id],
                created_at: now,
            },
            CoreTask {
                id: Uuid::new_v4(),
                project_id: tcc_id,
                parent_task_id: None,
                title: "Definir estrutura da introdução".to_string(),
                notes: String::new(),
                estimated_minutes: 90,
                actual_minutes: 90,
                remaining_minutes: 0,
                deadline_at: None,
                priority_override: None,
                min_chunk_minutes: 30,
                max_chunk_minutes: 90,
                status: TaskStatus::Done,
                depends_on: vec![],
                created_at: now,
            },
        ],
        habits: vec![RecurringHabit {
            id: habit_id,
            name: "Academia".to_string(),
            priority: Priority::High,
            duration_minutes: 75,
            target_per_week: 4,
            min_per_week: 2,
            max_per_day: 1,
            allowed_windows: vec![TimeWindow::new(6 * 60, 22 * 60)],
            preferred_windows: vec![TimeWindow::new(18 * 60, 21 * 60)],
            color_token: "secondary".to_string(),
            active: true,
            created_at: now,
        }],
        courses: vec![
            CourseWithBudget {
                budget: compute_budget(&course1),
                course: course1,
                sessions: vec![CourseSession {
                    id: Uuid::new_v4(),
                    course_id: course1_id,
                    weekday: 1,
                    start_minute: 14 * 60,
                    end_minute: 16 * 60,
                    absence_weight: 2,
                    semester_start: None,
                    semester_end: None,
                }],
            },
            CourseWithBudget {
                budget: compute_budget(&course2),
                course: course2,
                sessions: vec![CourseSession {
                    id: Uuid::new_v4(),
                    course_id: course2_id,
                    weekday: 0,
                    start_minute: 14 * 60,
                    end_minute: 16 * 60,
                    absence_weight: 2,
                    semester_start: None,
                    semester_end: None,
                }],
            },
        ],
        fixed_routines: vec![],
        pending_proposals: vec![PendingProposal {
            id: Uuid::new_v4(),
            kind: ProposalKind::ClassSkip,
            summary_pt: "O prazo do Capítulo 2 do TCC apertou após o atraso de hoje. Você tem 10 faltas seguras livres em Sistemas Distribuídos amanhã às 14:00.".to_string(),
            payload: ProposalPayload::ClassSkip {
                candidates: vec![ClassSkipCandidate {
                    course_id: course1_id,
                    course_name: "Sistemas Distribuídos".to_string(),
                    block_id: skip_block_id,
                    start_at: today_start + ChronoDuration::days(1) + ChronoDuration::hours(6),
                    end_at: today_start + ChronoDuration::days(1) + ChronoDuration::hours(8),
                    absence_weight: 2,
                    absences_used_after: 6,
                    max_absences: 15,
                    remaining_safe_skips_after: 8,
                    reason_pt: "Libera 2h contínuas antes da entrega do Cap. 2".to_string(),
                }],
                target_task_ids: vec![task1_id],
            },
            status: ProposalStatus::Pending,
            created_at: now - ChronoDuration::minutes(12),
        }],
        recent_changesets: vec![],
    };

    let msgs = vec![
        ChatMessageDto {
            id: Uuid::new_v4(),
            source: "agent_whatsapp".to_string(),
            role: "user".to_string(),
            content: "Atrasei 2h na revisão bibliográfica do TCC, consegue reencaixar?".to_string(),
            created_at: now - ChronoDuration::minutes(15),
        },
        ChatMessageDto {
            id: Uuid::new_v4(),
            source: "agent_whatsapp".to_string(),
            role: "assistant".to_string(),
            content: "Mantive seus 4 treinos de academia e movi o artigo técnico para sexta. Ainda faltam 2h para o Cap. 2 — preparei uma sugestão de falta segura em Sistemas Distribuídos amanhã (restariam 8 faltas seguras). Aprova?".to_string(),
            created_at: now - ChronoDuration::minutes(14),
        },
    ];

    (ov, msgs)
}

#[cfg(test)]
mod tests {
    use super::*;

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
            rail_expanded: false,
            rail_spring: SpringValue::new(0.0, SpringSpec::DEFAULT_SPATIAL),
            drawer_open: true,
            drawer_spring: SpringValue::new(1.0, SpringSpec::DEFAULT_SPATIAL),
            last_tick: Instant::now(),
            wave_phase: 0.0,
            now_utc: Utc::now(),
            config,
            client,
            demo_mode: false,
            section: NavSection::Today,
            connection: ConnectionState::Connecting,
            overview: None,
            app_settings: AppSettings::default(),
            chat_messages: Vec::new(),
            chat_input: String::new(),
            chat_busy: false,
            status_banner: None,
            busy: false,
            show_sleep_in_week: false,
            week_offset: 0,
            project_form: ProjectForm::default(),
            task_form: TaskForm::default(),
            habit_form: HabitForm::default(),
            pdf_hint: String::new(),
            pdf_uploading: false,
            pdf_draft: None,
        }
    }

    #[test]
    fn navigates_and_animates_drawer_and_rail_springs() {
        let mut app = sample_app();
        let _ = app.update(Message::Navigate(NavSection::Week));
        assert_eq!(app.section, NavSection::Week);

        let _ = app.update(Message::ToggleRail);
        assert!(app.rail_expanded);
        assert_eq!(app.rail_spring.target, 1.0);

        let _ = app.update(Message::ToggleDrawer);
        assert!(!app.drawer_open);
        assert_eq!(app.drawer_spring.target, 0.0);

        for _ in 0..80 {
            app.drawer_spring.step(1.0 / 60.0);
            app.rail_spring.step(1.0 / 60.0);
        }
        assert!(app.drawer_spring.value < 0.01);
        assert!(app.rail_spring.value > 0.99);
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

        let mut updated = AppSettings::default();
        updated.auto_reschedule_enabled = false;
        let _ = app.update(Message::SseReceived(SseStreamMessage::Event(
            SseEvent::SettingsUpdated {
                settings: updated.clone(),
            },
        )));
        assert!(!app.app_settings.auto_reschedule_enabled);
    }

    #[test]
    fn focus_block_picks_active_over_future() {
        let mut app = sample_app();
        let (ov, _) = build_demo_state(app.now_utc);
        app.overview = Some(ov);
        let (blk, is_now) = app.focus_block().expect("should find active block");
        assert!(is_now);
        assert!(blk.title.contains("TCC"));
    }
}
