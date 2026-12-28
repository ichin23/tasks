use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Element, Length};
use routine_core::api::CourseWithBudget;
use routine_core::{ProposalPayload, format_hhmm};

use crate::app::{Message, PdfDraft, RoutineApp};
use crate::theme::neumorphic;
use crate::theme::{Palette, Radius, TypeScale};
use crate::views::weekday_short_pt;
use crate::widgets::AbsenceMeter;

pub fn view<'a>(app: &'a RoutineApp, p: Palette) -> Element<'a, Message> {
    let header = row![
        column![
            text("Aulas & Faltas")
                .size(TypeScale::HEADLINE_MEDIUM)
                .font(TypeScale::medium_font())
                .color(p.on_surface),
            text("Importe o PDF da grade horária, revise os horários e acompanhe o limite de 25% por matéria")
                .size(TypeScale::BODY_SMALL)
                .color(p.on_surface_variant),
        ]
        .spacing(2),
        Space::new().width(Length::Fill),
    ]
    .align_y(Alignment::Center);

    let import_card = container(
        column![
            row![
                text("Importar Grade Horária (PDF)")
                    .size(TypeScale::TITLE_MEDIUM)
                    .font(TypeScale::bold_font())
                    .color(p.on_surface),
                Space::new().width(Length::Fill),
                button(
                    text(if app.pdf_uploading {
                        "Analisando PDF..."
                    } else {
                        "Selecionar PDF..."
                    })
                    .size(TypeScale::LABEL_LARGE)
                    .font(TypeScale::bold_font())
                )
                .padding([10, 18])
                .style(neumorphic::primary_button(p))
                .on_press(Message::PickPdfFile),
            ]
            .align_y(Alignment::Center),
            text_input(
                "Dica opcional para a IA (ex.: 'Sou da turma A, ignorar optativas')",
                &app.pdf_hint
            )
            .on_input(Message::PdfHintChanged)
            .padding(10)
            .style(neumorphic::neu_text_input(p)),
        ]
        .spacing(10),
    )
    .padding(18)
    .width(Length::Fill)
    .style(neumorphic::neu_card_high(p));

    let mut content = column![header, import_card].spacing(18).width(Length::Fill);

    // If user opened or just uploaded a PDF preview, show full inline timetable editor
    if let Some(draft) = &app.pdf_draft {
        content = content.push(view_pdf_draft_editor(draft, p));
    } else if let Some(ov) = &app.overview {
        // Show button to open any pending PDF proposal waiting in DB (e.g. sent via WhatsApp!)
        for prop in &ov.pending_proposals {
            if matches!(prop.payload, ProposalPayload::PdfImport { .. }) {
                content = content.push(
                    container(
                        row![
                            column![
                                text("PDF pendente aguardando revisão")
                                    .size(TypeScale::TITLE_SMALL)
                                    .font(TypeScale::bold_font())
                                    .color(p.on_tertiary_container),
                                text(prop.summary_pt.as_str())
                                    .size(TypeScale::BODY_SMALL)
                                    .color(p.on_tertiary_container),
                            ]
                            .spacing(4),
                            Space::new().width(Length::Fill),
                            button(
                                text("Abrir Editor")
                                    .size(TypeScale::LABEL_LARGE)
                                    .font(TypeScale::bold_font())
                            )
                            .padding([10, 16])
                            .style(neumorphic::tertiary_button(p))
                            .on_press(Message::OpenPdfProposalEditor(prop.id)),
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    )
                    .padding(18)
                    .width(Length::Fill)
                    .style(neumorphic::proposal_hero_card(p)),
                );
            }
        }
    }

    if let Some(ov) = &app.overview {
        content = content.push(
            text(format!("Disciplinas Ativas ({})", ov.courses.len()))
                .size(TypeScale::TITLE_MEDIUM)
                .font(TypeScale::bold_font())
                .color(p.on_surface),
        );

        if ov.courses.is_empty() {
            content = content.push(
                container(
                    text("Nenhuma disciplina importada ainda. Selecione o PDF da sua grade acima ou envie pelo WhatsApp.")
                        .size(TypeScale::BODY_MEDIUM)
                        .color(p.on_surface_variant),
                )
                .padding(20)
                .width(Length::Fill)
                .style(neumorphic::neu_inset(p, Radius::LG)),
            );
        } else {
            for item in &ov.courses {
                content = content.push(view_course_card(item, p));
            }
        }
    }

    scrollable(content.padding(iced::Padding {
        top: 0.0,
        right: 6.0,
        bottom: 20.0,
        left: 0.0,
    }))
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
}

