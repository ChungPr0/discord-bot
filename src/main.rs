use std::sync::Arc;

use anyhow::Result;
use tracing::{error, info};

use discord_community_bot::{
    build_discord_client,
    config::{AppConfig, LogConfig},
    infra::logging::init_logging,
    state::AppState,
};

#[tokio::main]
async fn main() -> Result<()> {
    let log_config = LogConfig::from_env();
    let _log_guard = init_logging(&log_config.dir, log_config.retention_days)?;

    info!("==========================================================");
    info!(
        "Starting Discord Community Bot v{} • Rust Engine",
        env!("CARGO_PKG_VERSION")
    );
    info!("==========================================================");

    let app_config = AppConfig::from_env()?;
    let state = AppState::initialize(&app_config.database_path)?;

    let mut client = build_discord_client(&app_config, Arc::clone(&state)).await?;
    let shard_manager = Arc::clone(&client.shard_manager);
    let state_for_shutdown = Arc::clone(&state);

    tokio::spawn(async move {
        wait_for_shutdown_signal().await;
        info!("Received shutdown signal. Closing Discord connection and checkpointing SQLite...");
        shard_manager.shutdown_all().await;
        state_for_shutdown.db.checkpoint();
    });

    if let Err(err) = client.start().await {
        error!("Discord Client loop error: {err:#}");
    }

    state.db.checkpoint();
    info!("Bot stopped cleanly.");
    Ok(())
}

async fn wait_for_shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut sigterm = signal(SignalKind::terminate()).expect("Failed to bind SIGTERM");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {},
            _ = sigterm.recv() => {},
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
