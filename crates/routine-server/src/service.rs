use std::sync::Arc;

use anyhow::{Context, Result, bail};
use chrono::{FixedOffset, Utc};
use routine_core::api::{ScheduleOverview, SseEvent};
use routine_core::settings::{AppSettings, UpdateAppSettingsRequest};
use routine_core::{
    BlockStatus, ChangeSet, ParsedTimetable, PendingProposal, ProposalKind, ProposalPayload,
    ProposalStatus, SchedulerInput, SchedulerOutput, schedule_horizon,
};
use tokio::sync::{Notify, broadcast};
use uuid::Uuid;

use crate::config::AppConfig;
use crate::db::Database;
use crate::mcp::oauth::OAuthPasswordLimiter;

#[derive(Clone)]
pub struct RoutineService {
    pub db: Database,
    pub config: AppConfig,
    pub events_tx: broadcast::Sender<SseEvent>,
    pub oauth_limiter: OAuthPasswordLimiter,
    pub google_push_notify: Arc<Notify>,
}

impl RoutineService {
    pub fn new(db: Database, config: AppConfig) -> Self {
        let (events_tx, _) = broadcast::channel(128);
        Self {
            db,
            config,
            events_tx,
            oauth_limiter: OAuthPasswordLimiter::default(),
            google_push_notify: Arc::new(Notify::new()),
        }
    }

    pub fn emit(&self, event: SseEvent) {
        let _ = self.events_tx.send(event);
    }

    pub async fn overview(&self) -> Result<ScheduleOverview> {
        Ok(ScheduleOverview {
            generated_at: Utc::now(),
            blocks: self.db.list_time_blocks().await?,
            projects: self.db.list_projects().await?,
            tasks: self.db.list_tasks().await?,
            habits: self.db.list_habits().await?,
            courses: self.db.list_courses_with_budgets().await?,
            fixed_routines: self.db.list_fixed_routines().await?,
            pending_proposals: self.db.list_pending_proposals().await?,
            recent_changesets: self.db.list_recent_changesets(10).await?,
        })
    }

    pub async fn app_settings(&self) -> Result<AppSettings> {
        self.db.get_app_settings().await
    }

    pub async fn update_app_settings(
        &self,
        req: UpdateAppSettingsRequest,
    ) -> Result<AppSettings> {
        let updated = self.db.update_app_settings(&req).await?;
        self.emit(SseEvent::SettingsUpdated {
            settings: updated.clone(),
        });
        Ok(updated)
    }

    pub async fn maybe_auto_reschedule(
        &self,
        source: &str,
        horizon_days: u32,
    ) -> Result<Option<(ChangeSet, Option<PendingProposal>, SchedulerOutput)>> {
        if !self.db.get_app_settings().await?.auto_reschedule_enabled {
            return Ok(None);
        }
        Ok(Some(self.reschedule(source, horizon_days).await?))
    }

    pub async fn reschedule(
        &self,
        source: &str,
        horizon_days: u32,
    ) -> Result<(ChangeSet, Option<PendingProposal>, SchedulerOutput)> {
        self.reschedule_at(source, horizon_days, Utc::now()).await
    }

    pub async fn reschedule_at(
        &self,
        source: &str,
        horizon_days: u32,
        now: chrono::DateTime<Utc>,
    ) -> Result<(ChangeSet, Option<PendingProposal>, SchedulerOutput)> {
        let input = SchedulerInput {
            now,
            tz_offset_minutes: self.config.local_tz_offset_minutes,
            horizon_days,
            projects: self.db.list_projects().await?,
            tasks: self.db.list_tasks().await?,
            habits: self.db.list_habits().await?,
            courses: self.db.list_courses().await?,
            course_sessions: self.db.list_course_sessions().await?,
            fixed_routines: self.db.list_fixed_routines().await?,
            existing_blocks: self.db.list_time_blocks().await?,
        };

        let out = schedule_horizon(input);
        let cs = self
            .db
            .apply_schedule_with_changeset(source, &out.summary_pt, &out.blocks)
            .await?;

        self.emit(SseEvent::ScheduleUpdated {
            changeset_id: Some(cs.id),
            summary_pt: out.summary_pt.clone(),
        });
        if source != "google_sync" {
            self.google_push_notify.notify_one();
        }

        let mut proposal = None;
        if !out.class_skip_proposals.is_empty() {
            let offset = FixedOffset::east_opt(self.config.local_tz_offset_minutes * 60)
                .unwrap_or_else(|| FixedOffset::east_opt(-180 * 60).unwrap());

            let lines: Vec<String> = out
                .class_skip_proposals
                .iter()
                .map(|c| {
                    let ls = c.start_at.with_timezone(&offset);
                    let le = c.end_at.with_timezone(&offset);
                    format!(
                        "- {} ({} {}–{}): {}",
                        c.course_name,
                        ls.format("%d/%m"),
                        ls.format("%H:%M"),
                        le.format("%H:%M"),
                        c.reason_pt
                    )
                })
                .collect();

            let summary_pt = format!(
                "Semana apertou para tarefas prioritárias. Posso dispensar a(s) aula(s) abaixo para abrir espaço?\n{}\nResponda 'sim' para aprovar ou 'não' para manter as aulas.",
                lines.join("\n")
            );

            let prop = PendingProposal {
                id: Uuid::new_v4(),
                kind: ProposalKind::ClassSkip,
                summary_pt,
                payload: ProposalPayload::ClassSkip {
                    candidates: out.class_skip_proposals.clone(),
                    target_task_ids: out.task_deficits.iter().map(|d| d.task_id).collect(),
                },
                status: ProposalStatus::Pending,
                created_at: Utc::now(),
            };
            self.db.insert_proposal(&prop).await?;
            self.emit(SseEvent::ProposalCreated {
                proposal: prop.clone(),
            });
            proposal = Some(prop);
        }

        Ok((cs, proposal, out))
    }

