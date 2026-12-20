use serenity::all::{
    Colour, Context, CreateButton, GuildId, GuildMemberUpdateEvent, Member, PremiumTier, User,
};
use tracing::{error, info, warn};

use crate::domain::GuildSettings;
use crate::i18n;
use crate::infra::{SettingsStore, telemetry};
use crate::services::invites::{InviteTracker, ResolvedJoinInvite};
use crate::ui::{RenderedCard, V2Container, V2Message, render};

pub struct MemberWelcomeData<'a> {
    pub guild_id: GuildId,
    pub server_name: &'a str,
    pub member_count: u64,
    pub user_id: u64,
    pub display_name: &'a str,
    pub avatar_url: &'a str,
    pub created_unix: i64,
    pub invite_info: &'a ResolvedJoinInvite,
}

pub fn build_welcome_card(settings: &GuildSettings, data: &MemberWelcomeData<'_>) -> RenderedCard {
    let lang = settings.language;
    let roles_mention = settings
        .roles_channel_id
        .map(|id| format!("<#{id}>"))
        .unwrap_or_else(|| i18n::t(lang, "common.roles_channel_fallback").to_string());
    let user_mention = format!("<@{}>", data.user_id);
    let count_str = data.member_count.max(1).to_string();
    let created_str = format!("<t:{}:R>", data.created_unix);
    let uses_str = data.invite_info.uses.to_string();
    let default_emoji = settings.emojis.get("welcome");

    let vars = [
        ("emoji", default_emoji),
        ("user", user_mention.as_str()),
        ("name", data.display_name),
        ("server", data.server_name),
        ("count", count_str.as_str()),
        ("roles_channel", roles_mention.as_str()),
        ("created", created_str.as_str()),
        ("inviter", data.invite_info.inviter_mention.as_str()),
        ("inviter_name", data.invite_info.inviter_name.as_str()),
        ("invite_code", data.invite_info.code.as_str()),
        ("invite_uses", uses_str.as_str()),
    ];

    let tpl = &settings.templates.welcome;
    let color = render::parse_hex_color(&tpl.color_hex, Colour::new(0x10B981));
    let top_content = render::render_template(&tpl.content, &vars, &settings.emojis);
    let title = render::render_template(&tpl.title, &vars, &settings.emojis);
    let description = render::render_template(&tpl.description, &vars, &settings.emojis);

    let mut container = V2Container::new(color);
    if !title.trim().is_empty() {
        container.add_text(format!("### {}", title.trim()));
        container.add_divider();
    }
    container.add_section_thumbnail(description, Some(data.avatar_url));
    container.add_banner(tpl.image_url.as_deref());

    let footer_line = render::footer_subtext(data.server_name);
    if let Some(rc_id) = settings.roles_channel_id {
        let jump_url = format!(
            "https://discord.com/channels/{}/{rc_id}",
            data.guild_id.get()
        );
        let label = tpl
            .button_label
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| i18n::t(lang, "services.welcome.btn_select_roles"));
        let btn = render::button_with_emoji(
            CreateButton::new_link(jump_url),
            settings.emojis.get("verify"),
            label,
        );
        container.add_divider();
        container.add_section_button(footer_line, btn);
    } else {
        container.add_text(footer_line);
    }

    let allowed_users = if top_content.contains(&user_mention) {
        vec![data.user_id]
    } else {
        Vec::new()
    };

    let mut msg = V2Message::with_container(container).allow_only_users(allowed_users);
    msg.prepend_text_if_non_empty(top_content);
    RenderedCard::v2(msg)
}

pub fn build_welcome_dm_card(
    settings: &GuildSettings,
    guild_id: GuildId,
    server_name: &str,
    guild_icon: Option<&str>,
    user_id: u64,
    display_name: &str,
) -> RenderedCard {
    let lang = settings.language;
    let roles_mention = settings
        .roles_channel_id
        .map(|id| format!("<#{id}>"))
        .unwrap_or_else(|| i18n::t(lang, "common.roles_channel_fallback").to_string());
    let user_mention = format!("<@{user_id}>");
    let default_emoji = settings.emojis.get("welcome");

    let vars = [
        ("emoji", default_emoji),
        ("user", user_mention.as_str()),
        ("name", display_name),
        ("server", server_name),
        ("roles_channel", roles_mention.as_str()),
    ];

    let tpl = &settings.templates.welcome_dm;
    let color = render::parse_hex_color(&tpl.color_hex, Colour::new(0x3B82F6));
    let top_content = render::render_template(&tpl.content, &vars, &settings.emojis);
    let title = render::render_template(&tpl.title, &vars, &settings.emojis);
    let description = render::render_template(&tpl.description, &vars, &settings.emojis);

    let mut container = V2Container::new(color);
    if !title.trim().is_empty() {
        container.add_text(format!("### {}", title.trim()));
        container.add_divider();
    }
    container.add_section_thumbnail(description, guild_icon);
    container.add_banner(tpl.image_url.as_deref());

    let footer_line = render::footer_subtext(server_name);
    if let Some(rc_id) = settings.roles_channel_id {
        let jump_url = format!("https://discord.com/channels/{}/{rc_id}", guild_id.get());
        let label = tpl
            .button_label
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| i18n::t(lang, "services.welcome.btn_open_roles"));
        let btn = render::button_with_emoji(
            CreateButton::new_link(jump_url),
            settings.emojis.get("verify"),
            label,
        );
        container.add_divider();
        container.add_section_button(footer_line, btn);
    } else {
        container.add_text(footer_line);
    }

    let mut msg = V2Message::with_container(container);
    msg.prepend_text_if_non_empty(top_content);
    RenderedCard::v2(msg)
}

