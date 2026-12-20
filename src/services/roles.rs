use std::collections::HashMap;
use std::sync::Arc;

use serenity::all::{
    ButtonStyle, ChannelId, Colour, ComponentInteraction, Context, CreateActionRow, CreateButton,
    CreateInteractionResponse, CreateInteractionResponseMessage, EditInteractionResponse, GuildId,
    MessageId, Reaction, RoleId,
};
use tokio::task::JoinSet;
use tracing::{error, info, warn};

use crate::domain::{GuildSettings, Language, PanelMode, RoleBinding, RolePanelInfo};
use crate::i18n;
use crate::infra::SettingsStore;
use crate::ui::{
    RenderedCard, V2Container, V2Message, components_v2, interaction as ui_ix, render,
};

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

    if matched_roles.len() == 1 {
        let role_id = matched_roles[0];
        match ctx
            .http
            .add_member_role(guild_id, user_id, role_id, Some("Emoji role selection"))
            .await
        {
            Ok(_) => info!("[Roles] Granted role {role_id} to {user_id} via reaction"),
            Err(err) => error!("[Roles] Failed granting role {role_id} to {user_id}: {err}"),
        }
        return;
    }

    let mut tasks = JoinSet::new();
    for role_id in matched_roles {
        let http = Arc::clone(&ctx.http);
        tasks.spawn(async move {
            match http
                .add_member_role(guild_id, user_id, role_id, Some("Emoji role selection"))
                .await
            {
                Ok(_) => info!("[Roles] Granted role {role_id} to {user_id} via reaction"),
                Err(err) => error!("[Roles] Failed granting role {role_id} to {user_id}: {err}"),
            }
        });
    }
    while tasks.join_next().await.is_some() {}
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

    if matched_roles.len() == 1 {
        let role_id = matched_roles[0];
        match ctx
            .http
            .remove_member_role(guild_id, user_id, role_id, Some("Removed emoji reaction"))
            .await
        {
            Ok(_) => info!("[Roles] Removed role {role_id} from {user_id} via reaction"),
            Err(err) => warn!("[Roles] Failed removing role {role_id} from {user_id}: {err}"),
        }
        return;
    }

    let mut tasks = JoinSet::new();
    for role_id in matched_roles {
        let http = Arc::clone(&ctx.http);
        tasks.spawn(async move {
            match http
                .remove_member_role(guild_id, user_id, role_id, Some("Removed emoji reaction"))
                .await
            {
                Ok(_) => info!("[Roles] Removed role {role_id} from {user_id} via reaction"),
                Err(err) => warn!("[Roles] Failed removing role {role_id} from {user_id}: {err}"),
            }
        });
    }
    while tasks.join_next().await.is_some() {}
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
    let fallback_color = Colour::new(0x22C55E);

    match mode {
        PanelMode::Reactions => {
            let embed = render::render_embed_from_template(
                tpl,
                &vars,
                &settings.emojis,
                fallback_color,
                None,
                guild_icon,
                server_name,
            );
            RenderedCard::classic(
                render::render_template(&tpl.content, &vars, &settings.emojis),
                embed,
                Vec::new(),
            )
        }
        PanelMode::Buttons => build_roles_v2_card(
            settings,
            server_name,
            guild_icon,
            &bindings,
            role_names,
            &vars,
            fallback_color,
        ),
    }
}

