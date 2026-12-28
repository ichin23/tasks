use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Element, Length};
use routine_core::api::CourseWithBudget;
use routine_core::{ProposalPayload, format_hhmm};

use crate::app::{Message, PdfDraft, RoutineApp};
use crate::theme::neumorphic;
use crate::theme::{Palette, Radius, TypeScale};
use crate::views::weekday_short_pt;
use crate::widgets::AbsenceMeter;
use crate::widgets::icons::{IconKind, icon};

pub fn view<'a>(app: &'a RoutineApp, p: Palette) -> Element<'a, Message> {
    let header = column![
        text("Aulas & Faltas")
            .size(TypeScale::HEADLINE_MEDIUM)
            .font(TypeScale::sans_bold())
            .color(p.on_surface),
        text("Importe o PDF da grade horária e acompanhe o limite de 25% por disciplina")
            .size(TypeScale::BODY_SMALL)
            .color(p.on_surface_variant),
    ]
    .spacing(4);

    // Clean PDF drop/import surface with single high-emphasis Filled button
    let import_card = container(
        column![
            row![
                column![
                    text("Importar grade em PDF")
                        .size(TypeScale::TITLE_MEDIUM)
                        .font(TypeScale::sans_semibold())
                        .color(p.on_surface),
                    text("A IA extrai matérias, salas e horários para você revisar antes de salvar")
                        .size(TypeScale::BODY_SMALL)
                        .color(p.on_surface_variant),
                ]
                .spacing(2),
                Space::new().width(Length::Fill),
                button(
                    row![
                        icon(IconKind::Upload, 17.0, p.on_primary),
                        text(if app.pdf_uploading {
                            "Analisando..."
                        } else {
                            "Selecionar PDF"
                        })
                        .size(TypeScale::LABEL_LARGE)
                        .font(TypeScale::sans_semibold()),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([11, 20])
                .style(neumorphic::filled_button(p))
                .on_press(Message::PickPdfFile),
            ]
            .spacing(16)
            .align_y(Alignment::Center),
            text_input(
                "Dica opcional (ex.: 'Sou da turma A, ignorar optativas')",
                &app.pdf_hint
            )
            .on_input(Message::PdfHintChanged)
            .padding(11)
            .style(neumorphic::neu_text_input(p)),
        ]
        .spacing(14),
    )
    .padding(22)
    .width(Length::Fill)
    .style(neumorphic::neu_surface(p, Radius::LG_INCREASED));

    let mut content = column![header, import_card].spacing(22).width(Length::Fill);

    if let Some(draft) = &app.pdf_draft {
        content = content.push(view_pdf_draft_editor(draft, p));
    } else if let Some(ov) = &app.overview {
        for prop in &ov.pending_proposals {
            if matches!(prop.payload, ProposalPayload::PdfImport { .. }) {
                content = content.push(
                    container(
                        row![
                            column![
                                text("Grade PDF aguardando revisão")
                                    .size(TypeScale::TITLE_SMALL)
                                    .font(TypeScale::sans_bold())
                                    .color(p.on_tertiary_container),
                                text(prop.summary_pt.as_str())
                                    .size(TypeScale::BODY_SMALL)
                                    .color(p.on_tertiary_container),
                            ]
                            .spacing(4),
                            Space::new().width(Length::Fill),
                            button(
                                text("Revisar agora")
                                    .size(TypeScale::LABEL_LARGE)
                                    .font(TypeScale::sans_semibold()),
                            )
                            .padding([10, 18])
                            .style(neumorphic::filled_tertiary_button(p))
                            .on_press(Message::OpenPdfProposalEditor(prop.id)),
                        ]
                        .spacing(16)
                        .align_y(Alignment::Center),
                    )
                    .padding(20)
                    .width(Length::Fill)
                    .style(neumorphic::proposal_hero_card(p)),
                );
            }
        }
    }

    if let Some(ov) = &app.overview {
        content = content.push(
            text(format!("Disciplinas ativas ({})", ov.courses.len()))
                .size(TypeScale::TITLE_MEDIUM)
                .font(TypeScale::sans_semibold())
                .color(p.on_surface),
        );

        if ov.courses.is_empty() {
            content = content.push(
                container(
                    text("Nenhuma disciplina cadastrada. Envie o PDF acima ou mande pelo WhatsApp.")
                        .size(TypeScale::BODY_MEDIUM)
                        .color(p.on_surface_variant),
                )
                .padding([20, 22])
                .width(Length::Fill)
                .style(neumorphic::neu_inset(p, Radius::LG_INCREASED)),
            );
        } else {
            for item in &ov.courses {
                content = content.push(view_course_card(item, p));
            }
        }
    }

    scrollable(
        container(content)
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

fn view_pdf_draft_editor<'a>(draft: &'a PdfDraft, p: Palette) -> Element<'a, Message> {
    let mut col = column![
        row![
            column![
                text("Revisão da grade extraída")
                    .size(TypeScale::TITLE_LARGE)
                    .font(TypeScale::sans_bold())
                    .color(p.on_tertiary_container),
                text("Corrija qualquer nome, sala, total de aulas ou horário antes de salvar.")
                    .size(TypeScale::BODY_SMALL)
                    .color(p.on_tertiary_container),
            ]
            .spacing(2),
            Space::new().width(Length::Fill),
            button(
                row![
                    icon(IconKind::Plus, 15.0, p.on_tertiary_container),
                    text("Disciplina")
                        .size(TypeScale::LABEL_MEDIUM)
                        .font(TypeScale::sans_medium()),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([8, 14])
            .style(neumorphic::outlined_button(p))
            .on_press(Message::PdfDraftAddCourse),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(14);

    for (cidx, course) in draft.timetable.courses.iter().enumerate() {
        let mut course_box = column![
            row![
                text_input("Código", &course.code)
                    .on_input(move |v| Message::PdfDraftCourseCode(cidx, v))
                    .width(Length::Fixed(96.0))
                    .padding(9)
                    .style(neumorphic::neu_text_input(p)),
                text_input("Nome da disciplina", &course.name)
                    .on_input(move |v| Message::PdfDraftCourseName(cidx, v))
                    .padding(9)
                    .style(neumorphic::neu_text_input(p)),
                text_input("Sala", &course.room)
                    .on_input(move |v| Message::PdfDraftCourseRoom(cidx, v))
                    .width(Length::Fixed(96.0))
                    .padding(9)
                    .style(neumorphic::neu_text_input(p)),
                text_input("Aulas", &course.total_semester_classes.to_string())
                    .on_input(move |v| Message::PdfDraftCourseClasses(cidx, v))
                    .width(Length::Fixed(70.0))
                    .padding(9)
                    .style(neumorphic::neu_text_input(p)),
                button(icon(IconKind::Trash, 16.0, p.error))
                    .padding(8)
                    .style(neumorphic::icon_button(p, Some(p.error)))
                    .on_press(Message::PdfDraftRemoveCourse(cidx)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(10);

        for (sidx, sess) in course.sessions.iter().enumerate() {
            let mut wd_row = row![].spacing(4);
            // Display Sunday first (6 = Sun, 0 = Mon .. 5 = Sat in backend convention)
            for wd in [6u8, 0, 1, 2, 3, 4, 5] {
                wd_row = wd_row.push(
                    button(text(weekday_short_pt(wd)).size(TypeScale::LABEL_SMALL))
                        .padding([5, 8])
                        .style(neumorphic::toggle_chip(p, sess.weekday == wd))
                        .on_press(Message::PdfDraftSessionWeekday(cidx, sidx, wd)),
                );
            }

            course_box = course_box.push(
                row![
                    wd_row,
                    text_input("HH:MM", &sess.start_hhmm)
                        .on_input(move |v| Message::PdfDraftSessionStart(cidx, sidx, v))
                        .width(Length::Fixed(76.0))
                        .padding(7)
                        .style(neumorphic::neu_text_input(p)),
                    text("–").color(p.on_surface_variant),
                    text_input("HH:MM", &sess.end_hhmm)
                        .on_input(move |v| Message::PdfDraftSessionEnd(cidx, sidx, v))
                        .width(Length::Fixed(76.0))
                        .padding(7)
                        .style(neumorphic::neu_text_input(p)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }

        col = col
            .push(
                container(Space::new().height(1))
                    .width(Length::Fill)
                    .style(neumorphic::hairline_divider(p)),
            )
            .push(course_box);
    }

    col = col.push(
        row![
            Space::new().width(Length::Fill),
            button(text("Descartar").size(TypeScale::LABEL_LARGE))
                .padding([10, 16])
                .style(neumorphic::text_button(p, p.on_tertiary_container))
                .on_press(Message::PdfDraftDiscard),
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
            .on_press(Message::PdfDraftApprove),
        ]
        .spacing(8),
    );

    container(col)
        .padding(22)
        .width(Length::Fill)
        .style(neumorphic::proposal_hero_card(p))
        .into()
}

fn view_course_card<'a>(item: &'a CourseWithBudget, p: Palette) -> Element<'a, Message> {
    let c = &item.course;
    let b = &item.budget;

    let (meter_color, badge_bg, badge_fg) = if b.remaining_safe == 0 {
        (p.error, p.error_container, p.on_error_container)
    } else if b.remaining_safe <= 3 {
        (p.tertiary, p.tertiary_container, p.on_tertiary_container)
    } else {
        (p.secondary, p.secondary_container, p.on_secondary_container)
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
        .join("  ·  ");

    let subtitle = if c.room.is_empty() {
        sessions_str
    } else {
        format!("Sala {}  ·  {sessions_str}", c.room)
    };

    container(
        column![
            row![
                column![
                    row![
                        container(
                            text(if c.code.is_empty() {
                                "AULA"
                            } else {
                                c.code.as_str()
                            })
                            .size(TypeScale::LABEL_SMALL)
                            .font(TypeScale::mono_semibold()),
                        )
                        .padding([3, 9])
                        .style(neumorphic::pill_badge(
                            p.surface_container_highest,
                            p.on_surface_variant
                        )),
                        text(c.name.as_str())
                            .size(TypeScale::TITLE_MEDIUM)
                            .font(TypeScale::sans_bold())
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
                        "{}/{}  ·  {} seguras",
                        b.used, b.max_absences, b.remaining_safe
                    ))
                    .size(TypeScale::LABEL_MEDIUM)
                    .font(TypeScale::mono_semibold()),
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
        .spacing(14),
    )
    .padding(20)
    .width(Length::Fill)
    .style(neumorphic::tonal_card(p, Radius::LG_INCREASED))
    .into()
}
