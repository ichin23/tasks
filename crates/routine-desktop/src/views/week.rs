use chrono::{Datelike, Duration as ChronoDuration, Local};
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Alignment, Element, Length};
use routine_core::{BlockKind, BlockStatus, TimeBlock};

use crate::app::{Message, RoutineApp};
use crate::theme::neumorphic;
use crate::theme::{Palette, Radius, TypeScale};
use crate::views::{block_colors, block_kind_label, weekday_short_pt};

pub fn view<'a>(app: &'a RoutineApp, p: Palette) -> Element<'a, Message> {
    let today_local = app.now_utc.with_timezone(&Local).date_naive();

    let header = row![
        column![
            text("Semana")
                .size(TypeScale::HEADLINE_MEDIUM)
                .font(TypeScale::medium_font())
                .color(p.on_surface),
            text("Próximos 7 dias • clique em qualquer aula para marcar como prova / obrigatória")
                .size(TypeScale::BODY_SMALL)
                .color(p.on_surface_variant),
        ]
        .spacing(2),
        Space::new().width(Length::Fill),
        button(
            text(if app.show_sleep_in_week {
                "Ocultar Sono"
            } else {
                "Mostrar Sono"
            })
            .size(TypeScale::LABEL_MEDIUM)
        )
        .padding([8, 14])
        .style(neumorphic::chip_button(p, app.show_sleep_in_week))
        .on_press(Message::ToggleShowSleep),
        button(text("Desfazer").size(TypeScale::LABEL_LARGE))
            .padding([8, 14])
            .style(neumorphic::tonal_button(p))
            .on_press(Message::TriggerUndo),
        button(
            text("Replanejar")
                .size(TypeScale::LABEL_LARGE)
                .font(TypeScale::bold_font())
        )
        .padding([8, 16])
        .style(neumorphic::primary_button(p))
        .on_press(Message::TriggerReschedule),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let legend = row![
        legend_pill("Tarefa / TCC", BlockKind::Task, p),
        legend_pill("Hábito / Academia", BlockKind::Habit, p),
        legend_pill("Aula", BlockKind::Class, p),
        legend_pill("Trabalho", BlockKind::Work, p),
        legend_pill("Pessoal", BlockKind::Personal, p),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut days_row = row![].spacing(10).width(Length::Fill);

    for offset in 0..7i64 {
        let day_date = today_local + ChronoDuration::days(offset);
        let wd_idx = day_date.weekday().num_days_from_monday() as u8;
        let is_today = offset == 0;

        let mut day_blocks: Vec<&TimeBlock> = app
            .overview
            .as_ref()
            .map(|ov| {
                ov.blocks
                    .iter()
                    .filter(|b| {
                        let d = b.start_at.with_timezone(&Local).date_naive();
                        d == day_date
                            && (app.show_sleep_in_week || b.kind != BlockKind::Sleep)
                    })
                    .collect()
            })
            .unwrap_or_default();
        day_blocks.sort_by_key(|b| b.start_at);

        let day_title = format!("{} {}", weekday_short_pt(wd_idx), day_date.format("%d/%m"));
        let mut day_col = column![
            row![
                text(day_title)
                    .size(TypeScale::TITLE_SMALL)
                    .font(TypeScale::bold_font())
                    .color(if is_today { p.primary } else { p.on_surface }),
                Space::new().width(Length::Fill),
                text(format!("{}", day_blocks.len()))
                    .size(TypeScale::LABEL_SMALL)
                    .font(TypeScale::mono_font())
                    .color(p.on_surface_variant),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(8)
        .width(Length::Fill);

        if day_blocks.is_empty() {
            day_col = day_col.push(
                container(
                    text("Livre")
                        .size(TypeScale::BODY_SMALL)
                        .color(p.on_surface_variant),
                )
                .padding(12)
                .width(Length::Fill)
                .style(neumorphic::neu_inset(
                    p,
                    Radius::optical_inner(Radius::LG_INCREASED, 10.0),
                )),
            );
        } else {
            for blk in day_blocks {
                day_col = day_col.push(view_week_block(blk, p));
            }
        }

        let card = if is_today {
            container(day_col)
                .padding(10)
                .width(Length::FillPortion(1))
                .style(neumorphic::neu_card_high(p))
        } else {
            container(day_col)
                .padding(10)
                .width(Length::FillPortion(1))
                .style(neumorphic::neu_card(p))
        };

        days_row = days_row.push(card);
    }

    let content = column![header, legend, days_row]
        .spacing(16)
        .width(Length::Fill);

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

fn view_week_block<'a>(blk: &'a TimeBlock, p: Palette) -> Element<'a, Message> {
    let (bg, fg, accent) = block_colors(blk.kind, p);
    let inner_radius = Radius::optical_inner(Radius::LG_INCREASED, 10.0);
    let range = RoutineApp::format_local_range(blk.start_at, blk.end_at);

    let mut meta = block_kind_label(blk.kind).to_string();
    if blk.is_skipped {
        meta.push_str(" • FALTA");
    } else if blk.is_locked && blk.kind == BlockKind::Class {
        meta.push_str(" • PROVA");
    } else if blk.status == BlockStatus::Completed {
        meta.push_str(" • OK");
    }

    let mut inner = column![
        text(range)
            .size(TypeScale::LABEL_SMALL)
            .font(TypeScale::mono_font())
            .color(fg),
        text(blk.title.as_str())
            .size(TypeScale::BODY_SMALL)
            .font(TypeScale::bold_font())
            .color(fg),
        text(meta)
            .size(TypeScale::LABEL_SMALL)
            .color(fg),
    ]
    .spacing(3)
    .width(Length::Fill);

    if blk.kind == BlockKind::Class && !blk.is_skipped {
        let lock_text = if blk.is_locked { "Destravar" } else { "Travar Prova" };
        inner = inner.push(
            button(text(lock_text).size(TypeScale::LABEL_SMALL))
                .padding([3, 8])
                .style(neumorphic::tonal_button(p))
                .on_press(Message::ToggleBlockLock(blk.id, !blk.is_locked)),
        );
    }

    container(inner)
        .padding([8, 10])
        .width(Length::Fill)
        .style(neumorphic::block_tile(bg, fg, accent, inner_radius))
        .into()
}

fn legend_pill<'a>(label: &'static str, kind: BlockKind, p: Palette) -> Element<'a, Message> {
    let (bg, fg, _) = block_colors(kind, p);
    container(
        text(label)
            .size(TypeScale::LABEL_SMALL)
            .font(TypeScale::bold_font()),
    )
    .padding([4, 10])
    .style(neumorphic::pill_badge(bg, fg))
    .into()
}
