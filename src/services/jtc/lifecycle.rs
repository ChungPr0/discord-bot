use std::sync::Arc;

use serenity::all::{
    ChannelId, ChannelType, Context, CreateChannel, CreateMessage, GuildId,
    PermissionOverwriteType, UserId, VoiceState,
};
use tracing::{error, info, warn};

use super::{CreatingGuard, JoinToCreateService, RoomState};
use crate::domain::GuildSettings;
use crate::i18n;
use crate::infra::telemetry;

impl JoinToCreateService {
    pub async fn cleanup_guild_channels(&self, ctx: &Context, guild_id: GuildId) {
        if !self.cleaned_guilds.insert(guild_id) {
            return;
        }

        let trigger_id = self.settings.get(guild_id).jtc_trigger_channel();
        let candidates: Vec<ChannelId> = self
            .rooms
            .iter()
            .filter(|entry| entry.value().guild_id == guild_id || entry.value().guild_id.get() == 0)
            .map(|entry| *entry.key())
            .collect();

        if candidates.is_empty() {
            return;
        }

        let mut deleted_count = 0usize;

        for channel_id in candidates {
            if Some(channel_id) == trigger_id {
                continue;
            }

            let channel_opt = ctx
                .cache
                .guild(guild_id)
                .and_then(|g| g.channels.get(&channel_id).cloned());
            let channel_opt = match channel_opt {
                Some(ch) => Some(ch),
                None => match channel_id.to_channel(&ctx.http).await {
                    Ok(ch) => ch.guild(),
                    Err(_) => None,
                },
            };

            let Some(guild_channel) = channel_opt else {
                self.forget_room(channel_id);
                continue;
            };

            if guild_channel.guild_id != guild_id {
                continue;
            }

            if let Some(mut room) = self.rooms.get_mut(&channel_id) {
                room.guild_id = guild_id;
                if let Some(limit) = guild_channel.user_limit {
                    room.user_limit = limit;
                }
                room.cached_overwrites = guild_channel.permission_overwrites.clone();
                if room.base_overwrites.is_empty() {
                    room.base_overwrites = Self::snapshot_role_overwrites(
                        ctx,
                        guild_id,
                        &guild_channel.permission_overwrites,
                    );
                }
                let updated = room.clone();
                drop(room);
                self.persist_room(channel_id, &updated);
            }

            let humans = self.human_members_in_channel(ctx, guild_id, channel_id);
            if humans.is_empty() {
                self.forget_room(channel_id);
                if channel_id.delete(&ctx.http).await.is_ok() {
                    deleted_count += 1;
                }
            } else {
                let current_owner = self.rooms.get(&channel_id).map(|r| r.owner_id);
                if let Some(owner_id) = current_owner
                    && !humans.contains(&owner_id)
                {
                    let new_owner = humans[0];
                    self.transfer_ownership_internal(
                        ctx, guild_id, channel_id, owner_id, new_owner, true,
                    )
                    .await;
                }
            }
        }

        if deleted_count > 0 {
            info!(
                "[JTC Cleanup] Guild {}: deleted {} empty room(s)",
                guild_id, deleted_count
            );
        }
    }