fn build_roles_v2_card(
    settings: &GuildSettings,
    server_name: &str,
    guild_icon: Option<&str>,
    bindings: &[&RoleBinding],
    role_names: &HashMap<u64, String>,
    full_vars: &[(&str, &str)],
    fallback_color: Colour,
) -> RenderedCard {
    const DISCORD_MAX_V2_COMPONENTS: usize = 40;

    let lang = settings.language;
    let tpl = &settings.templates.verify;
    let color = render::parse_hex_color(&tpl.color_hex, fallback_color);
    let top_content = render::render_template(&tpl.content, full_vars, &settings.emojis);
    let title = render::render_template(&tpl.title, full_vars, &settings.emojis);

    let unique_bindings = collect_unique_role_bindings(bindings);

    let has_top = !top_content.trim().is_empty();
    let has_icon = guild_icon.is_some_and(components_v2::is_http_url);
    let has_banner = tpl
        .image_url
        .as_deref()
        .is_some_and(components_v2::is_http_url);

    // Overhead in inline mode:
    // optional top text (1) + Container (1) + intro block (3 with thumbnail, 1 without)
    // + divider (1) + optional banner (1) + footer text (1).
    let inline_overhead =
        usize::from(has_top) + 1 + if has_icon { 3 } else { 1 } + 1 + usize::from(has_banner) + 1;
    let max_inline_roles = DISCORD_MAX_V2_COMPONENTS.saturating_sub(inline_overhead) / 3;

    let mut container = V2Container::new(color);
    let mut external_rows = Vec::new();

    if unique_bindings.is_empty() {
        let full_desc = render::render_template(&tpl.description, full_vars, &settings.emojis);
        if !title.trim().is_empty() {
            container.add_text(format!("### {}", title.trim()));
            container.add_divider();
        }
        container.add_section_thumbnail(full_desc, guild_icon);
    } else if unique_bindings.len() <= max_inline_roles {
        // Strip `{role_list}` from the intro text so roles are not duplicated above their inline rows.
        let intro_vars: Vec<(&str, &str)> = full_vars
            .iter()
            .map(|&(k, v)| if k == "role_list" { (k, "") } else { (k, v) })
            .collect();
        let intro_desc = render::render_template(&tpl.description, &intro_vars, &settings.emojis);

        let mut intro_parts = Vec::new();
        if !title.trim().is_empty() {
            intro_parts.push(format!("### {}", title.trim()));
        }
        if !intro_desc.trim().is_empty() {
            intro_parts.push(intro_desc.trim().to_string());
        }
        let intro_block = if intro_parts.is_empty() {
            format!("### {server_name}")
        } else {
            intro_parts.join("\n")
        };

        container.add_section_thumbnail(intro_block, guild_icon);
        container.add_divider();

        for b in &unique_bindings {
            let line = format_single_role_line(b);
            let btn = build_single_role_button(b, role_names, lang);
            container.add_section_button(line, btn);
        }
    } else {
        // 12..=25 roles: render the complete role list inside the Container and place
        // 5-per-row toggle buttons directly underneath so total V2 components stay <= 40.
        let full_desc = render::render_template(&tpl.description, full_vars, &settings.emojis);
        if !title.trim().is_empty() {
            container.add_text(format!("### {}", title.trim()));
            container.add_divider();
        }
        container.add_section_thumbnail(full_desc, guild_icon);
        external_rows = build_role_buttons_from_unique(&unique_bindings, role_names, lang);
    }

    container.add_banner(tpl.image_url.as_deref());
    container.add_text(render::footer_subtext(server_name));

    let mut msg = V2Message::with_container(container).suppress_mentions(true);
    msg.prepend_text_if_non_empty(top_content);
    msg.push_action_rows(external_rows);
    RenderedCard::v2(msg)
}

fn format_single_role_line(b: &RoleBinding) -> String {
    match b.label.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(desc) => format!("• {} <@&{}> — {}", b.emoji, b.role_id, desc),
        None => format!("• {} <@&{}>", b.emoji, b.role_id),
    }
}

fn format_role_list(bindings: &[&RoleBinding], lang: Language) -> String {
    if !bindings.is_empty() {
        return bindings
            .iter()
            .map(|b| format_single_role_line(b))
            .collect::<Vec<_>>()
            .join("\n");
    }

    i18n::t(lang, "services.roles.empty_list").to_string()
}

fn collect_unique_role_bindings<'a>(bindings: &[&'a RoleBinding]) -> Vec<&'a RoleBinding> {
    let mut unique = Vec::new();
    let mut seen_roles = Vec::new();
    for &b in bindings {
        if seen_roles.contains(&b.role_id) {
            continue;
        }
        seen_roles.push(b.role_id);
        unique.push(b);
        if unique.len() == 25 {
            break;
        }
    }
    unique
}

fn build_single_role_button(
    b: &RoleBinding,
    role_names: &HashMap<u64, String>,
    lang: Language,
) -> CreateButton {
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

    render::button_with_emoji(
        CreateButton::new(format!("roles:toggle:{}", b.role_id)).style(ButtonStyle::Secondary),
        &b.emoji,
        &short_label,
    )
}