    pub async fn create_pdf_import_proposal(
        &self,
        timetable: ParsedTimetable,
    ) -> Result<PendingProposal> {
        let course_lines: Vec<String> = timetable
            .courses
            .iter()
            .map(|c| {
                format!(
                    "- {} ({}) — {} sessão(ões)/semana, limite de faltas {:.0}%",
                    c.name,
                    c.code,
                    c.sessions.len(),
                    c.max_absence_percent * 100.0
                )
            })
            .collect();

        let summary_pt = format!(
            "Extraí {} disciplina(s) do PDF:\n{}\nConfirma a importação na sua grade? (Você pode editar qualquer detalhe depois.)",
            timetable.courses.len(),
            course_lines.join("\n")
        );

        let prop = PendingProposal {
            id: Uuid::new_v4(),
            kind: ProposalKind::PdfImport,
            summary_pt,
            payload: ProposalPayload::PdfImport { timetable },
            status: ProposalStatus::Pending,
            created_at: Utc::now(),
        };
        self.db.insert_proposal(&prop).await?;
        self.emit(SseEvent::ProposalCreated {
            proposal: prop.clone(),
        });
        Ok(prop)
    }

    pub async fn approve_proposal(
        &self,
        proposal_id: Uuid,
        source: &str,
        override_timetable: Option<ParsedTimetable>,
    ) -> Result<String> {
        let prop = self
            .db
            .get_proposal(proposal_id)
            .await?
            .context("proposta não encontrada")?;

        if prop.status != ProposalStatus::Pending {
            bail!("esta proposta já foi processada ({})", prop.status.as_str());
        }

        let msg = match prop.payload {
            ProposalPayload::ClassSkip { candidates, .. } => {
                for c in &candidates {
                    self.db
                        .set_block_status(c.block_id, BlockStatus::Skipped)
                        .await?;
                    self.db
                        .record_course_absence(c.course_id, c.absence_weight)
                        .await?;
                }
                self.db
                    .update_proposal_status(proposal_id, ProposalStatus::Approved)
                    .await?;
                self.emit(SseEvent::ProposalResolved {
                    proposal_id,
                    approved: true,
                });

                let summary = match self.maybe_auto_reschedule(source, 14).await? {
                    Some((_, _, out)) => out.summary_pt,
                    None => "Reorganização automática desativada — use Replanejar quando quiser atualizar a agenda.".to_string(),
                };
                format!(
                    "Dispensa aprovada para {} aula(s) e faltas registradas. {}",
                    candidates.len(),
                    summary
                )
            }
            ProposalPayload::PdfImport { timetable } => {
                let final_tt = override_timetable.unwrap_or(timetable);
                let count = self.db.import_timetable(&final_tt).await?;
                self.db
                    .update_proposal_status(proposal_id, ProposalStatus::Approved)
                    .await?;
                self.emit(SseEvent::ProposalResolved {
                    proposal_id,
                    approved: true,
                });

                let summary = match self.maybe_auto_reschedule(source, 14).await? {
                    Some((_, _, out)) => out.summary_pt,
                    None => "Reorganização automática desativada — use Replanejar quando quiser encaixar as aulas na agenda.".to_string(),
                };
                format!(
                    "Importei {} disciplina(s) do PDF para sua grade! {}",
                    count, summary
                )
            }
            ProposalPayload::MajorReschedule { description } => {
                self.db
                    .update_proposal_status(proposal_id, ProposalStatus::Approved)
                    .await?;
                self.emit(SseEvent::ProposalResolved {
                    proposal_id,
                    approved: true,
                });
                let (_, _, out) = self.reschedule(source, 14).await?;
                format!("Replanejamento aprovado ({description}). {}", out.summary_pt)
            }
        };

        Ok(msg)
    }

    pub async fn reject_proposal(&self, proposal_id: Uuid) -> Result<String> {
        let prop = self
            .db
            .get_proposal(proposal_id)
            .await?
            .context("proposta não encontrada")?;
        if prop.status != ProposalStatus::Pending {
            bail!("esta proposta já foi processada");
        }
        self.db
            .update_proposal_status(proposal_id, ProposalStatus::Rejected)
            .await?;
        self.emit(SseEvent::ProposalResolved {
            proposal_id,
            approved: false,
        });
        Ok("Proposta rejeitada. Nenhuma falta ou alteração pendente foi aplicada.".to_string())
    }

    pub async fn undo_last(&self, specific_id: Option<Uuid>) -> Result<Option<ChangeSet>> {
        let reverted = self.db.undo_last_changeset(specific_id).await?;
        if let Some(ref cs) = reverted {
            self.emit(SseEvent::ScheduleUpdated {
                changeset_id: Some(cs.id),
                summary_pt: format!("Alteração desfeita: {}", cs.summary_pt),
            });
            self.google_push_notify.notify_one();
        }
        Ok(reverted)
    }
}
