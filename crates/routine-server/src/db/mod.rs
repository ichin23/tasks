mod google_calendar;
pub use google_calendar::*;
mod hydration;
mod media;
mod oauth;
pub use oauth::*;
mod push;
pub use push::PushSubscription;
mod settings;
mod workouts;
pub use workouts::WorkoutDbError;

use anyhow::{Context, Result};
use chrono::{DateTime, NaiveDate, Utc};
use routine_core::absence::compute_budget;
use routine_core::api::{ChatMessageDto, CourseWithBudget};
use routine_core::{
    BlockKind, BlockStatus, ChangeSet, Course, CourseSession, FixedRoutine, FixedRoutineKind,
    ParsedTimetable, PendingProposal, Priority, Project, ProjectStatus, ProposalKind,
    ProposalPayload, ProposalStatus, RecurringHabit, Task, TaskStatus, TimeBlock, TimeWindow,
    parse_hhmm,
};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};
use std::str::FromStr;
use uuid::Uuid;

#[derive(Clone)]
pub struct Database {
    pool: SqlitePool,
}

impl Database {
    pub async fn connect(database_url: &str) -> Result<Self> {
        let opts = SqliteConnectOptions::from_str(database_url)
            .with_context(|| format!("invalid DATABASE_URL: {database_url}"))?
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal);

        let max_conns = if database_url.contains(":memory:") { 1 } else { 8 };
        let pool = SqlitePoolOptions::new()
            .max_connections(max_conns)
            .connect_with(opts)
            .await?;

        sqlx::migrate!("./migrations").run(&pool).await?;
        Ok(Self { pool })
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    // ---------------- Projects ----------------

