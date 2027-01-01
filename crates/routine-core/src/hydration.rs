use std::collections::HashMap;

use chrono::{DateTime, Duration, FixedOffset, NaiveDate, NaiveTime, TimeZone, Timelike, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const DEFAULT_HYDRATION_GOAL_ML: u32 = 2500;
pub const DEFAULT_HYDRATION_CUP_ML: u32 = 250;
pub const DEFAULT_HYDRATION_INTERVAL_MIN: u32 = 90;
pub const DEFAULT_HYDRATION_START_MIN: u16 = 8 * 60; // 08:00
pub const DEFAULT_HYDRATION_END_MIN: u16 = 22 * 60; // 22:00

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HydrationSettings {
    pub enabled: bool,
    pub daily_goal_ml: u32,
    pub default_cup_ml: u32,
    pub reminder_interval_minutes: u32,
    /// Minutes since local midnight [0..=1439]
    pub active_start_minute: u16,
    /// Minutes since local midnight [1..=1440]
    pub active_end_minute: u16,
    pub respect_sleep_blocks: bool,
    pub updated_at: DateTime<Utc>,
}

impl Default for HydrationSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            daily_goal_ml: DEFAULT_HYDRATION_GOAL_ML,
            default_cup_ml: DEFAULT_HYDRATION_CUP_ML,
            reminder_interval_minutes: DEFAULT_HYDRATION_INTERVAL_MIN,
            active_start_minute: DEFAULT_HYDRATION_START_MIN,
            active_end_minute: DEFAULT_HYDRATION_END_MIN,
            respect_sleep_blocks: true,
            updated_at: Utc::now(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaterLogEntry {
    pub id: Uuid,
    pub amount_ml: u32,
    pub logged_at: DateTime<Utc>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HydrationDaySummary {
    pub date: NaiveDate,
    pub total_ml: u32,
    pub goal_ml: u32,
    pub goal_reached: bool,
    pub entry_count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HydrationStatus {
    pub date: NaiveDate,
    pub settings: HydrationSettings,
    pub today_total_ml: u32,
    pub remaining_ml: u32,
    pub progress_fraction: f32,
    pub goal_reached: bool,
    pub current_streak_days: u32,
    pub last_logged_at: Option<DateTime<Utc>>,
    pub next_reminder_at: Option<DateTime<Utc>>,
    pub today_entries: Vec<WaterLogEntry>,
    pub recent_days: Vec<HydrationDaySummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogWaterRequest {
    pub amount_ml: u32,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub logged_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateHydrationSettingsRequest {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub daily_goal_ml: Option<u32>,
    #[serde(default)]
    pub default_cup_ml: Option<u32>,
    #[serde(default)]
    pub reminder_interval_minutes: Option<u32>,
    #[serde(default)]
    pub active_start_minute: Option<u16>,
    #[serde(default)]
    pub active_end_minute: Option<u16>,
    #[serde(default)]
    pub respect_sleep_blocks: Option<bool>,
}

fn local_minute_of_day(dt: DateTime<FixedOffset>) -> u16 {
    (dt.hour() * 60 + dt.minute()) as u16
}

fn local_datetime_for_minute(
    date: NaiveDate,
    minute: u16,
    offset: FixedOffset,
) -> DateTime<Utc> {
    let clamped = minute.min(1440);
    if clamped == 1440 {
        let next_day = date + Duration::days(1);
        let naive = next_day.and_time(NaiveTime::MIN);
        return offset
            .from_local_datetime(&naive)
            .single()
            .unwrap_or_else(|| offset.from_utc_datetime(&naive))
            .with_timezone(&Utc);
    }
    let h = (clamped / 60) as u32;
    let m = (clamped % 60) as u32;
    let naive = date.and_hms_opt(h, m, 0).expect("valid minute of day");
    offset
        .from_local_datetime(&naive)
        .single()
        .unwrap_or_else(|| offset.from_utc_datetime(&naive))
        .with_timezone(&Utc)
}

fn is_within_active_window(minute: u16, start_min: u16, end_min: u16) -> bool {
    if start_min <= end_min {
        minute >= start_min && minute < end_min
    } else {
        minute >= start_min || minute < end_min
    }
}

/// Computes the next hydration reminder timestamp (UTC), or `None` if disabled or daily goal already met.
pub fn compute_next_reminder_at(
    now: DateTime<Utc>,
    offset: FixedOffset,
    settings: &HydrationSettings,
    today_total_ml: u32,
    last_logged_at: Option<DateTime<Utc>>,
    last_reminded_at: Option<DateTime<Utc>>,
) -> Option<DateTime<Utc>> {
    if !settings.enabled || today_total_ml >= settings.daily_goal_ml {
        return None;
    }

    let local_now = now.with_timezone(&offset);
    let today = local_now.date_naive();
    let interval = Duration::minutes(settings.reminder_interval_minutes.max(15) as i64);

    let window_start = local_datetime_for_minute(today, settings.active_start_minute, offset);
    let window_end = local_datetime_for_minute(today, settings.active_end_minute, offset);

    if now < window_start {
        return Some(window_start);
    }
    if settings.active_start_minute < settings.active_end_minute && now >= window_end {
        let tomorrow = today + Duration::days(1);
        return Some(local_datetime_for_minute(
            tomorrow,
            settings.active_start_minute,
            offset,
        ));
    }

    // Determine the most recent anchor today (drink or prior reminder)
    let today_logged = last_logged_at.filter(|ts| ts.with_timezone(&offset).date_naive() == today);
    let today_reminded =
        last_reminded_at.filter(|ts| ts.with_timezone(&offset).date_naive() == today);

    let anchor = match (today_logged, today_reminded) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };

    let candidate = match anchor {
        Some(ts) => ts + interval,
        None => window_start + interval,
    };

    if settings.active_start_minute < settings.active_end_minute && candidate >= window_end {
        let tomorrow = today + Duration::days(1);
        return Some(local_datetime_for_minute(
            tomorrow,
            settings.active_start_minute,
            offset,
        ));
    }

    Some(candidate.max(now))
}

/// Returns true when the reminder daemon should send a hydration push notification right now.
pub fn should_send_hydration_reminder(
    now: DateTime<Utc>,
    offset: FixedOffset,
    settings: &HydrationSettings,
    today_total_ml: u32,
    last_logged_at: Option<DateTime<Utc>>,
    last_reminded_at: Option<DateTime<Utc>>,
    is_sleeping: bool,
) -> bool {
    if !settings.enabled {
        return false;
    }
    if today_total_ml >= settings.daily_goal_ml {
        return false;
    }
    if settings.respect_sleep_blocks && is_sleeping {
        return false;
    }

    let local_now = now.with_timezone(&offset);
    let minute = local_minute_of_day(local_now);
    if !is_within_active_window(minute, settings.active_start_minute, settings.active_end_minute) {
        return false;
    }

    let today = local_now.date_naive();
    let interval = Duration::minutes(settings.reminder_interval_minutes.max(15) as i64);
    let window_start = local_datetime_for_minute(today, settings.active_start_minute, offset);

    let today_logged = last_logged_at.filter(|ts| ts.with_timezone(&offset).date_naive() == today);
    let today_reminded =
        last_reminded_at.filter(|ts| ts.with_timezone(&offset).date_naive() == today);

    let anchor = match (today_logged, today_reminded) {
        (Some(a), Some(b)) => a.max(b),
        (Some(a), None) => a,
        (None, Some(b)) => b,
        // If user hasn't drunk or been reminded yet today, wait one interval after window_start
        // (or trigger immediately if we're already past window_start + interval).
        (None, None) => window_start,
    };

    now >= anchor + interval
}

/// Builds a complete `HydrationStatus` from settings and logs spanning at least the last 30+ days.
pub fn build_hydration_status(
    now: DateTime<Utc>,
    offset: FixedOffset,
    settings: HydrationSettings,
    logs: Vec<WaterLogEntry>,
    last_reminded_at: Option<DateTime<Utc>>,
    recent_days_count: usize,
) -> HydrationStatus {
    let today = now.with_timezone(&offset).date_naive();
    let goal = settings.daily_goal_ml.max(1);

    let mut per_day: HashMap<NaiveDate, (u32, u32)> = HashMap::new();
    let mut today_entries: Vec<WaterLogEntry> = Vec::new();
    let mut last_logged_at: Option<DateTime<Utc>> = None;

    for entry in logs {
        if last_logged_at.is_none_or(|prev| entry.logged_at > prev) {
            last_logged_at = Some(entry.logged_at);
        }
        let local_date = entry.logged_at.with_timezone(&offset).date_naive();
        let slot = per_day.entry(local_date).or_insert((0, 0));
        slot.0 = slot.0.saturating_add(entry.amount_ml);
        slot.1 = slot.1.saturating_add(1);
        if local_date == today {
            today_entries.push(entry);
        }
    }

    // Most recent first for today's timeline
    today_entries.sort_by(|a, b| b.logged_at.cmp(&a.logged_at));

    let today_total_ml = per_day.get(&today).map(|v| v.0).unwrap_or(0);
    let remaining_ml = goal.saturating_sub(today_total_ml);
    let progress_fraction = (today_total_ml as f32) / (goal as f32);
    let goal_reached = today_total_ml >= goal;

    // Streak: count consecutive days meeting goal up to today (or ending yesterday if today is still in progress)
    let mut streak = 0u32;
    let mut cursor = if goal_reached {
        today
    } else {
        today - Duration::days(1)
    };
    while per_day.get(&cursor).is_some_and(|(ml, _)| *ml >= goal) {
        streak += 1;
        cursor -= Duration::days(1);
    }

    let days_n = recent_days_count.clamp(1, 30);
    let mut recent_days = Vec::with_capacity(days_n);
    for back in (0..days_n).rev() {
        let d = today - Duration::days(back as i64);
        let (ml, cnt) = per_day.get(&d).copied().unwrap_or((0, 0));
        recent_days.push(HydrationDaySummary {
            date: d,
            total_ml: ml,
            goal_ml: goal,
            goal_reached: ml >= goal,
            entry_count: cnt,
        });
    }

    let next_reminder_at = compute_next_reminder_at(
        now,
        offset,
        &settings,
        today_total_ml,
        last_logged_at,
        last_reminded_at,
    );

    HydrationStatus {
        date: today,
        settings,
        today_total_ml,
        remaining_ml,
        progress_fraction,
        goal_reached,
        current_streak_days: streak,
        last_logged_at,
        next_reminder_at,
        today_entries,
        recent_days,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brt() -> FixedOffset {
        FixedOffset::east_opt(-180 * 60).unwrap()
    }

    fn dt_brt(y: i32, mo: u32, d: u32, h: u32, m: u32) -> DateTime<Utc> {
        brt()
            .with_ymd_and_hms(y, mo, d, h, m, 0)
            .single()
            .unwrap()
            .with_timezone(&Utc)
    }

    #[test]
    fn reminder_waits_for_interval_and_resets_after_drinking() {
        let settings = HydrationSettings {
            enabled: true,
            daily_goal_ml: 2500,
            default_cup_ml: 250,
            reminder_interval_minutes: 60,
            active_start_minute: 8 * 60,
            active_end_minute: 22 * 60,
            respect_sleep_blocks: true,
            updated_at: dt_brt(2026, 5, 10, 7, 0),
        };

        // 08:30 -> only 30 min since 08:00 start -> false
        assert!(!should_send_hydration_reminder(
            dt_brt(2026, 5, 10, 8, 30),
            brt(),
            &settings,
            0,
            None,
            None,
            false
        ));

        // 09:00 -> 60 min since 08:00 -> true
        assert!(should_send_hydration_reminder(
            dt_brt(2026, 5, 10, 9, 0),
            brt(),
            &settings,
            0,
            None,
            None,
            false
        ));

        // User drank at 08:45 -> at 09:15 only 30 min elapsed -> false
        assert!(!should_send_hydration_reminder(
            dt_brt(2026, 5, 10, 9, 15),
            brt(),
            &settings,
            250,
            Some(dt_brt(2026, 5, 10, 8, 45)),
            None,
            false
        ));

        // At 09:45 -> 60 min since drink -> true
        assert!(should_send_hydration_reminder(
            dt_brt(2026, 5, 10, 9, 45),
            brt(),
            &settings,
            250,
            Some(dt_brt(2026, 5, 10, 8, 45)),
            None,
            false
        ));

        // Suppressed when sleeping
        assert!(!should_send_hydration_reminder(
            dt_brt(2026, 5, 10, 9, 45),
            brt(),
            &settings,
            250,
            Some(dt_brt(2026, 5, 10, 8, 45)),
            None,
            true
        ));

        // Suppressed when goal is reached
        assert!(!should_send_hydration_reminder(
            dt_brt(2026, 5, 10, 15, 0),
            brt(),
            &settings,
            2500,
            Some(dt_brt(2026, 5, 10, 13, 0)),
            None,
            false
        ));
    }

    #[test]
    fn status_computes_streak_progress_and_recent_days() {
        let now = dt_brt(2026, 5, 10, 14, 0);
        let settings = HydrationSettings {
            daily_goal_ml: 2000,
            ..Default::default()
        };
        let logs = vec![
            WaterLogEntry {
                id: Uuid::new_v4(),
                amount_ml: 2100,
                logged_at: dt_brt(2026, 5, 8, 18, 0),
                note: None,
            },
            WaterLogEntry {
                id: Uuid::new_v4(),
                amount_ml: 2000,
                logged_at: dt_brt(2026, 5, 9, 19, 0),
                note: None,
            },
            WaterLogEntry {
                id: Uuid::new_v4(),
                amount_ml: 500,
                logged_at: dt_brt(2026, 5, 10, 10, 0),
                note: None,
            },
        ];

        let status = build_hydration_status(now, brt(), settings.clone(), logs, None, 7);
        assert_eq!(status.today_total_ml, 500);
        assert_eq!(status.remaining_ml, 1500);
        assert!(!status.goal_reached);
        // Streak counts May 8 + May 9 while May 10 is still in progress
        assert_eq!(status.current_streak_days, 2);
        assert_eq!(status.recent_days.len(), 7);
        assert_eq!(status.today_entries.len(), 1);
    }
}