fn view_pdf_draft_editor<'a>(draft: &'a PdfDraft, p: Palette) -> Element<'a, Message> {
    let mut col = column![
        row![
            column![
                text("Revisão Editável da Grade Extraída")
                    .size(TypeScale::TITLE_LARGE)
                    .font(TypeScale::bold_font())
                    .color(p.on_tertiary_container),
                text("Ajuste qualquer nome, sala, total de aulas ou horário antes de confirmar.")
                    .size(TypeScale::BODY_SMALL)
                    .color(p.on_tertiary_container),
            ]
            .spacing(2),
            Space::new().width(Length::Fill),
            button(text("+ Disciplina").size(TypeScale::LABEL_MEDIUM))
                .padding([8, 12])
                .style(neumorphic::tonal_button(p))
                .on_press(Message::PdfDraftAddCourse),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(12);

    for (cidx, course) in draft.timetable.courses.iter().enumerate() {
        let mut course_box = column![
            row![
                text_input("Código", &course.code)
                    .on_input(move |v| Message::PdfDraftCourseCode(cidx, v))
                    .width(Length::Fixed(100.0))
                    .padding(8)
                    .style(neumorphic::neu_text_input(p)),
                text_input("Nome da Disciplina", &course.name)
                    .on_input(move |v| Message::PdfDraftCourseName(cidx, v))
                    .padding(8)
                    .style(neumorphic::neu_text_input(p)),
                text_input("Sala", &course.room)
                    .on_input(move |v| Message::PdfDraftCourseRoom(cidx, v))
                    .width(Length::Fixed(100.0))
                    .padding(8)
                    .style(neumorphic::neu_text_input(p)),
                text_input("Aulas", &course.total_semester_classes.to_string())
                    .on_input(move |v| Message::PdfDraftCourseClasses(cidx, v))
                    .width(Length::Fixed(72.0))
                    .padding(8)
                    .style(neumorphic::neu_text_input(p)),
                button(text("Remover").size(TypeScale::LABEL_SMALL))
                    .padding([6, 10])
                    .style(neumorphic::danger_button(p))
                    .on_press(Message::PdfDraftRemoveCourse(cidx)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(8);

        for (sidx, sess) in course.sessions.iter().enumerate() {
            let mut wd_row = row![].spacing(4);
            for wd in 0..7u8 {
                wd_row = wd_row.push(
                    button(text(weekday_short_pt(wd)).size(TypeScale::LABEL_SMALL))
                        .padding([4, 7])
                        .style(neumorphic::chip_button(p, sess.weekday == wd))
                        .on_press(Message::PdfDraftSessionWeekday(cidx, sidx, wd)),
                );
            }

            course_box = course_box.push(
                row![
                    wd_row,
                    text_input("HH:MM", &sess.start_hhmm)
                        .on_input(move |v| Message::PdfDraftSessionStart(cidx, sidx, v))
                        .width(Length::Fixed(76.0))
                        .padding(6)
                        .style(neumorphic::neu_text_input(p)),
                    text("–").color(p.on_surface_variant),
                    text_input("HH:MM", &sess.end_hhmm)
                        .on_input(move |v| Message::PdfDraftSessionEnd(cidx, sidx, v))
                        .width(Length::Fixed(76.0))
                        .padding(6)
                        .style(neumorphic::neu_text_input(p)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }

        col = col.push(
            container(course_box)
                .padding(12)
                .width(Length::Fill)
                .style(neumorphic::neu_card(p)),
        );
    }

    col = col.push(
        row![
            button(
                text("Confirmar Grade Editada")
                    .size(TypeScale::LABEL_LARGE)
                    .font(TypeScale::bold_font())
            )
            .padding([10, 18])
            .style(neumorphic::primary_button(p))
            .on_press(Message::PdfDraftApprove),
            button(text("Descartar").size(TypeScale::LABEL_LARGE))
                .padding([10, 16])
                .style(neumorphic::danger_button(p))
                .on_press(Message::PdfDraftDiscard),
        ]
        .spacing(10),
    );

    container(col)
        .padding(20)
        .width(Length::Fill)
        .style(neumorphic::proposal_hero_card(p))
        .into()
}

fn view_course_card<'a>(item: &'a CourseWithBudget, p: Palette) -> Element<'a, Message> {
    let c = &item.course;
    let b = &item.budget;

    let meter_color = if b.remaining_safe == 0 {
        p.error
    } else if b.remaining_safe <= 2 {
        p.tertiary
    } else {
        p.secondary
    };

    let (badge_bg, badge_fg) = if b.remaining_safe == 0 {
        (p.error_container, p.on_error_container)
    } else if b.remaining_safe <= 2 {
        (p.tertiary_container, p.on_tertiary_container)
    } else {
        (p.secondary_container, p.on_secondary_container)
    };

    let sessions_str = item
        .sessions
        .iter()
        .map(|s| {
            format!(
                "{} {}–{}",
                weekday_short_pt(s.weekday),
                format_hhmm(s.start_minute),
                format_hhmm(s.end_minute)
            )
        })
        .collect::<Vec<_>>()
        .join("  •  ");

    let subtitle = if c.room.is_empty() {
        sessions_str
    } else {
        format!("Sala {}  •  {sessions_str}", c.room)
    };

    container(
        column![
            row![
                column![
                    row![
                        container(
                            text(if c.code.is_empty() { "AULA" } else { c.code.as_str() })
                                .size(TypeScale::LABEL_SMALL)
                                .font(TypeScale::mono_font())
                        )
                        .padding([3, 8])
                        .style(neumorphic::pill_badge(
                            p.surface_container_highest,
                            p.on_surface
                        )),
                        text(c.name.as_str())
                            .size(TypeScale::TITLE_MEDIUM)
                            .font(TypeScale::bold_font())
                            .color(p.on_surface),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                    text(subtitle)
                        .size(TypeScale::BODY_SMALL)
                        .color(p.on_surface_variant),
                ]
                .spacing(4),
                Space::new().width(Length::Fill),
                container(
                    text(format!(
                        "{}/{} faltas ({} seguras livres)",
                        b.used, b.max_absences, b.remaining_safe
                    ))
                    .size(TypeScale::LABEL_MEDIUM)
                    .font(TypeScale::mono_font())
                )
                .padding([5, 12])
                .style(neumorphic::pill_badge(badge_bg, badge_fg)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            AbsenceMeter::view(
                b.used,
                b.max_absences,
                c.safety_buffer_classes,
                p.surface_container_lowest,
                meter_color,
                p.outline,
            ),
        ]
        .spacing(12),
    )
    .padding(18)
    .width(Length::Fill)
    .style(neumorphic::neu_card(p))
    .into()
}
