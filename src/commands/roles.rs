use std::collections::BTreeMap;
use std::sync::Arc;

use serenity::all::{
    ChannelId, ChannelType, CommandInteraction, CommandOptionType, Context, CreateCommand,
    CreateCommandOption, CreateEmbed, CreateInteractionResponseMessage, MessageId, Permissions,
    ResolvedValue,
};
use tokio::task::JoinSet;
use tracing::warn;

use crate::domain::{PanelMode, RoleBinding, RolePanelInfo};
use crate::i18n;
use crate::services::roles as roles_svc;
use crate::state::AppState;
use crate::ui::{COLOR_PRIMARY, interaction as ui_ix, render};

pub fn definition() -> CreateCommand {
    let panel = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "panel",
        i18n::en("cmd.roles.sub_panel"),
    )
    .description_localized("vi", i18n::vi("cmd.roles.sub_panel"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Channel,
            "channel",
            i18n::en("cmd.roles.opt_panel_channel"),
        )
        .description_localized("vi", i18n::vi("cmd.roles.opt_panel_channel"))
        .channel_types(vec![ChannelType::Text]),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "mode",
            i18n::en("cmd.roles.opt_panel_mode"),
        )
        .description_localized("vi", i18n::vi("cmd.roles.opt_panel_mode"))
        .add_string_choice("Emoji Reactions", "reactions")
        .add_string_choice("Toggle Buttons", "buttons"),
    );

    let add = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "add",
        i18n::en("cmd.roles.sub_add"),
    )
    .description_localized("vi", i18n::vi("cmd.roles.sub_add"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Role,
            "role",
            i18n::en("cmd.roles.opt_add_role"),
        )
        .description_localized("vi", i18n::vi("cmd.roles.opt_add_role"))
        .required(true),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "emoji",
            i18n::en("cmd.roles.opt_add_emoji"),
        )
        .description_localized("vi", i18n::vi("cmd.roles.opt_add_emoji"))
        .required(true),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "label",
            i18n::en("cmd.roles.opt_add_label"),
        )
        .description_localized("vi", i18n::vi("cmd.roles.opt_add_label"))
        .max_length(80),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "button_label",
            i18n::en("cmd.roles.opt_add_button_label"),
        )
        .description_localized("vi", i18n::vi("cmd.roles.opt_add_button_label"))
        .max_length(75),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "message_id",
            i18n::en("cmd.roles.opt_add_message_id"),
        )
        .description_localized("vi", i18n::vi("cmd.roles.opt_add_message_id")),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Channel,
            "channel",
            i18n::en("cmd.roles.opt_add_channel"),
        )
        .description_localized("vi", i18n::vi("cmd.roles.opt_add_channel"))
        .channel_types(vec![ChannelType::Text]),
    );

    let remove = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "remove",
        i18n::en("cmd.roles.sub_remove"),
    )
    .description_localized("vi", i18n::vi("cmd.roles.sub_remove"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Role,
            "role",
            i18n::en("cmd.roles.opt_remove_role"),
        )
        .description_localized("vi", i18n::vi("cmd.roles.opt_remove_role")),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "emoji",
            i18n::en("cmd.roles.opt_remove_emoji"),
        )
        .description_localized("vi", i18n::vi("cmd.roles.opt_remove_emoji")),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "message_id",
            i18n::en("cmd.roles.opt_remove_message_id"),
        )
        .description_localized("vi", i18n::vi("cmd.roles.opt_remove_message_id")),
    );

    let list = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "list",
        i18n::en("cmd.roles.sub_list"),
    )
    .description_localized("vi", i18n::vi("cmd.roles.sub_list"));

    let clear = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "clear",
        i18n::en("cmd.roles.sub_clear"),
    )
    .description_localized("vi", i18n::vi("cmd.roles.sub_clear"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "message_id",
            i18n::en("cmd.roles.opt_clear_message_id"),
        )
        .description_localized("vi", i18n::vi("cmd.roles.opt_clear_message_id")),
    );

    CreateCommand::new("roles")
        .description(i18n::en("cmd.roles.desc"))
        .description_localized("vi", i18n::vi("cmd.roles.desc"))
        .default_member_permissions(Permissions::MANAGE_ROLES)
        .add_option(panel)
        .add_option(add)
        .add_option(remove)
        .add_option(list)
        .add_option(clear)
}

