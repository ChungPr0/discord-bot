use std::collections::HashMap;

use serenity::all::{
    ButtonStyle, ChannelId, Colour, ComponentInteraction, Context, CreateActionRow, CreateButton,
    EditMessage, GuildId, MessageId, Reaction, RoleId,
};
use tracing::{error, info, warn};

use crate::domain::{GuildSettings, Language, PanelMode, RoleBinding, RolePanelInfo};
use crate::i18n;
use crate::infra::SettingsStore;
use crate::ui::{RenderedCard, interaction as ui_ix, render};

pub const ROLES_BUTTON_PREFIX: &str = "roles:";

pub async fn handle_reaction_add(ctx: &Context, store: &SettingsStore, reaction: &Reaction) {
    let Some(guild_id) = reaction.guild_id else {
        return;
    };
    let Some(user_id) = reaction.user_id else {
        return;
    };
    if user_id == ctx.cache.current_user().id {
        return;
    }
    if reaction.member.as_ref().is_some_and(|m| m.user.bot) {
        return;
    }

    let settings = store.get(guild_id);
    let msg_id = reaction.message_id.get();

    let matched_roles: Vec<RoleId> = settings
        .role_bindings
        .iter()
        .filter(|b| b.message_id == msg_id && render::reaction_matches(&reaction.emoji, &b.emoji))
        .map(|b| RoleId::new(b.role_id))
        .collect();

    for role_id in matched_roles {
        match ctx
            .http
            .add_member_role(guild_id, user_id, role_id, Some("Emoji role selection"))
            .await
        {
            Ok(_) => info!("[Roles] Granted role {role_id} to {user_id} via reaction"),
            Err(err) => error!("[Roles] Failed granting role {role_id} to {user_id}: {err}"),
        }
    }
}

pub async fn handle_reaction_remove(ctx: &Context, store: &SettingsStore, reaction: &Reaction) {
    let Some(guild_id) = reaction.guild_id else {
        return;
    };
    let Some(user_id) = reaction.user_id else {
        return;
    };
    if user_id == ctx.cache.current_user().id {
        return;
    }

    let settings = store.get(guild_id);
    let msg_id = reaction.message_id.get();

    let matched_roles: Vec<RoleId> = settings
        .role_bindings
        .iter()
        .filter(|b| b.message_id == msg_id && render::reaction_matches(&reaction.emoji, &b.emoji))
        .map(|b| RoleId::new(b.role_id))
        .collect();

    for role_id in matched_roles {
        match ctx
            .http
            .remove_member_role(guild_id, user_id, role_id, Some("Removed emoji reaction"))
            .await
        {
            Ok(_) => info!("[Roles] Removed role {role_id} from {user_id} via reaction"),
            Err(err) => warn!("[Roles] Failed removing role {role_id} from {user_id}: {err}"),
        }
    }
}

pub fn build_roles_card(
    settings: &GuildSettings,
    server_name: &str,
    guild_icon: Option<&str>,
    panel_message_id: Option<u64>,
    mode: PanelMode,
    role_names: &HashMap<u64, String>,
) -> RenderedCard {
    let target_msg_id = panel_message_id.or(settings.active_panel_message_id);
    let bindings: Vec<&RoleBinding> = match target_msg_id {
        Some(mid) => settings.bindings_for_message(mid),
        None => Vec::new(),
    };

    let lang = settings.language;
    let role_list_str = format_role_list(&bindings, lang);
    let roles_channel = settings
        .roles_channel_id
        .map(|id| format!("<#{id}>"))
        .unwrap_or_else(|| i18n::t(lang, "common.roles_channel_fallback").to_string());
    let default_emoji = settings.emojis.get("verify");

    let vars = [
        ("emoji", default_emoji),
        ("server", server_name),
        ("roles_channel", roles_channel.as_str()),
        ("role_list", role_list_str.as_str()),
    ];

    let tpl = &settings.templates.verify;
    let embed = render::render_embed_from_template(
        tpl,
        &vars,
        &settings.emojis,
        Colour::new(0x22C55E),
        None,
        guild_icon,
        server_name,
    );

    let components = match mode {
        PanelMode::Reactions => Vec::new(),
        PanelMode::Buttons => build_role_buttons(&bindings, role_names, lang),
    };

    RenderedCard {
        content: render::render_template(&tpl.content, &vars, &settings.emojis),
        embed,
        components,
    }
}

fn format_role_list(bindings: &[&RoleBinding], lang: Language) -> String {
    if !bindings.is_empty() {
        return bindings
            .iter()
            .map(
                |b| match b.label.as_deref().filter(|s| !s.trim().is_empty()) {
                    Some(desc) => format!("• {} <@&{}> — {}", b.emoji, b.role_id, desc),
                    None => format!("• {} <@&{}>", b.emoji, b.role_id),
                },
            )
            .collect::<Vec<_>>()
            .join("\n");
    }

    i18n::t(lang, "services.roles.empty_list").to_string()
}

