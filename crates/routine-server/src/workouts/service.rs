use anyhow::Result;
use chrono::{DateTime, Datelike, Duration, FixedOffset, Utc};
use routine_core::api::SseEvent;
use routine_core::workouts::*;
use routine_core::{BlockKind, BlockStatus, RecurringHabit, TimeBlock};
use uuid::Uuid;

use crate::db::WorkoutDbError;
use crate::service::RoutineService;
use crate::workouts::pdf_parser::parse_time_hibrido_pdf;

impl RoutineService {
    async fn find_suggested_gym_habit(&self) -> Result<Option<RecurringHabit>> {
        let habits = self.db.list_habits().await?;
        Ok(habits.into_iter().find(|h| {
            if !h.active {
                return false;
            }
            let lower = h.name.to_lowercase();
            lower.contains("academia") || lower.contains("treino") || lower.contains("muscul")
        }))
    }

    async fn resolve_weekly_target(&self, active_program: Option<&WorkoutProgram>) -> Result<u32> {
        if let Some(prog) = active_program {
            if let Some(hid) = prog.linked_habit_id {
                let habits = self.db.list_habits().await?;
                if let Some(h) = habits.into_iter().find(|h| h.id == hid) {
                    return Ok(u32::from(h.target_per_week.max(1)));
                }
            }
        }
        Ok(3)
    }

    pub async fn workout_dashboard(&self) -> Result<WorkoutDashboardResponse> {
        self.workout_dashboard_at(Utc::now()).await
    }

    pub async fn workout_dashboard_at(
        &self,
        now: DateTime<Utc>,
    ) -> Result<WorkoutDashboardResponse> {
        let active_program = self.db.get_active_workout_program().await?;
        let mut draft_program = self.db.get_latest_draft_workout_program().await?;
        if let Some(ref mut draft) = draft_program {
            draft.suggested_habit_id = self.find_suggested_gym_habit().await?.map(|h| h.id);
        }

        let templates = if let Some(ref prog) = active_program {
            self.db.list_workout_templates_for_program(prog.id).await?
        } else {
            Vec::new()
        };

        let next_workout = if let Some(ref prog) = active_program {
            if let Some(tpl) = templates
                .iter()
                .find(|t| t.order_index == prog.current_template_order)
                .or_else(|| templates.first())
            {
                self.db.get_workout_template_detail(tpl.id).await?
            } else {
                None
            }
        } else {
            None
        };

        let active_session = self.db.get_active_workout_session().await?;
        let recent_sessions = self.db.list_recent_workout_sessions(20).await?;
        let weekly_target = self.resolve_weekly_target(active_program.as_ref()).await?;
        let consistency = self
            .db
            .compute_workout_consistency(now, self.config.local_tz_offset_minutes, weekly_target)
            .await?;
        let tracked_exercises = self.db.list_tracked_exercise_summaries().await?;

        Ok(WorkoutDashboardResponse {
            active_program,
            draft_program,
            next_workout,
            active_session,
            templates,
            recent_sessions,
            consistency,
            tracked_exercises,
        })
    }

    pub async fn import_workout_pdf(
        &self,
        pdf_bytes: &[u8],
        filename: &str,
    ) -> Result<WorkoutProgramPreview> {
        let owned_bytes = pdf_bytes.to_vec();
        let owned_name = filename.to_string();
        let parsed = tokio::task::spawn_blocking(move || {
            parse_time_hibrido_pdf(&owned_bytes, &owned_name)
                .map_err(|e| anyhow::Error::new(WorkoutDbError::InvalidInput(e.to_string())))
        })
        .await??;

        let mut preview = self.db.insert_parsed_workout_program(&parsed).await?;
        preview.suggested_habit_id = self.find_suggested_gym_habit().await?.map(|h| h.id);
        Ok(preview)
    }

    pub async fn activate_workout_program(
        &self,
        id: Uuid,
        req: ActivateProgramRequest,
    ) -> Result<WorkoutProgram> {
        let linked_habit_id = match req.linked_habit_id {
            Some(hid) => Some(hid),
            None => self.find_suggested_gym_habit().await?.map(|h| h.id),
        };
        let program = self
            .db
            .activate_workout_program(id, req.start_template_order, linked_habit_id)
            .await?;
        self.emit(SseEvent::ScheduleUpdated {
            changeset_id: None,
            summary_pt: format!("Ficha de treino '{}' ativada.", program.name),
        });
        Ok(program)
    }

