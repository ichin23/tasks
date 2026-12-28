use chrono::{Datelike, Duration as ChronoDuration, Local};
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Alignment, Element, Length};
use routine_core::{BlockKind, BlockStatus, TimeBlock};

use crate::app::{Message, RoutineApp};
use crate::theme::neumorphic;
use crate::theme::{Palette, Radius, TypeScale};
use crate::views::{block_colors, weekday_short_pt};
use crate::widgets::icons::{IconKind, icon};

pub fn view<'a>(app: &'a RoutineApp, p: Palette) -> Element<'a, Message> {
    let today_local = app.now_utc.with_timezone(&Local).date_naive();
    let days_since_sunday = today_local.weekday().num_days_from_sunday() as i64;
    let week_start =
        today_local - ChronoDuration::days(days_since_sunday) + ChronoDuration::weeks(app.week_offset);
    let week_end = week_start + ChronoDuration::days(6);

    let week_range_label = format!(
        "{} – {}  ·  use o cadeado nas aulas para marcar prova",
        week_start.format("%d/%m"),
        week_end.format("%d/%m")
    );

    let mut nav_controls = row![
        button(icon(IconKind::ChevronLeft, 18.0, p.on_surface_variant))
            .padding(8)
            .style(neumorphic::icon_button(p, None))
            .on_press(Message::ShiftWeek(-1)),
        button(icon(IconKind::ChevronRight, 18.0, p.on_surface_variant))
            .padding(8)
            .style(neumorphic::icon_button(p, None))
            .on_press(Message::ShiftWeek(1)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if app.week_offset != 0 {
        nav_controls = nav_controls.push(
            button(
                text("Esta semana")
                    .size(TypeScale::LABEL_MEDIUM)
                    .font(TypeScale::sans_medium()),
            )
            .padding([7, 12])
            .style(neumorphic::text_button(p, p.primary))
            .on_press(Message::ResetWeek),
        );
    }

    let header = row![
        column![
            text("Semana")
                .size(TypeScale::HEADLINE_MEDIUM)
                .font(TypeScale::sans_bold())
                .color(p.on_surface),
            text(week_range_label)
                .size(TypeScale::BODY_SMALL)
                .color(p.on_surface_variant),
        ]
        .spacing(4),
        Space::new().width(Length::Fill),
        nav_controls,
        button(
            if app.show_sleep_in_week {
                row![
                    icon(IconKind::Check, 14.0, p.on_secondary_container),
                    text("Sono")
                        .size(TypeScale::LABEL_MEDIUM)
                        .font(TypeScale::sans_semibold()),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
            } else {
                row![
                    text("Sono")
                        .size(TypeScale::LABEL_MEDIUM)
                        .font(TypeScale::sans_medium()),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
            },
        )
        .padding([8, 14])
        .style(neumorphic::toggle_chip(p, app.show_sleep_in_week))
        .on_press(Message::ToggleShowSleep),
        button(icon(IconKind::Undo, 18.0, p.on_surface_variant))
            .padding(10)
            .style(neumorphic::icon_button(p, None))
            .on_press(Message::TriggerUndo),
        button(
            row![
                icon(IconKind::Refresh, 16.0, p.on_primary),
                text("Replanejar")
                    .size(TypeScale::LABEL_LARGE)
                    .font(TypeScale::sans_semibold()),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([10, 18])
        .style(neumorphic::filled_button(p))
        .on_press(Message::TriggerReschedule),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let legend = row![
        legend_dot("Tarefa", p.primary, p),
        legend_dot("Hábito", p.secondary, p),
        legend_dot("Aula", p.tertiary, p),
        legend_dot("Trabalho", p.outline, p),
    ]
    .spacing(18)
    .align_y(Alignment::Center);

    let mut days_row = row![].spacing(10).width(Length::Fill);

    // Sunday (0) -> Saturday (6)
    for offset in 0..7i64 {
        let day_date = week_start + ChronoDuration::days(offset);
        let wd_idx = day_date.weekday().num_days_from_monday() as u8;
        let is_today = day_date == today_local;

        let mut day_blocks: Vec<&TimeBlock> = app
            .overview
            .as_ref()
            .map(|ov| {
                ov.blocks
                    .iter()
                    .filter(|b| {
                        let d = b.start_at.with_timezone(&Local).date_naive();
                        d == day_date && (app.show_sleep_in_week || b.kind != BlockKind::Sleep)
                    })
                    .collect()
            })
            .unwrap_or_default();
        day_blocks.sort_by_key(|b| b.start_at);

        let day_num_badge = container(
            text(day_date.day().to_string())
                .size(TypeScale::LABEL_LARGE)
                .font(TypeScale::mono_semibold()),
        )
        .width(Length::Fixed(30.0))
        .height(Length::Fixed(30.0))
        .center_x(Length::Fixed(30.0))
        .center_y(Length::Fixed(30.0))
        .style(if is_today {
            neumorphic::pill_badge(p.primary, p.on_primary)
        } else {
            neumorphic::pill_badge(iced::Color::TRANSPARENT, p.on_surface)
        });

        let mut day_col = column![
            column![
                text(weekday_short_pt(wd_idx))
                    .size(TypeScale::LABEL_SMALL)
                    .font(TypeScale::sans_medium())
                    .color(if is_today {
                        p.primary
                    } else {
                        p.on_surface_variant
                    }),
                day_num_badge,
            ]
            .spacing(4)
            .align_x(Alignment::Center)
            .width(Length::Fill),
            container(Space::new().height(1))
                .width(Length::Fill)
                .style(neumorphic::hairline_divider(p)),
        ]
        .spacing(10)
        .width(Length::Fill);

        if day_blocks.is_empty() {
            day_col = day_col.push(
                container(
                    text("Livre")
                        .size(TypeScale::LABEL_SMALL)
                        .color(p.on_surface_variant),
                )
                .padding([16, 8])
                .center_x(Length::Fill),
            );
        } else {
            for blk in day_blocks {
                day_col = day_col.push(view_week_block(blk, p));
            }
        }

        let col_card = if is_today {
            container(day_col)
                .padding([14, 10])
                .width(Length::FillPortion(1))
                .style(neumorphic::neu_surface(p, Radius::LG_INCREASED))
        } else {
            container(day_col)
                .padding([14, 10])
                .width(Length::FillPortion(1))
                .style(neumorphic::tonal_card(p, Radius::LG_INCREASED))
        };

        days_row = days_row.push(col_card);
    }

    let content = column![header, legend, days_row]
        .spacing(18)
        .width(Length::Fill);

    scrollable(content.padding(iced::Padding {
        top: 0.0,
        right: 8.0,
        bottom: 24.0,
        left: 0.0,
    }))
    .height(Length::Fill)
    .width(Length::Fill)
    .into()
}

fn view_week_block<'a>(blk: &'a TimeBlock, p: Palette) -> Element<'a, Message> {
    let (bg, fg, _) = block_colors(blk.kind, p);
    let inner_radius = Radius::optical_inner(Radius::LG_INCREASED, 10.0);
    let range = blk.start_at.with_timezone(&Local).format("%H:%M").to_string();

    let mut top = row![
        text(range)
            .size(TypeScale::LABEL_SMALL)
            .font(TypeScale::mono_semibold())
            .color(fg),
        Space::new().width(Length::Fill),
    ]
    .align_y(Alignment::Center);

    if matches!(blk.kind, BlockKind::Class | BlockKind::Task | BlockKind::Personal) && !blk.is_skipped {
        let icon_kind = if blk.is_locked {
            IconKind::Lock
        } else {
            IconKind::Unlock
        };
        top = top.push(
            button(icon(icon_kind, 13.0, fg))
                .padding(3)
                .style(neumorphic::icon_button(p, Some(fg)))
                .on_press(Message::ToggleBlockLock(blk.id, !blk.is_locked)),
        );
    } else if blk.status == BlockStatus::Completed {
        top = top.push(icon(IconKind::Check, 13.0, fg));
    }

    let card_bg = if blk.is_skipped {
        p.surface_container_lowest
    } else {
        bg
    };

    container(
        column![
            top,
            text(blk.title.as_str())
                .size(TypeScale::BODY_SMALL)
                .font(TypeScale::sans_medium())
                .color(if blk.is_skipped {
                    p.on_surface_variant
                } else {
                    fg
                }),
        ]
        .spacing(4)
        .width(Length::Fill),
    )
    .padding([9, 10])
    .width(Length::Fill)
    .style(neumorphic::block_surface(card_bg, fg, inner_radius))
    .into()
}

fn legend_dot<'a>(
    label: &'static str,
    dot_color: iced::Color,
    p: Palette,
) -> Element<'a, Message> {
    row![
        container(Space::new().width(8).height(8))
            .style(neumorphic::pill_badge(dot_color, dot_color)),
        text(label)
            .size(TypeScale::LABEL_MEDIUM)
            .color(p.on_surface_variant),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}
