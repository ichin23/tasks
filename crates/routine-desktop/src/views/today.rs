use chrono::Local;
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Alignment, Element, Length};
use routine_core::{BlockKind, BlockStatus, TimeBlock};

use crate::app::{Message, RoutineApp};
use crate::theme::neumorphic;
use crate::theme::{Palette, Radius, TypeScale};
use crate::views::{block_colors, block_kind_label, proposal_hero_card};
use crate::widgets::WavyProgress;

pub fn view<'a>(app: &'a RoutineApp, p: Palette) -> Element<'a, Message> {
    let today_local = app.now_utc.with_timezone(&Local).date_naive();
    let date_header = today_local.format("%A, %d/%m/%Y").to_string();

    let header = row![
        column![
            text("Hoje")
                .size(TypeScale::HEADLINE_MEDIUM)
                .font(TypeScale::medium_font())
                .color(p.on_surface),
            text(date_header)
                .size(TypeScale::BODY_MEDIUM)
                .color(p.on_surface_variant),
        ]
        .spacing(2),
        Space::new().width(Length::Fill),
        button(
            text("Desfazer")
                .size(TypeScale::LABEL_LARGE)
                .font(TypeScale::medium_font())
        )
        .padding([10, 16])
        .style(neumorphic::tonal_button(p))
        .on_press(Message::TriggerUndo),
        button(
            text("Replanejar Agora")
                .size(TypeScale::LABEL_LARGE)
                .font(TypeScale::bold_font())
        )
        .padding([10, 18])
        .style(neumorphic::primary_button(p))
        .on_press(Message::TriggerReschedule),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut body = column![header].spacing(18).width(Length::Fill);

    // Hero Moment 1: "Foco Agora / Próximo Bloco"
    body = body.push(view_focus_hero(app, p));

    // Hero Moment 2: Pending Proposals (ClassSkip / PdfImport)
    if let Some(ov) = &app.overview {
        for prop in &ov.pending_proposals {
            body = body.push(proposal_hero_card(prop, p));
        }

        // Today's timeline
        let mut today_blocks: Vec<&TimeBlock> = ov
            .blocks
            .iter()
            .filter(|b| b.start_at.with_timezone(&Local).date_naive() == today_local)
            .collect();
        today_blocks.sort_by_key(|b| b.start_at);

        let completed_count = today_blocks
            .iter()
            .filter(|b| b.status == BlockStatus::Completed)
            .count();

        let timeline_header = row![
            text("Linha do Tempo de Hoje")
                .size(TypeScale::TITLE_MEDIUM)
                .font(TypeScale::bold_font())
                .color(p.on_surface),
            Space::new().width(Length::Fill),
            container(
                text(format!(
                    "{completed_count}/{} concluídos",
                    today_blocks.len()
                ))
                .size(TypeScale::LABEL_MEDIUM)
                .font(TypeScale::mono_font())
            )
            .padding([4, 10])
            .style(neumorphic::pill_badge(
                p.surface_container_highest,
                p.on_surface_variant
            )),
        ]
        .align_y(Alignment::Center);

        let mut timeline_col = column![timeline_header].spacing(10).width(Length::Fill);

        if today_blocks.is_empty() {
            timeline_col = timeline_col.push(
                container(
                    text("Nenhum bloco agendado para hoje. Use o painel do Agente ou clique em 'Replanejar Agora'.")
                        .size(TypeScale::BODY_MEDIUM)
                        .color(p.on_surface_variant),
                )
                .padding(20)
                .width(Length::Fill)
                .style(neumorphic::neu_inset(p, Radius::LG)),
            );
        } else {
            for blk in today_blocks {
                timeline_col = timeline_col.push(view_timeline_row(blk, p));
            }
        }

        body = body.push(
            container(timeline_col)
                .padding(18)
                .width(Length::Fill)
                .style(neumorphic::neu_card(p)),
        );
    } else {
        body = body.push(
            container(
                text(if app.busy {
                    "Sincronizando com o servidor..."
                } else {
                    "Sem dados do servidor. Verifique a URL e o Token em Configurações."
                })
                .size(TypeScale::BODY_MEDIUM)
                .color(p.on_surface_variant),
            )
            .padding(24)
            .width(Length::Fill)
            .style(neumorphic::neu_inset(p, Radius::LG_INCREASED)),
        );
    }

    scrollable(body.padding(iced::Padding {
        top: 0.0,
        right: 6.0,
        bottom: 20.0,
        left: 0.0,
    }))
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
}

