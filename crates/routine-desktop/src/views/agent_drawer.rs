use chrono::Local;
use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Element, Length};

use crate::app::{Message, RoutineApp};
use crate::theme::neumorphic;
use crate::theme::{Palette, Radius, TypeScale};
use crate::widgets::icons::{IconKind, icon, icon_styled};

pub fn view<'a>(app: &'a RoutineApp, p: Palette, width: f32) -> Element<'a, Message> {
    let header = row![
        icon_styled(IconKind::Sparkle, 20.0, p.primary, true),
        column![
            text("Agente")
                .size(TypeScale::TITLE_MEDIUM)
                .font(TypeScale::sans_bold())
                .color(p.on_surface),
            text("Sincronizado com o WhatsApp")
                .size(TypeScale::LABEL_SMALL)
                .color(p.on_surface_variant),
        ]
        .spacing(1),
        Space::new().width(Length::Fill),
        button(icon(IconKind::Close, 18.0, p.on_surface_variant))
            .padding(8)
            .style(neumorphic::icon_button(p, None))
            .on_press(Message::ToggleDrawer),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    // Zero-LLM quick deterministic commands
    let quick_chips = row![
        quick_chip("hoje", p),
        quick_chip("faltas", p),
        quick_chip("replanejar", p),
        quick_chip("desfazer", p),
    ]
    .spacing(6);

    let mut feed = column![].spacing(12).width(Length::Fill);

    if app.chat_messages.is_empty() {
        feed = feed.push(
            container(
                column![
                    text("Como posso organizar seu dia?")
                        .size(TypeScale::TITLE_SMALL)
                        .font(TypeScale::sans_semibold())
                        .color(p.on_surface),
                    text("Relate atrasos, peça para dividir o TCC, encaixe a academia ou use os atalhos acima sem gastar tokens.")
                        .size(TypeScale::BODY_SMALL)
                        .color(p.on_surface_variant),
                ]
                .spacing(6),
            )
            .padding(16)
            .width(Length::Fill)
            .style(neumorphic::neu_inset(p, Radius::LG)),
        );
    } else {
        for msg in &app.chat_messages {
            let is_user = msg.role == "user";
            let source_label = match msg.source.as_str() {
                "agent_whatsapp" => "WhatsApp",
                "agent_desktop" => "Desktop",
                "agent_mobile" => "Mobile",
                _ => "Sistema",
            };
            let ts = msg
                .created_at
                .with_timezone(&Local)
                .format("%H:%M")
                .to_string();

            let bubble_body = container(
                text(msg.content.as_str())
                    .size(TypeScale::BODY_SMALL)
                    .color(if is_user {
                        p.on_primary_container
                    } else {
                        p.on_surface
                    }),
            )
            .padding([11, 15])
            .max_width(290.0)
            .style(neumorphic::chat_bubble(p, is_user));

            let meta = text(format!("{source_label} · {ts}"))
                .size(10.5)
                .font(TypeScale::mono_regular())
                .color(p.on_surface_variant);

            let aligned: Element<'a, Message> = if is_user {
                row![
                    Space::new().width(Length::Fill),
                    column![bubble_body, meta]
                        .spacing(4)
                        .align_x(Alignment::End),
                ]
                .into()
            } else {
                row![
                    column![bubble_body, meta]
                        .spacing(4)
                        .align_x(Alignment::Start),
                    Space::new().width(Length::Fill),
                ]
                .into()
            };

            feed = feed.push(aligned);
        }
    }

    if app.chat_busy {
        feed = feed.push(
            container(
                row![
                    icon(IconKind::Sparkle, 14.0, p.primary),
                    text("Recalculando...")
                        .size(TypeScale::BODY_SMALL)
                        .color(p.primary),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([8, 12])
            .style(neumorphic::pill_badge(
                p.surface_container_high,
                p.primary,
            )),
        );
    }

    // Pill floating inset composer with circular send icon button
    let composer = container(
        row![
            text_input("Fale com seu agente...", &app.chat_input)
                .on_input(Message::ChatInputChanged)
                .on_submit(Message::SendChat)
                .padding([10, 12])
                .style(neumorphic::seamless_text_input(p)),
            button(icon(IconKind::Send, 18.0, p.on_primary))
                .padding(9)
                .style(neumorphic::filled_button(p))
                .on_press_maybe(if app.chat_input.trim().is_empty() || app.chat_busy {
                    None
                } else {
                    Some(Message::SendChat)
                }),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([5, 6])
    .width(Length::Fill)
    .style(neumorphic::neu_inset(p, Radius::XL));

    container(
        column![
            header,
            quick_chips,
            container(Space::new().height(1))
                .width(Length::Fill)
                .style(neumorphic::hairline_divider(p)),
            scrollable(feed.padding(iced::Padding {
                top: 4.0,
                right: 6.0,
                bottom: 8.0,
                left: 0.0,
            }))
            .id(crate::app::CHAT_SCROLL_ID)
            .anchor_bottom()
            .height(Length::Fill)
            .width(Length::Fill),
            composer,
        ]
        .spacing(12)
        .height(Length::Fill),
    )
    .width(Length::Fixed(width))
    .height(Length::Fill)
    .padding(18)
    .style(neumorphic::drawer_surface(p))
    .into()
}

fn quick_chip<'a>(cmd: &'static str, p: Palette) -> Element<'a, Message> {
    button(
        text(cmd)
            .size(TypeScale::LABEL_SMALL)
            .font(TypeScale::sans_medium()),
    )
    .padding([5, 11])
    .style(neumorphic::toggle_chip(p, false))
    .on_press(Message::SendQuickPrompt(cmd.to_string()))
    .into()
}
