use std::sync::Arc;

use serenity::all::{
    ButtonStyle, ChannelId, Context, CreateActionRow, CreateButton, CreateEmbed, CreateEmbedAuthor,
    EditMessage, GuildId, UserId,
};
use tokio::task::JoinSet;

use super::{JoinToCreateService, RoomState};
use crate::domain::GuildSettings;
use crate::i18n;
use crate::ui::{COLOR_VOICE, COLOR_VOICE_LOCKED, render};

impl JoinToCreateService {
    pub(super) async fn build_panel_embed(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        gs: &GuildSettings,
        state: &RoomState,
    ) -> (String, CreateEmbed) {
        let (owner_name, owner_avatar) = self
            .resolve_user_profile(ctx, guild_id, state.owner_id)
            .await;

        self.build_panel_embed_with_profile(
            ctx,
            guild_id,
            gs,
            state,
            &owner_name,
            owner_avatar.as_deref(),
        )
    }

    pub(super) fn build_panel_embed_with_profile(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        gs: &GuildSettings,
        state: &RoomState,
        owner_name: &str,
        owner_avatar: Option<&str>,
    ) -> (String, CreateEmbed) {
        let server_name = ctx
            .cache
            .guild(guild_id)
            .map(|g| g.name.clone())
            .unwrap_or_default();

        let lang = gs.language;

        let lock_state = if state.is_locked {
            format!(
                "{} {}",
                gs.emojis.get("lock"),
                i18n::t(lang, "services.jtc.state_locked")
            )
        } else {
            format!(
                "{} {}",
                gs.emojis.get("unlock"),
                i18n::t(lang, "services.jtc.state_open")
            )
        };

        let hide_state = if state.is_hidden {
            format!(
                "{} {}",
                gs.emojis.get("hide"),
                i18n::t(lang, "services.jtc.state_hidden")
            )
        } else {
            format!(
                "{} {}",
                gs.emojis.get("show"),
                i18n::t(lang, "services.jtc.state_visible")
            )
        };

        let limit_state = if state.user_limit == 0 {
            i18n::t(lang, "services.jtc.limit_unlimited").to_string()
        } else {
            let lim_s = state.user_limit.to_string();
            i18n::tf(lang, "services.jtc.limit_max", &[("limit", &lim_s)])
        };

        let owner_mention = format!("<@{}>", state.owner_id.get());
        let created_str = format!("<t:{}:R>", state.created_at);

        let vars = [
            ("owner", owner_mention.as_str()),
            ("owner_name", owner_name),
            ("server", server_name.as_str()),
            ("lock_state", lock_state.as_str()),
            ("hide_state", hide_state.as_str()),
            ("limit_state", limit_state.as_str()),
            ("created", created_str.as_str()),
        ];

        let tpl = &gs.templates.jtc_panel;
        let base_color = render::parse_hex_color(&tpl.color_hex, COLOR_VOICE);
        let color = if state.is_locked || state.is_hidden {
            COLOR_VOICE_LOCKED
        } else {
            base_color
        };

        let title = render::render_template(&tpl.title, &vars, &gs.emojis);
        let description = render::render_template(&tpl.description, &vars, &gs.emojis);
        let content = render::render_template(&tpl.content, &vars, &gs.emojis);

        let mut author = CreateEmbedAuthor::new(if title.trim().is_empty() {
            owner_name.to_string()
        } else {
            title
        });
        if let Some(url) = owner_avatar {
            author = author.icon_url(url);
        }

        let mut embed = CreateEmbed::new()
            .author(author)
            .description(description)
            .color(color)
            .footer(render::footer(&server_name));

        if let Some(ref img) = tpl.image_url
            && (img.starts_with("http://") || img.starts_with("https://"))
        {
            embed = embed.image(img);
        }

        (content, embed)
    }

    /// Uses a balanced 3-row layout (3 + 3 + 2) so buttons never wrap into orphan rows
    /// inside Discord's narrow Voice Text Chat panel or mobile clients.
    pub(super) fn build_panel_components(
        gs: &GuildSettings,
        state: &RoomState,
    ) -> Vec<CreateActionRow> {
        let em = &gs.emojis;
        let lang = gs.language;

        let lock_btn = if state.is_locked {
            render::button_with_emoji(
                CreateButton::new("jtc:toggle_lock").style(ButtonStyle::Success),
                em.get("unlock"),
                i18n::t(lang, "services.jtc.btn_unlock"),
            )
        } else {
            render::button_with_emoji(
                CreateButton::new("jtc:toggle_lock").style(ButtonStyle::Secondary),
                em.get("lock"),
                i18n::t(lang, "services.jtc.btn_lock"),
            )
        };

        let hide_btn = if state.is_hidden {
            render::button_with_emoji(
                CreateButton::new("jtc:toggle_hide").style(ButtonStyle::Primary),
                em.get("show"),
                i18n::t(lang, "services.jtc.btn_show"),
            )
        } else {
            render::button_with_emoji(
                CreateButton::new("jtc:toggle_hide").style(ButtonStyle::Secondary),
                em.get("hide"),
                i18n::t(lang, "services.jtc.btn_hide"),
            )
        };

        let rename_btn = render::button_with_emoji(
            CreateButton::new("jtc:rename").style(ButtonStyle::Secondary),
            em.get("rename"),
            i18n::t(lang, "services.jtc.btn_rename"),
        );

        let limit_btn = render::button_with_emoji(
            CreateButton::new("jtc:limit").style(ButtonStyle::Secondary),
            em.get("limit"),
            i18n::t(lang, "services.jtc.btn_limit"),
        );

        let permit_btn = render::button_with_emoji(
            CreateButton::new("jtc:permit").style(ButtonStyle::Success),
            em.get("permit"),
            i18n::t(lang, "services.jtc.btn_permit"),
        );

        let kick_btn = render::button_with_emoji(
            CreateButton::new("jtc:kick").style(ButtonStyle::Danger),
            em.get("kick"),
            i18n::t(lang, "services.jtc.btn_kick"),
        );

        let transfer_btn = render::button_with_emoji(
            CreateButton::new("jtc:transfer").style(ButtonStyle::Secondary),
            em.get("transfer"),
            i18n::t(lang, "services.jtc.btn_transfer"),
        );

        let claim_btn = render::button_with_emoji(
            CreateButton::new("jtc:claim").style(ButtonStyle::Secondary),
            em.get("claim"),
            i18n::t(lang, "services.jtc.btn_claim"),
        );

        vec![
            CreateActionRow::Buttons(vec![lock_btn, hide_btn, rename_btn]),
            CreateActionRow::Buttons(vec![limit_btn, permit_btn, kick_btn]),
            CreateActionRow::Buttons(vec![transfer_btn, claim_btn]),
        ]
    }