fn view_focus_hero<'a>(app: &'a RoutineApp, p: Palette) -> Element<'a, Message> {
    let Some((blk, is_active)) = app.focus_block() else {
        return container(
            column![
                text("FOCO AGORA")
                    .size(TypeScale::LABEL_MEDIUM)
                    .font(TypeScale::bold_font())
                    .color(p.on_primary_container),
                text("Agenda livre — nenhum bloco pendente agora")
                    .size(TypeScale::TITLE_LARGE)
                    .font(TypeScale::medium_font())
                    .color(p.on_primary_container),
                text("Peça ao Agente no painel lateral para adicionar tarefas, quebrar seu TCC ou encaixar a academia.")
                    .size(TypeScale::BODY_MEDIUM)
                    .color(p.on_primary_container),
            ]
            .spacing(8),
        )
        .padding(24)
        .width(Length::Fill)
        .style(neumorphic::hero_focus_card(p))
        .into();
    };

    let total_mins = blk.duration_minutes().max(1);
    let (progress, status_caption) = if is_active {
        let elapsed = (app.now_utc - blk.start_at).num_minutes().max(0);
        let remaining = (blk.end_at - app.now_utc).num_minutes().max(0);
        (
            (elapsed as f32 / total_mins as f32).clamp(0.05, 1.0),
            format!("EM ANDAMENTO • faltam {remaining} min"),
        )
    } else {
        let starts_in = (blk.start_at - app.now_utc).num_minutes().max(0);
        let caption = if starts_in >= 60 {
            format!("PRÓXIMO BLOCO • em {}h{:02}m", starts_in / 60, starts_in % 60)
        } else {
            format!("PRÓXIMO BLOCO • em {starts_in} min")
        };
        (0.0, caption)
    };

    let range_str = RoutineApp::format_local_range(blk.start_at, blk.end_at);

    let mut actions = row![].spacing(10).align_y(Alignment::Center);

    let task_ref = if blk.kind == BlockKind::Task {
        blk.ref_id
    } else {
        None
    };

    actions = actions.push(
        button(
            text("Concluir Bloco")
                .size(TypeScale::LABEL_LARGE)
                .font(TypeScale::bold_font()),
        )
        .padding([10, 18])
        .style(neumorphic::primary_button(p))
        .on_press(Message::CompleteBlock(blk.id, task_ref)),
    );

    if let Some(tid) = task_ref {
        actions = actions
            .push(
                button(
                    text("+30 min")
                        .size(TypeScale::LABEL_LARGE)
                        .font(TypeScale::medium_font()),
                )
                .padding([10, 14])
                .style(neumorphic::tonal_button(p))
                .on_press(Message::DelayTask(tid, 30)),
            )
            .push(
                button(
                    text("Atrasei 1h")
                        .size(TypeScale::LABEL_LARGE)
                        .font(TypeScale::medium_font()),
                )
                .padding([10, 14])
                .style(neumorphic::tertiary_button(p))
                .on_press(Message::DelayTask(tid, 60)),
            );
    }

    if blk.kind == BlockKind::Class {
        let lock_label = if blk.is_locked {
            "Destravar Aula"
        } else {
            "Marcar Prova / Obrigatória"
        };
        actions = actions.push(
            button(text(lock_label).size(TypeScale::LABEL_LARGE))
                .padding([10, 14])
                .style(neumorphic::tonal_button(p))
                .on_press(Message::ToggleBlockLock(blk.id, !blk.is_locked)),
        );
    }

    let hero_inner = column![
        row![
            container(
                text(status_caption)
                    .size(TypeScale::LABEL_MEDIUM)
                    .font(TypeScale::bold_font())
            )
            .padding([4, 12])
            .style(neumorphic::pill_badge(p.primary, p.on_primary)),
            Space::new().width(Length::Fill),
            container(
                text(format!("{}  •  {}", block_kind_label(blk.kind), range_str))
                    .size(TypeScale::LABEL_MEDIUM)
                    .font(TypeScale::mono_font())
            )
            .padding([4, 12])
            .style(neumorphic::pill_badge(
                p.surface_container_high,
                p.on_surface
            )),
        ]
        .align_y(Alignment::Center),
        text(blk.title.as_str())
            .size(TypeScale::TITLE_LARGE)
            .font(TypeScale::bold_font())
            .color(p.on_primary_container),
        WavyProgress::view(
            progress,
            p.outline_variant,
            p.primary,
            app.wave_phase,
        ),
        actions,
    ]
    .spacing(14);

    container(hero_inner)
        .padding(24)
        .width(Length::Fill)
        .style(neumorphic::hero_focus_card(p))
        .into()
}