pub fn build_farewell_card(
    settings: &GuildSettings,
    server_name: &str,
    member_count: u64,
    user_id: u64,
    display_name: &str,
    avatar_url: &str,
) -> RenderedCard {
    let user_mention = format!("<@{user_id}>");
    let count_str = member_count.to_string();
    let default_emoji = settings.emojis.get("farewell");

    let vars = [
        ("emoji", default_emoji),
        ("user", user_mention.as_str()),
        ("name", display_name),
        ("server", server_name),
        ("count", count_str.as_str()),
    ];

    let tpl = &settings.templates.farewell;
    let embed = render::render_embed_from_template(
        tpl,
        &vars,
        &settings.emojis,
        Colour::new(0xEF4444),
        Some((display_name, avatar_url)),
        Some(avatar_url),
        server_name,
    );

    RenderedCard::classic(
        render::render_template(&tpl.content, &vars, &settings.emojis),
        embed,
        Vec::new(),
    )
}

pub fn build_boost_card(
    settings: &GuildSettings,
    server_name: &str,
    user_id: u64,
    display_name: &str,
    avatar_url: &str,
    boost_count: usize,
    boost_tier: u8,
) -> RenderedCard {
    let next_target = if boost_count < 2 {
        2
    } else if boost_count < 7 {
        7
    } else {
        14
    };
    let bar = render::progress_bar(boost_count, next_target, 10);
    let user_mention = format!("<@{user_id}>");
    let count_str = boost_count.to_string();
    let tier_str = boost_tier.to_string();
    let target_str = next_target.to_string();
    let default_emoji = settings.emojis.get("boost");

    let vars = [
        ("emoji", default_emoji),
        ("user", user_mention.as_str()),
        ("name", display_name),
        ("server", server_name),
        ("boost_count", count_str.as_str()),
        ("boost_tier", tier_str.as_str()),
        ("boost_target", target_str.as_str()),
        ("boost_bar", bar.as_str()),
    ];

    let tpl = &settings.templates.boost;
    let embed = render::render_embed_from_template(
        tpl,
        &vars,
        &settings.emojis,
        Colour::new(0xF47FFF),
        Some((display_name, avatar_url)),
        Some(avatar_url),
        server_name,
    );

    RenderedCard::classic(
        render::render_template(&tpl.content, &vars, &settings.emojis),
        embed,
        Vec::new(),
    )
}

fn template_uses_invite_vars(settings: &GuildSettings) -> bool {
    let tpl = &settings.templates.welcome;
    [&tpl.content, &tpl.title, &tpl.description]
        .iter()
        .any(|s| s.contains("{inviter") || s.contains("{invite_"))
}