fn build_role_buttons_from_unique(
    unique_bindings: &[&RoleBinding],
    role_names: &HashMap<u64, String>,
    lang: Language,
) -> Vec<CreateActionRow> {
    if unique_bindings.is_empty() {
        return Vec::new();
    }

    let mut rows = Vec::new();
    let mut current_row = Vec::new();

    for b in unique_bindings {
        current_row.push(build_single_role_button(b, role_names, lang));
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

    if let Err(err) = card.edit_message(&ctx.http, channel_id, message_id).await {
        warn!(
            "[Roles] Could not update panel message {} in {}: {err}",
            panel.message_id, panel.channel_id
        );
    }
}

pub async fn sync_all_panels_on_discord(
    ctx: &Context,
    guild_id: GuildId,
    settings: &GuildSettings,
) {
    if settings.role_panels.is_empty() {
        return;
    }

    let (server_name, guild_icon) = ctx
        .cache
        .guild(guild_id)
        .map(|g| (g.name.clone(), g.icon_url()))
        .unwrap_or_else(|| ("Server".to_string(), None));
    let role_names = collect_guild_role_names(ctx, guild_id);

    let mut tasks = JoinSet::new();
    for panel in &settings.role_panels {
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
        let http = Arc::clone(&ctx.http);

        tasks.spawn(async move {
            if let Err(err) = card.edit_message(&http, channel_id, message_id).await {
                warn!(
                    "[Roles] Could not update panel message {} in {}: {err}",
                    message_id, channel_id
                );
            }
        });
    }
    while tasks.join_next().await.is_some() {}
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

    let optimistic_reply = if has_role {
        i18n::tf(lang, "services.roles.removed_role", &[("role_id", &rid_s)])
    } else {
        i18n::tf(
            lang,
            "services.roles.added_role",
            &[
                ("emoji", settings.emojis.get("verify")),
                ("role_id", &rid_s),
            ],
        )
    };

    let role_fut = async {
        if has_role {
            ctx.http
                .remove_member_role(
                    guild_id,
                    interaction.user.id,
                    role_id,
                    Some("Role panel toggle off"),
                )
                .await
        } else {
            ctx.http
                .add_member_role(
                    guild_id,
                    interaction.user.id,
                    role_id,
                    Some("Role panel toggle on"),
                )
                .await
        }
    };

    let reply_fut = interaction.create_response(
        &ctx.http,
        CreateInteractionResponse::Message(
            CreateInteractionResponseMessage::new()
                .content(&optimistic_reply)
                .ephemeral(true),
        ),
    );

    let (role_res, reply_res) = tokio::join!(role_fut, reply_fut);

    if let Err(err) = role_res {
        if has_role {
            error!("[Roles] Failed removing role {role_id}: {err}");
        } else {
            error!("[Roles] Failed granting role {role_id}: {err}");
        }
        let err_msg = i18n::t(lang, "services.roles.update_failed");
        if reply_res.is_ok() {
            let _ = interaction
                .edit_response(&ctx.http, EditInteractionResponse::new().content(err_msg))
                .await;
        } else {
            ui_ix::reply_component_ephemeral(ctx, interaction, err_msg).await;
        }
    } else if let Err(err) = reply_res {
        error!(
            "[Interaction] Component reply failed for {}: {err}",
            interaction.data.custom_id
        );
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    fn count_v2_components(val: &Value) -> usize {
        let Some(obj) = val.as_object() else {
            return 0;
        };
        let mut total = usize::from(obj.contains_key("type"));
        if let Some(arr) = obj.get("components").and_then(Value::as_array) {
            for child in arr {
                total += count_v2_components(child);
            }
        }
        if let Some(acc) = obj.get("accessory") {
            total += count_v2_components(acc);
        }
        total
    }

    #[test]
    fn roles_v2_card_uses_inline_buttons_and_stays_under_40_components_up_to_25_roles() {
        let mut gs = GuildSettings::new(GuildId::new(1));
        gs.templates.verify.content = "Pick your roles:".to_string();
        gs.templates.verify.image_url = Some("https://example.com/banner.png".to_string());

        let mut role_names = HashMap::new();
        for i in 1..=5_u64 {
            role_names.insert(i, format!("Role{i}"));
            gs.role_bindings.push(RoleBinding {
                message_id: 100,
                channel_id: Some(10),
                emoji: "⭐".to_string(),
                role_id: i,
                label: Some(format!("Desc {i}")),
                button_label: None,
            });
        }

        let inline_card = build_roles_card(
            &gs,
            "TestServer",
            Some("https://example.com/icon.png"),
            Some(100),
            PanelMode::Buttons,
            &role_names,
        );
        let RenderedCard::V2(inline_msg) = inline_card else {
            panic!("expected V2 card for Buttons mode");
        };
        let inline_json = inline_msg.to_create_payload();
        let inline_total: usize = inline_json["components"]
            .as_array()
            .unwrap()
            .iter()
            .map(count_v2_components)
            .sum();
        assert!(inline_total <= 40, "inline total was {inline_total}");
        // Only top text + Container (no external ActionRows when <= max_inline_roles)
        assert_eq!(inline_json["components"].as_array().unwrap().len(), 2);

        // Expand to 25 roles and confirm overflow layout also stays <= 40 components.
        for i in 6..=25_u64 {
            role_names.insert(i, format!("Role{i}"));
            gs.role_bindings.push(RoleBinding {
                message_id: 100,
                channel_id: Some(10),
                emoji: "⭐".to_string(),
                role_id: i,
                label: None,
                button_label: None,
            });
        }

        let overflow_card = build_roles_card(
            &gs,
            "TestServer",
            Some("https://example.com/icon.png"),
            Some(100),
            PanelMode::Buttons,
            &role_names,
        );
        let RenderedCard::V2(overflow_msg) = overflow_card else {
            panic!("expected V2 card for Buttons mode");
        };
        let overflow_json = overflow_msg.to_create_payload();
        let overflow_total: usize = overflow_json["components"]
            .as_array()
            .unwrap()
            .iter()
            .map(count_v2_components)
            .sum();
        assert!(overflow_total <= 40, "overflow total was {overflow_total}");
    }
}
