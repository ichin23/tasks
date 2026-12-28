pub mod agent_drawer;
pub mod courses;
pub mod projects;
pub mod settings;
pub mod today;
pub mod week;

use iced::widget::{button, column, container, row, text, Space};
use iced::{Alignment, Color, Element, Length};
use routine_core::{BlockKind, PendingProposal, Priority, ProposalPayload};

use crate::app::{Message, RoutineApp};
use crate::theme::neumorphic;
use crate::theme::{Palette, TypeScale};
use crate::widgets::icons::{IconKind, icon, icon_styled};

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

/// Returns `(container_tint, foreground_text, accent_dot)` following M3 tonal roles.
pub fn block_colors(kind: BlockKind, p: Palette) -> (Color, Color, Color) {
    match kind {
        BlockKind::Task => (p.primary_container, p.on_primary_container, p.primary),
        BlockKind::Habit => (p.secondary_container, p.on_secondary_container, p.secondary),
        BlockKind::Class => (p.tertiary_container, p.on_tertiary_container, p.tertiary),
        BlockKind::Work => (p.surface_container_high, p.on_surface, p.outline),
        BlockKind::Sleep => (p.surface_container_low, p.on_surface_variant, p.outline_variant),
        BlockKind::Personal => (p.surface_container, p.on_surface, p.outline),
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

/// Hero Moment 2: Expressive Pending Proposal card (ClassSkip / PDF Import).
/// Follows M3 button hierarchy: low-emphasis Reject on left, high-emphasis Approve on right.
pub fn proposal_hero_card<'a>(prop: &'a PendingProposal, p: Palette) -> Element<'a, Message> {
    let heading = match &prop.payload {
        ProposalPayload::ClassSkip { .. } => "Sugestão de falta para proteger seu prazo",
        ProposalPayload::PdfImport { .. } => "Grade horária extraída do PDF",
        ProposalPayload::MajorReschedule { .. } => "Proposta de replanejamento",
    };

    let mut content = column![
        row![
            icon_styled(IconKind::Sparkle, 20.0, p.tertiary, true),
            text(heading)
                .size(TypeScale::TITLE_MEDIUM)
                .font(TypeScale::sans_bold())
                .color(p.on_tertiary_container),
            Space::new().width(Length::Fill),
            text(prop.created_at.format("%H:%M").to_string())
                .size(TypeScale::LABEL_SMALL)
                .font(TypeScale::mono_regular())
                .color(p.on_tertiary_container),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        text(prop.summary_pt.as_str())
            .size(TypeScale::BODY_MEDIUM)
            .color(p.on_tertiary_container),
    ]
    .spacing(12);

    if let ProposalPayload::ClassSkip { candidates, .. } = &prop.payload {
        for cand in candidates {
            let time_range = RoutineApp::format_local_range(cand.start_at, cand.end_at);
            let detail_row = row![
                column![
                    text(cand.course_name.as_str())
                        .size(TypeScale::BODY_MEDIUM)
                        .font(TypeScale::sans_semibold())
                        .color(p.on_tertiary_container),
                    text(cand.reason_pt.as_str())
                        .size(TypeScale::BODY_SMALL)
                        .color(p.on_tertiary_container),
                ]
                .spacing(2),
                Space::new().width(Length::Fill),
                column![
                    text(time_range)
                        .size(TypeScale::LABEL_MEDIUM)
                        .font(TypeScale::mono_semibold())
                        .color(p.on_tertiary_container),
                    text(format!(
                        "{}/{} faltas · {} seguras após",
                        cand.absences_used_after,
                        cand.max_absences,
                        cand.remaining_safe_skips_after
                    ))
                    .size(TypeScale::LABEL_SMALL)
                    .font(TypeScale::mono_regular())
                    .color(p.on_tertiary_container),
                ]
                .align_x(Alignment::End)
                .spacing(2),
            ]
            .spacing(12)
            .align_y(Alignment::Center);

            content = content
                .push(
                    container(Space::new().height(1))
                        .width(Length::Fill)
                        .style(neumorphic::hairline_divider(p)),
                )
                .push(detail_row);
        }
    }

    // M3 button placement: lower emphasis on left, primary approval CTA on right
    let mut actions = row![
        Space::new().width(Length::Fill),
        button(
            text("Rejeitar")
                .size(TypeScale::LABEL_LARGE)
                .font(TypeScale::sans_medium()),
        )
        .padding([10, 16])
        .style(neumorphic::text_button(p, p.on_tertiary_container))
        .on_press(Message::RejectProposal(prop.id)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    match &prop.payload {
        ProposalPayload::PdfImport { .. } => {
            actions = actions
                .push(
                    button(
                        text("Revisar grade")
                            .size(TypeScale::LABEL_LARGE)
                            .font(TypeScale::sans_medium()),
                    )
                    .padding([10, 16])
                    .style(neumorphic::outlined_button(p))
                    .on_press(Message::OpenPdfProposalEditor(prop.id)),
                )
                .push(
                    button(
                        row![
                            icon(IconKind::Check, 16.0, p.on_tertiary),
                            text("Confirmar grade")
                                .size(TypeScale::LABEL_LARGE)
                                .font(TypeScale::sans_semibold()),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding([10, 20])
                    .style(neumorphic::filled_tertiary_button(p))
                    .on_press(Message::ApproveProposal(prop.id, None)),
                );
        }
        ProposalPayload::ClassSkip { .. } => {
            actions = actions.push(
                button(
                    row![
                        icon(IconKind::Check, 16.0, p.on_tertiary),
                        text("Aprovar falta")
                            .size(TypeScale::LABEL_LARGE)
                            .font(TypeScale::sans_semibold()),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([10, 20])
                .style(neumorphic::filled_tertiary_button(p))
                .on_press(Message::ApproveProposal(prop.id, None)),
            );
        }
        ProposalPayload::MajorReschedule { .. } => {
            actions = actions.push(
                button(
                    text("Aprovar")
                        .size(TypeScale::LABEL_LARGE)
                        .font(TypeScale::sans_semibold()),
                )
                .padding([10, 20])
                .style(neumorphic::filled_tertiary_button(p))
                .on_press(Message::ApproveProposal(prop.id, None)),
            );
        }
    }

    content = content.push(actions);

    container(content)
        .padding(22)
        .width(Length::Fill)
        .style(neumorphic::proposal_hero_card(p))
        .into()
}
