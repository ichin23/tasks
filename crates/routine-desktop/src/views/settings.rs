use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Element, Length};

use crate::app::{ConnectionState, Message, RoutineApp};
use crate::config::DesktopConfig;
use crate::theme::neumorphic;
use crate::theme::{Palette, TypeScale};

pub fn view<'a>(app: &'a RoutineApp, p: Palette) -> Element<'a, Message> {
    let conn_status = match &app.connection {
        ConnectionState::Connected => "Conectado (REST + SSE ativo)".to_string(),
        ConnectionState::Connecting => "Conectando ao servidor...".to_string(),
        ConnectionState::Disconnected(e) => format!("Desconectado: {e}"),
    };

    let cfg_path = DesktopConfig::config_path()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "não disponível".to_string());

    let content = column![
        column![
            text("Configurações")
                .size(TypeScale::HEADLINE_MEDIUM)
                .font(TypeScale::medium_font())
                .color(p.on_surface),
            text("Conecte o desktop ao seu notebook home server via rede local ou Tailscale")
                .size(TypeScale::BODY_SMALL)
                .color(p.on_surface_variant),
        ]
        .spacing(2),
        container(
            column![
                text("Conexão com o Servidor")
                    .size(TypeScale::TITLE_MEDIUM)
                    .font(TypeScale::bold_font()),
                text(format!("Status: {conn_status}"))
                    .size(TypeScale::BODY_SMALL)
                    .color(p.on_surface_variant),
                column![
                    text("URL do Servidor (ex.: http://100.x.y.z:8080 ou http://127.0.0.1:8080)")
                        .size(TypeScale::LABEL_MEDIUM)
                        .color(p.on_surface_variant),
                    text_input("http://127.0.0.1:8080", &app.settings_url)
                        .on_input(Message::SettingsUrlChanged)
                        .padding(10)
                        .style(neumorphic::neu_text_input(p)),
                ]
                .spacing(6),
                column![
                    text("Token Bearer (API_AUTH_TOKEN do .env do servidor)")
                        .size(TypeScale::LABEL_MEDIUM)
                        .color(p.on_surface_variant),
                    text_input("seu-token-secreto", &app.settings_token)
                        .on_input(Message::SettingsTokenChanged)
                        .secure(true)
                        .padding(10)
                        .style(neumorphic::neu_text_input(p)),
                ]
                .spacing(6),
                row![
                    button(
                        text("Salvar & Reconectar")
                            .size(TypeScale::LABEL_LARGE)
                            .font(TypeScale::bold_font())
                    )
                    .padding([10, 18])
                    .style(neumorphic::primary_button(p))
                    .on_press(Message::SaveSettings),
                    button(text("Testar Conexão").size(TypeScale::LABEL_LARGE))
                        .padding([10, 16])
                        .style(neumorphic::tonal_button(p))
                        .on_press(Message::TestConnection),
                ]
                .spacing(10),
                text(format!("Arquivo de configuração: {cfg_path}"))
                    .size(TypeScale::LABEL_SMALL)
                    .font(TypeScale::mono_font())
                    .color(p.on_surface_variant),
            ]
            .spacing(14),
        )
        .padding(20)
        .width(Length::Fill)
        .style(neumorphic::neu_card(p)),
        container(
            column![
                text("Aparência & Notificações Linux")
                    .size(TypeScale::TITLE_MEDIUM)
                    .font(TypeScale::bold_font()),
                row![
                    column![
                        text("Esquema de Cores (M3 Expressive + Neomorfismo)")
                            .size(TypeScale::BODY_MEDIUM),
                        text(if app.config.dark_mode {
                            "Modo Escuro suave ativo"
                        } else {
                            "Modo Claro ativo"
                        })
                        .size(TypeScale::BODY_SMALL)
                        .color(p.on_surface_variant),
                    ]
                    .spacing(2),
                    Space::new().width(Length::Fill),
                    button(
                        text(if app.config.dark_mode {
                            "Mudar para Claro"
                        } else {
                            "Mudar para Escuro"
                        })
                        .size(TypeScale::LABEL_MEDIUM)
                    )
                    .padding([8, 14])
                    .style(neumorphic::tonal_button(p))
                    .on_press(Message::ToggleTheme),
                ]
                .align_y(Alignment::Center),
                row![
                    column![
                        text("Notificações Nativas D-Bus (Lembretes 15 min antes & Propostas)")
                            .size(TypeScale::BODY_MEDIUM),
                        text(if app.config.notifications_enabled {
                            "Ativadas"
                        } else {
                            "Silenciadas no desktop"
                        })
                        .size(TypeScale::BODY_SMALL)
                        .color(p.on_surface_variant),
                    ]
                    .spacing(2),
                    Space::new().width(Length::Fill),
                    button(
                        text(if app.config.notifications_enabled {
                            "Desativar"
                        } else {
                            "Ativar"
                        })
                        .size(TypeScale::LABEL_MEDIUM)
                    )
                    .padding([8, 14])
                    .style(neumorphic::chip_button(p, app.config.notifications_enabled))
                    .on_press(Message::ToggleNotifications),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(14),
        )
        .padding(20)
        .width(Length::Fill)
        .style(neumorphic::neu_card(p)),
    ]
    .spacing(18)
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
