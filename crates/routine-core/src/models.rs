use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    Low = 1,
    MediumLow = 2,
    Medium = 3,
    High = 4,
    Critical = 5,
}

impl Priority {
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Low,
            2 => Self::MediumLow,
            3 => Self::Medium,
            4 => Self::High,
            _ => Self::Critical,
        }
    }

    pub fn label_pt(self) -> &'static str {
        match self {
            Self::Low => "Baixa",
            Self::MediumLow => "Média-Baixa",
            Self::Medium => "Média",
            Self::High => "Alta",
            Self::Critical => "Crítica",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectStatus {
    Active,
    Paused,
    Done,
    Archived,
}

impl ProjectStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Done => "done",
            Self::Archived => "archived",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "paused" => Self::Paused,
            "done" => Self::Done,
            "archived" => Self::Archived,
            _ => Self::Active,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub priority: Priority,
    pub color_token: String,
    pub deadline_at: Option<DateTime<Utc>>,
    pub status: ProjectStatus,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Todo,
    InProgress,
    Done,
    Cancelled,
}

impl TaskStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::Done => "done",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "in_progress" => Self::InProgress,
            "done" => Self::Done,
            "cancelled" => Self::Cancelled,
            _ => Self::Todo,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: Uuid,
    pub project_id: Uuid,
    pub parent_task_id: Option<Uuid>,
    pub title: String,
    pub notes: String,
    pub estimated_minutes: u32,
    pub actual_minutes: u32,
    pub remaining_minutes: u32,
    pub deadline_at: Option<DateTime<Utc>>,
    pub priority_override: Option<Priority>,
    pub min_chunk_minutes: u32,
    pub max_chunk_minutes: u32,
    pub status: TaskStatus,
    pub depends_on: Vec<Uuid>,
    pub created_at: DateTime<Utc>,
}

/// Time-of-day window expressed in minutes since midnight [0..=1440].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeWindow {
    pub start_minute: u16,
    pub end_minute: u16,
}

impl TimeWindow {
    pub fn new(start_minute: u16, end_minute: u16) -> Self {
        Self {
            start_minute: start_minute.min(1440),
            end_minute: end_minute.min(1440),
        }
    }

    pub fn from_hhmm(start: &str, end: &str) -> Option<Self> {
        Some(Self::new(parse_hhmm(start)?, parse_hhmm(end)?))
    }

    pub fn contains_range(&self, start_min: u16, end_min: u16) -> bool {
        if self.start_minute <= self.end_minute {
            start_min >= self.start_minute && end_min <= self.end_minute
        } else {
            // Wrap-around window (unlikely for gym, supported for completeness)
            start_min >= self.start_minute || end_min <= self.end_minute
        }
    }
}

pub fn parse_hhmm(s: &str) -> Option<u16> {
    let mut parts = s.trim().split(':');
    let h: u16 = parts.next()?.parse().ok()?;
    let m: u16 = parts.next()?.parse().ok()?;
    if h > 24 || m >= 60 || (h == 24 && m > 0) {
        return None;
    }
    Some(h * 60 + m)
}

pub fn format_hhmm(minutes: u16) -> String {
    let h = (minutes / 60) % 24;
    let m = minutes % 60;
    format!("{h:02}:{m:02}")
}

