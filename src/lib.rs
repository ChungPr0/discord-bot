pub mod commands;
pub mod config;
pub mod domain;
pub mod gateway;
pub mod i18n;
pub mod infra;
pub mod services;
pub mod state;
pub mod ui;

use std::sync::Arc;

use anyhow::{Context, Result};
use serenity::all::{Client, GatewayIntents, Settings as CacheSettings};

use crate::config::AppConfig;
use crate::gateway::GatewayHandler;
use crate::state::AppState;

pub async fn build_discord_client(app_config: &AppConfig, state: Arc<AppState>) -> Result<Client> {
    let intents = GatewayIntents::GUILDS
        | GatewayIntents::GUILD_MEMBERS
        | GatewayIntents::GUILD_INVITES
        | GatewayIntents::GUILD_VOICE_STATES
        | GatewayIntents::GUILD_MESSAGE_REACTIONS;

    let mut cache_settings = CacheSettings::default();
    cache_settings.max_messages = 0;

    Client::builder(&app_config.discord_token, intents)
        .event_handler(GatewayHandler::new(state))
        .cache_settings(cache_settings)
        .await
        .context("Failed to initialize Discord Client")
}