    pub async fn update_workout_program_settings(
        &self,
        id: Uuid,
        req: UpdateProgramSettingsRequest,
    ) -> Result<Option<WorkoutProgram>> {
        let updated = self
            .db
            .update_workout_program_settings(id, req.current_template_order, req.linked_habit_id)
            .await?;
        if updated.is_some() {
            self.emit(SseEvent::ScheduleUpdated {
                changeset_id: None,
                summary_pt: "Configurações do programa de treino atualizadas.".to_string(),
            });
        }
        Ok(updated)
    }

    pub async fn delete_workout_program(&self, id: Uuid) -> Result<bool> {
        let deleted = self.db.delete_workout_program(id).await?;
        if deleted {
            self.emit(SseEvent::ScheduleUpdated {
                changeset_id: None,
                summary_pt: "Programa de treino removido.".to_string(),
            });
        }
        Ok(deleted)
    }

    pub async fn exercise_history(
        &self,
        canonical_key: &str,
    ) -> Result<Option<ExerciseHistoryResponse>> {
        self.db
            .get_exercise_history(canonical_key, self.config.local_tz_offset_minutes)
            .await
    }

    pub async fn start_or_resume_workout_session(
        &self,
        req: StartSessionRequest,
    ) -> Result<WorkoutSessionDetail> {
        if let Some(existing) = self.db.get_active_workout_session().await? {
            if !req.force_new {
                return Ok(existing);
            }
            self.db
                .complete_or_abandon_workout_session(
                    existing.session.id,
                    true,
                    "Substituído por novo treino",
                    Utc::now(),
                    None,
                    false,
                )
                .await?;
        }
        let detail = match self
            .db
            .create_workout_session_from_template(req.template_id, Utc::now())
            .await
        {
            Ok(d) => d,
            Err(err) if !req.force_new => {
                // Handle concurrent start race blocked by partial unique index on in_progress
                if let Some(existing) = self.db.get_active_workout_session().await? {
                    return Ok(existing);
                }
                return Err(err);
            }
            Err(err) => return Err(err),
        };
        self.emit(SseEvent::ScheduleUpdated {
            changeset_id: None,
            summary_pt: format!("Treino iniciado: {}", detail.session.title),
        });
        Ok(detail)
    }

    pub async fn get_workout_session(
        &self,
        session_id: Uuid,
    ) -> Result<Option<WorkoutSessionDetail>> {
        self.db.get_workout_session_detail(session_id).await
    }

    pub async fn upsert_workout_set(
        &self,
        session_id: Uuid,
        req: UpsertSetLogRequest,
    ) -> Result<UpsertSetLogResponse> {
        self.db
            .upsert_workout_set_log(session_id, &req, Utc::now())
            .await
    }

    pub async fn delete_workout_set(
        &self,
        session_id: Uuid,
        set_id: Uuid,
    ) -> Result<Option<WorkoutSessionDetail>> {
        self.db.delete_workout_set_log(session_id, set_id).await
    }

    pub async fn apply_workout_block_action(
        &self,
        session_id: Uuid,
        block_id: Uuid,
        req: BlockActionRequest,
    ) -> Result<WorkoutSessionDetail> {
        self.db
            .apply_session_block_action(
                session_id,
                block_id,
                req.action,
                req.skip_reason,
                Utc::now(),
            )
            .await
    }

    pub async fn finish_workout_session(
        &self,
        session_id: Uuid,
        req: FinishSessionRequest,
    ) -> Result<WorkoutFinishSummary> {
        self.finish_workout_session_at(session_id, req, Utc::now())
            .await
    }

