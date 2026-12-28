use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Element, Length};

use crate::app::{ConnectionState, Message, RoutineApp};
use crate::config::DesktopConfig;
use crate::theme::neumorphic;
use crate::theme::{Palette, Radius, TypeScale};
use crate::widgets::icons::{IconKind, icon};

pub fn view<'a>(app: &'a RoutineApp, p: Palette) -> Element<'a, Message> {
    let (conn_dot, conn_status) = match &app.connection {
        ConnectionState::Connected => (p.success, "Conectado · REST + SSE ativo".to_string()),
        ConnectionState::Connecting => (p.tertiary, "Conectando ao servidor...".to_string()),
        ConnectionState::Disconnected(e) => (p.error, format!("Desconectado · {e}")),
    };

    let cfg_path = DesktopConfig::config_path()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "não disponível".to_string());

    let content = column![
        column![
            text("Ajustes")
                .size(TypeScale::HEADLINE_MEDIUM)
                .font(TypeScale::sans_bold())
                .color(p.on_surface),
            text("Conexão com o home server, aparência e alertas do sistema")
                .size(TypeScale::BODY_SMALL)
                .color(p.on_surface_variant),
        ]
        .spacing(4),
        container(
            column![
                row![
                    text("Servidor")
                        .size(TypeScale::TITLE_MEDIUM)
                        .font(TypeScale::sans_semibold()),
                    Space::new().width(Length::Fill),
                    row![
                        container(Space::new().width(8).height(8))
                            .style(neumorphic::pill_badge(conn_dot, conn_dot)),
                        text(conn_status)
                            .size(TypeScale::LABEL_MEDIUM)
                            .color(p.on_surface_variant),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .align_y(Alignment::Center),
                column![
                    text("Endereço (Tailscale ou rede local)")
                        .size(TypeScale::LABEL_MEDIUM)
                        .color(p.on_surface_variant),
                    text_input("http://100.x.y.z:8080", &app.settings_url)
                        .on_input(Message::SettingsUrlChanged)
                        .padding(11)
                        .style(neumorphic::neu_text_input(p)),
                ]
                .spacing(6),
                column![
                    text("Token Bearer (API_AUTH_TOKEN)")
                        .size(TypeScale::LABEL_MEDIUM)
                        .color(p.on_surface_variant),
                    text_input("seu-token-secreto", &app.settings_token)
                        .on_input(Message::SettingsTokenChanged)
                        .secure(true)
                        .padding(11)
                        .style(neumorphic::neu_text_input(p)),
                ]
                .spacing(6),
                row![
                    text(cfg_path)
                        .size(TypeScale::LABEL_SMALL)
                        .font(TypeScale::mono_regular())
                        .color(p.on_surface_variant),
                    Space::new().width(Length::Fill),
                    button(text("Testar").size(TypeScale::LABEL_LARGE))
                        .padding([10, 16])
                        .style(neumorphic::outlined_button(p))
                        .on_press(Message::TestConnection),
                    button(
                        row![
                            icon(IconKind::Check, 16.0, p.on_primary),
                            text("Salvar")
                                .size(TypeScale::LABEL_LARGE)
                                .font(TypeScale::sans_semibold()),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding([10, 20])
                    .style(neumorphic::filled_button(p))
                    .on_press(Message::SaveSettings),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            ]
            .spacing(16),
        )
        .padding(24)
        .width(Length::Fill)
        .style(neumorphic::neu_surface(p, Radius::LG_INCREASED)),
        container(
            column![
                text("Preferências")
                    .size(TypeScale::TITLE_MEDIUM)
                    .font(TypeScale::sans_semibold()),
                row![
                    column![
                        text("Aparência")
                            .size(TypeScale::BODY_MEDIUM)
                            .font(TypeScale::sans_medium()),
                        text(if app.config.dark_mode {
                            "Modo escuro ativo"
                        } else {
                            "Modo claro ativo"
                        })
                        .size(TypeScale::BODY_SMALL)
                        .color(p.on_surface_variant),
                    ]
                    .spacing(2),
                    Space::new().width(Length::Fill),
                    button(
                        row![
                            icon(
                                if app.config.dark_mode {
                                    IconKind::Sun
                                } else {
                                    IconKind::Moon
                                },
                                16.0,
                                p.on_secondary_container
                            ),
                            text(if app.config.dark_mode {
                                "Mudar para claro"
                            } else {
                                "Mudar para escuro"
                            })
                            .size(TypeScale::LABEL_MEDIUM)
                            .font(TypeScale::sans_medium()),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding([9, 16])
                    .style(neumorphic::tonal_button(p))
                    .on_press(Message::ToggleTheme),
                ]
                .align_y(Alignment::Center),
                container(Space::new().height(1))
                    .width(Length::Fill)
                    .style(neumorphic::hairline_divider(p)),
                row![
                    column![
                        text("Notificações Linux (D-Bus)")
                            .size(TypeScale::BODY_MEDIUM)
                            .font(TypeScale::sans_medium()),
                        text("Lembretes 15 minutos antes dos blocos e alertas de proposta")
                            .size(TypeScale::BODY_SMALL)
                            .color(p.on_surface_variant),
                    ]
                    .spacing(2),
                    Space::new().width(Length::Fill),
                    button(
                        text(if app.config.notifications_enabled {
                            "Ativadas"
                        } else {
                            "Silenciadas"
                        })
                        .size(TypeScale::LABEL_MEDIUM)
                        .font(TypeScale::sans_medium()),
                    )
                    .padding([8, 16])
                    .style(neumorphic::toggle_chip(p, app.config.notifications_enabled))
                    .on_press(Message::ToggleNotifications),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(16),
        )
        .padding(24)
        .width(Length::Fill)
        .style(neumorphic::tonal_card(p, Radius::LG_INCREASED)),
    ]
    .spacing(20)
    .width(Length::Fill);

    scrollable(
        container(content)
            .max_width(720.0)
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