/// Flexible recurring habit (e.g., Gym 4x/week, 75min indivisible, within opening hours).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecurringHabit {
    pub id: Uuid,
    pub name: String,
    pub priority: Priority,
    pub duration_minutes: u32,
    pub target_per_week: u8,
    pub min_per_week: u8,
    pub max_per_day: u8,
    pub allowed_windows: Vec<TimeWindow>,
    pub preferred_windows: Vec<TimeWindow>,
    pub color_token: String,
    pub active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Course {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub professor: String,
    pub total_semester_classes: u32,
    /// e.g. 0.25 for 25% maximum absences
    pub max_absence_percent: f32,
    pub absences_used: u32,
    /// Safety buffer of classes never recommended to skip (e.g. 1)
    pub safety_buffer_classes: u32,
    /// 1 = lowest academic impact to skip, 5 = highest
    pub importance: u8,
    pub room: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CourseSession {
    pub id: Uuid,
    pub course_id: Uuid,
    /// 0 = Monday .. 6 = Sunday
    pub weekday: u8,
    pub start_minute: u16,
    pub end_minute: u16,
    /// Number of class credits/blocks counted as absence if skipped (e.g., 2 for a 2h class)
    pub absence_weight: u32,
    pub semester_start: Option<NaiveDate>,
    pub semester_end: Option<NaiveDate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FixedRoutineKind {
    Work,
    Sleep,
    Commute,
    Meal,
    Personal,
}

impl FixedRoutineKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Work => "work",
            Self::Sleep => "sleep",
            Self::Commute => "commute",
            Self::Meal => "meal",
            Self::Personal => "personal",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "work" => Self::Work,
            "sleep" => Self::Sleep,
            "commute" => Self::Commute,
            "meal" => Self::Meal,
            _ => Self::Personal,
        }
    }

    pub fn to_block_kind(self) -> BlockKind {
        match self {
            Self::Work => BlockKind::Work,
            Self::Sleep => BlockKind::Sleep,
            Self::Commute | Self::Meal | Self::Personal => BlockKind::Personal,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixedRoutine {
    pub id: Uuid,
    pub name: String,
    pub kind: FixedRoutineKind,
    /// 0 = Monday .. 6 = Sunday
    pub weekdays: Vec<u8>,
    pub start_minute: u16,
    pub end_minute: u16,
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockKind {
    Class,
    Work,
    Sleep,
    Task,
    Habit,
    Personal,
}

impl BlockKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Class => "class",
            Self::Work => "work",
            Self::Sleep => "sleep",
            Self::Task => "task",
            Self::Habit => "habit",
            Self::Personal => "personal",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "class" => Self::Class,
            "work" => Self::Work,
            "sleep" => Self::Sleep,
            "task" => Self::Task,
            "habit" => Self::Habit,
            _ => Self::Personal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockStatus {
    Planned,
    InProgress,
    Completed,
    Missed,
    Skipped,
}

impl BlockStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::InProgress => "in_progress",
            Self::Completed => "completed",
            Self::Missed => "missed",
            Self::Skipped => "skipped",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "in_progress" => Self::InProgress,
            "completed" => Self::Completed,
            "missed" => Self::Missed,
            "skipped" => Self::Skipped,
            _ => Self::Planned,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeBlock {
    pub id: Uuid,
    pub kind: BlockKind,
    pub ref_id: Option<Uuid>,
    pub course_id: Option<Uuid>,
    pub title: String,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    /// True for work, sleep, exams, mandatory classes, or manually pinned blocks
    pub is_locked: bool,
    pub is_skipped: bool,
    pub absence_weight: u32,
    pub status: BlockStatus,
}

impl TimeBlock {
    pub fn duration_minutes(&self) -> i64 {
        (self.end_at - self.start_at).num_minutes().max(0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassSkipCandidate {
    pub course_id: Uuid,
    pub course_name: String,
    pub block_id: Uuid,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub absence_weight: u32,
    pub absences_used_after: u32,
    pub max_absences: u32,
    pub remaining_safe_skips_after: u32,
    pub reason_pt: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalKind {
    ClassSkip,
    MajorReschedule,
    PdfImport,
}

impl ProposalKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ClassSkip => "class_skip",
            Self::MajorReschedule => "major_reschedule",
            Self::PdfImport => "pdf_import",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "major_reschedule" => Self::MajorReschedule,
            "pdf_import" => Self::PdfImport,
            _ => Self::ClassSkip,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalStatus {
    Pending,
    Approved,
    Rejected,
    Expired,
}

impl ProposalStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
            Self::Expired => "expired",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "approved" => Self::Approved,
            "rejected" => Self::Rejected,
            "expired" => Self::Expired,
            _ => Self::Pending,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProposalPayload {
    ClassSkip {
        candidates: Vec<ClassSkipCandidate>,
        target_task_ids: Vec<Uuid>,
    },
    PdfImport {
        timetable: ParsedTimetable,
    },
    MajorReschedule {
        description: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingProposal {
    pub id: Uuid,
    pub kind: ProposalKind,
    pub summary_pt: String,
    pub payload: ProposalPayload,
    pub status: ProposalStatus,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedCourseSession {
    /// 0 = Monday .. 6 = Sunday
    pub weekday: u8,
    pub start_hhmm: String,
    pub end_hhmm: String,
    #[serde(default = "default_absence_weight")]
    pub absence_weight: u32,
}

fn default_absence_weight() -> u32 {
    2
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedCourseEntry {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub professor: String,
    #[serde(default)]
    pub room: String,
    #[serde(default = "default_semester_classes")]
    pub total_semester_classes: u32,
    #[serde(default = "default_max_absence_percent")]
    pub max_absence_percent: f32,
    pub sessions: Vec<ParsedCourseSession>,
}

fn default_semester_classes() -> u32 {
    60
}

fn default_max_absence_percent() -> f32 {
    0.25
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedTimetable {
    #[serde(default)]
    pub semester_label: String,
    pub courses: Vec<ParsedCourseEntry>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeSet {
    pub id: Uuid,
    pub source: String,
    pub summary_pt: String,
    pub before_blocks: Vec<TimeBlock>,
    pub after_blocks: Vec<TimeBlock>,
    pub reverted: bool,
    pub created_at: DateTime<Utc>,
}