    pub async fn finish_workout_session_at(
        &self,
        session_id: Uuid,
        req: FinishSessionRequest,
        finished_at: DateTime<Utc>,
    ) -> Result<WorkoutFinishSummary> {
        let existing = self
            .db
            .get_workout_session_detail(session_id)
            .await?
            .ok_or_else(|| WorkoutDbError::NotFound(format!("sessão {session_id}")))?;

        let active_program = if let Some(pid) = existing.session.program_id {
            self.db.get_workout_program(pid).await?
        } else {
            self.db.get_active_workout_program().await?
        };

        // Guard idempotency: never duplicate ad-hoc TimeBlocks or mutate an already-finished session
        if existing.session.status != WorkoutSessionStatus::InProgress {
            if existing.session.status == WorkoutSessionStatus::Completed && !req.abandon {
                let s = existing.session;
                let weekly_target = self.resolve_weekly_target(active_program.as_ref()).await?;
                let ref_time = s.finished_at.unwrap_or(finished_at);
                let consistency = self
                    .db
                    .compute_workout_consistency(
                        ref_time,
                        self.config.local_tz_offset_minutes,
                        weekly_target,
                    )
                    .await?;
                let duration_minutes = ((ref_time - s.started_at).num_seconds().max(60) / 60) as u32;
                let is_full_completion = s.total_blocks > 0
                    && s.skipped_blocks == 0
                    && s.completed_blocks == s.total_blocks;
                let linked_habit_name = match active_program.as_ref().and_then(|p| p.linked_habit_id) {
                    Some(hid) => self
                        .db
                        .list_habits()
                        .await?
                        .into_iter()
                        .find(|h| h.id == hid)
                        .map(|h| h.name),
                    None => None,
                };
                return Ok(WorkoutFinishSummary {
                    linked_habit_completed: s.linked_time_block_id.is_some(),
                    linked_habit_name,
                    session: s,
                    is_full_completion,
                    duration_minutes,
                    workouts_this_week: consistency.workouts_this_week,
                    weekly_target: consistency.weekly_target,
                    full_completion_streak: consistency.full_completion_streak,
                    next_workout_label: None,
                });
            }
            return Err(WorkoutDbError::InvalidInput(
                "Esta sessão de treino já foi encerrada.".into(),
            )
            .into());
        }

        let mut linked_habit_completed = false;
        let mut linked_habit_name: Option<String> = None;

        // 1. Finalize session FIRST so a DB failure never leaves orphan TimeBlocks
        let mut session = self
            .db
            .complete_or_abandon_workout_session(
                session_id,
                req.abandon,
                &req.notes,
                finished_at,
                None,
                false,
            )
            .await?;

        // 2. Reconcile linked habit TimeBlock on completion and attach link
        if !req.abandon {
            if let Some(ref prog) = active_program {
                if let Some(habit_id) = prog.linked_habit_id {
                    let habits = self.db.list_habits().await?;
                    if let Some(habit) = habits.into_iter().find(|h| h.id == habit_id) {
                        linked_habit_name = Some(habit.name.clone());
                        let (tb_id, created) = self
                            .reconcile_habit_block_on_finish(
                                &habit,
                                session.started_at,
                                finished_at,
                            )
                            .await?;
                        linked_habit_completed = true;
                        session = self
                            .db
                            .complete_or_abandon_workout_session(
                                session_id,
                                false,
                                &req.notes,
                                finished_at,
                                Some(tb_id),
                                created,
                            )
                            .await?;
                    }
                }
            }
        }

        // 3. Advance program cursor if completed (not abandoned)
        let mut next_workout_label: Option<String> = None;
        if !req.abandon {
            if let Some(ref prog) = active_program {
                let templates = self.db.list_workout_templates_for_program(prog.id).await?;
                if !templates.is_empty() {
                    let current_order = session
                        .template_id
                        .and_then(|tid| templates.iter().find(|t| t.id == tid))
                        .map(|t| t.order_index)
                        .unwrap_or(prog.current_template_order);
                    let next_order = (current_order + 1) % (templates.len() as u32);
                    self.db
                        .update_workout_program_cursor(prog.id, next_order)
                        .await?;
                    if let Some(next_tpl) = templates.iter().find(|t| t.order_index == next_order) {
                        next_workout_label = Some(format!(
                            "Semana {} · Treino {} — {}",
                            next_tpl.week_number, next_tpl.code, next_tpl.title
                        ));
                    }
                }
            }
        }

        let weekly_target = self.resolve_weekly_target(active_program.as_ref()).await?;
        let consistency = self
            .db
            .compute_workout_consistency(
                finished_at,
                self.config.local_tz_offset_minutes,
                weekly_target,
            )
            .await?;

        let duration_minutes = ((finished_at - session.started_at).num_seconds().max(60) / 60) as u32;
        let is_full_completion = !req.abandon
            && session.total_blocks > 0
            && session.skipped_blocks == 0
            && session.completed_blocks == session.total_blocks;

        let summary_pt = if req.abandon {
            format!("Treino descartado: {}", session.title)
        } else {
            format!(
                "Treino concluído: {} ({}/{} blocos)",
                session.title, session.completed_blocks, session.total_blocks
            )
        };
        self.emit(SseEvent::ScheduleUpdated {
            changeset_id: None,
            summary_pt,
        });

        Ok(WorkoutFinishSummary {
            session,
            is_full_completion,
            duration_minutes,
            workouts_this_week: consistency.workouts_this_week,
            weekly_target: consistency.weekly_target,
            full_completion_streak: consistency.full_completion_streak,
            linked_habit_completed,
            linked_habit_name,
            next_workout_label,
        })
    }

