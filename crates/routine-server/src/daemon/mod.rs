use std::sync::Arc;
use std::time::Duration;

use chrono::{FixedOffset, Utc};
use routine_core::api::SseEvent;
use routine_core::hydration::should_send_hydration_reminder;
use routine_core::{BlockKind, BlockStatus};
use tracing::{error, info};

use crate::messaging::MessagingChannel;
use crate::messaging::unifiedpush::{self, UnifiedPushPayload};
use crate::service::RoutineService;

pub fn spawn_reminder_daemon(service: RoutineService, messenger: Arc<dyn MessagingChannel>) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(60));
        loop {
            ticker.tick().await;
            if let Err(e) = tick_once(&service, messenger.as_ref()).await {
                error!("reminder daemon tick failed: {e:?}");
            }
        }
    });
}

pub async fn tick_once(service: &RoutineService, messenger: &dyn MessagingChannel) -> anyhow::Result<()> {
    let now = Utc::now();
    let offset = FixedOffset::east_opt(service.config.local_tz_offset_minutes * 60)
        .unwrap_or_else(|| FixedOffset::east_opt(-180 * 60).unwrap());
    let local_now = now.with_timezone(&offset);
    let primary_target = service.config.primary_notification_target();
    let has_up_subs = !service
        .db
        .list_push_subscriptions()
        .await
        .unwrap_or_default()
        .is_empty();
    let can_deliver_push = !primary_target.is_empty() || has_up_subs;
    let app_settings = service.app_settings().await.unwrap_or_default();

    // 1. Upcoming block reminders (e.g. 15 min before start)
    let workout_dash = if app_settings.modules.workouts {
        service.workout_dashboard().await.ok()
    } else {
        None
    };
    let linked_habit_id = workout_dash
        .as_ref()
        .and_then(|d| d.active_program.as_ref())
        .and_then(|p| p.linked_habit_id);
    let trained_today = workout_dash
        .as_ref()
        .map(|d| d.consistency.trained_today)
        .unwrap_or(false);
    let next_workout_summary = workout_dash
        .as_ref()
        .and_then(|d| d.next_workout.as_ref())
        .map(|nw| {
            (
                nw.template.week_number,
                nw.template.code.clone(),
                nw.template.title.clone(),
            )
        });

    let lead = service.config.reminder_lead_minutes.max(1);
    let blocks = service.db.list_time_blocks().await?;
    for b in &blocks {
        if b.is_skipped || b.status != BlockStatus::Planned {
            continue;
        }
        if matches!(b.kind, BlockKind::Sleep) {
            continue;
        }
        let is_linked_gym_block = b.kind == BlockKind::Habit
            && linked_habit_id.is_some()
            && b.ref_id == linked_habit_id;
        if is_linked_gym_block && trained_today {
            continue;
        }
        let mins_until = (b.start_at - now).num_minutes();
        if mins_until >= 0 && mins_until <= lead {
            let dedupe_key = format!("reminder:{}:{}", b.id, b.start_at.timestamp());
            if service.db.mark_notification_sent(&dedupe_key).await? {
                service.emit(SseEvent::Reminder {
                    block_id: b.id,
                    title: b.title.clone(),
                    starts_in_minutes: mins_until,
                });

                if can_deliver_push {
                    let ls = b.start_at.with_timezone(&offset);
                    let le = b.end_at.with_timezone(&offset);
                    let mut text = format!(
                        "⏰ Em {} min ({}–{}): *{}*\nSe precisar adiar ou concluir depois, é só ajustar no app ou pelo agente.",
                        mins_until,
                        ls.format("%H:%M"),
                        le.format("%H:%M"),
                        b.title
                    );
                    if is_linked_gym_block {
                        if let Some((w, ref code, ref title)) = next_workout_summary {
                            text.push_str(&format!(
                                "\n🏋️ Na fila: Semana {w} · Treino {code} — {title}"
                            ));
                        }
                    }
                    let notif_title = format!("Em {mins_until} min: {}", b.title);
                    let tags: &[&str] = if is_linked_gym_block {
                        &["alarm_clock", "muscle"]
                    } else {
                        &["alarm_clock"]
                    };
                    if !primary_target.is_empty() {
                        if let Err(e) = messenger
                            .send_notification(primary_target, &notif_title, &text, Some(4), tags)
                            .await
                        {
                            error!("failed to send reminder notification: {e:?}");
                        } else {
                            info!("sent reminder for block {}", b.id);
                        }
                    }
                    if has_up_subs {
                        let up_payload = UnifiedPushPayload {
                            kind: "reminder".into(),
                            title: notif_title,
                            body: text,
                            block_id: Some(b.id),
                            priority: 4,
                        };
                        if let Err(e) = unifiedpush::dispatch_to_all(
                            &service.db,
                            &service.config,
                            &up_payload,
                        )
                        .await
                        {
                            error!("failed to dispatch UnifiedPush reminder: {e:?}");
                        }
                    }
                }
            }
        }
    }

    // 2. Daily morning briefing
    let hhmm = local_now.format("%H:%M").to_string();
    let date_key = local_now.format("%Y-%m-%d").to_string();
    if hhmm == service.config.morning_briefing_time && can_deliver_push {
        let dedupe_key = format!("morning:{date_key}");
        if service.db.mark_notification_sent(&dedupe_key).await? {
            let today_blocks: Vec<String> = blocks
                .iter()
                .filter(|b| {
                    !b.is_skipped
                        && b.kind != BlockKind::Sleep
                        && b.start_at.with_timezone(&offset).date_naive() == local_now.date_naive()
                })
                .map(|b| {
                    let s = b.start_at.with_timezone(&offset).format("%H:%M");
                    let e = b.end_at.with_timezone(&offset).format("%H:%M");
                    format!("• {s}–{e}: {}", b.title)
                })
                .collect();

            let mut body = if today_blocks.is_empty() {
                "☀️ Bom dia! Hoje sua agenda está livre. Me diga o que quer priorizar.".to_string()
            } else {
                format!(
                    "☀️ Bom dia! Seu plano para hoje ({}):\n{}\n\nQualquer imprevisto, só avisar aqui que eu reorganizo.",
                    local_now.format("%d/%m"),
                    today_blocks.join("\n")
                )
            };
            if let Some(ref dash) = workout_dash {
                if dash.active_program.is_some()
                    && dash.consistency.workouts_this_week < dash.consistency.weekly_target
                {
                    if let Some((w, ref code, ref title)) = next_workout_summary {
                        body.push_str(&format!(
                            "\n🏋️ Na fila da academia: Semana {w} · Treino {code} ({title})"
                        ));
                    }
                }
            }
            let title = format!("Bom dia — Agenda de {}", local_now.format("%d/%m"));
            if !primary_target.is_empty() {
                let _ = messenger
                    .send_notification(primary_target, &title, &body, Some(3), &["sunny", "calendar"])
                    .await;
            }
            if has_up_subs {
                let up_payload = UnifiedPushPayload {
                    kind: "morning_briefing".into(),
                    title,
                    body,
                    block_id: None,
                    priority: 3,
                };
                let _ = unifiedpush::dispatch_to_all(&service.db, &service.config, &up_payload).await;
            }
        }
    }

    // 3. Evening check-in
    if hhmm == service.config.evening_checkin_time && can_deliver_push {
        let dedupe_key = format!("evening:{date_key}");
        if service.db.mark_notification_sent(&dedupe_key).await? {
            let msg = "🌙 Check-in do fim do dia: conseguiu fechar os blocos de hoje ou algo atrasou? Me conte no app ou pelo agente que eu já reajusto amanhã.";
            if !primary_target.is_empty() {
                let _ = messenger
                    .send_notification(
                        primary_target,
                        "Check-in do fim do dia",
                        msg,
                        Some(3),
                        &["crescent_moon"],
                    )
                    .await;
            }
            if has_up_subs {
                let up_payload = UnifiedPushPayload {
                    kind: "evening_checkin".into(),
                    title: "Check-in do fim do dia".into(),
                    body: msg.into(),
                    block_id: None,
                    priority: 3,
                };
                let _ = unifiedpush::dispatch_to_all(&service.db, &service.config, &up_payload).await;
            }
        }
    }

    // 4. Smart hydration reminders (interval-based, respects active window, sleep blocks, and daily goal)
    if can_deliver_push && app_settings.modules.hydration {
        if let Ok(row) = service.db.get_hydration_settings_row().await {
            if let Ok(status) = service.hydration_status_at(now).await {
                let is_sleeping = blocks.iter().any(|b| {
                    !b.is_skipped
                        && b.kind == BlockKind::Sleep
                        && b.start_at <= now
                        && b.end_at > now
                });

                if should_send_hydration_reminder(
                    now,
                    offset,
                    &row.settings,
                    status.today_total_ml,
                    status.last_logged_at,
                    row.last_reminded_at,
                    is_sleeping,
                ) {
                    if let Err(e) = service.db.set_hydration_last_reminded_at(now).await {
                        error!("failed to update hydration last_reminded_at: {e:?}");
                    } else {
                        let pct = (status.progress_fraction * 100.0).round() as u32;
                        let title = "💧 Hora de beber água".to_string();
                        let body = if status.today_total_ml == 0 {
                            format!(
                                "Comece sua hidratação de hoje! Que tal +{} ml agora? Meta: {} ml.",
                                row.settings.default_cup_ml, row.settings.daily_goal_ml
                            )
                        } else {
                            format!(
                                "Você está em {} / {} ml ({}%) — faltam {} ml. Que tal +{} ml agora?",
                                status.today_total_ml,
                                row.settings.daily_goal_ml,
                                pct,
                                status.remaining_ml,
                                row.settings.default_cup_ml
                            )
                        };

                        if !primary_target.is_empty() {
                            if let Err(e) = messenger
                                .send_notification(
                                    primary_target,
                                    &title,
                                    &body,
                                    Some(3),
                                    &["droplet"],
                                )
                                .await
                            {
                                error!("failed to send hydration notification: {e:?}");
                            } else {
                                info!("sent hydration reminder ({}/{} ml)", status.today_total_ml, row.settings.daily_goal_ml);
                            }
                        }
                        if has_up_subs {
                            let up_payload = UnifiedPushPayload {
                                kind: "hydration".into(),
                                title,
                                body,
                                block_id: None,
                                priority: 3,
                            };
                            if let Err(e) = unifiedpush::dispatch_to_all(
                                &service.db,
                                &service.config,
                                &up_payload,
                            )
                            .await
                            {
                                error!("failed to dispatch UnifiedPush hydration reminder: {e:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(())
}
