use std::collections::{HashMap, HashSet};

use anyhow::Result;
use chrono::{DateTime, Datelike, Duration, FixedOffset, Utc};
use routine_core::workouts::*;
use sqlx::Row;
use thiserror::Error;
use uuid::Uuid;

use super::{Database, parse_dt, parse_opt_dt, parse_uuid};

#[derive(Debug, Error)]
pub enum WorkoutDbError {
    #[error("Marque ao menos 1 série concluída antes de fechar o bloco.")]
    BlockRequiresAtLeastOneSet,
    #[error("Recurso de treino não encontrado: {0}")]
    NotFound(String),
    #[error("Operação inválida: {0}")]
    InvalidInput(String),
}

fn is_better_set(weight: f64, reps: u32, best_weight: f64, best_reps: u32) -> bool {
    if weight <= 0.0 || !weight.is_finite() || reps == 0 {
        return false;
    }
    weight > best_weight + 1e-6 || ((weight - best_weight).abs() <= 1e-6 && reps > best_reps)
}

impl Database {
    // ---------------- Programs & Templates ----------------

    pub async fn insert_parsed_workout_program(
        &self,
        parsed: &ParsedWorkoutProgram,
    ) -> Result<WorkoutProgramPreview> {
        let mut tx = self.pool.begin().await?;
        let program_id = Uuid::new_v4();
        let now = Utc::now();

        sqlx::query(
            r#"INSERT INTO workout_programs
               (id, name, source_filename, total_weeks, linked_habit_id, current_template_order, status, created_at)
               VALUES (?, ?, ?, ?, NULL, 0, 'draft', ?)"#,
        )
        .bind(program_id.to_string())
        .bind(&parsed.name)
        .bind(&parsed.source_filename)
        .bind(parsed.total_weeks as i64)
        .bind(now.to_rfc3339())
        .execute(&mut *tx)
        .await?;

        let mut total_blocks: u32 = 0;
        let mut total_exercises: u32 = 0;
        let mut templates = Vec::with_capacity(parsed.templates.len());

        for t in &parsed.templates {
            let template_id = Uuid::new_v4();
            sqlx::query(
                r#"INSERT INTO workout_templates
                   (id, program_id, week_number, stage_label, code, title, order_index)
                   VALUES (?, ?, ?, ?, ?, ?, ?)"#,
            )
            .bind(template_id.to_string())
            .bind(program_id.to_string())
            .bind(t.week_number as i64)
            .bind(&t.stage_label)
            .bind(&t.code)
            .bind(&t.title)
            .bind(t.order_index as i64)
            .execute(&mut *tx)
            .await?;

            for b in &t.blocks {
                total_blocks += 1;
                let block_id = Uuid::new_v4();
                sqlx::query(
                    r#"INSERT INTO workout_blocks
                       (id, template_id, block_number, method, method_label, order_index)
                       VALUES (?, ?, ?, ?, ?, ?)"#,
                )
                .bind(block_id.to_string())
                .bind(template_id.to_string())
                .bind(b.block_number as i64)
                .bind(b.method.as_str())
                .bind(&b.method_label)
                .bind(b.order_index as i64)
                .execute(&mut *tx)
                .await?;

                for ex in &b.exercises {
                    total_exercises += 1;
                    let ex_id = Uuid::new_v4();
                    sqlx::query(
                        r#"INSERT INTO workout_block_exercises
                           (id, block_id, order_index, display_name, canonical_key, target_sets,
                            target_reps_text, prescription_raw, is_weighted, video_url)
                           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
                    )
                    .bind(ex_id.to_string())
                    .bind(block_id.to_string())
                    .bind(ex.order_index as i64)
                    .bind(&ex.display_name)
                    .bind(&ex.canonical_key)
                    .bind(ex.target_sets.map(|s| s as i64))
                    .bind(&ex.target_reps_text)
                    .bind(&ex.prescription_raw)
                    .bind(if ex.is_weighted { 1i64 } else { 0i64 })
                    .bind(&ex.video_url)
                    .execute(&mut *tx)
                    .await?;
                }
            }

            templates.push(WorkoutTemplate {
                id: template_id,
                program_id,
                week_number: t.week_number,
                stage_label: t.stage_label.clone(),
                code: t.code.clone(),
                title: t.title.clone(),
                order_index: t.order_index,
                block_count: t.blocks.len() as u32,
            });
        }

        tx.commit().await?;

        let program = WorkoutProgram {
            id: program_id,
            name: parsed.name.clone(),
            source_filename: parsed.source_filename.clone(),
            total_weeks: parsed.total_weeks,
            linked_habit_id: None,
            current_template_order: 0,
            status: WorkoutProgramStatus::Draft,
            created_at: now,
        };

        Ok(WorkoutProgramPreview {
            program,
            total_templates: templates.len() as u32,
            total_blocks,
            total_exercises,
            youtube_links_count: parsed.youtube_links_count,
            warnings: parsed.warnings.clone(),
            suggested_habit_id: None,
            templates,
        })
    }

