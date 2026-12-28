pub mod agent_drawer;
pub mod courses;
pub mod projects;
pub mod settings;
pub mod today;
pub mod week;

use iced::widget::{button, column, container, row, text, Space};
use iced::{Alignment, Color, Element, Length};
use routine_core::{BlockKind, PendingProposal, Priority, ProposalPayload};

use crate::app::Message;
use crate::theme::neumorphic;
use crate::theme::{Palette, Radius, TypeScale};

pub fn block_kind_label(kind: BlockKind) -> &'static str {
    match kind {
        BlockKind::Class => "Aula",
        BlockKind::Work => "Trabalho",
        BlockKind::Sleep => "Sono",
        BlockKind::Task => "Tarefa",
        BlockKind::Habit => "Hábito",
        BlockKind::Personal => "Pessoal",
    }
}

pub fn block_colors(kind: BlockKind, p: Palette) -> (Color, Color, Color) {
    match kind {
        BlockKind::Task => (p.primary_container, p.on_primary_container, p.primary),
        BlockKind::Habit => (p.secondary_container, p.on_secondary_container, p.secondary),
        BlockKind::Class => (p.tertiary_container, p.on_tertiary_container, p.tertiary),
        BlockKind::Work => (p.surface_container_highest, p.on_surface, p.outline),
        BlockKind::Sleep => (p.surface_container_low, p.on_surface_variant, p.outline_variant),
        BlockKind::Personal => (p.surface_container_high, p.on_surface, p.outline_variant),
    }
}

pub fn priority_colors(prio: Priority, p: Palette) -> (Color, Color) {
    match prio {
        Priority::Critical => (p.error_container, p.on_error_container),
        Priority::High => (p.tertiary_container, p.on_tertiary_container),
        Priority::Medium => (p.primary_container, p.on_primary_container),
        Priority::MediumLow => (p.secondary_container, p.on_secondary_container),
        Priority::Low => (p.surface_container_highest, p.on_surface_variant),
    }
}

pub fn weekday_short_pt(wd: u8) -> &'static str {
    match wd % 7 {
        0 => "Seg",
        1 => "Ter",
        2 => "Qua",
        3 => "Qui",
        4 => "Sex",
        5 => "Sáb",
        _ => "Dom",
    }
}

/// Hero Moment 2: Expressive Pending Proposal card (ClassSkip / PDF Import / MajorReschedule).
pub fn proposal_hero_card<'a>(prop: &'a PendingProposal, p: Palette) -> Element<'a, Message> {
    let badge_label = match &prop.payload {
        ProposalPayload::ClassSkip { .. } => "SUGESTÃO DE FALTA — REQUER APROVAÇÃO",
        ProposalPayload::PdfImport { .. } => "GRADE EXTRAÍDA DO PDF — REVISAR",
        ProposalPayload::MajorReschedule { .. } => "REPLANEJAMENTO",
    };

    let mut content = column![
        row![
            container(
                text(badge_label)
                    .size(TypeScale::LABEL_SMALL)
                    .font(TypeScale::bold_font())
            )
            .padding([4, 10])
            .style(neumorphic::pill_badge(p.tertiary, p.on_tertiary)),
            Space::new().width(Length::Fill),
            text(prop.created_at.format("%d/%m %H:%M").to_string())
                .size(TypeScale::LABEL_SMALL)
                .font(TypeScale::mono_font())
                .color(p.on_tertiary_container),
        ]
        .align_y(Alignment::Center),
        text(prop.summary_pt.as_str())
            .size(TypeScale::BODY_MEDIUM)
            .color(p.on_tertiary_container),
    ]
    .spacing(12);

    if let ProposalPayload::ClassSkip { candidates, .. } = &prop.payload {
        for cand in candidates {
            let line = format!(
                "• {} ({}) — {} | Faltas após: {}/{} (restam {} seguras)",
                cand.course_name,
                crate::app::RoutineApp::format_local_range(cand.start_at, cand.end_at),
                cand.reason_pt,
                cand.absences_used_after,
                cand.max_absences,
                cand.remaining_safe_skips_after,
            );
            content = content.push(
                container(
                    text(line)
                        .size(TypeScale::BODY_SMALL)
                        .color(p.on_surface),
                )
                .padding([8, 12])
                .width(Length::Fill)
                .style(neumorphic::neu_inset(p, Radius::optical_inner(Radius::XL, 16.0))),
            );
        }
    }

    let mut actions = row![].spacing(10).align_y(Alignment::Center);

    match &prop.payload {
        ProposalPayload::PdfImport { .. } => {
            actions = actions
                .push(
                    button(
                        text("Revisar e Editar Grade")
                            .size(TypeScale::LABEL_LARGE)
                            .font(TypeScale::bold_font()),
                    )
                    .padding([10, 18])
                    .style(neumorphic::tertiary_button(p))
                    .on_press(Message::OpenPdfProposalEditor(prop.id)),
                )
                .push(
                    button(
                        text("Aprovar como está")
                            .size(TypeScale::LABEL_LARGE)
                            .font(TypeScale::bold_font()),
                    )
                    .padding([10, 16])
                    .style(neumorphic::primary_button(p))
                    .on_press(Message::ApproveProposal(prop.id, None)),
                );
        }
        ProposalPayload::ClassSkip { .. } => {
            actions = actions.push(
                button(
                    text("Aprovar Falta & Alocar")
                        .size(TypeScale::LABEL_LARGE)
                        .font(TypeScale::bold_font()),
                )
                .padding([10, 18])
                .style(neumorphic::tertiary_button(p))
                .on_press(Message::ApproveProposal(prop.id, None)),
            );
        }
        ProposalPayload::MajorReschedule { .. } => {
            actions = actions.push(
                button(
                    text("Aprovar")
                        .size(TypeScale::LABEL_LARGE)
                        .font(TypeScale::bold_font()),
                )
                .padding([10, 18])
                .style(neumorphic::tertiary_button(p))
                .on_press(Message::ApproveProposal(prop.id, None)),
            );
        }
    }

    actions = actions.push(
        button(
            text("Rejeitar")
                .size(TypeScale::LABEL_LARGE)
                .font(TypeScale::medium_font()),
        )
        .padding([10, 16])
        .style(neumorphic::danger_button(p))
        .on_press(Message::RejectProposal(prop.id)),
    );

    content = content.push(actions);

    container(content)
        .padding(20)
        .width(Length::Fill)
        .style(neumorphic::proposal_hero_card(p))
        .into()
}
