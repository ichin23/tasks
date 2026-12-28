mod app;
mod client;
mod config;
mod theme;
mod views;
mod widgets;

use app::RoutineApp;
use iced::Size;
use theme::palette::{
    FONT_MONO_REGULAR, FONT_MONO_SEMIBOLD, FONT_SANS_BOLD, FONT_SANS_MEDIUM, FONT_SANS_REGULAR,
    FONT_SANS_SEMIBOLD, TypeScale,
};

fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "routine_desktop=info".into()),
        )
        .init();

    iced::application(RoutineApp::boot, RoutineApp::update, RoutineApp::view)
        .title(RoutineApp::title)
        .theme(RoutineApp::theme)
        .subscription(RoutineApp::subscription)
        .font(FONT_SANS_REGULAR)
        .font(FONT_SANS_MEDIUM)
        .font(FONT_SANS_SEMIBOLD)
        .font(FONT_SANS_BOLD)
        .font(FONT_MONO_REGULAR)
        .font(FONT_MONO_SEMIBOLD)
        .default_font(TypeScale::sans_regular())
        .window_size(Size::new(1380.0, 860.0))
        .antialiasing(true)
        .centered()
        .run()
}
