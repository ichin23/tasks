use chrono::Local;
use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Element, Length};

use crate::app::{Message, RoutineApp};
use crate::theme::neumorphic;
use crate::theme::{Palette, Radius, TypeScale};

pub fn view<'a>(app: &'a RoutineApp, p: Palette, width: f32) -> Element<'a, Message> {
    let header = row![
        column![
            text("Agente Pessoal")
                .size(TypeScale::TITLE_MEDIUM)
                .font(TypeScale::bold_font())
                .color(p.on_surface),
            text("Mesmo histórico do WhatsApp")
                .size(TypeScale::LABEL_SMALL)
                .color(p.on_surface_variant),
        ]
        .spacing(2),
        Space::new().width(Length::Fill),
        button(text("Fechar").size(TypeScale::LABEL_SMALL))
            .padding([5, 10])
            .style(neumorphic::tonal_button(p))
            .on_press(Message::ToggleDrawer),
    ]
    .align_y(Alignment::Center);

    // Zero-LLM quick deterministic commands
    let quick_chips = row![
        quick_chip("hoje", p),
        quick_chip("faltas", p),
        quick_chip("replanejar", p),
        quick_chip("desfazer", p),
    ]
    .spacing(6);

    let mut feed = column![].spacing(10).width(Length::Fill);

    if app.chat_messages.is_empty() {
        feed = feed.push(
            container(
                text("Converse naturalmente: adicione tarefas do TCC, relate atrasos, peça para encaixar academia ou diga 'hoje' / 'faltas' sem gastar tokens de IA.")
                    .size(TypeScale::BODY_SMALL)
                    .color(p.on_surface_variant),
            )
            .padding(14)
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
            let ts = msg.created_at.with_timezone(&Local).format("%H:%M").to_string();

            let bubble = container(
                column![
                    row![
                        text(if is_user { "Você" } else { "Agente" })
                            .size(TypeScale::LABEL_SMALL)
                            .font(TypeScale::bold_font()),
                        Space::new().width(Length::Fill),
                        text(format!("{source_label} • {ts}"))
                            .size(TypeScale::LABEL_SMALL)
                            .font(TypeScale::mono_font())
                            .color(p.on_surface_variant),
                    ],
                    text(msg.content.as_str()).size(TypeScale::BODY_SMALL),
                ]
                .spacing(6),
            )
            .padding([10, 14])
            .width(Length::Fill)
            .style(neumorphic::chat_bubble(p, is_user));

            feed = feed.push(bubble);
        }
    }

    if app.chat_busy {
        feed = feed.push(
            container(
                text("Agente pensando e recalculando...")
                    .size(TypeScale::BODY_SMALL)
                    .color(p.primary),
            )
            .padding([8, 12])
            .width(Length::Fill)
            .style(neumorphic::neu_inset(p, Radius::MD)),
        );
    }

    let input_tray = container(
        row![
            text_input("Fale com seu agente...", &app.chat_input)
                .on_input(Message::ChatInputChanged)
                .on_submit(Message::SendChat)
                .padding(10)
                .style(neumorphic::neu_text_input(p)),
            button(
                text("Enviar")
                    .size(TypeScale::LABEL_MEDIUM)
                    .font(TypeScale::bold_font())
            )
            .padding([10, 14])
            .style(neumorphic::primary_button(p))
            .on_press(Message::SendChat),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding(8)
    .width(Length::Fill)
    .style(neumorphic::neu_inset(p, Radius::LG_INCREASED));

    container(
        column![
            header,
            quick_chips,
            scrollable(feed.padding(iced::Padding {
                top: 4.0,
                right: 6.0,
                bottom: 4.0,
                left: 0.0,
            }))
                .height(Length::Fill)
                .width(Length::Fill),
            input_tray,
        ]
        .spacing(12)
        .height(Length::Fill),
    )
    .width(Length::Fixed(width))
    .height(Length::Fill)
    .padding(16)
    .style(neumorphic::drawer_surface(p))
    .into()
}

fn quick_chip<'a>(cmd: &'static str, p: Palette) -> Element<'a, Message> {
    button(
        text(cmd)
            .size(TypeScale::LABEL_SMALL)
            .font(TypeScale::bold_font()),
    )
    .padding([5, 10])
    .style(neumorphic::chip_button(p, false))
    .on_press(Message::SendQuickPrompt(cmd.to_string()))
    .into()
}