fn build_role_buttons(
    bindings: &[&RoleBinding],
    role_names: &HashMap<u64, String>,
    lang: Language,
) -> Vec<CreateActionRow> {
    if bindings.is_empty() {
        return Vec::new();
    }

    let mut rows = Vec::new();
    let mut current_row = Vec::new();
    let mut seen_roles = Vec::new();

    for b in bindings.iter().take(25) {
        if seen_roles.contains(&b.role_id) {
            continue;
        }
        seen_roles.push(b.role_id);

        let button_text = match b
            .button_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(custom) => custom.to_string(),
            None => {
                let role_name = role_names
                    .get(&b.role_id)
                    .map(String::as_str)
                    .unwrap_or("Role");
                i18n::tf(
                    lang,
                    "services.roles.default_button",
                    &[("role", role_name)],
                )
            }
        };
        let short_label: String = button_text.chars().take(75).collect();

        let btn = render::button_with_emoji(
            CreateButton::new(format!("roles:toggle:{}", b.role_id)).style(ButtonStyle::Secondary),
            &b.emoji,
            &short_label,
        );
        current_row.push(btn);

        if current_row.len() == 5 {
            rows.push(CreateActionRow::Buttons(current_row));
            current_row = Vec::new();
        }
    }

    if !current_row.is_empty() {
        rows.push(CreateActionRow::Buttons(current_row));
    }

    rows
}

pub fn collect_guild_role_names(ctx: &Context, guild_id: GuildId) -> HashMap<u64, String> {
    ctx.cache
        .guild(guild_id)
        .map(|g| {
            g.roles
                .iter()
                .map(|(rid, role)| (rid.get(), role.name.clone()))
                .collect()
        })
        .unwrap_or_default()
}

pub async fn sync_panel_on_discord(
    ctx: &Context,
    guild_id: GuildId,
    settings: &GuildSettings,
    panel: &RolePanelInfo,
) {
    let (server_name, guild_icon) = ctx
        .cache
        .guild(guild_id)
        .map(|g| (g.name.clone(), g.icon_url()))
        .unwrap_or_else(|| ("Server".to_string(), None));
    let role_names = collect_guild_role_names(ctx, guild_id);

    let card = build_roles_card(
        settings,
        &server_name,
        guild_icon.as_deref(),
        Some(panel.message_id),
        panel.mode,
        &role_names,
    );

    let channel_id = ChannelId::new(panel.channel_id);
    let message_id = MessageId::new(panel.message_id);

    let edit = EditMessage::new()
        .content(card.content)
        .embed(card.embed)
        .components(card.components);

    if let Err(err) = channel_id.edit_message(&ctx.http, message_id, edit).await {
        warn!(
            "[Roles] Could not update panel message {} in {}: {err}",
            panel.message_id, panel.channel_id
        );
        return;
    }

    if panel.mode == PanelMode::Reactions {
        for b in settings.bindings_for_message(panel.message_id) {
            if let Some(reaction_type) = render::parse_emoji(&b.emoji) {
                let _ = channel_id
                    .create_reaction(&ctx.http, message_id, reaction_type)
                    .await;
            }
        }
    }
}

pub async fn handle_role_button(
    ctx: &Context,
    store: &SettingsStore,
    interaction: &ComponentInteraction,
) {
    let Some(guild_id) = interaction.guild_id else {
        return;
    };
    let settings = store.get(guild_id);
    let lang = settings.language;
    let custom_id = interaction.data.custom_id.as_str();

    let target_rid_u64 = if custom_id == "verify:claim_role" {
        match settings.role_bindings.first() {
            Some(first) => Some(first.role_id),
            None => {
                ui_ix::reply_component_ephemeral(
                    ctx,
                    interaction,
                    i18n::t(lang, "services.roles.panel_no_roles"),
                )
                .await;
                return;
            }
        }
    } else {
        custom_id
            .strip_prefix("roles:toggle:")
            .or_else(|| custom_id.strip_prefix("verify:toggle:"))
            .and_then(|raw| raw.parse::<u64>().ok())
    };

    let Some(rid_u64) = target_rid_u64 else {
        return;
    };
    let role_id = RoleId::new(rid_u64);
    let rid_s = rid_u64.to_string();

    let has_role = interaction
        .member
        .as_ref()
        .is_some_and(|m| m.roles.contains(&role_id));

    let role_err_msg = i18n::t(lang, "services.roles.update_failed").to_string();

    let reply_text = if has_role {
        match ctx
            .http
            .remove_member_role(
                guild_id,
                interaction.user.id,
                role_id,
                Some("Role panel toggle off"),
            )
            .await
        {
            Ok(_) => i18n::tf(lang, "services.roles.removed_role", &[("role_id", &rid_s)]),
            Err(err) => {
                error!("[Roles] Failed removing role {role_id}: {err}");
                role_err_msg
            }
        }
    } else {
        match ctx
            .http
            .add_member_role(
                guild_id,
                interaction.user.id,
                role_id,
                Some("Role panel toggle on"),
            )
            .await
        {
            Ok(_) => i18n::tf(
                lang,
                "services.roles.added_role",
                &[
                    ("emoji", settings.emojis.get("verify")),
                    ("role_id", &rid_s),
                ],
            ),
            Err(err) => {
                error!("[Roles] Failed granting role {role_id}: {err}");
                role_err_msg
            }
        }
    };

    ui_ix::reply_component_ephemeral(ctx, interaction, &reply_text).await;
}