fn view_timeline_row<'a>(blk: &'a TimeBlock, p: Palette) -> Element<'a, Message> {
    let (bg, fg, accent) = block_colors(blk.kind, p);
    let range = RoutineApp::format_local_range(blk.start_at, blk.end_at);
    let inner_radius = Radius::optical_inner(Radius::LG_INCREASED, 10.0);

    let status_tag = if blk.is_skipped {
        Some("DISPENSADA")
    } else if blk.status == BlockStatus::Completed {
        Some("CONCLUÍDO")
    } else if blk.is_locked && blk.kind == BlockKind::Class {
        Some("PROVA / FIXA")
    } else {
        None
    };

    let mut right_actions = row![].spacing(8).align_y(Alignment::Center);

    if let Some(tag) = status_tag {
        right_actions = right_actions.push(
            container(
                text(tag)
                    .size(TypeScale::LABEL_SMALL)
                    .font(TypeScale::bold_font()),
            )
            .padding([3, 9])
            .style(neumorphic::pill_badge(p.surface_container_highest, p.on_surface)),
        );
    }

    if blk.kind == BlockKind::Class && !blk.is_skipped {
        let label = if blk.is_locked { "Destravar" } else { "Travar Prova" };
        right_actions = right_actions.push(
            button(text(label).size(TypeScale::LABEL_SMALL))
                .padding([5, 10])
                .style(neumorphic::tonal_button(p))
                .on_press(Message::ToggleBlockLock(blk.id, !blk.is_locked)),
        );
    }

    if blk.status != BlockStatus::Completed && !blk.is_skipped && blk.kind != BlockKind::Sleep {
        let task_ref = if blk.kind == BlockKind::Task {
            blk.ref_id
        } else {
            None
        };
        right_actions = right_actions.push(
            button(
                text("Feito")
                    .size(TypeScale::LABEL_SMALL)
                    .font(TypeScale::bold_font()),
            )
            .padding([5, 12])
            .style(neumorphic::primary_button(p))
            .on_press(Message::CompleteBlock(blk.id, task_ref)),
        );
    }

    container(
        row![
            text(range)
                .size(TypeScale::BODY_SMALL)
                .font(TypeScale::mono_font())
                .color(fg),
            container(
                text(block_kind_label(blk.kind))
                    .size(TypeScale::LABEL_SMALL)
                    .font(TypeScale::bold_font())
            )
            .padding([3, 8])
            .style(neumorphic::pill_badge(p.surface_container_lowest, p.on_surface)),
            text(blk.title.as_str())
                .size(TypeScale::BODY_MEDIUM)
                .font(TypeScale::medium_font())
                .color(fg),
            Space::new().width(Length::Fill),
            right_actions,
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding([10, 14])
    .width(Length::Fill)
    .style(neumorphic::block_tile(bg, fg, accent, inner_radius))
    .into()
}