pub async fn handle_member_join(
    ctx: &Context,
    store: &SettingsStore,
    invites: &InviteTracker,
    new_member: &Member,
) {
    let settings = store.get(new_member.guild_id);
    let user = &new_member.user;

    let should_send_dm = settings.welcome_dm_enabled && !user.bot;
    let welcome_ch = if settings.welcome_enabled {
        settings.welcome_channel()
    } else {
        None
    };

    if !should_send_dm && welcome_ch.is_none() {
        return;
    }

    let display_name = new_member.display_name().to_string();
    let avatar_url = new_member.face();
    let created_unix = user.created_at().unix_timestamp();

    let (server_name, guild_icon, member_count) = ctx
        .cache
        .guild(new_member.guild_id)
        .map(|g| (g.name.clone(), g.icon_url(), g.member_count))
        .unwrap_or_else(|| ("Server".to_string(), None, 1));

    let dm_fut = async {
        if !should_send_dm {
            return;
        }
        let dm_card = build_welcome_dm_card(
            &settings,
            new_member.guild_id,
            &server_name,
            guild_icon.as_deref(),
            user.id.get(),
            &display_name,
        );
        match dm_card.send_dm(&ctx.http, user).await {
            Ok(_) => info!("[Welcome] Sent onboarding DM to {}", user.name),
            Err(_) => warn!("[Welcome] Could not send DM to {}", user.name),
        }
    };

    let channel_fut = async {
        let Some(welcome_ch) = welcome_ch else {
            return;
        };

        let invite_info = if user.bot {
            ResolvedJoinInvite {
                inviter_mention: "OAuth2 Integration".to_string(),
                inviter_name: "OAuth2".to_string(),
                code: "oauth2".to_string(),
                uses: 0,
            }
        } else if template_uses_invite_vars(&settings) {
            invites.resolve_member_join(ctx, new_member.guild_id).await
        } else {
            ResolvedJoinInvite::default()
        };

        let card = build_welcome_card(
            &settings,
            &MemberWelcomeData {
                guild_id: new_member.guild_id,
                server_name: &server_name,
                member_count,
                user_id: user.id.get(),
                display_name: &display_name,
                avatar_url: &avatar_url,
                created_unix,
                invite_info: &invite_info,
            },
        );

        if let Err(err) = card.send_to_channel(&ctx.http, welcome_ch).await {
            error!(
                "[Welcome] Failed sending welcome card for {}: {err}",
                user.name
            );
        }
    };

    tokio::join!(dm_fut, channel_fut);
}

pub async fn handle_member_remove(
    ctx: &Context,
    store: &SettingsStore,
    guild_id: GuildId,
    user: &User,
    member_data: Option<&Member>,
) {
    let settings = store.get(guild_id);
    if !settings.farewell_enabled {
        return;
    }
    let Some(farewell_ch) = settings.effective_farewell_channel() else {
        return;
    };

    let display_name = member_data
        .map(|m| m.display_name().to_string())
        .or_else(|| user.global_name.clone())
        .unwrap_or_else(|| user.name.clone());
    let avatar_url = user.face();

    let (server_name, member_count) = ctx
        .cache
        .guild(guild_id)
        .map(|g| (g.name.clone(), g.member_count))
        .unwrap_or_else(|| ("Server".to_string(), 0));

    let card = build_farewell_card(
        &settings,
        &server_name,
        member_count,
        user.id.get(),
        &display_name,
        &avatar_url,
    );

    if let Err(err) = card.send_to_channel(&ctx.http, farewell_ch).await {
        error!(
            "[Farewell] Failed sending farewell card for {}: {err}",
            user.name
        );
    }
}

pub async fn handle_member_update(
    ctx: &Context,
    store: &SettingsStore,
    old_if_available: Option<&Member>,
    event: &GuildMemberUpdateEvent,
) {
    let Some(new_boost_ts) = event.premium_since else {
        return;
    };

    let is_fresh_boost = match old_if_available {
        Some(old) => match old.premium_since {
            None => true,
            Some(old_ts) => new_boost_ts.unix_timestamp() > old_ts.unix_timestamp(),
        },
        None => (telemetry::now_unix() - new_boost_ts.unix_timestamp()).abs() <= 120,
    };

    if !is_fresh_boost {
        return;
    }

    let settings = store.get(event.guild_id);
    if !settings.boost_enabled {
        return;
    }
    let Some(boost_ch) = settings.effective_boost_channel() else {
        return;
    };

    let display_name = event
        .nick
        .clone()
        .or_else(|| event.user.global_name.clone())
        .unwrap_or_else(|| event.user.name.clone());
    let avatar_url = event.user.face();

    let (server_name, boost_count, tier_num) = ctx
        .cache
        .guild(event.guild_id)
        .map(|g| {
            let count = g.premium_subscription_count.unwrap_or(1) as usize;
            let tier = match g.premium_tier {
                PremiumTier::Tier0 => 0,
                PremiumTier::Tier1 => 1,
                PremiumTier::Tier2 => 2,
                PremiumTier::Tier3 => 3,
                _ => 0,
            };
            (g.name.clone(), count, tier)
        })
        .unwrap_or_else(|| ("Server".to_string(), 1, 0));

    let card = build_boost_card(
        &settings,
        &server_name,
        event.user.id.get(),
        &display_name,
        &avatar_url,
        boost_count,
        tier_num,
    );

    if let Err(err) = card.send_to_channel(&ctx.http, boost_ch).await {
        error!("[Boost] Failed sending boost card for {display_name}: {err}");
    } else {
        info!("[Boost] Announced boost by {display_name}");
    }
}