    pub async fn get_workout_program(&self, id: Uuid) -> Result<Option<WorkoutProgram>> {
        let row = sqlx::query(
            r#"SELECT id, name, source_filename, total_weeks, linked_habit_id,
                      current_template_order, status, created_at
               FROM workout_programs WHERE id = ?"#,
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;
        row.map(row_to_program).transpose()
    }

    pub async fn get_active_workout_program(&self) -> Result<Option<WorkoutProgram>> {
        let row = sqlx::query(
            r#"SELECT id, name, source_filename, total_weeks, linked_habit_id,
                      current_template_order, status, created_at
               FROM workout_programs
               WHERE status = 'active'
               ORDER BY created_at DESC LIMIT 1"#,
        )
        .fetch_optional(&self.pool)
        .await?;
        row.map(row_to_program).transpose()
    }

    pub async fn get_latest_draft_workout_program(&self) -> Result<Option<WorkoutProgramPreview>> {
        let row = sqlx::query(
            r#"SELECT id, name, source_filename, total_weeks, linked_habit_id,
                      current_template_order, status, created_at
               FROM workout_programs
               WHERE status = 'draft'
               ORDER BY created_at DESC LIMIT 1"#,
        )
        .fetch_optional(&self.pool)
        .await?;
        let Some(r) = row else {
            return Ok(None);
        };
        let program = row_to_program(r)?;
        let templates = self.list_workout_templates_for_program(program.id).await?;
        let stats = sqlx::query(
            r#"SELECT
                  COUNT(DISTINCT wb.id) AS block_cnt,
                  COUNT(wbe.id) AS ex_cnt,
                  SUM(CASE WHEN wbe.video_url IS NOT NULL AND wbe.video_url != '' THEN 1 ELSE 0 END) AS yt_cnt
               FROM workout_templates wt
               LEFT JOIN workout_blocks wb ON wb.template_id = wt.id
               LEFT JOIN workout_block_exercises wbe ON wbe.block_id = wb.id
               WHERE wt.program_id = ?"#,
        )
        .bind(program.id.to_string())
        .fetch_one(&self.pool)
        .await?;

        Ok(Some(WorkoutProgramPreview {
            program,
            total_templates: templates.len() as u32,
            total_blocks: stats.get::<i64, _>("block_cnt") as u32,
            total_exercises: stats.get::<i64, _>("ex_cnt") as u32,
            youtube_links_count: stats.get::<Option<i64>, _>("yt_cnt").unwrap_or(0) as u32,
            warnings: vec![],
            suggested_habit_id: None,
            templates,
        }))
    }

    pub async fn activate_workout_program(
        &self,
        id: Uuid,
        start_template_order: Option<u32>,
        linked_habit_id: Option<Uuid>,
    ) -> Result<WorkoutProgram> {
        let mut tx = self.pool.begin().await?;

        let exists = sqlx::query("SELECT id FROM workout_programs WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(&mut *tx)
            .await?;
        if exists.is_none() {
            return Err(WorkoutDbError::NotFound(format!("programa {id}")).into());
        }

        let tpl_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM workout_templates WHERE program_id = ?")
                .bind(id.to_string())
                .fetch_one(&mut *tx)
                .await?;
        let clamped_order = if tpl_count > 0 {
            start_template_order
                .unwrap_or(0)
                .min((tpl_count - 1) as u32)
        } else {
            0
        };

        if let Some(hid) = linked_habit_id {
            let habit_exists = sqlx::query("SELECT id FROM recurring_habits WHERE id = ?")
                .bind(hid.to_string())
                .fetch_optional(&mut *tx)
                .await?;
            if habit_exists.is_none() {
                return Err(WorkoutDbError::NotFound(format!("hábito {hid}")).into());
            }
        }

        // Archive currently active programs
        sqlx::query("UPDATE workout_programs SET status = 'archived' WHERE status = 'active' AND id != ?")
            .bind(id.to_string())
            .execute(&mut *tx)
            .await?;

        sqlx::query(
            r#"UPDATE workout_programs
               SET status = 'active',
                   current_template_order = ?,
                   linked_habit_id = COALESCE(?, linked_habit_id)
               WHERE id = ?"#,
        )
        .bind(clamped_order as i64)
        .bind(linked_habit_id.map(|u| u.to_string()))
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;

        let row = sqlx::query(
            r#"SELECT id, name, source_filename, total_weeks, linked_habit_id,
                      current_template_order, status, created_at
               FROM workout_programs WHERE id = ?"#,
        )
        .bind(id.to_string())
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;
        row_to_program(row)
    }

    pub async fn update_workout_program_settings(
        &self,
        id: Uuid,
        current_template_order: Option<u32>,
        linked_habit_id: Option<Option<Uuid>>,
    ) -> Result<Option<WorkoutProgram>> {
        let Some(existing) = self.get_workout_program(id).await? else {
            return Ok(None);
        };
        let tpl_count = self.list_workout_templates_for_program(id).await?.len() as u32;
        let new_order = match current_template_order {
            Some(o) if tpl_count > 0 => o.min(tpl_count - 1),
            Some(_) => 0,
            None => existing.current_template_order,
        };
        let new_habit = match linked_habit_id {
            Some(Some(hid)) => {
                let habit_exists = sqlx::query("SELECT id FROM recurring_habits WHERE id = ?")
                    .bind(hid.to_string())
                    .fetch_optional(&self.pool)
                    .await?;
                if habit_exists.is_none() {
                    return Err(WorkoutDbError::NotFound(format!("hábito {hid}")).into());
                }
                Some(hid)
            }
            Some(None) => None,
            None => existing.linked_habit_id,
        };

        sqlx::query(
            "UPDATE workout_programs SET current_template_order = ?, linked_habit_id = ? WHERE id = ?",
        )
        .bind(new_order as i64)
        .bind(new_habit.map(|u| u.to_string()))
        .bind(id.to_string())
        .execute(&self.pool)
        .await?;

        self.get_workout_program(id).await
    }

    pub async fn update_workout_program_cursor(
        &self,
        id: Uuid,
        next_template_order: u32,
    ) -> Result<()> {
        sqlx::query("UPDATE workout_programs SET current_template_order = ? WHERE id = ?")
            .bind(next_template_order as i64)
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn delete_workout_program(&self, id: Uuid) -> Result<bool> {
        let res = sqlx::query("DELETE FROM workout_programs WHERE id = ?")
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn list_workout_templates_for_program(
        &self,
        program_id: Uuid,
    ) -> Result<Vec<WorkoutTemplate>> {
        let rows = sqlx::query(
            r#"SELECT wt.id, wt.program_id, wt.week_number, wt.stage_label, wt.code, wt.title,
                      wt.order_index, COUNT(wb.id) AS block_count
               FROM workout_templates wt
               LEFT JOIN workout_blocks wb ON wb.template_id = wt.id
               WHERE wt.program_id = ?
               GROUP BY wt.id
               ORDER BY wt.order_index ASC"#,
        )
        .bind(program_id.to_string())
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(WorkoutTemplate {
                id: parse_uuid(&r.get::<String, _>("id"))?,
                program_id: parse_uuid(&r.get::<String, _>("program_id"))?,
                week_number: r.get::<i64, _>("week_number") as u32,
                stage_label: r.get("stage_label"),
                code: r.get("code"),
                title: r.get("title"),
                order_index: r.get::<i64, _>("order_index") as u32,
                block_count: r.get::<i64, _>("block_count") as u32,
            });
        }
        Ok(out)
    }

    pub async fn get_workout_template_detail(
        &self,
        template_id: Uuid,
    ) -> Result<Option<WorkoutTemplateDetail>> {
        let row = sqlx::query(
            r#"SELECT id, program_id, week_number, stage_label, code, title, order_index
               FROM workout_templates WHERE id = ?"#,
        )
        .bind(template_id.to_string())
        .fetch_optional(&self.pool)
        .await?;
        let Some(r) = row else {
            return Ok(None);
        };

        let block_rows = sqlx::query(
            r#"SELECT id, template_id, block_number, method, method_label, order_index
               FROM workout_blocks WHERE template_id = ?
               ORDER BY order_index ASC"#,
        )
        .bind(template_id.to_string())
        .fetch_all(&self.pool)
        .await?;

        let mut blocks = Vec::with_capacity(block_rows.len());
        let mut keys = Vec::new();
        for br in block_rows {
            let block_id = parse_uuid(&br.get::<String, _>("id"))?;
            let ex_rows = sqlx::query(
                r#"SELECT id, block_id, order_index, display_name, canonical_key, target_sets,
                          target_reps_text, prescription_raw, is_weighted, video_url
                   FROM workout_block_exercises
                   WHERE block_id = ?
                   ORDER BY order_index ASC"#,
            )
            .bind(block_id.to_string())
            .fetch_all(&self.pool)
            .await?;

            let mut exercises = Vec::with_capacity(ex_rows.len());
            for er in ex_rows {
                let ckey: String = er.get("canonical_key");
                keys.push(ckey.clone());
                exercises.push(WorkoutBlockExercise {
                    id: parse_uuid(&er.get::<String, _>("id"))?,
                    block_id,
                    order_index: er.get::<i64, _>("order_index") as u32,
                    display_name: er.get("display_name"),
                    canonical_key: ckey,
                    target_sets: er.get::<Option<i64>, _>("target_sets").map(|v| v as u32),
                    target_reps_text: er.get("target_reps_text"),
                    prescription_raw: er.get("prescription_raw"),
                    is_weighted: er.get::<i64, _>("is_weighted") != 0,
                    video_url: er.get("video_url"),
                });
            }

            blocks.push(WorkoutBlockWithExercises {
                block: WorkoutBlock {
                    id: block_id,
                    template_id,
                    block_number: br.get::<i64, _>("block_number") as u32,
                    method: WorkoutMethod::from_str(&br.get::<String, _>("method")),
                    method_label: br.get("method_label"),
                    order_index: br.get::<i64, _>("order_index") as u32,
                },
                exercises,
            });
        }

        let previous_sets = self.get_previous_sets_for_exercises(&keys, None).await?;
        let template = WorkoutTemplate {
            id: parse_uuid(&r.get::<String, _>("id"))?,
            program_id: parse_uuid(&r.get::<String, _>("program_id"))?,
            week_number: r.get::<i64, _>("week_number") as u32,
            stage_label: r.get("stage_label"),
            code: r.get("code"),
            title: r.get("title"),
            order_index: r.get::<i64, _>("order_index") as u32,
            block_count: blocks.len() as u32,
        };

        Ok(Some(WorkoutTemplateDetail {
            template,
            blocks,
            previous_sets,
        }))
    }

    // ---------------- Sessions & Logs ----------------

    pub async fn get_active_workout_session(&self) -> Result<Option<WorkoutSessionDetail>> {
        let row = sqlx::query(
            "SELECT id FROM workout_sessions WHERE status = 'in_progress' ORDER BY started_at DESC LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await?;
        let Some(r) = row else {
            return Ok(None);
        };
        let sid = parse_uuid(&r.get::<String, _>("id"))?;
        self.get_workout_session_detail(sid).await
    }

    pub async fn create_workout_session_from_template(
        &self,
        template_id: Uuid,
        started_at: DateTime<Utc>,
    ) -> Result<WorkoutSessionDetail> {
        let detail = self
            .get_workout_template_detail(template_id)
            .await?
            .ok_or_else(|| WorkoutDbError::NotFound(format!("template {template_id}")))?;

        let mut tx = self.pool.begin().await?;
        let session_id = Uuid::new_v4();
        let total_blocks = detail.blocks.len() as u32;

        sqlx::query(
            r#"INSERT INTO workout_sessions
               (id, program_id, template_id, title, week_number, workout_code, status,
                started_at, finished_at, total_blocks, completed_blocks, skipped_blocks,
                total_volume_kg, pr_count, linked_time_block_id, linked_time_block_created, notes)
               VALUES (?, ?, ?, ?, ?, ?, 'in_progress', ?, NULL, ?, 0, 0, 0.0, 0, NULL, 0, '')"#,
        )
        .bind(session_id.to_string())
        .bind(detail.template.program_id.to_string())
        .bind(detail.template.id.to_string())
        .bind(&detail.template.title)
        .bind(detail.template.week_number as i64)
        .bind(&detail.template.code)
        .bind(started_at.to_rfc3339())
        .bind(total_blocks as i64)
        .execute(&mut *tx)
        .await?;

        for b in &detail.blocks {
            let sb_id = Uuid::new_v4();
            sqlx::query(
                r#"INSERT INTO workout_session_blocks
                   (id, session_id, template_block_id, block_number, method, method_label,
                    queue_position, status, skip_reason, completed_at)
                   VALUES (?, ?, ?, ?, ?, ?, ?, 'pending', NULL, NULL)"#,
            )
            .bind(sb_id.to_string())
            .bind(session_id.to_string())
            .bind(b.block.id.to_string())
            .bind(b.block.block_number as i64)
            .bind(b.block.method.as_str())
            .bind(&b.block.method_label)
            .bind(b.block.order_index as i64)
            .execute(&mut *tx)
            .await?;

            for ex in &b.exercises {
                let se_id = Uuid::new_v4();
                sqlx::query(
                    r#"INSERT INTO workout_session_exercises
                       (id, session_block_id, order_index, display_name, canonical_key,
                        target_sets, target_reps_text, prescription_raw, is_weighted, video_url)
                       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
                )
                .bind(se_id.to_string())
                .bind(sb_id.to_string())
                .bind(ex.order_index as i64)
                .bind(&ex.display_name)
                .bind(&ex.canonical_key)
                .bind(ex.target_sets.map(|s| s as i64))
                .bind(&ex.target_reps_text)
                .bind(&ex.prescription_raw)
                .bind(if ex.is_weighted { 1i64 } else { 0i64 })
                .bind(&ex.video_url)
                .execute(&mut *tx)
                .await?;
            }
        }

        tx.commit().await?;

        self.get_workout_session_detail(session_id)
            .await?
            .ok_or_else(|| WorkoutDbError::NotFound(format!("sessão {session_id}")).into())
    }

    pub async fn get_workout_session_detail(
        &self,
        session_id: Uuid,
    ) -> Result<Option<WorkoutSessionDetail>> {
        let srow = sqlx::query(
            r#"SELECT id, program_id, template_id, title, week_number, workout_code, status,
                      started_at, finished_at, total_blocks, completed_blocks, skipped_blocks,
                      total_volume_kg, pr_count, linked_time_block_id, linked_time_block_created, notes
               FROM workout_sessions WHERE id = ?"#,
        )
        .bind(session_id.to_string())
        .fetch_optional(&self.pool)
        .await?;
        let Some(sr) = srow else {
            return Ok(None);
        };
        let session = row_to_session(sr)?;

        let block_rows = sqlx::query(
            r#"SELECT id, session_id, template_block_id, block_number, method, method_label,
                      queue_position, status, skip_reason, completed_at
               FROM workout_session_blocks
               WHERE session_id = ?
               ORDER BY queue_position ASC, block_number ASC"#,
        )
        .bind(session_id.to_string())
        .fetch_all(&self.pool)
        .await?;

        let set_rows = sqlx::query(
            r#"SELECT id, session_id, session_block_id, session_exercise_id,
                      exercise_canonical_key, exercise_display_name, set_number,
                      weight_kg, reps, note, completed, is_pr, logged_at
               FROM workout_set_logs
               WHERE session_id = ?
               ORDER BY set_number ASC"#,
        )
        .bind(session_id.to_string())
        .fetch_all(&self.pool)
        .await?;

        let mut sets_by_ex: HashMap<Uuid, Vec<WorkoutSetLog>> = HashMap::new();
        for sr in set_rows {
            let log = row_to_set_log(sr)?;
            sets_by_ex
                .entry(log.session_exercise_id)
                .or_default()
                .push(log);
        }

        let mut raw_blocks: Vec<(WorkoutSessionBlock, Vec<WorkoutSessionExercise>)> =
            Vec::with_capacity(block_rows.len());
        let mut all_keys = Vec::new();
        for br in block_rows {
            let sb_id = parse_uuid(&br.get::<String, _>("id"))?;
            let block = WorkoutSessionBlock {
                id: sb_id,
                session_id,
                template_block_id: br
                    .get::<Option<String>, _>("template_block_id")
                    .map(|s| parse_uuid(&s))
                    .transpose()?,
                block_number: br.get::<i64, _>("block_number") as u32,
                method: WorkoutMethod::from_str(&br.get::<String, _>("method")),
                method_label: br.get("method_label"),
                queue_position: br.get::<i64, _>("queue_position") as u32,
                status: WorkoutBlockStatus::from_str(&br.get::<String, _>("status")),
                skip_reason: br.get("skip_reason"),
                completed_at: parse_opt_dt(br.get("completed_at"))?,
            };

            let ex_rows = sqlx::query(
                r#"SELECT id, session_block_id, order_index, display_name, canonical_key,
                          target_sets, target_reps_text, prescription_raw, is_weighted, video_url
                   FROM workout_session_exercises
                   WHERE session_block_id = ?
                   ORDER BY order_index ASC"#,
            )
            .bind(sb_id.to_string())
            .fetch_all(&self.pool)
            .await?;

            let mut exs = Vec::with_capacity(ex_rows.len());
            for er in ex_rows {
                let key: String = er.get("canonical_key");
                all_keys.push(key.clone());
                exs.push(WorkoutSessionExercise {
                    id: parse_uuid(&er.get::<String, _>("id"))?,
                    session_block_id: sb_id,
                    order_index: er.get::<i64, _>("order_index") as u32,
                    display_name: er.get("display_name"),
                    canonical_key: key,
                    target_sets: er.get::<Option<i64>, _>("target_sets").map(|v| v as u32),
                    target_reps_text: er.get("target_reps_text"),
                    prescription_raw: er.get("prescription_raw"),
                    is_weighted: er.get::<i64, _>("is_weighted") != 0,
                    video_url: er.get("video_url"),
                });
            }
            raw_blocks.push((block, exs));
        }

        let prev_map = self
            .get_previous_sets_for_exercises(&all_keys, Some(session_id))
            .await?;

        let blocks = raw_blocks
            .into_iter()
            .map(|(block, exs)| {
                let exercises = exs
                    .into_iter()
                    .map(|exercise| {
                        let sets = sets_by_ex.remove(&exercise.id).unwrap_or_default();
                        let previous_sets = prev_map
                            .get(&exercise.canonical_key)
                            .cloned()
                            .unwrap_or_default();
                        WorkoutSessionExerciseDetail {
                            exercise,
                            sets,
                            previous_sets,
                        }
                    })
                    .collect();
                WorkoutSessionBlockDetail { block, exercises }
            })
            .collect();

        Ok(Some(WorkoutSessionDetail { session, blocks }))
    }

    pub async fn list_recent_workout_sessions(&self, limit: i64) -> Result<Vec<WorkoutSession>> {
        let rows = sqlx::query(
            r#"SELECT id, program_id, template_id, title, week_number, workout_code, status,
                      started_at, finished_at, total_blocks, completed_blocks, skipped_blocks,
                      total_volume_kg, pr_count, linked_time_block_id, linked_time_block_created, notes
               FROM workout_sessions
               WHERE status = 'completed'
               ORDER BY started_at DESC
               LIMIT ?"#,
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(row_to_session).collect()
    }

    pub async fn upsert_workout_set_log(
        &self,
        session_id: Uuid,
        req: &UpsertSetLogRequest,
        now: DateTime<Utc>,
    ) -> Result<UpsertSetLogResponse> {
        if req.set_number == 0 {
            return Err(WorkoutDbError::InvalidInput("set_number deve ser >= 1".into()).into());
        }
        if let Some(w) = req.weight_kg {
            if !w.is_finite() || w < 0.0 {
                return Err(WorkoutDbError::InvalidInput("weight_kg inválido".into()).into());
            }
        }

        let srow = sqlx::query("SELECT status FROM workout_sessions WHERE id = ?")
            .bind(session_id.to_string())
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| WorkoutDbError::NotFound(format!("sessão {session_id}")))?;
        let session_status = WorkoutSessionStatus::from_str(&srow.get::<String, _>("status"));
        if session_status == WorkoutSessionStatus::Abandoned {
            return Err(WorkoutDbError::InvalidInput(
                "Não é possível editar séries de um treino descartado.".into(),
            )
            .into());
        }

        let ex_row = sqlx::query(
            r#"SELECT se.session_block_id, se.display_name, se.canonical_key
               FROM workout_session_exercises se
               JOIN workout_session_blocks sb ON sb.id = se.session_block_id
               WHERE se.id = ? AND sb.session_id = ?"#,
        )
        .bind(req.session_exercise_id.to_string())
        .bind(session_id.to_string())
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| {
            WorkoutDbError::NotFound(format!("exercício {} na sessão {session_id}", req.session_exercise_id))
        })?;

        let block_id = parse_uuid(&ex_row.get::<String, _>("session_block_id"))?;
        let display_name: String = ex_row.get("display_name");
        let canonical_key: String = ex_row.get("canonical_key");

        // Compute provisional live PR for in_progress sessions against prior completed sessions
        let live_pr = if session_status == WorkoutSessionStatus::InProgress
            && req.completed
            && req.weight_kg.unwrap_or(0.0) > 0.0
            && req.reps.unwrap_or(0) > 0
        {
            self.check_beats_prior_completed_best(
                &canonical_key,
                session_id,
                req.weight_kg.unwrap_or(0.0),
                req.reps.unwrap_or(0),
            )
            .await?
        } else {
            false
        };

        let existing_id: Option<String> = sqlx::query_scalar(
            "SELECT id FROM workout_set_logs WHERE session_exercise_id = ? AND set_number = ?",
        )
        .bind(req.session_exercise_id.to_string())
        .bind(req.set_number as i64)
        .fetch_optional(&self.pool)
        .await?;

        let set_id = match existing_id {
            Some(id_str) => {
                sqlx::query(
                    r#"UPDATE workout_set_logs
                       SET weight_kg = ?, reps = ?, note = ?, completed = ?, is_pr = ?, logged_at = ?
                       WHERE id = ?"#,
                )
                .bind(req.weight_kg)
                .bind(req.reps.map(|r| r as i64))
                .bind(&req.note)
                .bind(if req.completed { 1i64 } else { 0i64 })
                .bind(if live_pr { 1i64 } else { 0i64 })
                .bind(now.to_rfc3339())
                .bind(&id_str)
                .execute(&self.pool)
                .await?;
                parse_uuid(&id_str)?
            }
            None => {
                let id = Uuid::new_v4();
                sqlx::query(
                    r#"INSERT INTO workout_set_logs
                       (id, session_id, session_block_id, session_exercise_id,
                        exercise_canonical_key, exercise_display_name, set_number,
                        weight_kg, reps, note, completed, is_pr, logged_at)
                       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
                )
                .bind(id.to_string())
                .bind(session_id.to_string())
                .bind(block_id.to_string())
                .bind(req.session_exercise_id.to_string())
                .bind(&canonical_key)
                .bind(&display_name)
                .bind(req.set_number as i64)
                .bind(req.weight_kg)
                .bind(req.reps.map(|r| r as i64))
                .bind(&req.note)
                .bind(if req.completed { 1i64 } else { 0i64 })
                .bind(if live_pr { 1i64 } else { 0i64 })
                .bind(now.to_rfc3339())
                .execute(&self.pool)
                .await?;
                id
            }
        };

        // If editing a completed session, recompute chronological PRs across all completed sessions
        if session_status == WorkoutSessionStatus::Completed {
            self.recompute_exercise_prs(&canonical_key).await?;
        }

        let session = self.recompute_session_aggregates(session_id).await?;
        let set_row = sqlx::query(
            r#"SELECT id, session_id, session_block_id, session_exercise_id,
                      exercise_canonical_key, exercise_display_name, set_number,
                      weight_kg, reps, note, completed, is_pr, logged_at
               FROM workout_set_logs WHERE id = ?"#,
        )
        .bind(set_id.to_string())
        .fetch_one(&self.pool)
        .await?;

        Ok(UpsertSetLogResponse {
            set_log: row_to_set_log(set_row)?,
            session,
        })
    }

    pub async fn delete_workout_set_log(
        &self,
        session_id: Uuid,
        set_id: Uuid,
    ) -> Result<Option<WorkoutSessionDetail>> {
        let row = sqlx::query(
            "SELECT exercise_canonical_key FROM workout_set_logs WHERE id = ? AND session_id = ?",
        )
        .bind(set_id.to_string())
        .bind(session_id.to_string())
        .fetch_optional(&self.pool)
        .await?;
        let Some(r) = row else {
            return Ok(None);
        };
        let canonical_key: String = r.get("exercise_canonical_key");

        sqlx::query("DELETE FROM workout_set_logs WHERE id = ? AND session_id = ?")
            .bind(set_id.to_string())
            .bind(session_id.to_string())
            .execute(&self.pool)
            .await?;

        self.recompute_exercise_prs(&canonical_key).await?;
        self.recompute_session_aggregates(session_id).await?;
        self.get_workout_session_detail(session_id).await
    }

    pub async fn apply_session_block_action(
        &self,
        session_id: Uuid,
        block_id: Uuid,
        action: WorkoutBlockAction,
        skip_reason: Option<String>,
        now: DateTime<Utc>,
    ) -> Result<WorkoutSessionDetail> {
        let srow = sqlx::query("SELECT status FROM workout_sessions WHERE id = ?")
            .bind(session_id.to_string())
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| WorkoutDbError::NotFound(format!("sessão {session_id}")))?;
        let session_status = WorkoutSessionStatus::from_str(&srow.get::<String, _>("status"));
        if session_status != WorkoutSessionStatus::InProgress {
            return Err(WorkoutDbError::InvalidInput(
                "Não é possível alterar blocos de um treino já encerrado.".into(),
            )
            .into());
        }

        let brow = sqlx::query(
            "SELECT id FROM workout_session_blocks WHERE id = ? AND session_id = ?",
        )
        .bind(block_id.to_string())
        .bind(session_id.to_string())
        .fetch_optional(&self.pool)
        .await?;
        if brow.is_none() {
            return Err(WorkoutDbError::NotFound(format!("bloco {block_id}")).into());
        }

        match action {
            WorkoutBlockAction::Complete => {
                let completed_sets: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM workout_set_logs WHERE session_block_id = ? AND completed = 1",
                )
                .bind(block_id.to_string())
                .fetch_one(&self.pool)
                .await?;
                if completed_sets < 1 {
                    return Err(WorkoutDbError::BlockRequiresAtLeastOneSet.into());
                }
                sqlx::query(
                    "UPDATE workout_session_blocks SET status = 'completed', skip_reason = NULL, completed_at = ? WHERE id = ?",
                )
                .bind(now.to_rfc3339())
                .bind(block_id.to_string())
                .execute(&self.pool)
                .await?;
            }
            WorkoutBlockAction::Defer => {
                let max_pos: i64 = sqlx::query_scalar(
                    "SELECT COALESCE(MAX(queue_position), 0) FROM workout_session_blocks WHERE session_id = ?",
                )
                .bind(session_id.to_string())
                .fetch_one(&self.pool)
                .await?;
                sqlx::query(
                    "UPDATE workout_session_blocks SET queue_position = ?, status = 'pending', skip_reason = NULL, completed_at = NULL WHERE id = ?",
                )
                .bind(max_pos + 1)
                .bind(block_id.to_string())
                .execute(&self.pool)
                .await?;
            }
            WorkoutBlockAction::Skip => {
                sqlx::query(
                    "UPDATE workout_session_blocks SET status = 'skipped', skip_reason = ?, completed_at = NULL WHERE id = ?",
                )
                .bind(skip_reason)
                .bind(block_id.to_string())
                .execute(&self.pool)
                .await?;
            }
            WorkoutBlockAction::Reopen => {
                sqlx::query(
                    "UPDATE workout_session_blocks SET status = 'pending', skip_reason = NULL, completed_at = NULL WHERE id = ?",
                )
                .bind(block_id.to_string())
                .execute(&self.pool)
                .await?;
            }
        }

        self.recompute_session_aggregates(session_id).await?;
        self.get_workout_session_detail(session_id)
            .await?
            .ok_or_else(|| WorkoutDbError::NotFound(format!("sessão {session_id}")).into())
    }

    pub async fn complete_or_abandon_workout_session(
        &self,
        session_id: Uuid,
        abandon: bool,
        notes: &str,
        finished_at: DateTime<Utc>,
        linked_time_block_id: Option<Uuid>,
        linked_time_block_created: bool,
    ) -> Result<WorkoutSession> {
        let new_status = if abandon {
            WorkoutSessionStatus::Abandoned
        } else {
            WorkoutSessionStatus::Completed
        };

        // Mark any remaining pending blocks as skipped when completing (so completed+skipped == total)
        if !abandon {
            // Auto-complete any pending block that already has >= 1 completed set; otherwise mark skipped
            let pending_blocks = sqlx::query(
                "SELECT id FROM workout_session_blocks WHERE session_id = ? AND status = 'pending'",
            )
            .bind(session_id.to_string())
            .fetch_all(&self.pool)
            .await?;
            for pb in pending_blocks {
                let bid: String = pb.get("id");
                let set_cnt: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM workout_set_logs WHERE session_block_id = ? AND completed = 1",
                )
                .bind(&bid)
                .fetch_one(&self.pool)
                .await?;
                if set_cnt >= 1 {
                    sqlx::query(
                        "UPDATE workout_session_blocks SET status = 'completed', completed_at = ? WHERE id = ?",
                    )
                    .bind(finished_at.to_rfc3339())
                    .bind(&bid)
                    .execute(&self.pool)
                    .await?;
                } else {
                    sqlx::query(
                        "UPDATE workout_session_blocks SET status = 'skipped', skip_reason = COALESCE(skip_reason, 'Encerrado antes') WHERE id = ?",
                    )
                    .bind(&bid)
                    .execute(&self.pool)
                    .await?;
                }
            }
        }

        sqlx::query(
            r#"UPDATE workout_sessions
               SET status = ?,
                   finished_at = ?,
                   notes = ?,
                   linked_time_block_id = COALESCE(?, linked_time_block_id),
                   linked_time_block_created = CASE WHEN ? IS NOT NULL THEN ? ELSE linked_time_block_created END
               WHERE id = ?"#,
        )
        .bind(new_status.as_str())
        .bind(finished_at.to_rfc3339())
        .bind(notes)
        .bind(linked_time_block_id.map(|u| u.to_string()))
        .bind(linked_time_block_id.map(|u| u.to_string()))
        .bind(if linked_time_block_created { 1i64 } else { 0i64 })
        .bind(session_id.to_string())
        .execute(&self.pool)
        .await?;

        // Recompute chronological PRs for all exercises touched in this session
        let keys: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT exercise_canonical_key FROM workout_set_logs WHERE session_id = ?",
        )
        .bind(session_id.to_string())
        .fetch_all(&self.pool)
        .await?;
        for key in keys {
            self.recompute_exercise_prs(&key).await?;
        }

