use chrono::{DateTime, Datelike, FixedOffset, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::{BlockKind, TimeBlock};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GooglePushMode {
    #[default]
    SingleCalendar,
    PerProject,
}

impl GooglePushMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SingleCalendar => "single_calendar",
            Self::PerProject => "per_project",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim() {
            "per_project" => Self::PerProject,
            _ => Self::SingleCalendar,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoogleCalendarEntry {
    pub calendar_id: String,
    pub summary: String,
    pub background_color: Option<String>,
    pub is_primary: bool,
    pub access_role: String,
    pub linity_owned: bool,
    pub pull_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoogleProjectCalendarMap {
    pub project_id: Uuid,
    pub google_calendar_id: String,
    pub auto_created: bool,
    pub is_explicit_override: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoogleCalendarSettings {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub pull_enabled: bool,
    #[serde(default = "default_true")]
    pub push_enabled: bool,
    #[serde(default)]
    pub push_mode: GooglePushMode,
    #[serde(default)]
    pub default_push_calendar_id: Option<String>,
    #[serde(default = "default_true")]
    pub push_tasks: bool,
    #[serde(default = "default_true")]
    pub push_courses: bool,
    #[serde(default = "default_true")]
    pub push_habits: bool,
    #[serde(default = "default_true")]
    pub push_fixed: bool,
    #[serde(default)]
    pub push_sleep: bool,
}

impl Default for GoogleCalendarSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            pull_enabled: true,
            push_enabled: true,
            push_mode: GooglePushMode::SingleCalendar,
            default_push_calendar_id: None,
            push_tasks: true,
            push_courses: true,
            push_habits: true,
            push_fixed: true,
            push_sleep: false,
        }
    }
}

impl GoogleCalendarSettings {
    pub fn should_push_kind(&self, kind: BlockKind) -> bool {
        match kind {
            BlockKind::Task => self.push_tasks,
            BlockKind::Class => self.push_courses,
            BlockKind::Habit => self.push_habits,
            BlockKind::Work | BlockKind::Personal => self.push_fixed,
            BlockKind::Sleep => self.push_sleep,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoogleCalendarStatus {
    pub configured_on_server: bool,
    #[serde(default)]
    pub oauth_client_id: Option<String>,
    pub connected: bool,
    pub account_email: Option<String>,
    pub settings: GoogleCalendarSettings,
    pub calendars: Vec<GoogleCalendarEntry>,
    pub project_maps: Vec<GoogleProjectCalendarMap>,
    #[serde(default)]
    pub read_only_block_ids: Vec<Uuid>,
    pub last_sync_at: Option<DateTime<Utc>>,
    pub last_sync_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectCalendarAssignment {
    pub project_id: Uuid,
    /// `None` clears explicit override (inherit default/push_mode);
    /// `Some("__auto__")` creates/uses an explicit `"Linity · <Projeto>"` calendar;
    /// `Some(id)` maps to an existing writable Google calendar.
    pub google_calendar_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateGoogleCalendarSettingsRequest {
    pub enabled: Option<bool>,
    pub pull_enabled: Option<bool>,
    pub push_enabled: Option<bool>,
    pub push_mode: Option<GooglePushMode>,
    /// Outer `Option` = whether to update; inner `Option` = `None` resets to auto `"Linity"`.
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub default_push_calendar_id: Option<Option<String>>,
    pub push_tasks: Option<bool>,
    pub push_courses: Option<bool>,
    pub push_habits: Option<bool>,
    pub push_fixed: Option<bool>,
    pub push_sleep: Option<bool>,
    pub pull_calendar_ids: Option<Vec<String>>,
    pub project_maps: Option<Vec<ProjectCalendarAssignment>>,
}

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoogleSyncSummary {
    pub pulled_upserted: u32,
    pub pulled_deleted: u32,
    pub pushed_created: u32,
    pub pushed_updated: u32,
    pub pushed_deleted: u32,
    pub calendar_count: u32,
    pub synced_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateTimeBlockRequest {
    pub title: Option<String>,
    pub date_local: Option<String>,
    pub start_hhmm: Option<String>,
    pub end_hhmm: Option<String>,
    pub kind: Option<BlockKind>,
}

pub fn is_writable_access_role(access_role: &str) -> bool {
    matches!(access_role.trim(), "owner" | "writer")
}

/// Deterministic mapping from Linity block kind / project color token to Google Calendar `colorId` ("1".."11").
pub fn google_color_id_for_block(kind: BlockKind, color_token: Option<&str>) -> &'static str {
    if kind == BlockKind::Task {
        if let Some(tok) = color_token {
            return match tok.trim().to_ascii_lowercase().as_str() {
                "primary" | "indigo" | "blue" => "9",
                "secondary" | "teal" | "green" | "emerald" => "10",
                "tertiary" | "amber" | "orange" | "yellow" => "5",
                "error" | "rose" | "red" | "coral" => "11",
                "purple" | "violet" | "grape" => "3",
                "cyan" | "sky" => "7",
                _ => "9",
            };
        }
        return "9";
    }
    match kind {
        BlockKind::Class => "3",    // Grape
        BlockKind::Habit => "10",   // Basil
        BlockKind::Work => "7",     // Peacock
        BlockKind::Personal => "6", // Tangerine
        BlockKind::Sleep => "8",    // Graphite
        BlockKind::Task => "9",
    }
}

/// Computes a stable logical key for reconciling outbound Google Calendar events across `reschedule()` UUID churn.
pub fn compute_reconcile_key(
    block: &TimeBlock,
    occurrence_index: usize,
    tz_offset_minutes: i32,
) -> String {
    let offset = FixedOffset::east_opt(tz_offset_minutes * 60)
        .unwrap_or_else(|| FixedOffset::east_opt(-180 * 60).unwrap());
    let local_start = block.start_at.with_timezone(&offset);

    match (block.kind, block.ref_id) {
        (_, None) => format!("fixed:{}", block.id),
        (BlockKind::Task, Some(task_id)) => format!("task:{task_id}:{occurrence_index}"),
        (BlockKind::Habit, Some(habit_id)) => {
            let iso = local_start.date_naive().iso_week();
            format!(
                "habit:{habit_id}:{}-W{:02}:{occurrence_index}",
                iso.year(),
                iso.week()
            )
        }
        (BlockKind::Class, Some(session_id)) => {
            format!("class:{session_id}:{}", block.start_at.to_rfc3339())
        }
        (BlockKind::Work | BlockKind::Sleep | BlockKind::Personal, Some(routine_id)) => {
            format!("routine:{routine_id}:{}", local_start.format("%Y-%m-%d"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{BlockKind, BlockStatus, TimeBlock};
    use chrono::{TimeZone, Utc};
    use uuid::Uuid;

    #[test]
    fn defaults_match_spec() {
        let s = GoogleCalendarSettings::default();
        assert!(s.enabled);
        assert!(s.pull_enabled);
        assert!(s.push_enabled);
        assert_eq!(s.push_mode, GooglePushMode::SingleCalendar);
        assert!(s.default_push_calendar_id.is_none());
        assert!(s.push_tasks);
        assert!(s.push_courses);
        assert!(s.push_habits);
        assert!(s.push_fixed);
        assert!(!s.push_sleep);
    }

    #[test]
    fn writable_access_roles_exclude_reader() {
        assert!(is_writable_access_role("owner"));
        assert!(is_writable_access_role("writer"));
        assert!(!is_writable_access_role("reader"));
        assert!(!is_writable_access_role("freeBusyReader"));
        assert!(!is_writable_access_role(""));
    }

    #[test]
    fn reconcile_key_is_stable_for_each_block_kind() {
        let block_id = Uuid::new_v4();
        let ref_id = Uuid::new_v4();
        let start = Utc.with_ymd_and_hms(2027, 1, 4, 15, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2027, 1, 4, 16, 0, 0).unwrap();

        let fixed = TimeBlock {
            id: block_id,
            kind: BlockKind::Personal,
            ref_id: None,
            course_id: None,
            title: "Dentista".into(),
            start_at: start,
            end_at: end,
            is_locked: true,
            is_skipped: false,
            absence_weight: 0,
            status: BlockStatus::Planned,
        };
        assert_eq!(
            compute_reconcile_key(&fixed, 0, -180),
            format!("fixed:{block_id}")
        );

        let task = TimeBlock {
            kind: BlockKind::Task,
            ref_id: Some(ref_id),
            ..fixed.clone()
        };
        assert_eq!(
            compute_reconcile_key(&task, 2, -180),
            format!("task:{ref_id}:2")
        );

        let habit = TimeBlock {
            kind: BlockKind::Habit,
            ref_id: Some(ref_id),
            ..fixed.clone()
        };
        assert_eq!(
            compute_reconcile_key(&habit, 1, -180),
            format!("habit:{ref_id}:2027-W01:1")
        );

        let class = TimeBlock {
            kind: BlockKind::Class,
            ref_id: Some(ref_id),
            ..fixed.clone()
        };
        assert_eq!(
            compute_reconcile_key(&class, 0, -180),
            format!("class:{ref_id}:{}", start.to_rfc3339())
        );

        let routine = TimeBlock {
            kind: BlockKind::Work,
            ref_id: Some(ref_id),
            ..fixed
        };
        assert_eq!(
            compute_reconcile_key(&routine, 0, -180),
            format!("routine:{ref_id}:2027-01-04")
        );
    }

    #[test]
    fn google_color_id_is_valid_palette_entry() {
        for (kind, token) in [
            (BlockKind::Task, Some("primary")),
            (BlockKind::Task, Some("tertiary")),
            (BlockKind::Class, None),
            (BlockKind::Habit, Some("secondary")),
            (BlockKind::Work, None),
            (BlockKind::Personal, None),
            (BlockKind::Sleep, None),
        ] {
            let cid = google_color_id_for_block(kind, token);
            let n: u8 = cid.parse().expect("numeric colorId");
            assert!((1..=11).contains(&n));
        }
    }
}
