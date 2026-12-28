use std::sync::Arc;
use std::time::Duration;

use chrono::{FixedOffset, Utc};
use routine_core::api::SseEvent;
use routine_core::{BlockKind, BlockStatus};
use tracing::{error, info};

use crate::messaging::MessagingChannel;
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
    let primary_chat = &service.config.whatsapp_primary_chat_id;

    // 1. Upcoming block reminders (e.g. 15 min before start)
    let lead = service.config.reminder_lead_minutes.max(1);
    let blocks = service.db.list_time_blocks().await?;
    for b in &blocks {
        if b.is_skipped || b.status != BlockStatus::Planned {
            continue;
        }
        if matches!(b.kind, BlockKind::Sleep) {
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

                if !primary_chat.is_empty() {
                    let ls = b.start_at.with_timezone(&offset);
                    let le = b.end_at.with_timezone(&offset);
                    let text = format!(
                        "⏰ Em {} min ({}–{}): *{}*\nSe precisar adiar ou concluir depois, é só me mandar mensagem aqui.",
                        mins_until,
                        ls.format("%H:%M"),
                        le.format("%H:%M"),
                        b.title
                    );
                    if let Err(e) = messenger.send_text(primary_chat, &text).await {
                        error!("failed to send WhatsApp reminder: {e:?}");
                    } else {
                        info!("sent reminder for block {}", b.id);
                    }
                }
            }
        }
    }

    // 2. Daily morning briefing
    let hhmm = local_now.format("%H:%M").to_string();
    let date_key = local_now.format("%Y-%m-%d").to_string();
    if hhmm == service.config.morning_briefing_time && !primary_chat.is_empty() {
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

            let body = if today_blocks.is_empty() {
                "☀️ Bom dia! Hoje sua agenda está livre. Me diga o que quer priorizar.".to_string()
            } else {
                format!(
                    "☀️ Bom dia! Seu plano para hoje ({}):\n{}\n\nQualquer imprevisto, só avisar aqui que eu reorganizo.",
                    local_now.format("%d/%m"),
                    today_blocks.join("\n")
                )
            };
            let _ = messenger.send_text(primary_chat, &body).await;
        }
    }

    // 3. Evening check-in
    if hhmm == service.config.evening_checkin_time && !primary_chat.is_empty() {
        let dedupe_key = format!("evening:{date_key}");
        if service.db.mark_notification_sent(&dedupe_key).await? {
            let msg = "🌙 Check-in do fim do dia: conseguiu fechar os blocos de hoje ou algo atrasou? Me conte em uma frase que eu já reajusto amanhã.";
            let _ = messenger.send_text(primary_chat, msg).await;
        }
    }

    Ok(())
}