    async fn reconcile_habit_block_on_finish(
        &self,
        habit: &RecurringHabit,
        started_at: DateTime<Utc>,
        finished_at: DateTime<Utc>,
    ) -> Result<(Uuid, bool)> {
        let offset = FixedOffset::east_opt(self.config.local_tz_offset_minutes * 60)
            .unwrap_or_else(|| FixedOffset::east_opt(-180 * 60).unwrap());
        let local_today = finished_at.with_timezone(&offset).date_naive();
        let blocks = self.db.list_time_blocks().await?;

        // Check if today already has a planned/in_progress block for this habit
        if let Some(today_block) = blocks.iter().find(|b| {
            !b.is_skipped
                && b.kind == BlockKind::Habit
                && b.ref_id == Some(habit.id)
                && matches!(b.status, BlockStatus::Planned | BlockStatus::InProgress)
                && b.start_at.with_timezone(&offset).date_naive() == local_today
        }) {
            self.db
                .set_block_status(today_block.id, BlockStatus::Completed)
                .await?;
            return Ok((today_block.id, false));
        }

        // Spontaneous workout: insert locked completed ad-hoc block
        let end_at = if finished_at > started_at {
            finished_at
        } else {
            started_at + Duration::minutes(habit.duration_minutes.max(15) as i64)
        };
        let adhoc = TimeBlock {
            id: Uuid::new_v4(),
            kind: BlockKind::Habit,
            ref_id: Some(habit.id),
            course_id: None,
            title: habit.name.clone(),
            start_at: started_at,
            end_at,
            is_locked: true,
            is_skipped: false,
            absence_weight: 0,
            status: BlockStatus::Completed,
        };
        self.db.insert_time_block(&adhoc).await?;

        // Surgical Sunday-first week quota reconciliation (never runs reschedule()!)
        let days_since_sunday = local_today.weekday().num_days_from_sunday() as i64;
        let week_start_date = local_today - Duration::days(days_since_sunday);
        let week_end_date = week_start_date + Duration::days(7);

        let updated_blocks = self.db.list_time_blocks().await?;
        let mut completed_in_week: usize = 0;
        let mut future_unlocked_planned: Vec<TimeBlock> = Vec::new();

        for b in updated_blocks {
            if b.is_skipped || b.kind != BlockKind::Habit || b.ref_id != Some(habit.id) {
                continue;
            }
            // Bucket completed blocks by end_at so a midnight-crossing workout finished on Sunday
            // counts in Sunday's Sunday-first week (matching compute_workout_consistency).
            let ref_ts = if b.status == BlockStatus::Completed {
                b.end_at
            } else {
                b.start_at
            };
            let b_date = ref_ts.with_timezone(&offset).date_naive();
            if b_date < week_start_date || b_date >= week_end_date {
                continue;
            }
            if b.status == BlockStatus::Completed {
                completed_in_week += 1;
            } else if b.status == BlockStatus::Planned && !b.is_locked && b.start_at >= finished_at
            {
                future_unlocked_planned.push(b);
            }
        }

        // Sort descending by start_at so we delete the latest future unlocked planned blocks first
        future_unlocked_planned.sort_by(|a, b| b.start_at.cmp(&a.start_at));
        let target = habit.target_per_week as usize;
        let mut total_planned_and_done = completed_in_week + future_unlocked_planned.len();
        for excess_block in future_unlocked_planned {
            if total_planned_and_done <= target {
                break;
            }
            self.db.delete_time_block(excess_block.id).await?;
            total_planned_and_done -= 1;
        }

        Ok((adhoc.id, true))
    }

    pub async fn delete_workout_session_and_reconcile(&self, session_id: Uuid) -> Result<bool> {
        let Some((deleted_session, _keys)) = self.db.delete_workout_session(session_id).await?
        else {
            return Ok(false);
        };

        if let Some(tb_id) = deleted_session.linked_time_block_id {
            if deleted_session.linked_time_block_created {
                let _ = self.db.delete_time_block(tb_id).await?;
            } else {
                let _ = self.db.set_block_status(tb_id, BlockStatus::Planned).await?;
            }
        }

        self.emit(SseEvent::ScheduleUpdated {
            changeset_id: None,
            summary_pt: format!("Treino removido: {}", deleted_session.title),
        });
        Ok(true)
    }
}
