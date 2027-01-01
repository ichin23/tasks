use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::absence::AbsenceBudget;
use crate::models::{
    ChangeSet, Course, CourseSession, FixedRoutine, ParsedTimetable, PendingProposal, Priority,
    Project, RecurringHabit, Task, TimeBlock, TimeWindow,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub message: String,
    #[serde(default = "default_channel")]
    pub source: String,
}

fn default_channel() -> String {
    "api".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatResponse {
    pub reply: String,
    pub changeset_id: Option<Uuid>,
    pub pending_proposals: Vec<PendingProposal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessageDto {
    pub id: Uuid,
    pub source: String,
    pub role: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleOverview {
    pub generated_at: DateTime<Utc>,
    pub blocks: Vec<TimeBlock>,
    pub projects: Vec<Project>,
    pub tasks: Vec<Task>,
    pub habits: Vec<RecurringHabit>,
    pub courses: Vec<CourseWithBudget>,
    pub fixed_routines: Vec<FixedRoutine>,
    pub pending_proposals: Vec<PendingProposal>,
    pub recent_changesets: Vec<ChangeSet>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CourseWithBudget {
    pub course: Course,
    pub sessions: Vec<CourseSession>,
    pub budget: AbsenceBudget,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProjectRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub priority: Priority,
    #[serde(default = "default_color")]
    pub color_token: String,
    pub deadline_at: Option<DateTime<Utc>>,
}

fn default_color() -> String {
    "primary".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateTaskRequest {
    pub project_id: Uuid,
    pub parent_task_id: Option<Uuid>,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    pub estimated_minutes: u32,
    pub deadline_at: Option<DateTime<Utc>>,
    pub priority_override: Option<Priority>,
    #[serde(default = "default_min_chunk")]
    pub min_chunk_minutes: u32,
    #[serde(default = "default_max_chunk")]
    pub max_chunk_minutes: u32,
    #[serde(default)]
    pub depends_on: Vec<Uuid>,
}

fn default_min_chunk() -> u32 {
    30
}

fn default_max_chunk() -> u32 {
    120
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertHabitRequest {
    pub id: Option<Uuid>,
    pub name: String,
    pub priority: Priority,
    pub duration_minutes: u32,
    pub target_per_week: u8,
    pub min_per_week: u8,
    #[serde(default = "default_max_per_day")]
    pub max_per_day: u8,
    pub allowed_windows: Vec<TimeWindow>,
    #[serde(default)]
    pub preferred_windows: Vec<TimeWindow>,
    #[serde(default = "default_habit_color")]
    pub color_token: String,
}

fn default_max_per_day() -> u8 {
    1
}

fn default_habit_color() -> String {
    "secondary".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertFixedRoutineRequest {
    pub id: Option<Uuid>,
    pub name: String,
    pub kind: crate::models::FixedRoutineKind,
    pub weekdays: Vec<u8>,
    pub start_hhmm: String,
    pub end_hhmm: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfirmPdfImportRequest {
    pub proposal_id: Uuid,
    pub timetable: ParsedTimetable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "data", rename_all = "snake_case")]
pub enum SseEvent {
    ScheduleUpdated {
        changeset_id: Option<Uuid>,
        summary_pt: String,
    },
    ProposalCreated {
        proposal: PendingProposal,
    },
    ProposalResolved {
        proposal_id: Uuid,
        approved: bool,
    },
    Reminder {
        block_id: Uuid,
        title: String,
        starts_in_minutes: i64,
    },
    HydrationUpdated {
        today_total_ml: u32,
        daily_goal_ml: u32,
        goal_reached: bool,
    },
    SettingsUpdated {
        settings: crate::settings::AppSettings,
    },
    GoogleCalendarUpdated {
        connected: bool,
        account_email: Option<String>,
        last_sync_at: Option<DateTime<Utc>>,
        last_sync_error: Option<String>,
    },
}
