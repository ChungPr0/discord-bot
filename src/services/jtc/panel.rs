use std::sync::Arc;

use serenity::all::{
    ButtonStyle, ChannelId, Context, CreateActionRow, CreateButton, GuildId, UserId,
};
use tokio::task::JoinSet;

use super::{JoinToCreateService, RoomState};
use crate::domain::GuildSettings;
use crate::i18n;
use crate::ui::{COLOR_VOICE, COLOR_VOICE_LOCKED, V2Container, V2Message, render};

pub struct JtcPanelView<'a> {
    pub server_name: &'a str,
    pub owner_id: UserId,
    pub owner_name: &'a str,
    pub owner_avatar: Option<&'a str>,
    pub is_locked: bool,
    pub is_hidden: bool,
    pub user_limit: u32,
    pub created_at: i64,
}

/// Renders the JTC control panel as a silent Discord Components V2 message:
/// - Accent-bordered `Container` with title, owner info + rounded avatar thumbnail,
///   and two inline toggle rows (`Lock/Unlock` and `Hide/Show`) right beside their live state.
/// - Two balanced 3-button external `ActionRow`s (`Rename | Limit | Permit` and
///   `Kick | Transfer | Claim`) below the panel card so buttons never wrap into orphan rows
///   inside Discord's narrow Voice Chat sidebar or mobile clients.
pub fn render_jtc_panel_v2(gs: &GuildSettings, view: &JtcPanelView<'_>) -> V2Message {
    let lang = gs.language;
    let em = &gs.emojis;

    let lock_state = if view.is_locked {
        format!(
            "{} {}",
            em.get("lock"),
            i18n::t(lang, "services.jtc.state_locked")
        )
    } else {
        format!(
            "{} {}",
            em.get("unlock"),
            i18n::t(lang, "services.jtc.state_open")
        )
    };

    let hide_state = if view.is_hidden {
        format!(
            "{} {}",
            em.get("hide"),
            i18n::t(lang, "services.jtc.state_hidden")
        )
    } else {
        format!(
            "{} {}",
            em.get("show"),
            i18n::t(lang, "services.jtc.state_visible")
        )
    };

    let limit_state = if view.user_limit == 0 {
        i18n::t(lang, "services.jtc.limit_unlimited").to_string()
    } else {
        let lim_s = view.user_limit.to_string();
        i18n::tf(lang, "services.jtc.limit_max", &[("limit", &lim_s)])
    };

    let owner_mention = format!("<@{}>", view.owner_id.get());
    let created_str = format!("<t:{}:R>", view.created_at);

    let vars = [
        ("owner", owner_mention.as_str()),
        ("owner_name", view.owner_name),
        ("server", view.server_name),
        ("lock_state", lock_state.as_str()),
        ("hide_state", hide_state.as_str()),
        ("limit_state", limit_state.as_str()),
        ("created", created_str.as_str()),
    ];

    let tpl = &gs.templates.jtc_panel;
    let base_color = render::parse_hex_color(&tpl.color_hex, COLOR_VOICE);
    let color = if view.is_locked || view.is_hidden {
        COLOR_VOICE_LOCKED
    } else {
        base_color
    };

    let raw_title = render::render_template(&tpl.title, &vars, em);
    let header_title = if raw_title.trim().is_empty() {
        view.owner_name
    } else {
        raw_title.trim()
    };
    let description = render::render_template(&tpl.description, &vars, em);
    let content = render::render_template(&tpl.content, &vars, em);

    let lock_btn = if view.is_locked {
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

    let hide_btn = if view.is_hidden {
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

    let mut container = V2Container::new(color);
    container.add_text(format!("### {header_title}"));
    container.add_divider();
    container.add_section_thumbnail(description, view.owner_avatar);
    container.add_divider();
    container.add_section_button(
        format!(
            "**{}:** {lock_state}",
            i18n::t(lang, "services.jtc.label_access")
        ),
        lock_btn,
    );
    container.add_section_button(
        format!(
            "**{}:** {hide_state}",
            i18n::t(lang, "services.jtc.label_visibility")
        ),
        hide_btn,
    );
    container.add_banner(tpl.image_url.as_deref());
    container.add_text(render::footer_subtext(view.server_name));

    let mut msg = V2Message::with_container(container)
        .silent(true)
        .suppress_mentions(true);
    msg.prepend_text_if_non_empty(content);
    msg.push_action_rows(vec![
        CreateActionRow::Buttons(vec![rename_btn, limit_btn, permit_btn]),
        CreateActionRow::Buttons(vec![kick_btn, transfer_btn, claim_btn]),
    ]);
    msg
}

impl JoinToCreateService {
    pub(super) async fn build_panel_v2(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        gs: &GuildSettings,
        state: &RoomState,
    ) -> V2Message {
        let (owner_name, owner_avatar) = self
            .resolve_user_profile(ctx, guild_id, state.owner_id)
            .await;

        self.build_panel_v2_with_profile(
            ctx,
            guild_id,
            gs,
            state,
            &owner_name,
            owner_avatar.as_deref(),
        )
    }

    pub(super) fn build_panel_v2_with_profile(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        gs: &GuildSettings,
        state: &RoomState,
        owner_name: &str,
        owner_avatar: Option<&str>,
    ) -> V2Message {
        let server_name = ctx
            .cache
            .guild(guild_id)
            .map(|g| g.name.clone())
            .unwrap_or_default();

        render_jtc_panel_v2(
            gs,
            &JtcPanelView {
                server_name: &server_name,
                owner_id: state.owner_id,
                owner_name,
                owner_avatar,
                is_locked: state.is_locked,
                is_hidden: state.is_hidden,
                user_limit: state.user_limit,
                created_at: state.created_at,
            },
        )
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
        let panel = self.build_panel_v2(ctx, guild_id, &gs, state).await;
        let _ = panel.edit(&ctx.http, channel_id, panel_msg_id).await;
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
        let panel =
            self.build_panel_v2_with_profile(ctx, guild_id, &gs, state, owner_name, owner_avatar);
        let _ = panel.edit(&ctx.http, channel_id, panel_msg_id).await;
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
            let panel = match self.resolve_user_profile_cached(ctx, guild_id, state.owner_id) {
                Some((owner_name, owner_avatar)) => self.build_panel_v2_with_profile(
                    ctx,
                    guild_id,
                    &gs,
                    &state,
                    &owner_name,
                    owner_avatar.as_deref(),
                ),
                None => self.build_panel_v2(ctx, guild_id, &gs, &state).await,
            };
            let http = Arc::clone(&ctx.http);

            tasks.spawn(async move {
                let _ = panel.edit(&http, cid, panel_msg_id).await;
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