    pub async fn refresh_panel_message(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        channel_id: ChannelId,
        state: &RoomState,
    ) {
        let Some(panel_msg_id) = state.panel_message_id else {
            return;
        };
        let gs = self.settings.get(guild_id);
        let (_, embed) = self.build_panel_embed(ctx, guild_id, &gs, state).await;
        let components = Self::build_panel_components(&gs, state);
        let edit = EditMessage::new().embed(embed).components(components);
        let _ = channel_id.edit_message(&ctx.http, panel_msg_id, edit).await;
    }

    pub async fn refresh_panel_message_with_profile(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        channel_id: ChannelId,
        state: &RoomState,
        owner_name: &str,
        owner_avatar: Option<&str>,
    ) {
        let Some(panel_msg_id) = state.panel_message_id else {
            return;
        };
        let gs = self.settings.get(guild_id);
        let (_, embed) = self.build_panel_embed_with_profile(
            ctx,
            guild_id,
            &gs,
            state,
            owner_name,
            owner_avatar,
        );
        let components = Self::build_panel_components(&gs, state);
        let edit = EditMessage::new().embed(embed).components(components);
        let _ = channel_id.edit_message(&ctx.http, panel_msg_id, edit).await;
    }

    pub async fn refresh_all_guild_panels(&self, ctx: &Context, guild_id: GuildId) {
        let active: Vec<(ChannelId, RoomState)> = self
            .rooms
            .iter()
            .filter(|r| r.value().guild_id == guild_id && r.value().panel_message_id.is_some())
            .map(|r| (*r.key(), r.value().clone()))
            .collect();

        if active.is_empty() {
            return;
        }

        let gs = self.settings.get(guild_id);
        let mut tasks = JoinSet::new();

        for (cid, state) in active {
            let Some(panel_msg_id) = state.panel_message_id else {
                continue;
            };
            let (_, embed) = match self.resolve_user_profile_cached(ctx, guild_id, state.owner_id) {
                Some((owner_name, owner_avatar)) => self.build_panel_embed_with_profile(
                    ctx,
                    guild_id,
                    &gs,
                    &state,
                    &owner_name,
                    owner_avatar.as_deref(),
                ),
                None => self.build_panel_embed(ctx, guild_id, &gs, &state).await,
            };
            let components = Self::build_panel_components(&gs, &state);
            let edit = EditMessage::new().embed(embed).components(components);
            let http = Arc::clone(&ctx.http);

            tasks.spawn(async move {
                let _ = cid.edit_message(&http, panel_msg_id, edit).await;
            });
        }

        while tasks.join_next().await.is_some() {}
    }

    pub(super) fn resolve_user_profile_cached(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        user_id: UserId,
    ) -> Option<(String, Option<String>)> {
        if let Some(cached) = ctx.cache.guild(guild_id).and_then(|g| {
            g.members
                .get(&user_id)
                .map(|m| (m.display_name().to_string(), Some(m.face())))
        }) {
            return Some(cached);
        }

        if let Some(cached_user) = ctx.cache.user(user_id) {
            let name = cached_user
                .global_name
                .clone()
                .unwrap_or_else(|| cached_user.name.clone());
            return Some((name, Some(cached_user.face())));
        }

        None
    }

    pub(super) async fn resolve_user_profile(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        user_id: UserId,
    ) -> (String, Option<String>) {
        if let Some(cached) = self.resolve_user_profile_cached(ctx, guild_id, user_id) {
            return cached;
        }

        match guild_id.member(&ctx.http, user_id).await {
            Ok(member) => (member.display_name().to_string(), Some(member.face())),
            Err(_) => match user_id.to_user(&ctx.http).await {
                Ok(user) => (
                    user.global_name
                        .clone()
                        .unwrap_or_else(|| user.name.clone()),
                    Some(user.face()),
                ),
                Err(_) => (format!("User {}", user_id.get()), None),
            },
        }
    }
}