pub async fn execute(ctx: &Context, command: &CommandInteraction, app: &AppState) {
    let lang = ui_ix::resolve_command_lang(app, command);
    let Some(guild_id) = command.guild_id else {
        ui_ix::reply_cmd_ephemeral(ctx, command, i18n::t(lang, "common.guild_only")).await;
        return;
    };
    if !ui_ix::require_manage_roles(ctx, command, lang).await {
        return;
    }

    let options = command.data.options();
    let Some(sub) = options.first() else {
        return;
    };
    let gs = app.settings.get(guild_id);
    let lang = gs.language;

    match (sub.name, &sub.value) {
        ("panel", ResolvedValue::SubCommand(sub_opts)) => {
            let target_channel = ui_ix::extract_channel_opt(sub_opts, "channel")
                .or_else(|| gs.roles_channel())
                .unwrap_or(command.channel_id);

            let mode = match ui_ix::extract_str_opt(sub_opts, "mode") {
                Some("buttons") => PanelMode::Buttons,
                _ => PanelMode::Reactions,
            };

            let (server_name, guild_icon) = ctx
                .cache
                .guild(guild_id)
                .map(|g| (g.name.clone(), g.icon_url()))
                .unwrap_or_else(|| ("Server".to_string(), None));
            let role_names = roles_svc::collect_guild_role_names(ctx, guild_id);

            let card = roles_svc::build_roles_card(
                &gs,
                &server_name,
                guild_icon.as_deref(),
                Some(0),
                mode,
                &role_names,
            );

            match target_channel
                .send_message(&ctx.http, card.into_create_message())
                .await
            {
                Ok(sent_msg) => {
                    let msg_id_u64 = sent_msg.id.get();
                    let _ = app.settings.update(guild_id, |s| {
                        s.role_panels.push(RolePanelInfo {
                            message_id: msg_id_u64,
                            channel_id: target_channel.get(),
                            mode,
                        });
                        s.active_panel_message_id = Some(msg_id_u64);
                    });

                    let mid_s = msg_id_u64.to_string();
                    let cid_s = target_channel.get().to_string();
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        &i18n::tf(
                            lang,
                            "cmd.roles.panel_created",
                            &[("message_id", &mid_s), ("channel_id", &cid_s)],
                        ),
                    )
                    .await;
                }
                Err(err) => {
                    warn!("[/roles panel] Failed sending in {target_channel}: {err}");
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        i18n::t(lang, "cmd.roles.panel_send_failed"),
                    )
                    .await;
                }
            }
        }

        ("add", ResolvedValue::SubCommand(sub_opts)) => {
            let Some(role_id) = ui_ix::extract_role_opt(sub_opts, "role") else {
                return;
            };
            let Some(raw_emoji_input) = ui_ix::extract_str_opt(sub_opts, "emoji") else {
                return;
            };

            let Some(resolved_emoji) = render::resolve_emoji_input(raw_emoji_input, &gs.emojis)
            else {
                ui_ix::reply_cmd_ephemeral(ctx, command, i18n::t(lang, "cmd.roles.invalid_emoji"))
                    .await;
                return;
            };

            let label = ui_ix::extract_str_opt(sub_opts, "label")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from);

            let button_label = ui_ix::extract_str_opt(sub_opts, "button_label")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from);

            let explicit_channel = ui_ix::extract_channel_opt(sub_opts, "channel");

            let (target_msg_id, target_channel) =
                if let Some(raw_mid) = ui_ix::extract_str_opt(sub_opts, "message_id") {
                    let Ok(parsed_mid) = raw_mid.trim().parse::<u64>() else {
                        ui_ix::reply_cmd_ephemeral(
                            ctx,
                            command,
                            i18n::t(lang, "cmd.roles.invalid_message_id"),
                        )
                        .await;
                        return;
                    };
                    let ch = explicit_channel
                        .or_else(|| {
                            gs.find_panel(parsed_mid)
                                .map(|p| ChannelId::new(p.channel_id))
                        })
                        .or_else(|| {
                            gs.role_bindings
                                .iter()
                                .find(|b| b.message_id == parsed_mid)
                                .and_then(|b| b.channel_id.map(ChannelId::new))
                        })
                        .or_else(|| gs.roles_channel())
                        .unwrap_or(command.channel_id);
                    (parsed_mid, ch)
                } else if let Some(active_mid) = gs.active_panel_message_id {
                    let ch = gs
                        .find_panel(active_mid)
                        .map(|p| ChannelId::new(p.channel_id))
                        .or_else(|| gs.roles_channel())
                        .unwrap_or(command.channel_id);
                    (active_mid, ch)
                } else {
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        i18n::t(lang, "cmd.roles.no_active_panel"),
                    )
                    .await;
                    return;
                };

            let tracked_panel = gs.find_panel(target_msg_id).cloned();

            let should_react = tracked_panel
                .as_ref()
                .map(|p| p.mode == PanelMode::Reactions)
                .unwrap_or(true);

            if should_react {
                let Some(reaction_type) = render::parse_emoji(&resolved_emoji) else {
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        i18n::t(lang, "cmd.roles.emoji_parse_failed"),
                    )
                    .await;
                    return;
                };
                if let Err(err) = target_channel
                    .create_reaction(&ctx.http, MessageId::new(target_msg_id), reaction_type)
                    .await
                {
                    warn!("[/roles add] Failed reacting to {target_msg_id}: {err}");
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        i18n::t(lang, "cmd.roles.react_failed"),
                    )
                    .await;
                    return;
                }
            }

            let updated_gs = match app.settings.update(guild_id, |s| {
                if let Some(existing) = s.role_bindings.iter_mut().find(|b| {
                    b.message_id == target_msg_id
                        && b.role_id == role_id.get()
                        && b.emoji == resolved_emoji
                }) {
                    if label.is_some() {
                        existing.label = label.clone();
                    }
                    if button_label.is_some() {
                        existing.button_label = button_label.clone();
                    }
                    existing.channel_id = Some(target_channel.get());
                } else {
                    s.role_bindings.push(RoleBinding {
                        message_id: target_msg_id,
                        channel_id: Some(target_channel.get()),
                        emoji: resolved_emoji.clone(),
                        role_id: role_id.get(),
                        label: label.clone(),
                        button_label: button_label.clone(),
                    });
                }
            }) {
                Ok(s) => s,
                Err(err) => {
                    let err_s = err.to_string();
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        &i18n::tf(lang, "common.db_error", &[("err", &err_s)]),
                    )
                    .await;
                    return;
                }
            };

            let rid_s = role_id.get().to_string();
            let mid_s = target_msg_id.to_string();
            let cid_s = target_channel.get().to_string();
            let reply_text = i18n::tf(
                lang,
                "cmd.roles.bound",
                &[
                    ("emoji", &resolved_emoji),
                    ("role_id", &rid_s),
                    ("message_id", &mid_s),
                    ("channel_id", &cid_s),
                ],
            );

            let sync_fut = async {
                if let Some(ref panel) = tracked_panel {
                    roles_svc::sync_panel_on_discord(ctx, guild_id, &updated_gs, panel).await;
                }
            };
            tokio::join!(
                sync_fut,
                ui_ix::reply_cmd_ephemeral(ctx, command, &reply_text),
            );
        }

        ("remove", ResolvedValue::SubCommand(sub_opts)) => {
            let role_filter = ui_ix::extract_role_opt(sub_opts, "role").map(|r| r.get());
            let emoji_filter = ui_ix::extract_str_opt(sub_opts, "emoji")
                .and_then(|raw| render::resolve_emoji_input(raw, &gs.emojis));

            if role_filter.is_none() && emoji_filter.is_none() {
                ui_ix::reply_cmd_ephemeral(
                    ctx,
                    command,
                    i18n::t(lang, "cmd.roles.remove_need_filter"),
                )
                .await;
                return;
            }

            let target_msg_id =
                if let Some(raw_mid) = ui_ix::extract_str_opt(sub_opts, "message_id") {
                    let Ok(parsed) = raw_mid.trim().parse::<u64>() else {
                        ui_ix::reply_cmd_ephemeral(
                            ctx,
                            command,
                            i18n::t(lang, "cmd.roles.invalid_message_id"),
                        )
                        .await;
                        return;
                    };
                    parsed
                } else if let Some(active_mid) = gs.active_panel_message_id {
                    active_mid
                } else {
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        i18n::t(lang, "cmd.roles.remove_need_message_id"),
                    )
                    .await;
                    return;
                };

            let mut removed_emojis = Vec::new();
            let mut removed_count = 0usize;

            let updated_gs = match app.settings.update(guild_id, |s| {
                s.role_bindings.retain(|b| {
                    if b.message_id != target_msg_id {
                        return true;
                    }
                    let role_match = role_filter.is_none_or(|rid| b.role_id == rid);
                    let emoji_match = emoji_filter.as_ref().is_none_or(|em| &b.emoji == em);

                    if role_match && emoji_match {
                        removed_count += 1;
                        removed_emojis.push((b.emoji.clone(), b.channel_id));
                        false
                    } else {
                        true
                    }
                });
            }) {
                Ok(s) => s,
                Err(err) => {
                    let err_s = err.to_string();
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        &i18n::tf(lang, "common.db_error", &[("err", &err_s)]),
                    )
                    .await;
                    return;
                }
            };

            if removed_count == 0 {
                ui_ix::reply_cmd_ephemeral(
                    ctx,
                    command,
                    i18n::t(lang, "cmd.roles.remove_none_matched"),
                )
                .await;
                return;
            }

            let count_s = removed_count.to_string();
            let mid_s = target_msg_id.to_string();
            let reply_text = i18n::tf(
                lang,
                "cmd.roles.removed",
                &[("count", &count_s), ("message_id", &mid_s)],
            );

            let reactions_fut = async {
                let mut tasks = JoinSet::new();
                for (em_str, ch_opt) in removed_emojis {
                    let still_used = updated_gs
                        .role_bindings
                        .iter()
                        .any(|b| b.message_id == target_msg_id && b.emoji == em_str);
                    if !still_used
                        && let Some(cid) = ch_opt
                        && let Some(rt) = render::parse_emoji(&em_str)
                    {
                        let http = Arc::clone(&ctx.http);
                        tasks.spawn(async move {
                            let _ = ChannelId::new(cid)
                                .delete_reaction_emoji(&http, MessageId::new(target_msg_id), rt)
                                .await;
                        });
                    }
                }
                while tasks.join_next().await.is_some() {}
            };

            let sync_fut = async {
                if let Some(panel) = updated_gs.find_panel(target_msg_id) {
                    roles_svc::sync_panel_on_discord(ctx, guild_id, &updated_gs, panel).await;
                }
            };

            tokio::join!(
                reactions_fut,
                sync_fut,
                ui_ix::reply_cmd_ephemeral(ctx, command, &reply_text),
            );
        }

        ("list", _) => {
            if gs.role_bindings.is_empty() {
                ui_ix::reply_cmd_ephemeral(ctx, command, i18n::t(lang, "cmd.roles.list_empty"))
                    .await;
                return;
            }

            let server_name = ui_ix::guild_name_from_cache(ctx, Some(guild_id));
            let mut by_msg: BTreeMap<u64, Vec<&RoleBinding>> = BTreeMap::new();
            for b in &gs.role_bindings {
                by_msg.entry(b.message_id).or_default().push(b);
            }

            let mut embed = CreateEmbed::new()
                .title(i18n::tf(
                    lang,
                    "cmd.roles.list_title",
                    &[("server", &server_name)],
                ))
                .color(COLOR_PRIMARY)
                .footer(render::footer(&server_name));

            let msg_word = i18n::t(lang, "cmd.roles.message_word");
            for (mid, list) in by_msg.into_iter().take(15) {
                let ch_id = list
                    .first()
                    .and_then(|b| b.channel_id)
                    .or_else(|| gs.find_panel(mid).map(|p| p.channel_id));

                let header = match ch_id {
                    Some(cid) => format!(
                        "{msg_word} `{mid}` • https://discord.com/channels/{}/{cid}/{mid}",
                        guild_id.get()
                    ),
                    None => format!("{msg_word} `{mid}`"),
                };

                let lines: Vec<String> = list
                    .iter()
                    .map(|b| match b.label.as_deref() {
                        Some(lbl) => format!("• {} → <@&{}> — {lbl}", b.emoji, b.role_id),
                        None => format!("• {} → <@&{}>", b.emoji, b.role_id),
                    })
                    .collect();

                embed = embed.field(header, lines.join("\n"), false);
            }

            ui_ix::send_cmd_response(
                ctx,
                command,
                CreateInteractionResponseMessage::new()
                    .embed(embed)
                    .ephemeral(true),
            )
            .await;
        }

        ("clear", ResolvedValue::SubCommand(sub_opts)) => {
            let msg_filter = match ui_ix::extract_str_opt(sub_opts, "message_id") {
                Some(raw) => match raw.trim().parse::<u64>() {
                    Ok(id) => Some(id),
                    Err(_) => {
                        ui_ix::reply_cmd_ephemeral(
                            ctx,
                            command,
                            i18n::t(lang, "cmd.roles.invalid_message_id"),
                        )
                        .await;
                        return;
                    }
                },
                None => None,
            };

            let updated_gs = match app.settings.update(guild_id, |s| match msg_filter {
                Some(mid) => {
                    s.role_bindings.retain(|b| b.message_id != mid);
                }
                None => {
                    s.role_bindings.clear();
                    s.role_panels.clear();
                    s.active_panel_message_id = None;
                }
            }) {
                Ok(s) => s,
                Err(err) => {
                    let err_s = err.to_string();
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        &i18n::tf(lang, "common.db_error", &[("err", &err_s)]),
                    )
                    .await;
                    return;
                }
            };

            let text = match msg_filter {
                Some(mid) => {
                    let mid_s = mid.to_string();
                    i18n::tf(lang, "cmd.roles.cleared_message", &[("message_id", &mid_s)])
                }
                None => i18n::t(lang, "cmd.roles.cleared_all").to_string(),
            };
            let sync_fut = async {
                if let Some(mid) = msg_filter
                    && let Some(panel) = updated_gs.find_panel(mid)
                {
                    roles_svc::sync_panel_on_discord(ctx, guild_id, &updated_gs, panel).await;
                }
            };
            tokio::join!(sync_fut, ui_ix::reply_cmd_ephemeral(ctx, command, &text));
        }

        _ => {}
    }
}
