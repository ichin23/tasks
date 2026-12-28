use std::sync::Arc;

use anyhow::Result;
use routine_server::agent::PersonalAgent;
use routine_server::config::AppConfig;
use routine_server::daemon::spawn_reminder_daemon;
use routine_server::db::Database;
use routine_server::http::{AppState, build_router};
use routine_server::llm::build_llm_provider;
use routine_server::messaging::waha::WahaClient;
use routine_server::service::RoutineService;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let config = AppConfig::from_env();
    let db = Database::connect(&config.database_url).await?;
    let llm = build_llm_provider(&config);
    let messenger = Arc::new(WahaClient::new(
        config.waha_base_url.clone(),
        config.waha_session.clone(),
        config.waha_api_key.clone(),
    ));

    let service = RoutineService::new(db, config.clone());
    let agent = PersonalAgent::new(service.clone(), llm.clone());

    spawn_reminder_daemon(service.clone(), messenger.clone());

    let state = AppState {
        service,
        agent,
        llm: llm.clone(),
        messenger,
    };

    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(&config.bind_addr).await?;
    info!(
        "routine-server listening on {} (llm_provider={})",
        config.bind_addr,
        llm.provider_name()
    );
    axum::serve(listener, app).await?;
    Ok(())
}