        self.recompute_session_aggregates(session_id).await
    }

    pub async fn delete_workout_session(
        &self,
        session_id: Uuid,
    ) -> Result<Option<(WorkoutSession, Vec<String>)>> {
        let srow = sqlx::query(
            r#"SELECT id, program_id, template_id, title, week_number, workout_code, status,
                      started_at, finished_at, total_blocks, completed_blocks, skipped_blocks,
                      total_volume_kg, pr_count, linked_time_block_id, linked_time_block_created, notes
               FROM workout_sessions WHERE id = ?"#,
        )
        .bind(session_id.to_string())
        .fetch_optional(&self.pool)
        .await?;
        let Some(sr) = srow else {
            return Ok(None);
        };
        let session = row_to_session(sr)?;

        let affected_keys: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT exercise_canonical_key FROM workout_set_logs WHERE session_id = ?",
        )
        .bind(session_id.to_string())
        .fetch_all(&self.pool)
        .await?;

        sqlx::query("DELETE FROM workout_sessions WHERE id = ?")
            .bind(session_id.to_string())
            .execute(&self.pool)
            .await?;

        for key in &affected_keys {
            self.recompute_exercise_prs(key).await?;
        }

        Ok(Some((session, affected_keys)))
    }

    // ---------------- History, Anterior & PR Engine ----------------

    async fn check_beats_prior_completed_best(
        &self,
        canonical_key: &str,
        exclude_session_id: Uuid,
        weight_kg: f64,
        reps: u32,
    ) -> Result<bool> {
        let rows = sqlx::query(
            r#"SELECT sl.weight_kg, sl.reps
               FROM workout_set_logs sl
               JOIN workout_sessions s ON s.id = sl.session_id
               WHERE sl.exercise_canonical_key = ?
                 AND sl.completed = 1
                 AND s.status = 'completed'
                 AND s.id != ?
                 AND sl.weight_kg IS NOT NULL AND sl.weight_kg > 0
                 AND sl.reps IS NOT NULL AND sl.reps > 0"#,
        )
        .bind(canonical_key)
        .bind(exclude_session_id.to_string())
        .fetch_all(&self.pool)
        .await?;

        if rows.is_empty() {
            // Baseline first-ever session for this exercise -> never PR spam
            return Ok(false);
        }

        let mut best_w = 0.0f64;
        let mut best_r = 0u32;
        for r in rows {
            let w = r.get::<f64, _>("weight_kg");
            let reps_val = r.get::<i64, _>("reps") as u32;
            if is_better_set(w, reps_val, best_w, best_r) {
                best_w = w;
                best_r = reps_val;
            }
        }
        Ok(is_better_set(weight_kg, reps, best_w, best_r))
    }

    pub async fn get_previous_sets_for_exercises(
        &self,
        canonical_keys: &[String],
        exclude_session_id: Option<Uuid>,
    ) -> Result<HashMap<String, Vec<PreviousSetHint>>> {
        let mut out = HashMap::new();
        let unique_keys: HashSet<&str> = canonical_keys.iter().map(|s| s.as_str()).collect();
        let exclude_str = exclude_session_id.map(|u| u.to_string());

        for key in unique_keys {
            let latest_session_id: Option<String> = if let Some(ref excl) = exclude_str {
                sqlx::query_scalar(
                    r#"SELECT s.id
                       FROM workout_set_logs sl
                       JOIN workout_sessions s ON s.id = sl.session_id
                       WHERE sl.exercise_canonical_key = ?
                         AND sl.completed = 1
                         AND s.status = 'completed'
                         AND s.id != ?
                       ORDER BY s.started_at DESC
                       LIMIT 1"#,
                )
                .bind(key)
                .bind(excl)
                .fetch_optional(&self.pool)
                .await?
            } else {
                sqlx::query_scalar(
                    r#"SELECT s.id
                       FROM workout_set_logs sl
                       JOIN workout_sessions s ON s.id = sl.session_id
                       WHERE sl.exercise_canonical_key = ?
                         AND sl.completed = 1
                         AND s.status = 'completed'
                       ORDER BY s.started_at DESC
                       LIMIT 1"#,
                )
                .bind(key)
                .fetch_optional(&self.pool)
                .await?
            };

            let Some(prev_sid) = latest_session_id else {
                continue;
            };

            let set_rows = sqlx::query(
                r#"SELECT set_number, weight_kg, reps, note
                   FROM workout_set_logs
                   WHERE session_id = ?
                     AND exercise_canonical_key = ?
                     AND completed = 1
                   ORDER BY set_number ASC"#,
            )
            .bind(prev_sid)
            .bind(key)
            .fetch_all(&self.pool)
            .await?;

            let hints: Vec<PreviousSetHint> = set_rows
                .into_iter()
                .map(|r| PreviousSetHint {
                    set_number: r.get::<i64, _>("set_number") as u32,
                    weight_kg: r.get("weight_kg"),
                    reps: r.get::<Option<i64>, _>("reps").map(|v| v as u32),
                    note: r.get("note"),
                })
                .collect();

            if !hints.is_empty() {
                out.insert(key.to_string(), hints);
            }
        }
        Ok(out)
    }

    pub async fn recompute_exercise_prs(&self, canonical_key: &str) -> Result<()> {
        let rows = sqlx::query(
            r#"SELECT sl.id, sl.session_id, sl.weight_kg, sl.reps, sl.completed
               FROM workout_set_logs sl
               JOIN workout_sessions s ON s.id = sl.session_id
               WHERE sl.exercise_canonical_key = ?
                 AND s.status = 'completed'
               ORDER BY s.started_at ASC, sl.set_number ASC"#,
        )
        .bind(canonical_key)
        .fetch_all(&self.pool)
        .await?;

        let mut tx = self.pool.begin().await?;
        let mut first_session_id: Option<String> = None;
        let mut best_w = 0.0f64;
        let mut best_r = 0u32;
        let mut touched_sessions: HashSet<String> = HashSet::new();

        for r in rows {
            let log_id: String = r.get("id");
            let sid: String = r.get("session_id");
            let completed = r.get::<i64, _>("completed") != 0;
            let weight = r.get::<Option<f64>, _>("weight_kg").unwrap_or(0.0);
            let reps = r.get::<Option<i64>, _>("reps").unwrap_or(0).max(0) as u32;
            touched_sessions.insert(sid.clone());

            let mut is_pr = false;
            if completed && weight > 0.0 && reps > 0 {
                if first_session_id.is_none() {
                    first_session_id = Some(sid.clone());
                }
                if first_session_id.as_deref() == Some(sid.as_str()) {
                    // Baseline session: updates running best without flagging PR
                    if is_better_set(weight, reps, best_w, best_r) {
                        best_w = weight;
                        best_r = reps;
                    }
                } else if is_better_set(weight, reps, best_w, best_r) {
                    is_pr = true;
                    best_w = weight;
                    best_r = reps;
                }
            }

            sqlx::query("UPDATE workout_set_logs SET is_pr = ? WHERE id = ?")
                .bind(if is_pr { 1i64 } else { 0i64 })
                .bind(&log_id)
                .execute(&mut *tx)
                .await?;
        }

        // Refresh pr_count on all affected completed sessions
        for sid in touched_sessions {
            sqlx::query(
                r#"UPDATE workout_sessions
                   SET pr_count = (
                       SELECT COUNT(*) FROM workout_set_logs
                       WHERE session_id = ? AND completed = 1 AND is_pr = 1
                   )
                   WHERE id = ?"#,
            )
            .bind(&sid)
            .bind(&sid)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(())
    }

    pub async fn recompute_session_aggregates(&self, session_id: Uuid) -> Result<WorkoutSession> {
        let sid = session_id.to_string();
        let block_stats = sqlx::query(
            r#"SELECT
                  COUNT(*) AS total_b,
                  SUM(CASE WHEN status = 'completed' THEN 1 ELSE 0 END) AS comp_b,
                  SUM(CASE WHEN status = 'skipped' THEN 1 ELSE 0 END) AS skip_b
               FROM workout_session_blocks WHERE session_id = ?"#,
        )
        .bind(&sid)
        .fetch_one(&self.pool)
        .await?;

        let set_stats = sqlx::query(
            r#"SELECT
                  COALESCE(SUM(CASE WHEN completed = 1 AND weight_kg > 0 AND reps > 0 THEN weight_kg * reps ELSE 0.0 END), 0.0) AS vol,
                  SUM(CASE WHEN completed = 1 AND is_pr = 1 THEN 1 ELSE 0 END) AS prs
               FROM workout_set_logs WHERE session_id = ?"#,
        )
        .bind(&sid)
        .fetch_one(&self.pool)
        .await?;

        let total_b = block_stats.get::<i64, _>("total_b");
        let comp_b = block_stats.get::<Option<i64>, _>("comp_b").unwrap_or(0);
        let skip_b = block_stats.get::<Option<i64>, _>("skip_b").unwrap_or(0);
        let vol = set_stats.get::<f64, _>("vol");
        let prs = set_stats.get::<Option<i64>, _>("prs").unwrap_or(0);

        sqlx::query(
            r#"UPDATE workout_sessions
               SET total_blocks = ?, completed_blocks = ?, skipped_blocks = ?,
                   total_volume_kg = ?, pr_count = ?
               WHERE id = ?"#,
        )
        .bind(total_b)
        .bind(comp_b)
        .bind(skip_b)
        .bind(vol)
        .bind(prs)
        .bind(&sid)
        .execute(&self.pool)
        .await?;

        let row = sqlx::query(
            r#"SELECT id, program_id, template_id, title, week_number, workout_code, status,
                      started_at, finished_at, total_blocks, completed_blocks, skipped_blocks,
                      total_volume_kg, pr_count, linked_time_block_id, linked_time_block_created, notes
               FROM workout_sessions WHERE id = ?"#,
        )
        .bind(&sid)
        .fetch_one(&self.pool)
        .await?;

        row_to_session(row)
    }

    pub async fn list_tracked_exercise_summaries(&self) -> Result<Vec<TrackedExerciseSummary>> {
        let rows = sqlx::query(
            r#"SELECT sl.exercise_canonical_key, sl.exercise_display_name, sl.session_id,
                      sl.weight_kg, sl.reps, s.started_at
               FROM workout_set_logs sl
               JOIN workout_sessions s ON s.id = sl.session_id
               WHERE s.status = 'completed' AND sl.completed = 1
               ORDER BY s.started_at ASC, sl.set_number ASC"#,
        )
        .fetch_all(&self.pool)
        .await?;

        struct PerSession {
            started_at: DateTime<Utc>,
            max_w: Option<f64>,
            reps_at_max_w: Option<u32>,
        }
        struct ExAcc {
            display_name: String,
            sessions: Vec<(String, PerSession)>,
            best_w: Option<f64>,
            last_logged_at: DateTime<Utc>,
        }

        let mut map: HashMap<String, ExAcc> = HashMap::new();
        for r in rows {
            let key: String = r.get("exercise_canonical_key");
            let name: String = r.get("exercise_display_name");
            let sid: String = r.get("session_id");
            let w: Option<f64> = r.get("weight_kg");
            let reps: Option<u32> = r.get::<Option<i64>, _>("reps").map(|v| v as u32);
            let started_at = parse_dt(&r.get::<String, _>("started_at"))?;

            let entry = map.entry(key).or_insert_with(|| ExAcc {
                display_name: name.clone(),
                sessions: Vec::new(),
                best_w: None,
                last_logged_at: started_at,
            });
            entry.display_name = name;
            if started_at > entry.last_logged_at {
                entry.last_logged_at = started_at;
            }
            if let Some(wv) = w.filter(|v| *v > 0.0) {
                entry.best_w = Some(entry.best_w.map_or(wv, |b| b.max(wv)));
            }

            if let Some((_, ps)) = entry.sessions.iter_mut().find(|(s, _)| s == &sid) {
                if let Some(wv) = w.filter(|v| *v > 0.0) {
                    let replace = ps.max_w.map_or(true, |cur| {
                        wv > cur + 1e-6 || ((wv - cur).abs() <= 1e-6 && reps > ps.reps_at_max_w)
                    });
                    if replace {
                        ps.max_w = Some(wv);
                        ps.reps_at_max_w = reps;
                    }
                }
            } else {
                entry.sessions.push((
                    sid,
                    PerSession {
                        started_at,
                        max_w: w.filter(|v| *v > 0.0),
                        reps_at_max_w: reps,
                    },
                ));
            }
        }

        let mut out: Vec<TrackedExerciseSummary> = map
            .into_iter()
            .map(|(canonical_key, mut acc)| {
                acc.sessions.sort_by_key(|(_, ps)| ps.started_at);
                let last = acc.sessions.last().map(|(_, ps)| ps);
                let prev_weighted = acc
                    .sessions
                    .iter()
                    .rev()
                    .skip(1)
                    .find_map(|(_, ps)| ps.max_w);
                let last_w = last.and_then(|p| p.max_w);
                let delta = match (last_w, prev_weighted) {
                    (Some(lw), Some(pw)) => Some(((lw - pw) * 100.0).round() / 100.0),
                    _ => None,
                };
                TrackedExerciseSummary {
                    canonical_key,
                    display_name: acc.display_name,
                    last_weight_kg: last_w,
                    last_reps: last.and_then(|p| p.reps_at_max_w),
                    best_weight_kg: acc.best_w,
                    delta_weight_kg: delta,
                    sessions_count: acc.sessions.len() as u32,
                    last_logged_at: acc.last_logged_at,
                }
            })
            .collect();

        out.sort_by(|a, b| b.last_logged_at.cmp(&a.last_logged_at));
        Ok(out)
    }

    pub async fn get_exercise_history(
        &self,
        canonical_key: &str,
        tz_offset_minutes: i32,
    ) -> Result<Option<ExerciseHistoryResponse>> {
        let rows = sqlx::query(
            r#"SELECT sl.id, sl.session_id, sl.session_block_id, sl.session_exercise_id,
                      sl.exercise_canonical_key, sl.exercise_display_name, sl.set_number,
                      sl.weight_kg, sl.reps, sl.note, sl.completed, sl.is_pr, sl.logged_at,
                      s.started_at
               FROM workout_set_logs sl
               JOIN workout_sessions s ON s.id = sl.session_id
               WHERE sl.exercise_canonical_key = ?
                 AND s.status = 'completed'
                 AND sl.completed = 1
               ORDER BY s.started_at ASC, sl.set_number ASC"#,
        )
        .bind(canonical_key)
        .fetch_all(&self.pool)
        .await?;

        if rows.is_empty() {
            return Ok(None);
        }

        let offset = FixedOffset::east_opt(tz_offset_minutes * 60)
            .unwrap_or_else(|| FixedOffset::east_opt(-180 * 60).unwrap());

        let mut display_name = String::new();
        let mut grouped: Vec<(Uuid, DateTime<Utc>, Vec<WorkoutSetLog>)> = Vec::new();

        for r in rows {
            let started_at = parse_dt(&r.get::<String, _>("started_at"))?;
            let log = row_to_set_log(r)?;
            display_name = log.exercise_display_name.clone();
            if let Some((_, _, list)) = grouped.iter_mut().find(|(sid, _, _)| *sid == log.session_id) {
                list.push(log);
            } else {
                grouped.push((log.session_id, started_at, vec![log]));
            }
        }

        let mut best_weight: Option<f64> = None;
        let mut best_1rm: Option<f64> = None;
        let mut points = Vec::with_capacity(grouped.len());

        for (session_id, started_at, sets) in grouped {
            let mut max_w = 0.0f64;
            let mut max_1rm = 0.0f64;
            let mut vol = 0.0f64;
            for s in &sets {
                let w = s.weight_kg.unwrap_or(0.0);
                let reps = s.reps.unwrap_or(0);
                if w > 0.0 {
                    max_w = max_w.max(w);
                    if reps > 0 {
                        let est = estimate_1rm_epley(w, reps);
                        max_1rm = max_1rm.max(est);
                        vol += w * reps as f64;
                    }
                }
            }
            if max_w > 0.0 {
                best_weight = Some(best_weight.map_or(max_w, |b| b.max(max_w)));
            }
            if max_1rm > 0.0 {
                best_1rm = Some(best_1rm.map_or(max_1rm, |b| b.max(max_1rm)));
            }
            let session_date = started_at.with_timezone(&offset).format("%Y-%m-%d").to_string();
            points.push(ExerciseHistoryPoint {
                session_id,
                session_date,
                started_at,
                max_weight_kg: max_w,
                estimated_1rm_kg: (max_1rm * 10.0).round() / 10.0,
                total_volume_kg: (vol * 10.0).round() / 10.0,
                sets,
            });
        }

        Ok(Some(ExerciseHistoryResponse {
            canonical_key: canonical_key.to_string(),
            display_name,
            best_weight_kg: best_weight,
            best_estimated_1rm_kg: best_1rm.map(|v| (v * 10.0).round() / 10.0),
            points,
        }))
    }

    pub async fn compute_workout_consistency(
        &self,
        now: DateTime<Utc>,
        tz_offset_minutes: i32,
        weekly_target: u32,
    ) -> Result<WorkoutConsistency> {
        let rows = sqlx::query(
            r#"SELECT id, program_id, template_id, title, week_number, workout_code, status,
                      started_at, finished_at, total_blocks, completed_blocks, skipped_blocks,
                      total_volume_kg, pr_count, linked_time_block_id, linked_time_block_created, notes
               FROM workout_sessions
               WHERE status = 'completed'
               ORDER BY started_at DESC"#,
        )
        .fetch_all(&self.pool)
        .await?;

        let sessions: Vec<WorkoutSession> = rows
            .into_iter()
            .map(row_to_session)
            .collect::<Result<Vec<_>>>()?;

        let offset = FixedOffset::east_opt(tz_offset_minutes * 60)
            .unwrap_or_else(|| FixedOffset::east_opt(-180 * 60).unwrap());
        let local_today = now.with_timezone(&offset).date_naive();
        let days_since_sunday = local_today.weekday().num_days_from_sunday() as i64;
        let week_start_date = local_today - Duration::days(days_since_sunday);
        let week_end_date = week_start_date + Duration::days(7);
        let cutoff_30d = now - Duration::days(30);

        let mut workouts_this_week = 0u32;
        let mut trained_today = false;
        let mut completed_30d = 0u32;
        let mut total_30d = 0u32;

        for s in &sessions {
            let ref_dt = s.finished_at.unwrap_or(s.started_at);
            let local_d = ref_dt.with_timezone(&offset).date_naive();
            if local_d >= week_start_date && local_d < week_end_date {
                workouts_this_week += 1;
            }
            if local_d == local_today {
                trained_today = true;
            }
            if ref_dt >= cutoff_30d {
                completed_30d += s.completed_blocks;
                total_30d += s.total_blocks;
            }
        }

        let mut full_completion_streak = 0u32;
        for s in &sessions {
            if s.total_blocks > 0 && s.skipped_blocks == 0 && s.completed_blocks == s.total_blocks {
                full_completion_streak += 1;
            } else {
                break;
            }
        }

        let completion_rate_30d = if total_30d > 0 {
            ((completed_30d as f64 / total_30d as f64) * 1000.0).round() / 1000.0
        } else {
            0.0
        };

        let last_session_volume_kg = sessions.first().map(|s| s.total_volume_kg).unwrap_or(0.0);

        Ok(WorkoutConsistency {
            workouts_this_week,
            weekly_target: weekly_target.max(1),
            trained_today,
            full_completion_streak,
            completion_rate_30d,
            total_completed_sessions: sessions.len() as u32,
            last_session_volume_kg,
        })
    }
}

