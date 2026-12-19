use std::collections::HashSet;
use std::sync::Arc;

use dashmap::{DashMap, DashSet};
use serenity::all::{
    ChannelId, Context, EventHandler, Guild, GuildChannel, GuildId, GuildMemberUpdateEvent,
    Interaction, InviteCreateEvent, InviteDeleteEvent, Member, Message, Reaction, Ready, ShardId,
    User, VoiceState,
};
use serenity::async_trait;
use tokio::task::JoinHandle;
use tracing::{error, info};

use crate::commands;
use crate::infra::telemetry;
use crate::services::{
    presence,
    roles::{self, ROLES_BUTTON_PREFIX},
    welcome,
};
use crate::state::AppState;

pub struct GatewayHandler {
    state: Arc<AppState>,
    synced_guilds: DashSet<GuildId>,
    presence_tasks: DashMap<ShardId, JoinHandle<()>>,
}

impl GatewayHandler {
    pub fn new(state: Arc<AppState>) -> Self {
        Self {
            state,
            synced_guilds: DashSet::new(),
            presence_tasks: DashMap::new(),
        }
    }
}

impl Drop for GatewayHandler {
    fn drop(&mut self) {
        for entry in self.presence_tasks.iter() {
            entry.value().abort();
        }
    }
}

#[async_trait]
impl EventHandler for GatewayHandler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        let handle = presence::spawn_presence_rotator(ctx.clone(), Arc::clone(&self.state));
        if let Some(previous) = self.presence_tasks.insert(ctx.shard_id, handle) {
            previous.abort();
        }

        let ram_info = telemetry::process_memory_mb()
            .map(|mb| format!("{mb:.2} MB"))
            .unwrap_or_else(|| "N/A".to_string());

        info!(
            "Bot online as '{}' id={} | RAM: {}",
            ready.user.name, ready.user.id, ram_info
        );

        let _ = serenity::all::Command::set_global_commands(&ctx.http, vec![]).await;
    }

    async fn guild_create(&self, ctx: Context, guild: Guild, _is_new: Option<bool>) {
        info!(
            "Synced guild '{}' id={} members={}",
            guild.name, guild.id, guild.member_count
        );

        let should_sync = self.synced_guilds.insert(guild.id);
        let register_fut = async {
            if !should_sync {
                return;
            }
            let cmds = commands::register_all();
            match guild.id.set_commands(&ctx.http, cmds).await {
                Ok(list) => info!(
                    "Registered {} slash commands for guild '{}'",
                    list.len(),
                    guild.name
                ),
                Err(err) => error!(
                    "Failed registering slash commands for guild '{}': {err}",
                    guild.name
                ),
            }
        };
        let invites_fut = async {
            if should_sync {
                self.state.invites.sync_guild(&ctx, guild.id).await;
            }
        };

        let existing_channels: HashSet<ChannelId> = guild.channels.keys().copied().collect();
        self.state
            .jtc
            .prune_missing_triggers(guild.id, &existing_channels);

        tokio::join!(
            register_fut,
            invites_fut,
            self.state.jtc.cleanup_guild_channels(&ctx, guild.id),
        );
    }

    async fn invite_create(&self, _ctx: Context, data: InviteCreateEvent) {
        self.state.invites.handle_invite_create(&data);
    }

    async fn invite_delete(&self, _ctx: Context, data: InviteDeleteEvent) {
        self.state.invites.handle_invite_delete(&data);
    }

    async fn guild_member_addition(&self, ctx: Context, new_member: Member) {
        welcome::handle_member_join(&ctx, &self.state.settings, &self.state.invites, &new_member)
            .await;
    }

    async fn guild_member_removal(
        &self,
        ctx: Context,
        guild_id: GuildId,
        user: User,
        member_data_if_available: Option<Member>,
    ) {
        welcome::handle_member_remove(
            &ctx,
            &self.state.settings,
            guild_id,
            &user,
            member_data_if_available.as_ref(),
        )
        .await;
    }

    async fn guild_member_update(
        &self,
        ctx: Context,
        old_if_available: Option<Member>,
        _new: Option<Member>,
        event: GuildMemberUpdateEvent,
    ) {
        welcome::handle_member_update(
            &ctx,
            &self.state.settings,
            old_if_available.as_ref(),
            &event,
        )
        .await;
    }

    async fn reaction_add(&self, ctx: Context, add_reaction: Reaction) {
        roles::handle_reaction_add(&ctx, &self.state.settings, &add_reaction).await;
    }

    async fn reaction_remove(&self, ctx: Context, removed_reaction: Reaction) {
        roles::handle_reaction_remove(&ctx, &self.state.settings, &removed_reaction).await;
    }

    async fn voice_state_update(&self, ctx: Context, old: Option<VoiceState>, new: VoiceState) {
        self.state.jtc.handle_voice_update(&ctx, old, new).await;
    }

    async fn channel_delete(
        &self,
        _ctx: Context,
        channel: GuildChannel,
        _messages: Option<Vec<Message>>,
    ) {
        self.state
            .jtc
            .handle_channel_deleted(channel.guild_id, channel.id);
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        match interaction {
            Interaction::Command(cmd) => {
                commands::dispatch(&ctx, &cmd, &self.state).await;
            }
            Interaction::Component(comp) => {
                let id = comp.data.custom_id.as_str();
                if id.starts_with(ROLES_BUTTON_PREFIX) || id.starts_with("verify:") {
                    roles::handle_role_button(&ctx, &self.state.settings, &comp).await;
                } else if id.starts_with("jtc:") {
                    self.state.jtc.handle_component(&ctx, &comp).await;
                }
            }
            Interaction::Modal(modal) => {
                let id = modal.data.custom_id.as_str();
                if id.starts_with("jtc:") {
                    self.state.jtc.handle_modal(&ctx, &modal).await;
                } else if id.starts_with("tpl:save:") {
                    commands::template::handle_modal(&ctx, &modal, &self.state).await;
                }
            }
            _ => {}
        }
    }
}
