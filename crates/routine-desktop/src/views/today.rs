use chrono::Local;
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Alignment, Element, Length};
use routine_core::{BlockKind, BlockStatus, TimeBlock};

use crate::app::{Message, RoutineApp};
use crate::theme::neumorphic;
use crate::theme::palette::format_date_pt;
use crate::theme::{Palette, Radius, TypeScale};
use crate::views::{block_colors, block_kind_label, proposal_hero_card};
use crate::widgets::icons::{IconKind, icon};
use crate::widgets::{TimelineMarker, WavyProgress};

pub fn view<'a>(app: &'a RoutineApp, p: Palette) -> Element<'a, Message> {
    let today_local = app.now_utc.with_timezone(&Local).date_naive();
    let date_header = format_date_pt(today_local);

    let today_blocks: Vec<&TimeBlock> = app
        .overview
        .as_ref()
        .map(|ov| {
            let mut list: Vec<&TimeBlock> = ov
                .blocks
                .iter()
                .filter(|b| b.start_at.with_timezone(&Local).date_naive() == today_local)
                .collect();
            list.sort_by_key(|b| b.start_at);
            list
        })
        .unwrap_or_default();

    let completed_count = today_blocks
        .iter()
        .filter(|b| b.status == BlockStatus::Completed)
        .count();
    let total_count = today_blocks.len();
    let subtitle = if total_count > 0 {
        format!("{date_header}  ·  {completed_count} de {total_count} concluídos")
    } else {
        date_header
    };

    // Clean top bar: lower-emphasis actions (Undo text + Replanejar tonal), saving filled CTA for Hero
    let header = row![
        column![
            text("Hoje")
                .size(TypeScale::HEADLINE_MEDIUM)
                .font(TypeScale::sans_bold())
                .color(p.on_surface),
            text(subtitle)
                .size(TypeScale::BODY_MEDIUM)
                .color(p.on_surface_variant),
        ]
        .spacing(4),
        Space::new().width(Length::Fill),
        button(
            row![
                icon(IconKind::Undo, 17.0, p.on_surface_variant),
                text("Desfazer")
                    .size(TypeScale::LABEL_LARGE)
                    .font(TypeScale::sans_medium()),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([10, 14])
        .style(neumorphic::text_button(p, p.on_surface_variant))
        .on_press(Message::TriggerUndo),
        button(
            row![
                icon(IconKind::Refresh, 17.0, p.on_secondary_container),
                text("Replanejar")
                    .size(TypeScale::LABEL_LARGE)
                    .font(TypeScale::sans_semibold()),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([10, 18])
        .style(neumorphic::tonal_button(p))
        .on_press(Message::TriggerReschedule),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut body = column![header].spacing(24).width(Length::Fill);

    // Hero Moment 1: Focus Now / Next Block
    body = body.push(view_focus_hero(app, p));

    // Hero Moment 2: Pending Proposals (ClassSkip / PDF Import)
    if let Some(ov) = &app.overview {
        for prop in &ov.pending_proposals {
            body = body.push(proposal_hero_card(prop, p));
        }

        // Clean vertical timeline directly on surface (no nested cards!)
        let mut timeline_section = column![
            text("Agenda do dia")
                .size(TypeScale::TITLE_MEDIUM)
                .font(TypeScale::sans_semibold())
                .color(p.on_surface),
        ]
        .spacing(12)
        .width(Length::Fill);

        if today_blocks.is_empty() {
            timeline_section = timeline_section.push(
                container(
                    row![
                        icon(IconKind::Today, 20.0, p.on_surface_variant),
                        text("Dia livre — peça ao agente para organizar suas tarefas ou importar sua grade.")
                            .size(TypeScale::BODY_MEDIUM)
                            .color(p.on_surface_variant),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                )
                .padding([20, 22])
                .width(Length::Fill)
                .style(neumorphic::neu_inset(p, Radius::LG_INCREASED)),
            );
        } else {
            let active_id = app.focus_block().filter(|(_, now)| *now).map(|(b, _)| b.id);
            let mut rows_col = column![].spacing(6).width(Length::Fill);
            for (idx, blk) in today_blocks.iter().enumerate() {
                let is_first = idx == 0;
                let is_last = idx + 1 == today_blocks.len();
                let is_active = active_id == Some(blk.id);
                rows_col = rows_col.push(view_timeline_row(blk, is_active, is_first, is_last, p));
            }
            timeline_section = timeline_section.push(rows_col);
        }

        body = body.push(timeline_section);
    } else {
        body = body.push(
            container(
                row![
                    icon(IconKind::Clock, 20.0, p.on_surface_variant),
                    text(if app.busy {
                        "Sincronizando agenda com o servidor..."
                    } else {
                        "Servidor não conectado. Configure o endereço Tailscale e o token em Ajustes."
                    })
                    .size(TypeScale::BODY_MEDIUM)
                    .color(p.on_surface_variant),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .padding([22, 24])
            .width(Length::Fill)
            .style(neumorphic::neu_inset(p, Radius::LG_INCREASED)),
        );
    }

    scrollable(
        container(body)
            .max_width(920.0)
            .padding(iced::Padding {
                top: 0.0,
                right: 12.0,
                bottom: 28.0,
                left: 0.0,
            }),
    )
    .height(Length::Fill)
    .width(Length::Fill)
    .into()
}

fn view_focus_hero<'a>(app: &'a RoutineApp, p: Palette) -> Element<'a, Message> {
    let Some((blk, is_active)) = app.focus_block() else {
        return container(
            column![
                text("Nenhum bloco em andamento")
                    .size(TypeScale::HEADLINE_SMALL)
                    .font(TypeScale::sans_bold())
                    .color(p.on_primary_container),
                text("Abra o painel do agente para planejar o dia, quebrar etapas do TCC ou encaixar a academia.")
                    .size(TypeScale::BODY_MEDIUM)
                    .color(p.on_primary_container_muted),
            ]
            .spacing(8),
        )
        .padding(28)
        .width(Length::Fill)
        .style(neumorphic::hero_focus_card(p))
        .into();
    };

    let total_mins = blk.duration_minutes().max(1);
    let (progress, time_metric, time_sub) = if is_active {
        let elapsed = (app.now_utc - blk.start_at).num_minutes().max(0);
        let remaining = (blk.end_at - app.now_utc).num_minutes().max(0);
        let m = if remaining >= 60 {
            format!("{}h{:02}m", remaining / 60, remaining % 60)
        } else {
            format!("{remaining} min")
        };
        (
            (elapsed as f32 / total_mins as f32).clamp(0.06, 1.0),
            m,
            "restantes".to_string(),
        )
    } else {
        let starts_in = (blk.start_at - app.now_utc).num_minutes().max(0);
        let m = if starts_in >= 60 {
            format!("em {}h{:02}m", starts_in / 60, starts_in % 60)
        } else {
            format!("em {starts_in} min")
        };
        (0.0, m, "próximo bloco".to_string())
    };

    let range_str = RoutineApp::format_local_range(blk.start_at, blk.end_at);
    let task_ref = if blk.kind == BlockKind::Task {
        blk.ref_id
    } else {
        None
    };

    // Action hierarchy: secondary/delay actions on left, single high-emphasis Filled CTA on right
    let mut actions = row![].spacing(8).align_y(Alignment::Center);

    if let Some(tid) = task_ref {
        actions = actions
            .push(
                button(
                    row![
                        icon(IconKind::Clock, 15.0, p.on_primary_container),
                        text("+30 min")
                            .size(TypeScale::LABEL_LARGE)
                            .font(TypeScale::sans_medium()),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([10, 14])
                .style(neumorphic::text_button(p, p.on_primary_container))
                .on_press(Message::DelayTask(tid, 30)),
            )
            .push(
                button(
                    text("Atrasei 1h")
                        .size(TypeScale::LABEL_LARGE)
                        .font(TypeScale::sans_medium()),
                )
                .padding([10, 16])
                .style(neumorphic::outlined_button(p))
                .on_press(Message::DelayTask(tid, 60)),
            );
    }

    if blk.kind == BlockKind::Class {
        let (lock_icon, lock_label) = if blk.is_locked {
            (IconKind::Unlock, "Destravar aula")
        } else {
            (IconKind::Lock, "Marcar prova")
        };
        actions = actions.push(
            button(
                row![
                    icon(lock_icon, 16.0, p.on_primary_container),
                    text(lock_label)
                        .size(TypeScale::LABEL_LARGE)
                        .font(TypeScale::sans_medium()),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([10, 14])
            .style(neumorphic::outlined_button(p))
            .on_press(Message::ToggleBlockLock(blk.id, !blk.is_locked)),
        );
    }

    actions = actions
        .push(Space::new().width(Length::Fill))
        .push(
            button(
                row![
                    icon(IconKind::Check, 17.0, p.on_primary),
                    text("Concluir")
                        .size(TypeScale::LABEL_LARGE)
                        .font(TypeScale::sans_semibold()),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([11, 22])
            .style(neumorphic::filled_button(p))
            .on_press(Message::CompleteBlock(blk.id, task_ref)),
        );

    let top_row = row![
        column![
            row![
                container(
                    text(block_kind_label(blk.kind))
                        .size(TypeScale::LABEL_SMALL)
                        .font(TypeScale::sans_semibold()),
                )
                .padding([4, 10])
                .style(neumorphic::pill_badge(p.primary, p.on_primary)),
                text(range_str)
                    .size(TypeScale::LABEL_MEDIUM)
                    .font(TypeScale::mono_semibold())
                    .color(p.on_primary_container_muted),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            text(blk.title.as_str())
                .size(TypeScale::HEADLINE_SMALL)
                .font(TypeScale::sans_bold())
                .color(p.on_primary_container),
        ]
        .spacing(8)
        .width(Length::Fill),
        column![
            text(time_metric)
                .size(TypeScale::TITLE_LARGE)
                .font(TypeScale::mono_semibold())
                .color(p.on_primary_container),
            text(time_sub)
                .size(TypeScale::LABEL_SMALL)
                .color(p.on_primary_container_muted),
        ]
        .align_x(Alignment::End)
        .spacing(2),
    ]
    .spacing(16)
    .align_y(Alignment::Start);

    container(
        column![
            top_row,
            WavyProgress::view(
                progress,
                iced::Color {
                    a: 0.22,
                    ..p.on_primary_container
                },
                p.primary,
                app.wave_phase,
            ),
            actions,
        ]
        .spacing(18),
    )
    .padding(26)
    .width(Length::Fill)
    .style(neumorphic::hero_focus_card(p))
    .into()
}

fn view_timeline_row<'a>(
    blk: &'a TimeBlock,
    is_active: bool,
    is_first: bool,
    is_last: bool,
    p: Palette,
) -> Element<'a, Message> {
    let (tint_bg, fg, dot_color) = block_colors(blk.kind, p);
    let start_local = blk.start_at.with_timezone(&Local);
    let duration_mins = blk.duration_minutes();
    let dur_label = if duration_mins >= 60 {
        let h = duration_mins / 60;
        let m = duration_mins % 60;
        if m == 0 {
            format!("{h}h")
        } else {
            format!("{h}h{m:02}")
        }
    } else {
        format!("{duration_mins}m")
    };

    let row_bg = if blk.status == BlockStatus::Completed || blk.is_skipped {
        p.surface_container_low
    } else if is_active {
        tint_bg
    } else {
        p.surface_container
    };
    let title_color = if blk.status == BlockStatus::Completed || blk.is_skipped {
        p.on_surface_variant
    } else if is_active {
        fg
    } else {
        p.on_surface
    };

    let mut meta_parts = vec![block_kind_label(blk.kind).to_string()];
    if blk.is_skipped {
        meta_parts.push("Falta aprovada".to_string());
    } else if blk.status == BlockStatus::Completed {
        meta_parts.push("Concluído".to_string());
    } else if blk.is_locked && blk.kind == BlockKind::Class {
        meta_parts.push("Prova / obrigatória".to_string());
    } else if blk.is_locked && matches!(blk.kind, BlockKind::Task | BlockKind::Personal) {
        meta_parts.push("Horário fixo".to_string());
    }

    let mut trailing = row![].spacing(4).align_y(Alignment::Center);

    if matches!(blk.kind, BlockKind::Class | BlockKind::Task | BlockKind::Personal) && !blk.is_skipped {
        let lock_icon = if blk.is_locked {
            IconKind::Lock
        } else {
            IconKind::Unlock
        };
        let lock_tint = if blk.is_locked {
            Some(p.tertiary)
        } else {
            None
        };
        trailing = trailing.push(
            button(icon(
                lock_icon,
                16.0,
                lock_tint.unwrap_or(p.on_surface_variant),
            ))
            .padding(8)
            .style(neumorphic::icon_button(p, lock_tint))
            .on_press(Message::ToggleBlockLock(blk.id, !blk.is_locked)),
        );
    }

    if blk.status != BlockStatus::Completed && !blk.is_skipped && blk.kind != BlockKind::Sleep {
        let task_ref = if blk.kind == BlockKind::Task {
            blk.ref_id
        } else {
            None
        };
        trailing = trailing.push(
            button(icon(IconKind::Check, 16.0, title_color))
                .padding(8)
                .style(neumorphic::icon_button(p, Some(title_color)))
                .on_press(Message::CompleteBlock(blk.id, task_ref)),
        );
    }

    let block_card = container(
        row![
            column![
                text(blk.title.as_str())
                    .size(TypeScale::BODY_MEDIUM)
                    .font(if is_active {
                        TypeScale::sans_semibold()
                    } else {
                        TypeScale::sans_medium()
                    })
                    .color(title_color),
                text(meta_parts.join("  ·  "))
                    .size(TypeScale::LABEL_SMALL)
                    .color(if is_active {
                        fg
                    } else {
                        p.on_surface_variant
                    }),
            ]
            .spacing(2)
            .width(Length::Fill),
            trailing,
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding([12, 16])
    .width(Length::Fill)
    .style(neumorphic::block_surface(row_bg, title_color, Radius::LG));

    row![
        column![
            text(start_local.format("%H:%M").to_string())
                .size(TypeScale::LABEL_MEDIUM)
                .font(TypeScale::mono_semibold())
                .color(if is_active {
                    p.primary
                } else {
                    p.on_surface
                }),
            text(dur_label)
                .size(TypeScale::LABEL_SMALL)
                .font(TypeScale::mono_regular())
                .color(p.on_surface_variant),
        ]
        .width(Length::Fixed(54.0))
        .align_x(Alignment::End)
        .spacing(2),
        TimelineMarker::view(
            if blk.status == BlockStatus::Completed {
                p.outline_variant
            } else {
                dot_color
            },
            p.outline_variant,
            is_active,
            is_first,
            is_last,
        ),
        block_card,
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .into()
}
