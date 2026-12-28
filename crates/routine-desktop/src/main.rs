mod app;
mod client;
mod config;
mod theme;
mod views;
mod widgets;

use app::RoutineApp;
use iced::Size;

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
        .window_size(Size::new(1360.0, 860.0))
        .antialiasing(true)
        .centered()
        .run()
}
