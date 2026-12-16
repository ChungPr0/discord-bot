use serenity::all::{
    ChannelId, Context, EditChannel, GuildId, PermissionOverwrite, PermissionOverwriteType,
    Permissions, RoleId, UserId,
};

use super::JoinToCreateService;
use crate::domain::SavedRoleOverwrite;

impl JoinToCreateService {
    pub(super) fn owner_permission_overwrite(owner_id: UserId) -> PermissionOverwrite {
        PermissionOverwrite {
            allow: Permissions::VIEW_CHANNEL
                | Permissions::CONNECT
                | Permissions::SPEAK
                | Permissions::STREAM
                | Permissions::USE_VAD
                | Permissions::MOVE_MEMBERS
                | Permissions::SEND_MESSAGES,
            deny: Permissions::empty(),
            kind: PermissionOverwriteType::Member(owner_id),
        }
    }

    /// Snapshots `@everyone` plus any non-staff, non-bot role overwrites from the base channel
    /// so Lock/Unlock and Hide/Show restore original category permissions losslessly.
    pub(super) fn snapshot_role_overwrites(
        ctx: &Context,
        guild_id: GuildId,
        overwrites: &[PermissionOverwrite],
    ) -> Vec<SavedRoleOverwrite> {
        let staff_or_bot_roles: Vec<RoleId> = ctx
            .cache
            .guild(guild_id)
            .map(|g| {
                g.roles
                    .iter()
                    .filter(|(rid, r)| {
                        rid.get() != guild_id.get()
                            && (r.managed
                                || r.permissions.administrator()
                                || r.permissions.manage_guild()
                                || r.permissions.manage_channels()
                                || r.permissions.move_members())
                    })
                    .map(|(rid, _)| *rid)
                    .collect()
            })
            .unwrap_or_default();

        let mut list = Vec::new();
        let mut has_everyone = false;

        for ow in overwrites {
            if let PermissionOverwriteType::Role(rid) = ow.kind {
                if staff_or_bot_roles.contains(&rid) {
                    continue;
                }
                if rid.get() == guild_id.get() {
                    has_everyone = true;
                }
                list.push(SavedRoleOverwrite {
                    role_id: rid.get(),
                    allow_bits: ow.allow.bits(),
                    deny_bits: ow.deny.bits(),
                });
            }
        }

        if !has_everyone {
            list.push(SavedRoleOverwrite {
                role_id: guild_id.get(),
                allow_bits: 0,
                deny_bits: 0,
            });
        }

        list
    }

    /// Reads current permission overwrites from Serenity cache, falling back to
    /// our in-memory `RoomState::cached_overwrites` before ever making a REST fetch.
    pub(super) async fn current_channel_overwrites(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        channel_id: ChannelId,
    ) -> Vec<PermissionOverwrite> {
        if let Some(cached) = ctx.cache.guild(guild_id).and_then(|g| {
            g.channels
                .get(&channel_id)
                .map(|c| c.permission_overwrites.clone())
        }) {
            return cached;
        }

        if let Some(local) = self
            .rooms
            .get(&channel_id)
            .filter(|r| !r.cached_overwrites.is_empty())
            .map(|r| r.cached_overwrites.clone())
        {
            return local;
        }

        match channel_id.to_channel(&ctx.http).await {
            Ok(ch) => ch
                .guild()
                .map(|gc| gc.permission_overwrites)
                .unwrap_or_default(),
            Err(_) => Vec::new(),
        }
    }

    fn upsert_overwrite(overwrites: &mut Vec<PermissionOverwrite>, target: PermissionOverwrite) {
        if let Some(existing) = overwrites.iter_mut().find(|ow| ow.kind == target.kind) {
            *existing = target;
        } else {
            overwrites.push(target);
        }
    }