fn row_to_program(r: sqlx::sqlite::SqliteRow) -> Result<WorkoutProgram> {
    Ok(WorkoutProgram {
        id: parse_uuid(&r.get::<String, _>("id"))?,
        name: r.get("name"),
        source_filename: r.get("source_filename"),
        total_weeks: r.get::<i64, _>("total_weeks") as u32,
        linked_habit_id: r
            .get::<Option<String>, _>("linked_habit_id")
            .map(|s| parse_uuid(&s))
            .transpose()?,
        current_template_order: r.get::<i64, _>("current_template_order") as u32,
        status: WorkoutProgramStatus::from_str(&r.get::<String, _>("status")),
        created_at: parse_dt(&r.get::<String, _>("created_at"))?,
    })
}

fn row_to_session(r: sqlx::sqlite::SqliteRow) -> Result<WorkoutSession> {
    Ok(WorkoutSession {
        id: parse_uuid(&r.get::<String, _>("id"))?,
        program_id: r
            .get::<Option<String>, _>("program_id")
            .map(|s| parse_uuid(&s))
            .transpose()?,
        template_id: r
            .get::<Option<String>, _>("template_id")
            .map(|s| parse_uuid(&s))
            .transpose()?,
        title: r.get("title"),
        week_number: r.get::<Option<i64>, _>("week_number").map(|v| v as u32),
        workout_code: r.get("workout_code"),
        status: WorkoutSessionStatus::from_str(&r.get::<String, _>("status")),
        started_at: parse_dt(&r.get::<String, _>("started_at"))?,
        finished_at: parse_opt_dt(r.get("finished_at"))?,
        total_blocks: r.get::<i64, _>("total_blocks") as u32,
        completed_blocks: r.get::<i64, _>("completed_blocks") as u32,
        skipped_blocks: r.get::<i64, _>("skipped_blocks") as u32,
        total_volume_kg: r.get("total_volume_kg"),
        pr_count: r.get::<i64, _>("pr_count") as u32,
        linked_time_block_id: r
            .get::<Option<String>, _>("linked_time_block_id")
            .map(|s| parse_uuid(&s))
            .transpose()?,
        linked_time_block_created: r.get::<i64, _>("linked_time_block_created") != 0,
        notes: r.get("notes"),
    })
}