    pub async fn handle_voice_update(
        &self,
        ctx: &Context,
        old: Option<VoiceState>,
        new: VoiceState,
    ) {
        let Some(guild_id) = new
            .guild_id
            .or_else(|| old.as_ref().and_then(|o| o.guild_id))
        else {
            return;
        };

        let old_channel = old.as_ref().and_then(|o| o.channel_id);
        let new_channel = new.channel_id;

        if old_channel == new_channel {
            return;
        }

        let left_temp_room = old_channel.filter(|id| self.rooms.contains_key(id));

        let trigger_join = {
            let gs = self.settings.get(guild_id);
            if let Some(trigger_id) = gs.jtc_trigger_channel()
                && new_channel == Some(trigger_id)
            {
                let is_bot = new.member.as_ref().map(|m| m.user.bot).unwrap_or(false);
                if !is_bot {
                    let (display_name, avatar_url) = match new.member.as_ref() {
                        Some(m) => (m.display_name().to_string(), Some(m.face())),
                        None => self
                            .resolve_user_profile_cached(ctx, guild_id, new.user_id)
                            .unwrap_or_else(|| {
                                (format!("Member {}", new.user_id.get() % 10000), None)
                            }),
                    };
                    Some((gs, trigger_id, display_name, avatar_url))
                } else {
                    None
                }
            } else {
                None
            }
        };

        match (left_temp_room, trigger_join) {
            (Some(left_id), Some((gs, trigger_id, display_name, avatar_url))) => {
                tokio::join!(
                    self.handle_room_leave(ctx, guild_id, left_id, new.user_id),
                    self.create_room_for_member(
                        ctx,
                        guild_id,
                        &gs,
                        trigger_id,
                        new.user_id,
                        &display_name,
                        avatar_url.as_deref(),
                    ),
                );
            }
            (Some(left_id), None) => {
                self.handle_room_leave(ctx, guild_id, left_id, new.user_id)
                    .await;
            }
            (None, Some((gs, trigger_id, display_name, avatar_url))) => {
                self.create_room_for_member(
                    ctx,
                    guild_id,
                    &gs,
                    trigger_id,
                    new.user_id,
                    &display_name,
                    avatar_url.as_deref(),
                )
                .await;
            }
            (None, None) => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn create_room_for_member(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        gs: &GuildSettings,
        trigger_id: ChannelId,
        user_id: UserId,
        display_name: &str,
        owner_avatar: Option<&str>,
    ) {
        if !self.creating_users.insert(user_id) {
            return;
        }
        let _guard = CreatingGuard {
            set: Arc::clone(&self.creating_users),
            user_id,
        };

        let (trigger_parent, mut overwrites) = {
            let cached = ctx.cache.guild(guild_id).and_then(|g| {
                g.channels
                    .get(&trigger_id)
                    .map(|ch| (ch.parent_id, ch.permission_overwrites.clone()))
            });
            match cached {
                Some(data) => data,
                None => match trigger_id.to_channel(&ctx.http).await {
                    Ok(ch) => ch
                        .guild()
                        .map(|gc| (gc.parent_id, gc.permission_overwrites))
                        .unwrap_or((None, Vec::new())),
                    Err(err) => {
                        error!("[JTC] Trigger channel {trigger_id} not found: {err}");
                        return;
                    }
                },
            }
        };

        let parent_category = gs.jtc_category().or(trigger_parent);

        if let Some(custom_cat) = gs.jtc_category()
            && Some(custom_cat) != trigger_parent
            && let Some(cat_overwrites) = ctx.cache.guild(guild_id).and_then(|g| {
                g.channels
                    .get(&custom_cat)
                    .map(|c| c.permission_overwrites.clone())
            })
        {
            overwrites = cat_overwrites;
        }

        let base_overwrites = Self::snapshot_role_overwrites(ctx, guild_id, &overwrites);

        overwrites.retain(|ow| ow.kind != PermissionOverwriteType::Member(user_id));
        overwrites.push(Self::owner_permission_overwrite(user_id));

        let room_name = gs.format_room_name(display_name);

        let mut builder = CreateChannel::new(&room_name)
            .kind(ChannelType::Voice)
            .permissions(overwrites);
        if let Some(cat_id) = parent_category {
            builder = builder.category(cat_id);
        }

        let new_channel = match guild_id.create_channel(&ctx.http, builder).await {
            Ok(ch) => ch,
            Err(err) => {
                error!("[JTC] Failed creating voice channel '{room_name}': {err}");
                return;
            }
        };

        let mut state = RoomState {
            guild_id,
            owner_id: user_id,
            panel_message_id: None,
            is_locked: false,
            is_hidden: false,
            user_limit: 0,
            created_at: telemetry::now_unix(),
            base_overwrites,
            cached_overwrites: new_channel.permission_overwrites.clone(),
        };

        // Insert into in-memory map immediately so voice/button events see the room,
        // build the control panel synchronously (0 extra REST calls), and fire
        // `move_member` + `send_message` in parallel without blocking on SQLite.
        self.rooms.insert(new_channel.id, state.clone());
        info!("[JTC] Created room '{}' for {}", room_name, display_name);

        let (content, embed) = self.build_panel_embed_with_profile(
            ctx,
            guild_id,
            gs,
            &state,
            display_name,
            owner_avatar,
        );
        let components = Self::build_panel_components(gs, &state);

        let mut msg_builder = CreateMessage::new().embed(embed).components(components);
        if !content.trim().is_empty() {
            msg_builder = msg_builder.content(content);
        }

        let (move_res, panel_res) = tokio::join!(
            guild_id.move_member(&ctx.http, user_id, new_channel.id),
            new_channel.id.send_message(&ctx.http, msg_builder),
        );

        if let Ok(panel_msg) = panel_res {
            state.panel_message_id = Some(panel_msg.id);
            if let Some(mut room) = self.rooms.get_mut(&new_channel.id) {
                room.panel_message_id = Some(panel_msg.id);
                let latest = room.clone();
                drop(room);
                self.persist_room(new_channel.id, &latest);
            }
        } else if self.rooms.contains_key(&new_channel.id) {
            self.persist_room(new_channel.id, &state);
        }

        if let Err(err) = move_res {
            warn!("[JTC] Could not move {display_name} into new room: {err}");
            if self
                .human_members_in_channel(ctx, guild_id, new_channel.id)
                .is_empty()
            {
                self.forget_room(new_channel.id);
                let _ = new_channel.id.delete(&ctx.http).await;
            }
        }
    }

    async fn handle_room_leave(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        channel_id: ChannelId,
        leaving_user: UserId,
    ) {
        let humans = self.human_members_in_channel(ctx, guild_id, channel_id);

        if humans.is_empty() {
            self.forget_room(channel_id);
            let _ = channel_id.delete(&ctx.http).await;
            info!("[JTC] Deleted empty room {channel_id}");
            return;
        }

        let current_owner = self.rooms.get(&channel_id).map(|r| r.owner_id);
        if current_owner == Some(leaving_user) {
            let new_owner = humans[0];
            self.transfer_ownership_internal(
                ctx,
                guild_id,
                channel_id,
                leaving_user,
                new_owner,
                true,
            )
            .await;
        }
    }

    pub(super) async fn transfer_ownership_internal(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        channel_id: ChannelId,
        old_owner: UserId,
        new_owner: UserId,
        announce_auto: bool,
    ) {
        let Some(mut state) = self.get_room(channel_id) else {
            return;
        };

        state.owner_id = new_owner;
        self.rooms.insert(channel_id, state.clone());
        self.persist_room(channel_id, &state);

        let announce_fut = async {
            if announce_auto {
                let gs = self.settings.get(guild_id);
                let uid_s = new_owner.get().to_string();
                let msg = i18n::tf(
                    gs.language,
                    "services.jtc.auto_transfer",
                    &[("emoji", gs.emojis.get("transfer")), ("user_id", &uid_s)],
                );
                let _ = channel_id
                    .send_message(&ctx.http, CreateMessage::new().content(msg))
                    .await;
            }
        };

        let (perm_res, _, _) = tokio::join!(
            self.swap_owner_overwrites(ctx, guild_id, channel_id, old_owner, new_owner),
            self.refresh_panel_message(ctx, guild_id, channel_id, &state),
            announce_fut,
        );
        if let Err(err) = perm_res {
            warn!("[JTC] Failed swapping owner overwrites for {channel_id}: {err:#}");
        }
    }

    pub async fn claim_room_for_user(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        channel_id: ChannelId,
        user_id: UserId,
    ) -> Result<String, String> {
        let gs = self.settings.get(guild_id);
        let lang = gs.language;

        let Some(state) = self.get_room(channel_id) else {
            return Err(i18n::t(lang, "services.jtc.claim_not_temp").to_string());
        };
        if state.owner_id == user_id {
            return Err(i18n::t(lang, "services.jtc.claim_already_owner").to_string());
        }
        let humans = self.human_members_in_channel(ctx, guild_id, channel_id);
        if humans.contains(&state.owner_id) {
            let owner_s = state.owner_id.get().to_string();
            return Err(i18n::tf(
                lang,
                "services.jtc.claim_owner_present",
                &[("owner_id", &owner_s)],
            ));
        }

        self.transfer_ownership_internal(ctx, guild_id, channel_id, state.owner_id, user_id, false)
            .await;
        Ok(i18n::tf(
            lang,
            "services.jtc.claim_ok",
            &[("emoji", gs.emojis.get("claim"))],
        ))
    }
}