    pub(super) fn apply_role_lock_hide_flags(
        overwrites: &mut Vec<PermissionOverwrite>,
        saved_roles: &[SavedRoleOverwrite],
        is_locked: bool,
        is_hidden: bool,
    ) {
        for saved in saved_roles {
            let mut allow = Permissions::from_bits_truncate(saved.allow_bits);
            let mut deny = Permissions::from_bits_truncate(saved.deny_bits);

            if is_locked {
                allow.remove(Permissions::CONNECT);
                deny.insert(Permissions::CONNECT);
            }

            if is_hidden {
                allow.remove(Permissions::VIEW_CHANNEL);
                deny.insert(Permissions::VIEW_CHANNEL);
            }

            let kind = PermissionOverwriteType::Role(RoleId::new(saved.role_id));
            Self::upsert_overwrite(overwrites, PermissionOverwrite { allow, deny, kind });
        }
    }

    /// Applies owner + all tracked role overwrites in ONE atomic `PATCH /channels/{id}` call
    /// instead of N+1 sequential `PUT` requests.
    pub async fn apply_room_visibility_and_lock(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        channel_id: ChannelId,
        is_locked: bool,
        is_hidden: bool,
        owner_id: UserId,
    ) -> anyhow::Result<Vec<PermissionOverwrite>> {
        let mut overwrites = self
            .current_channel_overwrites(ctx, guild_id, channel_id)
            .await;
        Self::upsert_overwrite(&mut overwrites, Self::owner_permission_overwrite(owner_id));

        let saved_roles: Vec<SavedRoleOverwrite> = self
            .get_room(channel_id)
            .map(|r| r.base_overwrites)
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| {
                vec![SavedRoleOverwrite {
                    role_id: guild_id.get(),
                    allow_bits: 0,
                    deny_bits: 0,
                }]
            });

        Self::apply_role_lock_hide_flags(&mut overwrites, &saved_roles, is_locked, is_hidden);

        let updated = channel_id
            .edit(&ctx.http, EditChannel::new().permissions(overwrites))
            .await?;

        Ok(updated.permission_overwrites)
    }

    /// Grants room access to multiple members in ONE atomic `PATCH /channels/{id}` call.
    pub(super) async fn grant_members_access(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        channel_id: ChannelId,
        member_ids: &[UserId],
    ) -> anyhow::Result<()> {
        let mut overwrites = self
            .current_channel_overwrites(ctx, guild_id, channel_id)
            .await;

        for &target_id in member_ids {
            Self::upsert_overwrite(
                &mut overwrites,
                PermissionOverwrite {
                    allow: Permissions::VIEW_CHANNEL
                        | Permissions::CONNECT
                        | Permissions::SPEAK
                        | Permissions::STREAM,
                    deny: Permissions::empty(),
                    kind: PermissionOverwriteType::Member(target_id),
                },
            );
        }

        let updated = channel_id
            .edit(&ctx.http, EditChannel::new().permissions(overwrites))
            .await?;

        if let Some(mut room) = self.rooms.get_mut(&channel_id) {
            room.cached_overwrites = updated.permission_overwrites;
        }

        Ok(())
    }

    /// Updates room owner overwrites atomically in ONE `PATCH /channels/{id}` call.
    pub(super) async fn swap_owner_overwrites(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        channel_id: ChannelId,
        old_owner: UserId,
        new_owner: UserId,
    ) -> anyhow::Result<()> {
        let mut overwrites = self
            .current_channel_overwrites(ctx, guild_id, channel_id)
            .await;

        if old_owner != new_owner {
            overwrites.retain(|ow| ow.kind != PermissionOverwriteType::Member(old_owner));
        }
        Self::upsert_overwrite(&mut overwrites, Self::owner_permission_overwrite(new_owner));

        let updated = channel_id
            .edit(&ctx.http, EditChannel::new().permissions(overwrites))
            .await?;

        if let Some(mut room) = self.rooms.get_mut(&channel_id) {
            room.cached_overwrites = updated.permission_overwrites;
        }

        Ok(())
    }
}
