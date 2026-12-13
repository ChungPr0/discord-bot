use serenity::all::{
    ChannelId, Context, GuildId, PermissionOverwrite, PermissionOverwriteType, Permissions, RoleId,
    UserId,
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

    pub async fn apply_room_visibility_and_lock(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        channel_id: ChannelId,
        is_locked: bool,
        is_hidden: bool,
        owner_id: UserId,
    ) -> anyhow::Result<()> {
        channel_id
            .create_permission(&ctx.http, Self::owner_permission_overwrite(owner_id))
            .await?;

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
            channel_id
                .create_permission(&ctx.http, PermissionOverwrite { allow, deny, kind })
                .await?;
        }

        Ok(())
    }
}
