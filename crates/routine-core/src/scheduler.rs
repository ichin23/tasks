use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Datelike, Duration, FixedOffset, NaiveDate, NaiveTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::absence::suggest_class_skips;
use crate::models::{
    BlockKind, BlockStatus, ClassSkipCandidate, Course, CourseSession, FixedRoutine, Priority,
    Project, ProjectStatus, RecurringHabit, Task, TaskStatus, TimeBlock, TimeWindow,
};

#[derive(Debug, Clone)]
pub struct SchedulerInput {
    pub now: DateTime<Utc>,
    /// Local timezone offset in minutes (e.g. -180 for America/Sao_Paulo UTC-3)
    pub tz_offset_minutes: i32,
    pub horizon_days: u32,
    pub projects: Vec<Project>,
    pub tasks: Vec<Task>,
    pub habits: Vec<RecurringHabit>,
    pub courses: Vec<Course>,
    pub course_sessions: Vec<CourseSession>,
    pub fixed_routines: Vec<FixedRoutine>,
    pub existing_blocks: Vec<TimeBlock>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskDeficit {
    pub task_id: Uuid,
    pub project_id: Uuid,
    pub title: String,
    pub priority: Priority,
    pub unscheduled_minutes: u32,
    pub deadline_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HabitDeficit {
    pub habit_id: Uuid,
    pub name: String,
    pub iso_week: (i32, u32),
    pub scheduled_count: u8,
    pub target_per_week: u8,
    pub min_per_week: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchedulerOutput {
    pub blocks: Vec<TimeBlock>,
    pub task_deficits: Vec<TaskDeficit>,
    pub habit_deficits: Vec<HabitDeficit>,
    pub class_skip_proposals: Vec<ClassSkipCandidate>,
    pub summary_pt: String,
}

#[derive(Debug, Clone, Copy)]
struct FreeGap {
    start: DateTime<Utc>,
    end: DateTime<Utc>,
}

impl FreeGap {
    fn minutes(&self) -> i64 {
        (self.end - self.start).num_minutes().max(0)
    }
}

fn round_up_15m(dt: DateTime<Utc>) -> DateTime<Utc> {
    let ts = dt.timestamp();
    let rem = ts.rem_euclid(900);
    if rem == 0 {
        dt
    } else {
        DateTime::from_timestamp(ts + (900 - rem), 0).unwrap_or(dt)
    }
}

fn local_date_time_to_utc(
    offset: FixedOffset,
    date: NaiveDate,
    minute_of_day: u16,
) -> DateTime<Utc> {
    let extra_days = (minute_of_day / 1440) as i64;
    let rem_min = minute_of_day % 1440;
    let d = date + Duration::days(extra_days);
    let t = NaiveTime::from_hms_opt((rem_min / 60) as u32, (rem_min % 60) as u32, 0)
        .unwrap_or(NaiveTime::MIN);
    offset
        .from_local_datetime(&d.and_time(t))
        .single()
        .expect("fixed offset is unambiguous")
        .with_timezone(&Utc)
}

fn subtract_interval(gaps: &mut Vec<FreeGap>, start: DateTime<Utc>, end: DateTime<Utc>) {
    if end <= start {
        return;
    }
    let mut next = Vec::with_capacity(gaps.len() + 1);
    for g in gaps.drain(..) {
        if end <= g.start || start >= g.end {
            next.push(g);
        } else {
            if g.start < start {
                next.push(FreeGap {
                    start: g.start,
                    end: start,
                });
            }
            if end < g.end {
                next.push(FreeGap {
                    start: end,
                    end: g.end,
                });
            }
        }
    }
    *gaps = next;
}

fn build_free_gaps(
    window_start: DateTime<Utc>,
    window_end: DateTime<Utc>,
    occupied: &[TimeBlock],
) -> Vec<FreeGap> {
    let mut gaps = vec![FreeGap {
        start: window_start,
        end: window_end,
    }];
    for b in occupied {
        if b.is_skipped || b.status == BlockStatus::Skipped {
            continue;
        }
        subtract_interval(&mut gaps, b.start_at, b.end_at);
    }
    gaps.retain(|g| g.minutes() > 0);
    gaps.sort_by_key(|g| g.start);
    gaps
}

fn effective_priority(task: &Task, project: &Project) -> Priority {
    task.priority_override.unwrap_or(project.priority)
}

fn task_score(
    task: &Task,
    project: &Project,
    now: DateTime<Utc>,
    unlock_count: usize,
) -> f64 {
    let proj_score = (project.priority.as_u8() as f64) * 30.0;
    let override_bonus = task
        .priority_override
        .map(|p| (p.as_u8() as f64) * 15.0)
        .unwrap_or(0.0);

    let effective_deadline = task.deadline_at.or(project.deadline_at);
    let urgency = match effective_deadline {
        Some(dl) => {
            let hours_left = (dl - now).num_minutes() as f64 / 60.0;
            let work_hours = (task.remaining_minutes as f64 / 60.0).max(0.25);
            let slack = hours_left - work_hours;
            if slack <= 0.0 {
                40.0 + (-slack).min(40.0)
            } else {
                // Smoothly decays from 40 as slack grows across 7 days (168h)
                40.0 / (1.0 + (slack / 24.0))
            }
        }
        None => 8.0,
    };

    let dep_bonus = (unlock_count.min(3) as f64) * 5.0;
    proj_score + urgency + override_bonus + dep_bonus
}

fn try_place_habit_session(
    habit: &RecurringHabit,
    week_days: &[NaiveDate],
    used_days: &HashSet<NaiveDate>,
    gaps: &mut Vec<FreeGap>,
    offset: FixedOffset,
    now: DateTime<Utc>,
) -> Option<(TimeBlock, NaiveDate)> {
    let duration = Duration::minutes(habit.duration_minutes as i64);
    let allowed: Vec<TimeWindow> = if habit.allowed_windows.is_empty() {
        vec![TimeWindow::new(6 * 60, 22 * 60)]
    } else {
        habit.allowed_windows.clone()
    };

    // Candidate placements: (is_preferred, start_utc, local_date)
    let mut best: Option<(bool, DateTime<Utc>, NaiveDate)> = None;

    for &day in week_days {
        if habit.max_per_day >= 1 && used_days.contains(&day) {
            continue;
        }
        for win in &allowed {
            let win_start = local_date_time_to_utc(offset, day, win.start_minute).max(now);
            let win_end = local_date_time_to_utc(offset, day, win.end_minute);
            if win_end - win_start < duration {
                continue;
            }
            for gap in gaps.iter() {
                let s = gap.start.max(win_start);
                let e = gap.end.min(win_end);
                if e - s < duration {
                    continue;
                }

                // Prefer placing inside preferred_windows if possible
                let mut candidate_start = s;
                let mut is_pref = false;
                for pref in &habit.preferred_windows {
                    let ps = local_date_time_to_utc(offset, day, pref.start_minute).max(s);
                    let pe = local_date_time_to_utc(offset, day, pref.end_minute).min(e);
                    if pe - ps >= duration {
                        candidate_start = ps;
                        is_pref = true;
                        break;
                    }
                }

                let replace = match best {
                    None => true,
                    Some((best_pref, best_start, _)) => {
                        (is_pref && !best_pref) || (is_pref == best_pref && candidate_start < best_start)
                    }
                };
                if replace {
                    best = Some((is_pref, candidate_start, day));
                }
            }
        }
    }

    let (_, start, day) = best?;
    let end = start + duration;
    subtract_interval(gaps, start, end);

    let block = TimeBlock {
        id: Uuid::new_v4(),
        kind: BlockKind::Habit,
        ref_id: Some(habit.id),
        course_id: None,
        title: habit.name.clone(),
        start_at: start,
        end_at: end,
        is_locked: false,
        is_skipped: false,
        absence_weight: 0,
        status: BlockStatus::Planned,
    };

    Some((block, day))
}

fn schedule_single_task(
    task: &Task,
    project: &Project,
    remaining_to_schedule: u32,
    earliest_start: DateTime<Utc>,
    gaps: &mut Vec<FreeGap>,
) -> (Vec<TimeBlock>, u32, DateTime<Utc>) {
    let mut remaining = remaining_to_schedule;
    if remaining == 0 {
        return (Vec::new(), 0, earliest_start);
    }
    let min_chunk = task.min_chunk_minutes.max(15).min(remaining.max(15));
    let max_chunk = task.max_chunk_minutes.max(min_chunk);
    let effective_deadline = task.deadline_at.or(project.deadline_at);

    let mut placed = Vec::new();
    let mut last_end = earliest_start;

    while remaining > 0 {
        let mut chosen: Option<(DateTime<Utc>, DateTime<Utc>)> = None;

        for gap in gaps.iter() {
            let s = gap.start.max(earliest_start);
            let mut e = gap.end;
            if let Some(dl) = effective_deadline {
                if s >= dl {
                    continue;
                }
                if e > dl {
                    e = dl;
                }
            }
            let avail = (e - s).num_minutes();
            let needed_min = remaining.min(min_chunk) as i64;
            if avail >= needed_min {
                let take = (remaining.min(max_chunk) as i64).min(avail);
                chosen = Some((s, s + Duration::minutes(take)));
                break;
            }
        }

        let Some((s, e)) = chosen else {
            break;
        };

        let took = (e - s).num_minutes() as u32;
        subtract_interval(gaps, s, e);
        remaining = remaining.saturating_sub(took);
        if e > last_end {
            last_end = e;
        }

        placed.push(TimeBlock {
            id: Uuid::new_v4(),
            kind: BlockKind::Task,
            ref_id: Some(task.id),
            course_id: None,
            title: format!("[{}] {}", project.name, task.title),
            start_at: s,
            end_at: e,
            is_locked: false,
            is_skipped: false,
            absence_weight: 0,
            status: BlockStatus::Planned,
        });
    }

    (placed, remaining, last_end)
}

/// Deterministic horizon scheduler.
///
/// Guarantees:
/// - Never overlaps work, sleep, non-skipped classes, or locked/in-progress blocks.
/// - Preserves completed, in-progress, locked, and approved-skipped blocks.
/// - Respects task dependencies and prioritizes by `(project priority, deadline urgency)`.
/// - Schedules indivisible `RecurringHabit` sessions within allowed windows, max 1/day,
///   protecting `min_per_week` while gracefully yielding extra sessions (`min+1..=target`) to high-priority crunch.
/// - Never auto-skips classes: emits `class_skip_proposals` when High/Critical deadlines cannot fit.
pub fn schedule_horizon(input: SchedulerInput) -> SchedulerOutput {
    let offset = FixedOffset::east_opt(input.tz_offset_minutes * 60)
        .unwrap_or_else(|| FixedOffset::east_opt(-180 * 60).unwrap());
    let now = round_up_15m(input.now);
    let horizon_days = input.horizon_days.max(1);
    let horizon_end = now + Duration::days(horizon_days as i64);

    let local_start_date = now.with_timezone(&offset).date_naive();
    let local_end_date = horizon_end.with_timezone(&offset).date_naive();

    // 1. Preserve immutable/historical/completed/in-progress/skipped/locked-exam blocks.
    // Drop future planned Task/Habit blocks, future planned FixedRoutine blocks, and future
    // unlocked planned Class blocks so editing/deleting routines or courses immediately
    // removes stale ghosts and re-materializes cleanly from current definitions.
    let mut final_blocks: Vec<TimeBlock> = input
        .existing_blocks
        .iter()
        .filter(|b| {
            let is_flexible_planned = matches!(b.kind, BlockKind::Task | BlockKind::Habit)
                && b.status == BlockStatus::Planned
                && !b.is_locked
                && b.start_at >= now;
            let is_routine_planned = matches!(
                b.kind,
                BlockKind::Work | BlockKind::Sleep | BlockKind::Personal
            ) && b.ref_id.is_some()
                && b.status == BlockStatus::Planned
                && !b.is_skipped
                && b.start_at >= now;
            let is_unlocked_class_planned = b.kind == BlockKind::Class
                && b.ref_id.is_some()
                && b.status == BlockStatus::Planned
                && !b.is_locked
                && !b.is_skipped
                && b.start_at >= now;
            !is_flexible_planned && !is_routine_planned && !is_unlocked_class_planned
        })
        .cloned()
        .collect();

    let course_map: HashMap<Uuid, &Course> = input.courses.iter().map(|c| (c.id, c)).collect();

    // Helper key to avoid duplicating already materialized class/routine blocks
    let existing_keys: HashSet<(Option<Uuid>, DateTime<Utc>)> = final_blocks
        .iter()
        .map(|b| (b.ref_id, b.start_at))
        .collect();

    // 2. Materialize fixed routines (work, sleep, etc.) and recurring classes across horizon
    let mut day = local_start_date - Duration::days(1); // include previous day for overnight sleep wrap
    while day <= local_end_date {
        let wd = day.weekday().num_days_from_monday() as u8;

        for routine in input.fixed_routines.iter().filter(|r| r.active) {
            if !routine.weekdays.contains(&wd) {
                continue;
            }
            let start_utc = local_date_time_to_utc(offset, day, routine.start_minute);
            let end_utc = if routine.end_minute > routine.start_minute {
                local_date_time_to_utc(offset, day, routine.end_minute)
            } else {
                // Wraps past midnight (e.g., sleep 23:00 -> 07:00)
                local_date_time_to_utc(offset, day + Duration::days(1), routine.end_minute)
            };

            if end_utc <= now || start_utc >= horizon_end {
                continue;
            }
            if existing_keys.contains(&(Some(routine.id), start_utc)) {
                continue;
            }

            final_blocks.push(TimeBlock {
                id: Uuid::new_v4(),
                kind: routine.kind.to_block_kind(),
                ref_id: Some(routine.id),
                course_id: None,
                title: routine.name.clone(),
                start_at: start_utc,
                end_at: end_utc,
                is_locked: true,
                is_skipped: false,
                absence_weight: 0,
                status: BlockStatus::Planned,
            });
        }

        for session in &input.course_sessions {
            if session.weekday != wd {
                continue;
            }
            if let Some(s) = session.semester_start
                && day < s
            {
                continue;
            }
            if let Some(e) = session.semester_end
                && day > e
            {
                continue;
            }

            let start_utc = local_date_time_to_utc(offset, day, session.start_minute);
            let end_utc = local_date_time_to_utc(offset, day, session.end_minute);
            if end_utc <= now || start_utc >= horizon_end {
                continue;
            }
            if existing_keys.contains(&(Some(session.id), start_utc)) {
                continue;
            }

            let title = course_map
                .get(&session.course_id)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "Aula".to_string());

            final_blocks.push(TimeBlock {
                id: Uuid::new_v4(),
                kind: BlockKind::Class,
                ref_id: Some(session.id),
                course_id: Some(session.course_id),
                title,
                start_at: start_utc,
                end_at: end_utc,
                is_locked: false,
                is_skipped: false,
                absence_weight: session.absence_weight,
                status: BlockStatus::Planned,
            });
        }

        day += Duration::days(1);
    }

    // 3. Build free gaps from all fixed/class/locked/in-progress blocks
    let mut gaps = build_free_gaps(now, horizon_end, &final_blocks);

    // Group horizon local dates by ISO week for RecurringHabit weekly quotas
    let mut weeks: HashMap<(i32, u32), Vec<NaiveDate>> = HashMap::new();
    let mut d = local_start_date;
    while d <= local_end_date {
        let iso = d.iso_week();
        weeks.entry((iso.year(), iso.week())).or_default().push(d);
        d += Duration::days(1);
    }
    let mut sorted_weeks: Vec<((i32, u32), Vec<NaiveDate>)> = weeks.into_iter().collect();
    sorted_weeks.sort_by_key(|(k, _)| *k);

    // Track already completed/in-progress habit days per (habit_id, iso_week)
    let mut habit_days_used: HashMap<(Uuid, (i32, u32)), HashSet<NaiveDate>> = HashMap::new();
    for b in &final_blocks {
        if b.kind == BlockKind::Habit
            && !b.is_skipped
            && matches!(b.status, BlockStatus::Completed | BlockStatus::InProgress | BlockStatus::Planned)
            && let Some(hid) = b.ref_id
        {
            let ld = b.start_at.with_timezone(&offset).date_naive();
            let iso = ld.iso_week();
            habit_days_used
                .entry((hid, (iso.year(), iso.week())))
                .or_default()
                .insert(ld);
        }
    }

    // Track already-locked (pinned) planned/in-progress Task blocks so we never duplicate
    // or move a task that the user explicitly pinned to a fixed date/time.
    let mut locked_task_minutes: HashMap<Uuid, u32> = HashMap::new();
    let mut locked_task_last_end: HashMap<Uuid, DateTime<Utc>> = HashMap::new();
    for b in &final_blocks {
        if b.kind == BlockKind::Task
            && b.is_locked
            && !b.is_skipped
            && matches!(b.status, BlockStatus::Planned | BlockStatus::InProgress)
            && let Some(tid) = b.ref_id
        {
            *locked_task_minutes.entry(tid).or_insert(0) += b.duration_minutes().max(0) as u32;
            locked_task_last_end
                .entry(tid)
                .and_modify(|e| {
                    if b.end_at > *e {
                        *e = b.end_at;
                    }
                })
                .or_insert(b.end_at);
        }
    }

    // 4. Prepare active tasks + priority scores + dependency unlock counts
    let project_map: HashMap<Uuid, &Project> = input
        .projects
        .iter()
        .filter(|p| p.status == ProjectStatus::Active)
        .map(|p| (p.id, p))
        .collect();

    let mut effective_remaining_map: HashMap<Uuid, u32> = HashMap::new();
    let mut fully_locked_task_ids: HashSet<Uuid> = HashSet::new();
    for t in &input.tasks {
        if matches!(t.status, TaskStatus::Todo | TaskStatus::InProgress)
            && t.remaining_minutes > 0
            && project_map.contains_key(&t.project_id)
        {
            let pinned = *locked_task_minutes.get(&t.id).unwrap_or(&0);
            let rem = t.remaining_minutes.saturating_sub(pinned);
            if rem == 0 {
                fully_locked_task_ids.insert(t.id);
            } else {
                effective_remaining_map.insert(t.id, rem);
            }
        }
    }

    let active_tasks: Vec<&Task> = input
        .tasks
        .iter()
        .filter(|t| effective_remaining_map.contains_key(&t.id))
        .collect();

    let mut unlock_counts: HashMap<Uuid, usize> = HashMap::new();
    for t in &active_tasks {
        for dep in &t.depends_on {
            *unlock_counts.entry(*dep).or_insert(0) += 1;
        }
    }

    // Unified priority queue of items:
    // - High/Critical tasks first if urgent
    // - Habit floor (min_per_week) gets priority * 30 + 20 protection
    // - Tasks scored via task_score()
    // - Habit extra sessions (min_per_week+1..=target_per_week) scored via priority * 22
    //   so Critical/High tasks naturally beat extra gym sessions during crunch, while gym beats Low projects!
    #[derive(Debug)]
    enum WorkItem {
        Task { task_id: Uuid, score: f64 },
        HabitSlot { habit_id: Uuid, week_key: (i32, u32), score: f64 },
    }

    let mut items: Vec<WorkItem> = Vec::new();

    for t in &active_tasks {
        let proj = project_map[&t.project_id];
        let score = task_score(t, proj, now, *unlock_counts.get(&t.id).unwrap_or(&0));
        items.push(WorkItem::Task {
            task_id: t.id,
            score,
        });
    }

    for habit in input.habits.iter().filter(|h| h.active) {
        for (week_key, _) in &sorted_weeks {
            let already = habit_days_used
                .get(&(habit.id, *week_key))
                .map(|s| s.len() as u8)
                .unwrap_or(0);
            let target = habit.target_per_week.max(habit.min_per_week);
            for slot_idx in already..target {
                let is_floor = slot_idx < habit.min_per_week;
                let base = (habit.priority.as_u8() as f64) * if is_floor { 30.0 } else { 22.0 };
                let score = if is_floor { base + 18.0 } else { base };
                items.push(WorkItem::HabitSlot {
                    habit_id: habit.id,
                    week_key: *week_key,
                    score,
                });
            }
        }
    }

    items.sort_by(|a, b| {
        let sa = match a {
            WorkItem::Task { score, .. } | WorkItem::HabitSlot { score, .. } => *score,
        };
        let sb = match b {
            WorkItem::Task { score, .. } | WorkItem::HabitSlot { score, .. } => *score,
        };
        sb.total_cmp(&sa)
    });

    let task_map: HashMap<Uuid, &Task> = active_tasks.iter().map(|t| (t.id, *t)).collect();
    let habit_map: HashMap<Uuid, &RecurringHabit> = input.habits.iter().map(|h| (h.id, h)).collect();
    let week_days_map: HashMap<(i32, u32), Vec<NaiveDate>> = sorted_weeks.into_iter().collect();

    // Track task finish timestamps so dependents start strictly after prerequisites
    let mut task_finish_at: HashMap<Uuid, DateTime<Utc>> = locked_task_last_end;
    let mut scheduled_task_ids: HashSet<Uuid> = input
        .tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Done || fully_locked_task_ids.contains(&t.id))
        .map(|t| t.id)
        .collect();

    let mut task_deficits: Vec<TaskDeficit> = Vec::new();
    let mut pending_tasks: Vec<Uuid> = Vec::new();

    // First pass: interleave habit slots and ready tasks in strict score order
    for item in items {
        match item {
            WorkItem::HabitSlot {
                habit_id,
                week_key,
                ..
            } => {
                if let (Some(habit), Some(days)) = (habit_map.get(&habit_id), week_days_map.get(&week_key)) {
                    let used = habit_days_used.entry((habit_id, week_key)).or_default();
                    if let Some((block, day)) =
                        try_place_habit_session(habit, days, used, &mut gaps, offset, now)
                    {
                        used.insert(day);
                        final_blocks.push(block);
                    }
                }
            }
            WorkItem::Task { task_id, .. } => {
                let task = task_map[&task_id];
                let deps_ready = task
                    .depends_on
                    .iter()
                    .all(|dep| scheduled_task_ids.contains(dep) || !task_map.contains_key(dep));
                if deps_ready {
                    let earliest = task
                        .depends_on
                        .iter()
                        .filter_map(|dep| task_finish_at.get(dep).copied())
                        .max()
                        .unwrap_or(now)
                        .max(now);
                    let proj = project_map[&task.project_id];
                    let rem_to_schedule = *effective_remaining_map
                        .get(&task.id)
                        .unwrap_or(&task.remaining_minutes);
                    let (placed, unscheduled, finish_at) =
                        schedule_single_task(task, proj, rem_to_schedule, earliest, &mut gaps);
                    final_blocks.extend(placed);
                    task_finish_at.insert(task.id, finish_at);
                    scheduled_task_ids.insert(task.id);
                    if unscheduled > 0 {
                        task_deficits.push(TaskDeficit {
                            task_id: task.id,
                            project_id: task.project_id,
                            title: task.title.clone(),
                            priority: effective_priority(task, proj),
                            unscheduled_minutes: unscheduled,
                            deadline_at: task.deadline_at.or(proj.deadline_at),
                        });
                    }
                } else {
                    pending_tasks.push(task_id);
                }
            }
        }
    }

    // Resolve remaining tasks that were waiting on prerequisites (up to N passes)
    let mut progress = true;
    while !pending_tasks.is_empty() && progress {
        progress = false;
        let mut still_waiting = Vec::new();
        for task_id in pending_tasks.drain(..) {
            let task = task_map[&task_id];
            let deps_ready = task
                .depends_on
                .iter()
                .all(|dep| scheduled_task_ids.contains(dep) || !task_map.contains_key(dep));
            if deps_ready {
                let earliest = task
                    .depends_on
                    .iter()
                    .filter_map(|dep| task_finish_at.get(dep).copied())
                    .max()
                    .unwrap_or(now)
                    .max(now);
                let proj = project_map[&task.project_id];
                let rem_to_schedule = *effective_remaining_map
                    .get(&task.id)
                    .unwrap_or(&task.remaining_minutes);
                let (placed, unscheduled, finish_at) =
                    schedule_single_task(task, proj, rem_to_schedule, earliest, &mut gaps);
                final_blocks.extend(placed);
                task_finish_at.insert(task.id, finish_at);
                scheduled_task_ids.insert(task.id);
                if unscheduled > 0 {
                    task_deficits.push(TaskDeficit {
                        task_id: task.id,
                        project_id: task.project_id,
                        title: task.title.clone(),
                        priority: effective_priority(task, proj),
                        unscheduled_minutes: unscheduled,
                        deadline_at: task.deadline_at.or(proj.deadline_at),
                    });
                }
                progress = true;
            } else {
                still_waiting.push(task_id);
            }
        }
        pending_tasks = still_waiting;
    }

    // Any cyclic dependencies still unscheduled are reported as deficits
    for task_id in pending_tasks {
        let task = task_map[&task_id];
        let proj = project_map[&task.project_id];
        task_deficits.push(TaskDeficit {
            task_id: task.id,
            project_id: task.project_id,
            title: task.title.clone(),
            priority: effective_priority(task, proj),
            unscheduled_minutes: task.remaining_minutes,
            deadline_at: task.deadline_at.or(proj.deadline_at),
        });
    }

    // Collect habit deficits
    let mut habit_deficits = Vec::new();
    for habit in input.habits.iter().filter(|h| h.active) {
        for week_key in week_days_map.keys() {
            let count = habit_days_used
                .get(&(habit.id, *week_key))
                .map(|s| s.len() as u8)
                .unwrap_or(0);
            if count < habit.target_per_week {
                habit_deficits.push(HabitDeficit {
                    habit_id: habit.id,
                    name: habit.name.clone(),
                    iso_week: *week_key,
                    scheduled_count: count,
                    target_per_week: habit.target_per_week,
                    min_per_week: habit.min_per_week,
                });
            }
        }
    }

    // 5. Crunch mode: if any High or Critical task has unscheduled minutes before its deadline,
    // suggest safe class skips (NEVER auto-apply them).
    let mut class_skip_proposals = Vec::new();
    let critical_deficits: Vec<&TaskDeficit> = task_deficits
        .iter()
        .filter(|d| d.priority >= Priority::High)
        .collect();

    if !critical_deficits.is_empty() {
        let total_needed: i64 = critical_deficits
            .iter()
            .map(|d| d.unscheduled_minutes as i64)
            .sum();
        let earliest_dl = critical_deficits
            .iter()
            .filter_map(|d| d.deadline_at)
            .min()
            .unwrap_or(horizon_end);

        class_skip_proposals =
            suggest_class_skips(&input.courses, &final_blocks, total_needed, earliest_dl, now);
    }

    final_blocks.sort_by_key(|b| (b.start_at, b.end_at));

    let task_blocks_count = final_blocks
        .iter()
        .filter(|b| b.kind == BlockKind::Task && b.status == BlockStatus::Planned)
        .count();
    let habit_blocks_count = final_blocks
        .iter()
        .filter(|b| b.kind == BlockKind::Habit && b.status == BlockStatus::Planned)
        .count();

    let summary_pt = if !class_skip_proposals.is_empty() {
        format!(
            "Agenda recalculada: {} blocos de tarefas e {} de hábitos alocados. Semana apertou ({} tarefa(s) prioritária(s) com déficit) — encontrei {} opção(ões) segura(s) de dispensa de aula para sua aprovação.",
            task_blocks_count,
            habit_blocks_count,
            critical_deficits.len(),
            class_skip_proposals.len()
        )
    } else if !task_deficits.is_empty() {
        format!(
            "Agenda recalculada: {} blocos de tarefas e {} de hábitos alocados. {} tarefa(s) não couberam integralmente antes do prazo.",
            task_blocks_count,
            habit_blocks_count,
            task_deficits.len()
        )
    } else {
        format!(
            "Agenda recalculada sem conflitos: {} blocos de tarefas e {} de hábitos alocados nos próximos {} dias.",
            task_blocks_count, habit_blocks_count, horizon_days
        )
    };

    SchedulerOutput {
        blocks: final_blocks,
        task_deficits,
        habit_deficits,
        class_skip_proposals,
        summary_pt,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{FixedRoutineKind, TimeWindow};

    fn dt(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    fn base_work_and_sleep() -> Vec<FixedRoutine> {
        vec![
            FixedRoutine {
                id: Uuid::new_v4(),
                name: "Trabalho".into(),
                kind: FixedRoutineKind::Work,
                weekdays: vec![0, 1, 2, 3, 4],
                start_minute: 9 * 60,
                end_minute: 18 * 60,
                active: true,
            },
            FixedRoutine {
                id: Uuid::new_v4(),
                name: "Sono".into(),
                kind: FixedRoutineKind::Sleep,
                weekdays: vec![0, 1, 2, 3, 4, 5, 6],
                start_minute: 23 * 60,
                end_minute: 7 * 60,
                active: true,
            },
        ]
    }

    #[test]
    fn never_overlaps_work_sleep_or_classes() {
        // Monday 2026-03-02 07:00 BRT = 10:00 UTC
        let now = dt("2026-03-02T10:00:00Z");
        let proj = Project {
            id: Uuid::new_v4(),
            name: "TCC".into(),
            description: "".into(),
            priority: Priority::Critical,
            color_token: "primary".into(),
            deadline_at: Some(dt("2026-03-06T23:59:00Z")),
            status: ProjectStatus::Active,
            created_at: now,
        };
        let task = Task {
            id: Uuid::new_v4(),
            project_id: proj.id,
            parent_task_id: None,
            title: "Revisão Bibliográfica".into(),
            notes: "".into(),
            estimated_minutes: 240,
            actual_minutes: 0,
            remaining_minutes: 240,
            deadline_at: Some(dt("2026-03-05T23:59:00Z")),
            priority_override: None,
            min_chunk_minutes: 60,
            max_chunk_minutes: 120,
            status: TaskStatus::Todo,
            depends_on: vec![],
            created_at: now,
        };

        let course = Course {
            id: Uuid::new_v4(),
            code: "MAT101".into(),
            name: "Cálculo".into(),
            professor: "Prof".into(),
            total_semester_classes: 60,
            max_absence_percent: 0.25,
            absences_used: 0,
            safety_buffer_classes: 1,
            importance: 3,
            room: "B1".into(),
        };
        let session = CourseSession {
            id: Uuid::new_v4(),
            course_id: course.id,
            weekday: 0, // Monday 19:00-21:00 BRT
            start_minute: 19 * 60,
            end_minute: 21 * 60,
            absence_weight: 2,
            semester_start: None,
            semester_end: None,
        };

        let out = schedule_horizon(SchedulerInput {
            now,
            tz_offset_minutes: -180,
            horizon_days: 4,
            projects: vec![proj],
            tasks: vec![task],
            habits: vec![],
            courses: vec![course],
            course_sessions: vec![session],
            fixed_routines: base_work_and_sleep(),
            existing_blocks: vec![],
        });

        assert!(out.task_deficits.is_empty());

        // Check zero overlap between any two non-skipped blocks
        for i in 0..out.blocks.len() {
            for j in (i + 1)..out.blocks.len() {
                let a = &out.blocks[i];
                let b = &out.blocks[j];
                if a.is_skipped || b.is_skipped {
                    continue;
                }
                assert!(
                    a.end_at <= b.start_at || b.end_at <= a.start_at,
                    "Overlap detected between {:?} and {:?}",
                    a,
                    b
                );
            }
        }
    }

    #[test]
    fn higher_priority_project_wins_limited_slots_and_respects_dependencies() {
        let now = dt("2026-03-02T10:00:00Z"); // Monday 07:00 BRT
        let tcc = Project {
            id: Uuid::new_v4(),
            name: "TCC".into(),
            description: "".into(),
            priority: Priority::Critical,
            color_token: "primary".into(),
            deadline_at: Some(dt("2026-03-03T02:00:00Z")), // Monday 23:00 BRT
            status: ProjectStatus::Active,
            created_at: now,
        };
        let side = Project {
            id: Uuid::new_v4(),
            name: "Side Project".into(),
            description: "".into(),
            priority: Priority::Low,
            color_token: "secondary".into(),
            deadline_at: Some(dt("2026-03-03T02:00:00Z")),
            status: ProjectStatus::Active,
            created_at: now,
        };

        let t1 = Task {
            id: Uuid::new_v4(),
            project_id: tcc.id,
            parent_task_id: None,
            title: "Etapa 1".into(),
            notes: "".into(),
            estimated_minutes: 120,
            actual_minutes: 0,
            remaining_minutes: 120,
            deadline_at: Some(dt("2026-03-03T02:00:00Z")),
            priority_override: None,
            min_chunk_minutes: 60,
            max_chunk_minutes: 120,
            status: TaskStatus::Todo,
            depends_on: vec![],
            created_at: now,
        };
        let t2 = Task {
            id: Uuid::new_v4(),
            project_id: tcc.id,
            parent_task_id: None,
            title: "Etapa 2".into(),
            notes: "".into(),
            estimated_minutes: 120,
            actual_minutes: 0,
            remaining_minutes: 120,
            deadline_at: Some(dt("2026-03-03T02:00:00Z")),
            priority_override: None,
            min_chunk_minutes: 60,
            max_chunk_minutes: 120,
            status: TaskStatus::Todo,
            depends_on: vec![t1.id],
            created_at: now,
        };
        let low_task = Task {
            id: Uuid::new_v4(),
            project_id: side.id,
            parent_task_id: None,
            title: "Refatorar blog".into(),
            notes: "".into(),
            estimated_minutes: 180,
            actual_minutes: 0,
            remaining_minutes: 180,
            deadline_at: Some(dt("2026-03-03T02:00:00Z")),
            priority_override: None,
            min_chunk_minutes: 60,
            max_chunk_minutes: 180,
            status: TaskStatus::Todo,
            depends_on: vec![],
            created_at: now,
        };

        let out = schedule_horizon(SchedulerInput {
            now,
            tz_offset_minutes: -180,
            horizon_days: 1,
            projects: vec![tcc, side],
            tasks: vec![low_task.clone(), t2.clone(), t1.clone()],
            habits: vec![],
            courses: vec![],
            course_sessions: vec![],
            fixed_routines: base_work_and_sleep(),
            existing_blocks: vec![],
        });

        let t1_blocks: Vec<&TimeBlock> = out
            .blocks
            .iter()
            .filter(|b| b.ref_id == Some(t1.id))
            .collect();
        let t2_blocks: Vec<&TimeBlock> = out
            .blocks
            .iter()
            .filter(|b| b.ref_id == Some(t2.id))
            .collect();

        assert!(!t1_blocks.is_empty());
        assert!(!t2_blocks.is_empty());
        let t1_end = t1_blocks.iter().map(|b| b.end_at).max().unwrap();
        let t2_start = t2_blocks.iter().map(|b| b.start_at).min().unwrap();
        assert!(t2_start >= t1_end, "Etapa 2 must start after Etapa 1 finishes");

        // TCC got all 4h (07-09 + 18-20); low-priority project only got leftover (if any)
        assert!(out.task_deficits.iter().all(|d| d.task_id == low_task.id));
    }

    #[test]
    fn recurring_habit_gym_is_indivisible_max_once_per_day_and_respects_hours() {
        let now = dt("2026-03-02T09:00:00Z"); // Monday 06:00 BRT
        let gym = RecurringHabit {
            id: Uuid::new_v4(),
            name: "Academia".into(),
            priority: Priority::High,
            duration_minutes: 75,
            target_per_week: 4,
            min_per_week: 3,
            max_per_day: 1,
            allowed_windows: vec![TimeWindow::from_hhmm("06:00", "21:30").unwrap()],
            preferred_windows: vec![TimeWindow::from_hhmm("07:00", "08:45").unwrap()],
            color_token: "secondary".into(),
            active: true,
            created_at: now,
        };

        let out = schedule_horizon(SchedulerInput {
            now,
            tz_offset_minutes: -180,
            horizon_days: 6,
            projects: vec![],
            tasks: vec![],
            habits: vec![gym.clone()],
            courses: vec![],
            course_sessions: vec![],
            fixed_routines: base_work_and_sleep(),
            existing_blocks: vec![],
        });

        let gym_blocks: Vec<&TimeBlock> = out
            .blocks
            .iter()
            .filter(|b| b.kind == BlockKind::Habit && b.ref_id == Some(gym.id))
            .collect();

        assert_eq!(gym_blocks.len(), 4);
        let offset = FixedOffset::east_opt(-180 * 60).unwrap();
        let mut days = HashSet::new();
        for b in gym_blocks {
            assert_eq!(b.duration_minutes(), 75, "Gym must never be split");
            let local_start = b.start_at.with_timezone(&offset);
            let local_end = b.end_at.with_timezone(&offset);
            assert!(local_start.time() >= NaiveTime::from_hms_opt(6, 0, 0).unwrap());
            assert!(local_end.time() <= NaiveTime::from_hms_opt(21, 30, 0).unwrap());
            assert!(days.insert(local_start.date_naive()), "Max 1 gym per day");
        }
    }

    #[test]
    fn crunch_suggests_safe_class_skip_and_never_auto_applies_or_skips_exams() {
        let now = dt("2026-03-02T10:00:00Z"); // Monday 07:00 BRT
        let tcc = Project {
            id: Uuid::new_v4(),
            name: "TCC".into(),
            description: "".into(),
            priority: Priority::Critical,
            color_token: "primary".into(),
            deadline_at: Some(dt("2026-03-03T02:00:00Z")), // Same day 23:00 BRT
            status: ProjectStatus::Active,
            created_at: now,
        };
        // Needs 6h today, but work is 09-18 (leaves 07-09=2h and 18-23=5h -> 7h total),
        // and two 2h classes occupy 18-20 (exam locked!) and 20-22 (skippable!).
        // Available free time = 07-09 (2h) + 22-23 (1h) = 3h -> 3h deficit!
        let urgent = Task {
            id: Uuid::new_v4(),
            project_id: tcc.id,
            parent_task_id: None,
            title: "Entrega Banca TCC".into(),
            notes: "".into(),
            estimated_minutes: 360,
            actual_minutes: 0,
            remaining_minutes: 360,
            deadline_at: Some(dt("2026-03-03T02:00:00Z")),
            priority_override: Some(Priority::Critical),
            min_chunk_minutes: 60,
            max_chunk_minutes: 180,
            status: TaskStatus::Todo,
            depends_on: vec![],
            created_at: now,
        };

        let exam_course = Course {
            id: Uuid::new_v4(),
            code: "PROVA".into(),
            name: "Sistemas Distribuídos".into(),
            professor: "A".into(),
            total_semester_classes: 60,
            max_absence_percent: 0.25,
            absences_used: 0,
            safety_buffer_classes: 1,
            importance: 5,
            room: "101".into(),
        };
        let skippable_course = Course {
            id: Uuid::new_v4(),
            code: "OPT".into(),
            name: "Optativa Leve".into(),
            professor: "B".into(),
            total_semester_classes: 60,
            max_absence_percent: 0.25,
            absences_used: 2, // max 15, buffer 1 -> 12 safe skips left
            safety_buffer_classes: 1,
            importance: 2,
            room: "102".into(),
        };
        let maxed_course = Course {
            id: Uuid::new_v4(),
            code: "LIM".into(),
            name: "No Limite de Faltas".into(),
            professor: "C".into(),
            total_semester_classes: 60,
            max_absence_percent: 0.25,
            absences_used: 14, // max 15, buffer 1 -> 0 safe skips!
            safety_buffer_classes: 1,
            importance: 1,
            room: "103".into(),
        };

        // Pre-materialized blocks for Monday evening
        let exam_block = TimeBlock {
            id: Uuid::new_v4(),
            kind: BlockKind::Class,
            ref_id: None,
            course_id: Some(exam_course.id),
            title: "Prova SD".into(),
            start_at: dt("2026-03-02T21:00:00Z"), // 18:00 BRT
            end_at: dt("2026-03-02T23:00:00Z"),   // 20:00 BRT
            is_locked: true,                      // Exam! Cannot skip!
            is_skipped: false,
            absence_weight: 2,
            status: BlockStatus::Planned,
        };
        let skip_block = TimeBlock {
            id: Uuid::new_v4(),
            kind: BlockKind::Class,
            ref_id: None,
            course_id: Some(skippable_course.id),
            title: "Optativa Leve".into(),
            start_at: dt("2026-03-02T23:00:00Z"), // 20:00 BRT
            end_at: dt("2026-03-03T01:00:00Z"),   // 22:00 BRT
            is_locked: false,
            is_skipped: false,
            absence_weight: 2,
            status: BlockStatus::Planned,
        };
        let maxed_block = TimeBlock {
            id: Uuid::new_v4(),
            kind: BlockKind::Class,
            ref_id: None,
            course_id: Some(maxed_course.id),
            title: "No Limite".into(),
            start_at: dt("2026-03-03T01:00:00Z"), // 22:00 BRT
            end_at: dt("2026-03-03T02:00:00Z"),   // 23:00 BRT
            is_locked: false,
            is_skipped: false,
            absence_weight: 1,
            status: BlockStatus::Planned,
        };

        let out = schedule_horizon(SchedulerInput {
            now,
            tz_offset_minutes: -180,
            horizon_days: 1,
            projects: vec![tcc],
            tasks: vec![urgent],
            habits: vec![],
            courses: vec![exam_course, skippable_course.clone(), maxed_course],
            course_sessions: vec![],
            fixed_routines: base_work_and_sleep(),
            existing_blocks: vec![exam_block, skip_block.clone(), maxed_block],
        });

        // Class MUST NOT be auto-skipped
        let still_planned = out
            .blocks
            .iter()
            .find(|b| b.id == skip_block.id)
            .expect("skip block remains in schedule until approved");
        assert!(!still_planned.is_skipped);

        // Exactly ONE safe candidate proposed: Optativa Leve (not the exam, not the maxed course)
        assert_eq!(out.class_skip_proposals.len(), 1);
        assert_eq!(out.class_skip_proposals[0].course_id, skippable_course.id);
        assert_eq!(out.class_skip_proposals[0].absences_used_after, 4);
    }

    #[test]
    fn updating_fixed_routine_weekdays_clears_stale_future_blocks() {
        let now = dt("2026-03-01T12:00:00Z"); // Sunday 09:00 BRT
        let lunch_id = Uuid::new_v4();

        // First schedule lunch mistakenly on Tue..Sat (1..=5)
        let wrong_lunch = FixedRoutine {
            id: lunch_id,
            name: "Almoço".into(),
            kind: FixedRoutineKind::Meal,
            weekdays: vec![1, 2, 3, 4, 5],
            start_minute: 12 * 60,
            end_minute: 13 * 60,
            active: true,
        };
        let first = schedule_horizon(SchedulerInput {
            now,
            tz_offset_minutes: -180,
            horizon_days: 7,
            projects: vec![],
            tasks: vec![],
            habits: vec![],
            courses: vec![],
            course_sessions: vec![],
            fixed_routines: vec![wrong_lunch],
            existing_blocks: vec![],
        });

        let offset = FixedOffset::east_opt(-180 * 60).unwrap();
        assert!(
            first
                .blocks
                .iter()
                .any(|b| b.title == "Almoço"
                    && b.start_at.with_timezone(&offset).weekday() == chrono::Weekday::Sat),
            "setup: Saturday should initially have the misplaced lunch"
        );

        // Now fix lunch to Mon..Fri (0..=4) and reschedule using previous blocks
        let fixed_lunch = FixedRoutine {
            id: lunch_id,
            name: "Almoço".into(),
            kind: FixedRoutineKind::Meal,
            weekdays: vec![0, 1, 2, 3, 4],
            start_minute: 12 * 60,
            end_minute: 13 * 60,
            active: true,
        };
        let second = schedule_horizon(SchedulerInput {
            now,
            tz_offset_minutes: -180,
            horizon_days: 7,
            projects: vec![],
            tasks: vec![],
            habits: vec![],
            courses: vec![],
            course_sessions: vec![],
            fixed_routines: vec![fixed_lunch],
            existing_blocks: first.blocks,
        });

        assert!(
            !second
                .blocks
                .iter()
                .any(|b| b.title == "Almoço"
                    && b.start_at.with_timezone(&offset).weekday() == chrono::Weekday::Sat),
            "Saturday ghost lunch must be removed after fixing weekdays"
        );
        assert!(
            second
                .blocks
                .iter()
                .any(|b| b.title == "Almoço"
                    && b.start_at.with_timezone(&offset).weekday() == chrono::Weekday::Mon),
            "Monday lunch must now be present"
        );
    }

    #[test]
    fn fixed_locked_event_is_never_moved_and_blocks_flexible_tasks() {
        // Now: Monday 09:00 BRT -> 12:00 UTC
        let now = dt("2026-03-02T12:00:00Z");
        // Fixed meeting tomorrow (Tuesday) 14:00–15:00 BRT -> 17:00–18:00 UTC
        let meeting_start = dt("2026-03-03T17:00:00Z");
        let meeting_end = dt("2026-03-03T18:00:00Z");
        let meeting_id = Uuid::new_v4();

        let meeting = TimeBlock {
            id: meeting_id,
            kind: BlockKind::Personal,
            ref_id: None,
            course_id: None,
            title: "Reunião com orientador".into(),
            start_at: meeting_start,
            end_at: meeting_end,
            is_locked: true,
            is_skipped: false,
            absence_weight: 0,
            status: BlockStatus::Planned,
        };

        let proj = Project {
            id: Uuid::new_v4(),
            name: "TCC".into(),
            description: "".into(),
            priority: Priority::Critical,
            color_token: "primary".into(),
            deadline_at: Some(dt("2026-03-05T23:59:00Z")),
            status: ProjectStatus::Active,
            created_at: now,
        };
        let task = Task {
            id: Uuid::new_v4(),
            project_id: proj.id,
            parent_task_id: None,
            title: "Escrever capítulo 2".into(),
            notes: "".into(),
            estimated_minutes: 360,
            actual_minutes: 0,
            remaining_minutes: 360,
            deadline_at: Some(dt("2026-03-05T23:59:00Z")),
            priority_override: None,
            min_chunk_minutes: 60,
            max_chunk_minutes: 120,
            status: TaskStatus::Todo,
            depends_on: vec![],
            created_at: now,
        };

        let out = schedule_horizon(SchedulerInput {
            now,
            tz_offset_minutes: -180,
            horizon_days: 5,
            projects: vec![proj],
            tasks: vec![task],
            habits: vec![],
            courses: vec![],
            course_sessions: vec![],
            fixed_routines: vec![],
            existing_blocks: vec![meeting],
        });

        let kept = out
            .blocks
            .iter()
            .find(|b| b.id == meeting_id)
            .expect("fixed locked meeting must remain in schedule");
        assert_eq!(kept.start_at, meeting_start);
        assert_eq!(kept.end_at, meeting_end);
        assert!(kept.is_locked);

        for b in out.blocks.iter().filter(|b| b.id != meeting_id) {
            assert!(
                b.end_at <= meeting_start || b.start_at >= meeting_end,
                "no flexible task may overlap fixed meeting: {:?}",
                b
            );
        }
    }

    #[test]
    fn locked_task_block_is_preserved_without_duplicating_minutes() {
        let now = dt("2026-03-02T12:00:00Z"); // Monday 09:00 BRT
        let pinned_start = dt("2026-03-03T18:00:00Z"); // Tuesday 15:00 BRT
        let pinned_end = dt("2026-03-03T19:00:00Z"); // Tuesday 16:00 BRT

        let proj = Project {
            id: Uuid::new_v4(),
            name: "TCC".into(),
            description: "".into(),
            priority: Priority::High,
            color_token: "primary".into(),
            deadline_at: Some(dt("2026-03-06T23:59:00Z")),
            status: ProjectStatus::Active,
            created_at: now,
        };
        let task = Task {
            id: Uuid::new_v4(),
            project_id: proj.id,
            parent_task_id: None,
            title: "Reunião semanal TCC".into(),
            notes: "".into(),
            estimated_minutes: 60,
            actual_minutes: 0,
            remaining_minutes: 60,
            deadline_at: Some(dt("2026-03-04T00:00:00Z")),
            priority_override: None,
            min_chunk_minutes: 60,
            max_chunk_minutes: 60,
            status: TaskStatus::Todo,
            depends_on: vec![],
            created_at: now,
        };
        let pinned_block = TimeBlock {
            id: Uuid::new_v4(),
            kind: BlockKind::Task,
            ref_id: Some(task.id),
            course_id: None,
            title: "[TCC] Reunião semanal TCC".into(),
            start_at: pinned_start,
            end_at: pinned_end,
            is_locked: true,
            is_skipped: false,
            absence_weight: 0,
            status: BlockStatus::Planned,
        };

        let out = schedule_horizon(SchedulerInput {
            now,
            tz_offset_minutes: -180,
            horizon_days: 5,
            projects: vec![proj],
            tasks: vec![task.clone()],
            habits: vec![],
            courses: vec![],
            course_sessions: vec![],
            fixed_routines: vec![],
            existing_blocks: vec![pinned_block.clone()],
        });

        let task_blocks: Vec<&TimeBlock> = out
            .blocks
            .iter()
            .filter(|b| b.ref_id == Some(task.id))
            .collect();
        assert_eq!(task_blocks.len(), 1, "pinned task must not be duplicated into an earlier slot");
        assert_eq!(task_blocks[0].start_at, pinned_start);
        assert_eq!(task_blocks[0].end_at, pinned_end);
    }
}