    pub async fn insert_project(&self, p: &Project) -> Result<()> {
        sqlx::query(
            r#"INSERT INTO projects (id, name, description, priority, color_token, deadline_at, status, created_at)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?)"#,
        )
        .bind(p.id.to_string())
        .bind(&p.name)
        .bind(&p.description)
        .bind(p.priority.as_u8() as i64)
        .bind(&p.color_token)
        .bind(p.deadline_at.map(|d| d.to_rfc3339()))
        .bind(p.status.as_str())
        .bind(p.created_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn update_project_priority(&self, id: Uuid, priority: Priority) -> Result<bool> {
        let res = sqlx::query("UPDATE projects SET priority = ? WHERE id = ?")
            .bind(priority.as_u8() as i64)
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn list_projects(&self) -> Result<Vec<Project>> {
        let rows = sqlx::query(
            "SELECT id, name, description, priority, color_token, deadline_at, status, created_at FROM projects ORDER BY priority DESC, created_at ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(Project {
                id: parse_uuid(&r.get::<String, _>("id"))?,
                name: r.get("name"),
                description: r.get("description"),
                priority: Priority::from_u8(r.get::<i64, _>("priority") as u8),
                color_token: r.get("color_token"),
                deadline_at: parse_opt_dt(r.get("deadline_at"))?,
                status: ProjectStatus::from_str(&r.get::<String, _>("status")),
                created_at: parse_dt(&r.get::<String, _>("created_at"))?,
            });
        }
        Ok(out)
    }

    pub async fn find_project_by_name(&self, name: &str) -> Result<Option<Project>> {
        let projects = self.list_projects().await?;
        let needle = name.trim().to_lowercase();
        Ok(projects
            .into_iter()
            .find(|p| p.name.to_lowercase() == needle || p.name.to_lowercase().contains(&needle)))
    }

    // ---------------- Tasks ----------------

    pub async fn insert_task(&self, t: &Task) -> Result<()> {
        let deps_json = serde_json::to_string(&t.depends_on)?;
        sqlx::query(
            r#"INSERT INTO tasks
               (id, project_id, parent_task_id, title, notes, estimated_minutes, actual_minutes,
                remaining_minutes, deadline_at, priority_override, min_chunk_minutes, max_chunk_minutes,
                status, depends_on_json, created_at)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
        )
        .bind(t.id.to_string())
        .bind(t.project_id.to_string())
        .bind(t.parent_task_id.map(|u| u.to_string()))
        .bind(&t.title)
        .bind(&t.notes)
        .bind(t.estimated_minutes as i64)
        .bind(t.actual_minutes as i64)
        .bind(t.remaining_minutes as i64)
        .bind(t.deadline_at.map(|d| d.to_rfc3339()))
        .bind(t.priority_override.map(|p| p.as_u8() as i64))
        .bind(t.min_chunk_minutes as i64)
        .bind(t.max_chunk_minutes as i64)
        .bind(t.status.as_str())
        .bind(deps_json)
        .bind(t.created_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_tasks(&self) -> Result<Vec<Task>> {
        let rows = sqlx::query(
            r#"SELECT id, project_id, parent_task_id, title, notes, estimated_minutes, actual_minutes,
                      remaining_minutes, deadline_at, priority_override, min_chunk_minutes,
                      max_chunk_minutes, status, depends_on_json, created_at
               FROM tasks ORDER BY created_at ASC"#,
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let deps: Vec<Uuid> =
                serde_json::from_str(&r.get::<String, _>("depends_on_json")).unwrap_or_default();
            out.push(Task {
                id: parse_uuid(&r.get::<String, _>("id"))?,
                project_id: parse_uuid(&r.get::<String, _>("project_id"))?,
                parent_task_id: r
                    .get::<Option<String>, _>("parent_task_id")
                    .as_deref()
                    .map(parse_uuid)
                    .transpose()?,
                title: r.get("title"),
                notes: r.get("notes"),
                estimated_minutes: r.get::<i64, _>("estimated_minutes").max(0) as u32,
                actual_minutes: r.get::<i64, _>("actual_minutes").max(0) as u32,
                remaining_minutes: r.get::<i64, _>("remaining_minutes").max(0) as u32,
                deadline_at: parse_opt_dt(r.get("deadline_at"))?,
                priority_override: r
                    .get::<Option<i64>, _>("priority_override")
                    .map(|v| Priority::from_u8(v as u8)),
                min_chunk_minutes: r.get::<i64, _>("min_chunk_minutes").max(15) as u32,
                max_chunk_minutes: r.get::<i64, _>("max_chunk_minutes").max(30) as u32,
                status: TaskStatus::from_str(&r.get::<String, _>("status")),
                depends_on: deps,
                created_at: parse_dt(&r.get::<String, _>("created_at"))?,
            });
        }
        Ok(out)
    }

    pub async fn update_task_progress(
        &self,
        task_id: Uuid,
        add_actual_minutes: u32,
        new_remaining_minutes: Option<u32>,
        delay_extra_minutes: Option<u32>,
        mark_done: bool,
    ) -> Result<Option<Task>> {
        let tasks = self.list_tasks().await?;
        let Some(mut task) = tasks.into_iter().find(|t| t.id == task_id) else {
            return Ok(None);
        };

        task.actual_minutes = task.actual_minutes.saturating_add(add_actual_minutes);
        if mark_done {
            task.remaining_minutes = 0;
            task.status = TaskStatus::Done;
        } else {
            if let Some(rem) = new_remaining_minutes {
                task.remaining_minutes = rem;
            } else {
                task.remaining_minutes = task.remaining_minutes.saturating_sub(add_actual_minutes);
            }
            if let Some(extra) = delay_extra_minutes {
                task.remaining_minutes = task.remaining_minutes.saturating_add(extra);
                task.estimated_minutes = task.estimated_minutes.saturating_add(extra);
            }
            if task.remaining_minutes == 0 {
                task.status = TaskStatus::Done;
            } else if task.actual_minutes > 0 {
                task.status = TaskStatus::InProgress;
            }
        }

        sqlx::query(
            "UPDATE tasks SET actual_minutes = ?, remaining_minutes = ?, estimated_minutes = ?, status = ? WHERE id = ?",
        )
        .bind(task.actual_minutes as i64)
        .bind(task.remaining_minutes as i64)
        .bind(task.estimated_minutes as i64)
        .bind(task.status.as_str())
        .bind(task.id.to_string())
        .execute(&self.pool)
        .await?;

        Ok(Some(task))
    }

    pub async fn delete_task(&self, task_id: Uuid) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM time_blocks WHERE ref_id = ? AND kind = 'task' AND status = 'planned'")
            .bind(task_id.to_string())
            .execute(&mut *tx)
            .await?;
        let res = sqlx::query("DELETE FROM tasks WHERE id = ?")
            .bind(task_id.to_string())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(res.rows_affected() > 0)
    }

    // ---------------- Recurring Habits ----------------

    pub async fn upsert_habit(&self, h: &RecurringHabit) -> Result<()> {
        let allowed = serde_json::to_string(&h.allowed_windows)?;
        let preferred = serde_json::to_string(&h.preferred_windows)?;
        sqlx::query(
            r#"INSERT INTO recurring_habits
               (id, name, priority, duration_minutes, target_per_week, min_per_week, max_per_day,
                allowed_windows_json, preferred_windows_json, color_token, active, created_at)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
               ON CONFLICT(id) DO UPDATE SET
                 name = excluded.name,
                 priority = excluded.priority,
                 duration_minutes = excluded.duration_minutes,
                 target_per_week = excluded.target_per_week,
                 min_per_week = excluded.min_per_week,
                 max_per_day = excluded.max_per_day,
                 allowed_windows_json = excluded.allowed_windows_json,
                 preferred_windows_json = excluded.preferred_windows_json,
                 color_token = excluded.color_token,
                 active = excluded.active"#,
        )
        .bind(h.id.to_string())
        .bind(&h.name)
        .bind(h.priority.as_u8() as i64)
        .bind(h.duration_minutes as i64)
        .bind(h.target_per_week as i64)
        .bind(h.min_per_week as i64)
        .bind(h.max_per_day as i64)
        .bind(allowed)
        .bind(preferred)
        .bind(&h.color_token)
        .bind(if h.active { 1i64 } else { 0i64 })
        .bind(h.created_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_habits(&self) -> Result<Vec<RecurringHabit>> {
        let rows = sqlx::query(
            r#"SELECT id, name, priority, duration_minutes, target_per_week, min_per_week, max_per_day,
                      allowed_windows_json, preferred_windows_json, color_token, active, created_at
               FROM recurring_habits ORDER BY priority DESC, name ASC"#,
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let allowed: Vec<TimeWindow> =
                serde_json::from_str(&r.get::<String, _>("allowed_windows_json"))
                    .unwrap_or_default();
            let preferred: Vec<TimeWindow> =
                serde_json::from_str(&r.get::<String, _>("preferred_windows_json"))
                    .unwrap_or_default();
            out.push(RecurringHabit {
                id: parse_uuid(&r.get::<String, _>("id"))?,
                name: r.get("name"),
                priority: Priority::from_u8(r.get::<i64, _>("priority") as u8),
                duration_minutes: r.get::<i64, _>("duration_minutes").max(15) as u32,
                target_per_week: r.get::<i64, _>("target_per_week").clamp(1, 7) as u8,
                min_per_week: r.get::<i64, _>("min_per_week").clamp(0, 7) as u8,
                max_per_day: r.get::<i64, _>("max_per_day").clamp(1, 3) as u8,
                allowed_windows: allowed,
                preferred_windows: preferred,
                color_token: r.get("color_token"),
                active: r.get::<i64, _>("active") != 0,
                created_at: parse_dt(&r.get::<String, _>("created_at"))?,
            });
        }
        Ok(out)
    }

    // ---------------- Courses & Sessions ----------------

    pub async fn upsert_course(&self, c: &Course) -> Result<()> {
        sqlx::query(
            r#"INSERT INTO courses
               (id, code, name, professor, total_semester_classes, max_absence_percent,
                absences_used, safety_buffer_classes, importance, room)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
               ON CONFLICT(id) DO UPDATE SET
                 code = excluded.code,
                 name = excluded.name,
                 professor = excluded.professor,
                 total_semester_classes = excluded.total_semester_classes,
                 max_absence_percent = excluded.max_absence_percent,
                 absences_used = excluded.absences_used,
                 safety_buffer_classes = excluded.safety_buffer_classes,
                 importance = excluded.importance,
                 room = excluded.room"#,
        )
        .bind(c.id.to_string())
        .bind(&c.code)
        .bind(&c.name)
        .bind(&c.professor)
        .bind(c.total_semester_classes as i64)
        .bind(c.max_absence_percent as f64)
        .bind(c.absences_used as i64)
        .bind(c.safety_buffer_classes as i64)
        .bind(c.importance as i64)
        .bind(&c.room)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn insert_course_session(&self, s: &CourseSession) -> Result<()> {
        sqlx::query(
            r#"INSERT INTO course_sessions
               (id, course_id, weekday, start_minute, end_minute, absence_weight, semester_start, semester_end)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?)"#,
        )
        .bind(s.id.to_string())
        .bind(s.course_id.to_string())
        .bind(s.weekday as i64)
        .bind(s.start_minute as i64)
        .bind(s.end_minute as i64)
        .bind(s.absence_weight as i64)
        .bind(s.semester_start.map(|d| d.to_string()))
        .bind(s.semester_end.map(|d| d.to_string()))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn import_timetable(&self, timetable: &ParsedTimetable) -> Result<usize> {
        let mut count = 0usize;
        for entry in &timetable.courses {
            let course_id = Uuid::new_v4();
            let course = Course {
                id: course_id,
                code: entry.code.clone(),
                name: entry.name.clone(),
                professor: entry.professor.clone(),
                total_semester_classes: entry.total_semester_classes.max(1),
                max_absence_percent: if entry.max_absence_percent <= 0.0 {
                    0.25
                } else {
                    entry.max_absence_percent
                },
                absences_used: 0,
                safety_buffer_classes: 1,
                importance: 3,
                room: entry.room.clone(),
            };
            self.upsert_course(&course).await?;
            for sess in &entry.sessions {
                let Some(start_minute) = parse_hhmm(&sess.start_hhmm) else {
                    continue;
                };
                let Some(end_minute) = parse_hhmm(&sess.end_hhmm) else {
                    continue;
                };
                if end_minute <= start_minute {
                    continue;
                }
                let cs = CourseSession {
                    id: Uuid::new_v4(),
                    course_id,
                    weekday: sess.weekday.min(6),
                    start_minute,
                    end_minute,
                    absence_weight: sess.absence_weight.max(1),
                    semester_start: None,
                    semester_end: None,
                };
                self.insert_course_session(&cs).await?;
            }
            count += 1;
        }
        Ok(count)
    }

    pub async fn list_courses(&self) -> Result<Vec<Course>> {
        let rows = sqlx::query(
            r#"SELECT id, code, name, professor, total_semester_classes, max_absence_percent,
                      absences_used, safety_buffer_classes, importance, room
               FROM courses ORDER BY name ASC"#,
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(Course {
                id: parse_uuid(&r.get::<String, _>("id"))?,
                code: r.get("code"),
                name: r.get("name"),
                professor: r.get("professor"),
                total_semester_classes: r.get::<i64, _>("total_semester_classes").max(1) as u32,
                max_absence_percent: r.get::<f64, _>("max_absence_percent") as f32,
                absences_used: r.get::<i64, _>("absences_used").max(0) as u32,
                safety_buffer_classes: r.get::<i64, _>("safety_buffer_classes").max(0) as u32,
                importance: r.get::<i64, _>("importance").clamp(1, 5) as u8,
                room: r.get("room"),
            });
        }
        Ok(out)
    }

    pub async fn list_course_sessions(&self) -> Result<Vec<CourseSession>> {
        let rows = sqlx::query(
            r#"SELECT id, course_id, weekday, start_minute, end_minute, absence_weight, semester_start, semester_end
               FROM course_sessions ORDER BY weekday ASC, start_minute ASC"#,
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(CourseSession {
                id: parse_uuid(&r.get::<String, _>("id"))?,
                course_id: parse_uuid(&r.get::<String, _>("course_id"))?,
                weekday: r.get::<i64, _>("weekday").clamp(0, 6) as u8,
                start_minute: r.get::<i64, _>("start_minute").clamp(0, 1440) as u16,
                end_minute: r.get::<i64, _>("end_minute").clamp(0, 1440) as u16,
                absence_weight: r.get::<i64, _>("absence_weight").max(1) as u32,
                semester_start: r
                    .get::<Option<String>, _>("semester_start")
                    .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok()),
                semester_end: r
                    .get::<Option<String>, _>("semester_end")
                    .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok()),
            });
        }
        Ok(out)
    }

    pub async fn list_courses_with_budgets(&self) -> Result<Vec<CourseWithBudget>> {
        let courses = self.list_courses().await?;
        let sessions = self.list_course_sessions().await?;
        Ok(courses
            .into_iter()
            .map(|c| {
                let budget = compute_budget(&c);
                let cs = sessions
                    .iter()
                    .filter(|s| s.course_id == c.id)
                    .cloned()
                    .collect();
                CourseWithBudget {
                    course: c,
                    sessions: cs,
                    budget,
                }
            })
            .collect())
    }

    pub async fn record_course_absence(&self, course_id: Uuid, weight: u32) -> Result<()> {
        sqlx::query("UPDATE courses SET absences_used = absences_used + ? WHERE id = ?")
            .bind(weight as i64)
            .bind(course_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn replace_course_sessions(
        &self,
        course_id: Uuid,
        sessions: &[CourseSession],
    ) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM course_sessions WHERE course_id = ?")
            .bind(course_id.to_string())
            .execute(&mut *tx)
            .await?;
        for s in sessions {
            sqlx::query(
                r#"INSERT INTO course_sessions
                   (id, course_id, weekday, start_minute, end_minute, absence_weight, semester_start, semester_end)
                   VALUES (?, ?, ?, ?, ?, ?, ?, ?)"#,
            )
            .bind(s.id.to_string())
            .bind(course_id.to_string())
            .bind(s.weekday as i64)
            .bind(s.start_minute as i64)
            .bind(s.end_minute as i64)
            .bind(s.absence_weight as i64)
            .bind(s.semester_start.map(|d| d.format("%Y-%m-%d").to_string()))
            .bind(s.semester_end.map(|d| d.format("%Y-%m-%d").to_string()))
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn delete_course(&self, course_id: Uuid) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM course_sessions WHERE course_id = ?")
            .bind(course_id.to_string())
            .execute(&mut *tx)
            .await?;
        let res = sqlx::query("DELETE FROM courses WHERE id = ?")
            .bind(course_id.to_string())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(res.rows_affected() > 0)
    }

    // ---------------- Fixed Routines ----------------

    pub async fn upsert_fixed_routine(&self, r: &FixedRoutine) -> Result<()> {
        let wd = serde_json::to_string(&r.weekdays)?;
        sqlx::query(
            r#"INSERT INTO fixed_routines (id, name, kind, weekdays_json, start_minute, end_minute, active)
               VALUES (?, ?, ?, ?, ?, ?, ?)
               ON CONFLICT(id) DO UPDATE SET
                 name = excluded.name,
                 kind = excluded.kind,
                 weekdays_json = excluded.weekdays_json,
                 start_minute = excluded.start_minute,
                 end_minute = excluded.end_minute,
                 active = excluded.active"#,
        )
        .bind(r.id.to_string())
        .bind(&r.name)
        .bind(r.kind.as_str())
        .bind(wd)
        .bind(r.start_minute as i64)
        .bind(r.end_minute as i64)
        .bind(if r.active { 1i64 } else { 0i64 })
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_fixed_routines(&self) -> Result<Vec<FixedRoutine>> {
        let rows = sqlx::query(
            "SELECT id, name, kind, weekdays_json, start_minute, end_minute, active FROM fixed_routines",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let weekdays: Vec<u8> =
                serde_json::from_str(&r.get::<String, _>("weekdays_json")).unwrap_or_default();
            out.push(FixedRoutine {
                id: parse_uuid(&r.get::<String, _>("id"))?,
                name: r.get("name"),
                kind: FixedRoutineKind::from_str(&r.get::<String, _>("kind")),
                weekdays,
                start_minute: r.get::<i64, _>("start_minute").clamp(0, 1440) as u16,
                end_minute: r.get::<i64, _>("end_minute").clamp(0, 1440) as u16,
                active: r.get::<i64, _>("active") != 0,
            });
        }
        Ok(out)
    }

    pub async fn delete_fixed_routine(&self, id: Uuid) -> Result<bool> {
        let res = sqlx::query("DELETE FROM fixed_routines WHERE id = ?")
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    // ---------------- Time Blocks & ChangeSets ----------------

    pub async fn list_time_blocks(&self) -> Result<Vec<TimeBlock>> {
        let rows = sqlx::query(
            r#"SELECT id, kind, ref_id, course_id, title, start_at, end_at, is_locked, is_skipped, absence_weight, status
               FROM time_blocks ORDER BY start_at ASC"#,
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(TimeBlock {
                id: parse_uuid(&r.get::<String, _>("id"))?,
                kind: BlockKind::from_str(&r.get::<String, _>("kind")),
                ref_id: r
                    .get::<Option<String>, _>("ref_id")
                    .as_deref()
                    .map(parse_uuid)
                    .transpose()?,
                course_id: r
                    .get::<Option<String>, _>("course_id")
                    .as_deref()
                    .map(parse_uuid)
                    .transpose()?,
                title: r.get("title"),
                start_at: parse_dt(&r.get::<String, _>("start_at"))?,
                end_at: parse_dt(&r.get::<String, _>("end_at"))?,
                is_locked: r.get::<i64, _>("is_locked") != 0,
                is_skipped: r.get::<i64, _>("is_skipped") != 0,
                absence_weight: r.get::<i64, _>("absence_weight").max(0) as u32,
                status: BlockStatus::from_str(&r.get::<String, _>("status")),
            });
        }
        Ok(out)
    }

    pub async fn get_time_block(&self, block_id: Uuid) -> Result<Option<TimeBlock>> {
        let row = sqlx::query(
            r#"SELECT id, kind, ref_id, course_id, title, start_at, end_at, is_locked, is_skipped, absence_weight, status
               FROM time_blocks WHERE id = ?"#,
        )
        .bind(block_id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(TimeBlock {
                id: parse_uuid(&r.get::<String, _>("id"))?,
                kind: BlockKind::from_str(&r.get::<String, _>("kind")),
                ref_id: r
                    .get::<Option<String>, _>("ref_id")
                    .as_deref()
                    .map(parse_uuid)
                    .transpose()?,
                course_id: r
                    .get::<Option<String>, _>("course_id")
                    .as_deref()
                    .map(parse_uuid)
                    .transpose()?,
                title: r.get("title"),
                start_at: parse_dt(&r.get::<String, _>("start_at"))?,
                end_at: parse_dt(&r.get::<String, _>("end_at"))?,
                is_locked: r.get::<i64, _>("is_locked") != 0,
                is_skipped: r.get::<i64, _>("is_skipped") != 0,
                absence_weight: r.get::<i64, _>("absence_weight").max(0) as u32,
                status: BlockStatus::from_str(&r.get::<String, _>("status")),
            })),
            None => Ok(None),
        }
    }

    pub async fn insert_time_block(&self, b: &TimeBlock) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        insert_block_tx(&mut tx, b).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn update_time_block(&self, b: &TimeBlock) -> Result<bool> {
        let res = sqlx::query(
            r#"UPDATE time_blocks
               SET kind = ?, ref_id = ?, course_id = ?, title = ?, start_at = ?, end_at = ?,
                   is_locked = ?, is_skipped = ?, absence_weight = ?, status = ?
               WHERE id = ?"#,
        )
        .bind(b.kind.as_str())
        .bind(b.ref_id.map(|u| u.to_string()))
        .bind(b.course_id.map(|u| u.to_string()))
        .bind(&b.title)
        .bind(b.start_at.to_rfc3339())
        .bind(b.end_at.to_rfc3339())
        .bind(if b.is_locked { 1i64 } else { 0i64 })
        .bind(if b.is_skipped { 1i64 } else { 0i64 })
        .bind(b.absence_weight as i64)
        .bind(b.status.as_str())
        .bind(b.id.to_string())
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn delete_time_block(&self, block_id: Uuid) -> Result<bool> {
        let res = sqlx::query("DELETE FROM time_blocks WHERE id = ?")
            .bind(block_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn set_block_locked(&self, block_id: Uuid, is_locked: bool) -> Result<bool> {
        let res = sqlx::query("UPDATE time_blocks SET is_locked = ? WHERE id = ?")
            .bind(if is_locked { 1i64 } else { 0i64 })
            .bind(block_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn set_block_status(&self, block_id: Uuid, status: BlockStatus) -> Result<bool> {
        let is_skipped = status == BlockStatus::Skipped;
        let res = sqlx::query("UPDATE time_blocks SET status = ?, is_skipped = ? WHERE id = ?")
            .bind(status.as_str())
            .bind(if is_skipped { 1i64 } else { 0i64 })
            .bind(block_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    /// Replaces the current schedule atomically and records a reversible ChangeSet for Undo.
    pub async fn apply_schedule_with_changeset(
        &self,
        source: &str,
        summary_pt: &str,
        new_blocks: &[TimeBlock],
    ) -> Result<ChangeSet> {
        let before_blocks = self.list_time_blocks().await?;
        let changeset = ChangeSet {
            id: Uuid::new_v4(),
            source: source.to_string(),
            summary_pt: summary_pt.to_string(),
            before_blocks: before_blocks.clone(),
            after_blocks: new_blocks.to_vec(),
            reverted: false,
            created_at: Utc::now(),
        };

        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM time_blocks").execute(&mut *tx).await?;
        for b in new_blocks {
            insert_block_tx(&mut tx, b).await?;
        }
        sqlx::query(
            r#"INSERT INTO change_sets (id, source, summary_pt, before_blocks_json, after_blocks_json, reverted, created_at)
               VALUES (?, ?, ?, ?, ?, 0, ?)"#,
        )
        .bind(changeset.id.to_string())
        .bind(&changeset.source)
        .bind(&changeset.summary_pt)
        .bind(serde_json::to_string(&changeset.before_blocks)?)
        .bind(serde_json::to_string(&changeset.after_blocks)?)
        .bind(changeset.created_at.to_rfc3339())
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(changeset)
    }

    pub async fn undo_last_changeset(&self, specific_id: Option<Uuid>) -> Result<Option<ChangeSet>> {
        let row = match specific_id {
            Some(id) => {
                sqlx::query(
                    "SELECT id, source, summary_pt, before_blocks_json, after_blocks_json, reverted, created_at FROM change_sets WHERE id = ? AND reverted = 0",
                )
                .bind(id.to_string())
                .fetch_optional(&self.pool)
                .await?
            }
            None => {
                sqlx::query(
                    "SELECT id, source, summary_pt, before_blocks_json, after_blocks_json, reverted, created_at FROM change_sets WHERE reverted = 0 ORDER BY created_at DESC LIMIT 1",
                )
                .fetch_optional(&self.pool)
                .await?
            }
        };

        let Some(r) = row else {
            return Ok(None);
        };

        let cs = ChangeSet {
            id: parse_uuid(&r.get::<String, _>("id"))?,
            source: r.get("source"),
            summary_pt: r.get("summary_pt"),
            before_blocks: serde_json::from_str(&r.get::<String, _>("before_blocks_json"))?,
            after_blocks: serde_json::from_str(&r.get::<String, _>("after_blocks_json"))?,
            reverted: true,
            created_at: parse_dt(&r.get::<String, _>("created_at"))?,
        };

        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM time_blocks").execute(&mut *tx).await?;
        for b in &cs.before_blocks {
            insert_block_tx(&mut tx, b).await?;
        }
        sqlx::query("UPDATE change_sets SET reverted = 1 WHERE id = ?")
            .bind(cs.id.to_string())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;

        Ok(Some(cs))
    }

    pub async fn list_recent_changesets(&self, limit: i64) -> Result<Vec<ChangeSet>> {
        let rows = sqlx::query(
            "SELECT id, source, summary_pt, before_blocks_json, after_blocks_json, reverted, created_at FROM change_sets ORDER BY created_at DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(ChangeSet {
                id: parse_uuid(&r.get::<String, _>("id"))?,
                source: r.get("source"),
                summary_pt: r.get("summary_pt"),
                before_blocks: serde_json::from_str(&r.get::<String, _>("before_blocks_json"))?,
                after_blocks: serde_json::from_str(&r.get::<String, _>("after_blocks_json"))?,
                reverted: r.get::<i64, _>("reverted") != 0,
                created_at: parse_dt(&r.get::<String, _>("created_at"))?,
            });
        }
        Ok(out)
    }

    // ---------------- Pending Proposals ----------------

    pub async fn insert_proposal(&self, p: &PendingProposal) -> Result<()> {
        sqlx::query(
            r#"INSERT INTO pending_proposals (id, kind, summary_pt, payload_json, status, created_at)
               VALUES (?, ?, ?, ?, ?, ?)"#,
        )
        .bind(p.id.to_string())
        .bind(p.kind.as_str())
        .bind(&p.summary_pt)
        .bind(serde_json::to_string(&p.payload)?)
        .bind(p.status.as_str())
        .bind(p.created_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_pending_proposals(&self) -> Result<Vec<PendingProposal>> {
        let rows = sqlx::query(
            "SELECT id, kind, summary_pt, payload_json, status, created_at FROM pending_proposals WHERE status = 'pending' ORDER BY created_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(PendingProposal {
                id: parse_uuid(&r.get::<String, _>("id"))?,
                kind: ProposalKind::from_str(&r.get::<String, _>("kind")),
                summary_pt: r.get("summary_pt"),
                payload: serde_json::from_str::<ProposalPayload>(&r.get::<String, _>("payload_json"))?,
                status: ProposalStatus::from_str(&r.get::<String, _>("status")),
                created_at: parse_dt(&r.get::<String, _>("created_at"))?,
            });
        }
        Ok(out)
    }

    pub async fn get_proposal(&self, id: Uuid) -> Result<Option<PendingProposal>> {
        let row = sqlx::query(
            "SELECT id, kind, summary_pt, payload_json, status, created_at FROM pending_proposals WHERE id = ?",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        let Some(r) = row else {
            return Ok(None);
        };
        Ok(Some(PendingProposal {
            id: parse_uuid(&r.get::<String, _>("id"))?,
            kind: ProposalKind::from_str(&r.get::<String, _>("kind")),
            summary_pt: r.get("summary_pt"),
            payload: serde_json::from_str(&r.get::<String, _>("payload_json"))?,
            status: ProposalStatus::from_str(&r.get::<String, _>("status")),
            created_at: parse_dt(&r.get::<String, _>("created_at"))?,
        }))
    }

    pub async fn update_proposal_status(&self, id: Uuid, status: ProposalStatus) -> Result<()> {
        sqlx::query("UPDATE pending_proposals SET status = ? WHERE id = ?")
            .bind(status.as_str())
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ---------------- Chat History & Notifications ----------------

    pub async fn append_chat_message(&self, source: &str, role: &str, content: &str) -> Result<()> {
        sqlx::query(
            "INSERT INTO chat_messages (id, source, role, content, created_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(source)
        .bind(role)
        .bind(content)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn recent_chat_history(&self, limit: i64) -> Result<Vec<(String, String)>> {
        let rows = sqlx::query(
            "SELECT role, content FROM chat_messages ORDER BY created_at DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        let mut hist: Vec<(String, String)> = rows
            .into_iter()
            .map(|r| (r.get::<String, _>("role"), r.get::<String, _>("content")))
            .collect();
        hist.reverse();
        Ok(hist)
    }

    pub async fn list_chat_messages(&self, limit: i64) -> Result<Vec<ChatMessageDto>> {
        let rows = sqlx::query(
            "SELECT id, source, role, content, created_at FROM chat_messages ORDER BY created_at DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(ChatMessageDto {
                id: parse_uuid(&r.get::<String, _>("id"))?,
                source: r.get("source"),
                role: r.get("role"),
                content: r.get("content"),
                created_at: parse_dt(&r.get::<String, _>("created_at"))?,
            });
        }
        out.reverse();
        Ok(out)
    }

    pub async fn mark_notification_sent(&self, dedupe_key: &str) -> Result<bool> {
        let res = sqlx::query(
            "INSERT OR IGNORE INTO sent_notifications (dedupe_key, sent_at) VALUES (?, ?)",
        )
        .bind(dedupe_key)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected() > 0)
    }
}

async fn insert_block_tx(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, b: &TimeBlock) -> Result<()> {
    sqlx::query(
        r#"INSERT INTO time_blocks
           (id, kind, ref_id, course_id, title, start_at, end_at, is_locked, is_skipped, absence_weight, status)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
    )
    .bind(b.id.to_string())
    .bind(b.kind.as_str())
    .bind(b.ref_id.map(|u| u.to_string()))
    .bind(b.course_id.map(|u| u.to_string()))
    .bind(&b.title)
    .bind(b.start_at.to_rfc3339())
    .bind(b.end_at.to_rfc3339())
    .bind(if b.is_locked { 1i64 } else { 0i64 })
    .bind(if b.is_skipped { 1i64 } else { 0i64 })
    .bind(b.absence_weight as i64)
    .bind(b.status.as_str())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

fn parse_uuid(s: &str) -> Result<Uuid> {
    Ok(Uuid::parse_str(s)?)
}

fn parse_dt(s: &str) -> Result<DateTime<Utc>> {
    Ok(DateTime::parse_from_rfc3339(s)?.with_timezone(&Utc))
}

fn parse_opt_dt(s: Option<String>) -> Result<Option<DateTime<Utc>>> {
    match s {
        Some(v) if !v.is_empty() => Ok(Some(parse_dt(&v)?)),
        _ => Ok(None),
    }
}