fn row_to_set_log(r: sqlx::sqlite::SqliteRow) -> Result<WorkoutSetLog> {
    Ok(WorkoutSetLog {
        id: parse_uuid(&r.get::<String, _>("id"))?,
        session_id: parse_uuid(&r.get::<String, _>("session_id"))?,
        session_block_id: parse_uuid(&r.get::<String, _>("session_block_id"))?,
        session_exercise_id: parse_uuid(&r.get::<String, _>("session_exercise_id"))?,
        exercise_canonical_key: r.get("exercise_canonical_key"),
        exercise_display_name: r.get("exercise_display_name"),
        set_number: r.get::<i64, _>("set_number") as u32,
        weight_kg: r.get("weight_kg"),
        reps: r.get::<Option<i64>, _>("reps").map(|v| v as u32),
        note: r.get("note"),
        completed: r.get::<i64, _>("completed") != 0,
        is_pr: r.get::<i64, _>("is_pr") != 0,
        logged_at: parse_dt(&r.get::<String, _>("logged_at"))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn sample_parsed_program(name: &str) -> ParsedWorkoutProgram {
        ParsedWorkoutProgram {
            name: name.to_string(),
            source_filename: "sample.pdf".to_string(),
            total_weeks: 1,
            youtube_links_count: 2,
            warnings: vec![],
            templates: vec![ParsedWorkoutTemplate {
                week_number: 1,
                stage_label: "1ª ETAPA · BASE".to_string(),
                code: "A".to_string(),
                title: "PEITO, OMBRO E BÍCEPS".to_string(),
                order_index: 0,
                blocks: vec![
                    ParsedWorkoutBlock {
                        block_number: 1,
                        method: WorkoutMethod::RepTarget,
                        method_label: "META DE REPETIÇÕES".to_string(),
                        order_index: 0,
                        exercises: vec![ParsedWorkoutExercise {
                            order_index: 0,
                            display_name: "VOADOR".to_string(),
                            canonical_key: "voador".to_string(),
                            target_sets: Some(4),
                            target_reps_text: "10".to_string(),
                            prescription_raw: "4 X 10 VOADOR".to_string(),
                            is_weighted: true,
                            video_url: Some("https://youtu.be/voador".to_string()),
                        }],
                    },
                    ParsedWorkoutBlock {
                        block_number: 2,
                        method: WorkoutMethod::Abdominal,
                        method_label: "ABDOMINAL".to_string(),
                        order_index: 1,
                        exercises: vec![ParsedWorkoutExercise {
                            order_index: 0,
                            display_name: "SEQUÊNCIA TABATA".to_string(),
                            canonical_key: "sequencia_tabata".to_string(),
                            target_sets: Some(2),
                            target_reps_text: "Tabata".to_string(),
                            prescription_raw: "2X SEQUÊNCIA TABATA".to_string(),
                            is_weighted: false,
                            video_url: Some("https://youtu.be/tabata".to_string()),
                        }],
                    },
                ],
            }],
        }
    }

    #[tokio::test]
    async fn test_program_draft_activate_archive_preserves_history() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let p1 = db
            .insert_parsed_workout_program(&sample_parsed_program("Prog 1"))
            .await
            .unwrap();
        assert_eq!(p1.program.status, WorkoutProgramStatus::Draft);

        let active1 = db
            .activate_workout_program(p1.program.id, Some(0), None)
            .await
            .unwrap();
        assert_eq!(active1.status, WorkoutProgramStatus::Active);

        let t1 = p1.templates[0].id;
        let t0 = Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap();
        let s1 = db.create_workout_session_from_template(t1, t0).await.unwrap();
        let ex_id = s1.blocks[0].exercises[0].exercise.id;
        db.upsert_workout_set_log(
            s1.session.id,
            &UpsertSetLogRequest {
                session_exercise_id: ex_id,
                set_number: 1,
                weight_kg: Some(40.0),
                reps: Some(10),
                note: String::new(),
                completed: true,
            },
            t0,
        )
        .await
        .unwrap();
        db.complete_or_abandon_workout_session(s1.session.id, false, "", t0, None, false)
            .await
            .unwrap();

        let p2 = db
            .insert_parsed_workout_program(&sample_parsed_program("Prog 2"))
            .await
            .unwrap();
        db.activate_workout_program(p2.program.id, Some(0), None)
            .await
            .unwrap();

        // History by canonical_key is preserved across program archival
        let prev = db
            .get_previous_sets_for_exercises(&["voador".to_string()], None)
            .await
            .unwrap();
        assert_eq!(prev.get("voador").unwrap().len(), 1);
        assert_eq!(prev.get("voador").unwrap()[0].weight_kg, Some(40.0));
    }

    #[tokio::test]
    async fn test_previous_sets_and_chronological_pr_recomputation() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let p1 = db
            .insert_parsed_workout_program(&sample_parsed_program("Prog PR"))
            .await
            .unwrap();
        db.activate_workout_program(p1.program.id, Some(0), None)
            .await
            .unwrap();
        let tid = p1.templates[0].id;

        // Session 1: baseline 40kg x 10 -> is_pr = false
        let d1 = Utc.with_ymd_and_hms(2026, 12, 10, 12, 0, 0).unwrap();
        let s1 = db.create_workout_session_from_template(tid, d1).await.unwrap();
        let ex1 = s1.blocks[0].exercises[0].exercise.id;
        db.upsert_workout_set_log(
            s1.session.id,
            &UpsertSetLogRequest {
                session_exercise_id: ex1,
                set_number: 1,
                weight_kg: Some(40.0),
                reps: Some(10),
                note: String::new(),
                completed: true,
            },
            d1,
        )
        .await
        .unwrap();
        db.complete_or_abandon_workout_session(s1.session.id, false, "", d1, None, false)
            .await
            .unwrap();

        // Session 2: accidental typo 500kg x 10 -> is_pr = true
        let d2 = Utc.with_ymd_and_hms(2026, 12, 14, 12, 0, 0).unwrap();
        let s2 = db.create_workout_session_from_template(tid, d2).await.unwrap();
        let ex2 = s2.blocks[0].exercises[0].exercise.id;
        db.upsert_workout_set_log(
            s2.session.id,
            &UpsertSetLogRequest {
                session_exercise_id: ex2,
                set_number: 1,
                weight_kg: Some(500.0),
                reps: Some(10),
                note: String::new(),
                completed: true,
            },
            d2,
        )
        .await
        .unwrap();
        db.complete_or_abandon_workout_session(s2.session.id, false, "", d2, None, false)
            .await
            .unwrap();

        // Session 3: 45kg x 10 -> blocked by 500kg typo -> is_pr = false
        let d3 = Utc.with_ymd_and_hms(2026, 12, 18, 12, 0, 0).unwrap();
        let s3 = db.create_workout_session_from_template(tid, d3).await.unwrap();
        let ex3 = s3.blocks[0].exercises[0].exercise.id;
        db.upsert_workout_set_log(
            s3.session.id,
            &UpsertSetLogRequest {
                session_exercise_id: ex3,
                set_number: 1,
                weight_kg: Some(45.0),
                reps: Some(10),
                note: String::new(),
                completed: true,
            },
            d3,
        )
        .await
        .unwrap();
        db.complete_or_abandon_workout_session(s3.session.id, false, "", d3, None, false)
            .await
            .unwrap();

        // Verify Session 3 was blocked before fix
        let s3_before = db
            .get_workout_session_detail(s3.session.id)
            .await
            .unwrap()
            .unwrap();
        assert!(!s3_before.blocks[0].exercises[0].sets[0].is_pr);

        // Fix typo in Session 2 to 42.5kg x 10 and recompute
        db.upsert_workout_set_log(
            s2.session.id,
            &UpsertSetLogRequest {
                session_exercise_id: ex2,
                set_number: 1,
                weight_kg: Some(42.5),
                reps: Some(10),
                note: String::new(),
                completed: true,
            },
            d2,
        )
        .await
        .unwrap();
        db.recompute_exercise_prs("voador").await.unwrap();
        db.recompute_session_aggregates(s2.session.id).await.unwrap();
        db.recompute_session_aggregates(s3.session.id).await.unwrap();

        let s1_after = db
            .get_workout_session_detail(s1.session.id)
            .await
            .unwrap()
            .unwrap();
        let s2_after = db
            .get_workout_session_detail(s2.session.id)
            .await
            .unwrap()
            .unwrap();
        let s3_after = db
            .get_workout_session_detail(s3.session.id)
            .await
            .unwrap()
            .unwrap();

        assert!(!s1_after.blocks[0].exercises[0].sets[0].is_pr);
        assert!(s2_after.blocks[0].exercises[0].sets[0].is_pr);
        assert!(s3_after.blocks[0].exercises[0].sets[0].is_pr);

        // Also create an in_progress session and ensure get_previous_sets ignores it
        let d4 = Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap();
        let s4 = db.create_workout_session_from_template(tid, d4).await.unwrap();
        let ex4 = s4.blocks[0].exercises[0].exercise.id;
        db.upsert_workout_set_log(
            s4.session.id,
            &UpsertSetLogRequest {
                session_exercise_id: ex4,
                set_number: 1,
                weight_kg: Some(99.0),
                reps: Some(10),
                note: String::new(),
                completed: true,
            },
            d4,
        )
        .await
        .unwrap();
        let prev = db
            .get_previous_sets_for_exercises(&["voador".to_string()], Some(s4.session.id))
            .await
            .unwrap();
        assert_eq!(prev["voador"][0].weight_kg, Some(45.0));
    }

    #[tokio::test]
    async fn test_block_defer_and_complete_gate() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let p = db
            .insert_parsed_workout_program(&sample_parsed_program("Prog Gate"))
            .await
            .unwrap();
        let tid = p.templates[0].id;
        let now = Utc::now();
        let s = db.create_workout_session_from_template(tid, now).await.unwrap();
        let b1 = s.blocks[0].block.id;
        let b2 = s.blocks[1].block.id;
        let ex1 = s.blocks[0].exercises[0].exercise.id;

        // Completing block with 0 sets fails with typed error
        let err = db
            .apply_session_block_action(s.session.id, b1, WorkoutBlockAction::Complete, None, now)
            .await
            .unwrap_err();
        assert!(err.downcast_ref::<WorkoutDbError>().is_some());

        // Deferring moves b1 to the back of the queue
        let after_defer = db
            .apply_session_block_action(s.session.id, b1, WorkoutBlockAction::Defer, None, now)
            .await
            .unwrap();
        assert_eq!(after_defer.blocks[0].block.id, b2);
        assert_eq!(after_defer.blocks[1].block.id, b1);

        // Skipping b2 records reason, reopening restores pending
        let after_skip = db
            .apply_session_block_action(
                s.session.id,
                b2,
                WorkoutBlockAction::Skip,
                Some("Sem tempo".to_string()),
                now,
            )
            .await
            .unwrap();
        let b2_state = after_skip.blocks.iter().find(|b| b.block.id == b2).unwrap();
        assert_eq!(b2_state.block.status, WorkoutBlockStatus::Skipped);
        assert_eq!(b2_state.block.skip_reason.as_deref(), Some("Sem tempo"));

        let after_reopen = db
            .apply_session_block_action(s.session.id, b2, WorkoutBlockAction::Reopen, None, now)
            .await
            .unwrap();
        let b2_re = after_reopen.blocks.iter().find(|b| b.block.id == b2).unwrap();
        assert_eq!(b2_re.block.status, WorkoutBlockStatus::Pending);

        // Logging 1 completed set unlocks Complete on b1
        db.upsert_workout_set_log(
            s.session.id,
            &UpsertSetLogRequest {
                session_exercise_id: ex1,
                set_number: 1,
                weight_kg: Some(30.0),
                reps: Some(12),
                note: String::new(),
                completed: true,
            },
            now,
        )
        .await
        .unwrap();
        let after_complete = db
            .apply_session_block_action(s.session.id, b1, WorkoutBlockAction::Complete, None, now)
            .await
            .unwrap();
        let b1_done = after_complete.blocks.iter().find(|b| b.block.id == b1).unwrap();
        assert_eq!(b1_done.block.status, WorkoutBlockStatus::Completed);
    }

    #[tokio::test]
    async fn test_consistency_sunday_first_week_and_full_streak() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let p = db
            .insert_parsed_workout_program(&sample_parsed_program("Prog Cons"))
            .await
            .unwrap();
        let tid = p.templates[0].id;

        let run_session = |db: Database, when: DateTime<Utc>, skip_second: bool| async move {
            let s = db.create_workout_session_from_template(tid, when).await.unwrap();
            for (idx, b) in s.blocks.iter().enumerate() {
                if idx == 1 && skip_second {
                    db.apply_session_block_action(
                        s.session.id,
                        b.block.id,
                        WorkoutBlockAction::Skip,
                        Some("Fadiga".to_string()),
                        when,
                    )
                    .await
                    .unwrap();
                } else {
                    let ex = b.exercises[0].exercise.id;
                    db.upsert_workout_set_log(
                        s.session.id,
                        &UpsertSetLogRequest {
                            session_exercise_id: ex,
                            set_number: 1,
                            weight_kg: Some(20.0),
                            reps: Some(10),
                            note: String::new(),
                            completed: true,
                        },
                        when,
                    )
                    .await
                    .unwrap();
                    db.apply_session_block_action(
                        s.session.id,
                        b.block.id,
                        WorkoutBlockAction::Complete,
                        None,
                        when,
                    )
                    .await
                    .unwrap();
                }
            }
            db.complete_or_abandon_workout_session(s.session.id, false, "", when, None, false)
                .await
                .unwrap();
        };

        // 2026-12-26 is Saturday (previous Sunday-first week), partial -> breaks streak
        run_session(
            db.clone(),
            Utc.with_ymd_and_hms(2026, 12, 26, 15, 0, 0).unwrap(),
            true,
        )
        .await;
        // 2026-12-27 is Sunday (start of new Sunday-first week), full
        run_session(
            db.clone(),
            Utc.with_ymd_and_hms(2026, 12, 27, 15, 0, 0).unwrap(),
            false,
        )
        .await;
        // 2026-12-29 is Tuesday (same week), full
        let now = Utc.with_ymd_and_hms(2026, 12, 29, 15, 0, 0).unwrap();
        run_session(db.clone(), now, false).await;

        let c = db.compute_workout_consistency(now, -180, 3).await.unwrap();
        assert_eq!(c.workouts_this_week, 2); // Sun + Tue (Sat excluded!)
        assert!(c.trained_today);
        assert_eq!(c.full_completion_streak, 2); // Tue + Sun (stopped by Sat partial)
        assert_eq!(c.total_completed_sessions, 3);
    }
}
