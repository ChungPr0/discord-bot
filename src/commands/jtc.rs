use serenity::all::{
    ChannelId, ChannelType, CommandInteraction, CommandOptionType, Context, CreateChannel,
    CreateCommand, CreateCommandOption, CreateEmbed, CreateInteractionResponseMessage, Permissions,
    ResolvedValue,
};
use tracing::warn;

use crate::domain::{GuildSettings, JtcHub, Language, MAX_JTC_HUBS};
use crate::i18n;
use crate::state::AppState;
use crate::ui::{COLOR_VOICE, interaction as ui_ix, render};

pub fn definition() -> CreateCommand {
    let add = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "add",
        i18n::en("cmd.jtc.sub_add"),
    )
    .description_localized("vi", i18n::vi("cmd.jtc.sub_add"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Channel,
            "channel",
            i18n::en("cmd.jtc.opt_channel_optional"),
        )
        .description_localized("vi", i18n::vi("cmd.jtc.opt_channel_optional"))
        .channel_types(vec![ChannelType::Voice]),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "trigger_name",
            i18n::en("cmd.jtc.opt_trigger_name"),
        )
        .description_localized("vi", i18n::vi("cmd.jtc.opt_trigger_name"))
        .min_length(1)
        .max_length(95),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Channel,
            "category",
            i18n::en("cmd.jtc.opt_category"),
        )
        .description_localized("vi", i18n::vi("cmd.jtc.opt_category"))
        .channel_types(vec![ChannelType::Category]),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "name_template",
            i18n::en("cmd.jtc.opt_name_template"),
        )
        .description_localized("vi", i18n::vi("cmd.jtc.opt_name_template"))
        .min_length(1)
        .max_length(50),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Integer,
            "limit",
            i18n::en("cmd.jtc.opt_limit"),
        )
        .description_localized("vi", i18n::vi("cmd.jtc.opt_limit"))
        .min_int_value(0)
        .max_int_value(99),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Boolean,
            "locked",
            i18n::en("cmd.jtc.opt_locked"),
        )
        .description_localized("vi", i18n::vi("cmd.jtc.opt_locked")),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Boolean,
            "hidden",
            i18n::en("cmd.jtc.opt_hidden"),
        )
        .description_localized("vi", i18n::vi("cmd.jtc.opt_hidden")),
    );

    let edit = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "edit",
        i18n::en("cmd.jtc.sub_edit"),
    )
    .description_localized("vi", i18n::vi("cmd.jtc.sub_edit"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Channel,
            "channel",
            i18n::en("cmd.jtc.opt_channel_required"),
        )
        .description_localized("vi", i18n::vi("cmd.jtc.opt_channel_required"))
        .channel_types(vec![ChannelType::Voice])
        .required(true),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Channel,
            "category",
            i18n::en("cmd.jtc.opt_category"),
        )
        .description_localized("vi", i18n::vi("cmd.jtc.opt_category"))
        .channel_types(vec![ChannelType::Category]),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Boolean,
            "clear_category",
            i18n::en("cmd.jtc.opt_clear_category"),
        )
        .description_localized("vi", i18n::vi("cmd.jtc.opt_clear_category")),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "name_template",
            i18n::en("cmd.jtc.opt_name_template"),
        )
        .description_localized("vi", i18n::vi("cmd.jtc.opt_name_template"))
        .min_length(1)
        .max_length(50),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Boolean,
            "clear_name_template",
            i18n::en("cmd.jtc.opt_clear_name_template"),
        )
        .description_localized("vi", i18n::vi("cmd.jtc.opt_clear_name_template")),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Integer,
            "limit",
            i18n::en("cmd.jtc.opt_limit"),
        )
        .description_localized("vi", i18n::vi("cmd.jtc.opt_limit"))
        .min_int_value(0)
        .max_int_value(99),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Boolean,
            "locked",
            i18n::en("cmd.jtc.opt_locked"),
        )
        .description_localized("vi", i18n::vi("cmd.jtc.opt_locked")),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Boolean,
            "hidden",
            i18n::en("cmd.jtc.opt_hidden"),
        )
        .description_localized("vi", i18n::vi("cmd.jtc.opt_hidden")),
    );

    let remove = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "remove",
        i18n::en("cmd.jtc.sub_remove"),
    )
    .description_localized("vi", i18n::vi("cmd.jtc.sub_remove"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Channel,
            "channel",
            i18n::en("cmd.jtc.opt_channel_required"),
        )
        .description_localized("vi", i18n::vi("cmd.jtc.opt_channel_required"))
        .channel_types(vec![ChannelType::Voice])
        .required(true),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Boolean,
            "delete_channel",
            i18n::en("cmd.jtc.opt_delete_channel"),
        )
        .description_localized("vi", i18n::vi("cmd.jtc.opt_delete_channel")),
    );

    let list = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "list",
        i18n::en("cmd.jtc.sub_list"),
    )
    .description_localized("vi", i18n::vi("cmd.jtc.sub_list"));

    let clear = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "clear",
        i18n::en("cmd.jtc.sub_clear"),
    )
    .description_localized("vi", i18n::vi("cmd.jtc.sub_clear"));

    CreateCommand::new("jtc")
        .description(i18n::en("cmd.jtc.desc"))
        .description_localized("vi", i18n::vi("cmd.jtc.desc"))
        .default_member_permissions(Permissions::MANAGE_GUILD)
        .add_option(add)
        .add_option(edit)
        .add_option(remove)
        .add_option(list)
        .add_option(clear)
}

fn format_hub_summary(
    lang: Language,
    gs: &GuildSettings,
    hub: &JtcHub,
    active_rooms: Option<usize>,
) -> String {
    let trigger = format!("<#{}>", hub.trigger_channel_id);
    let category = hub
        .category_id
        .map(|id| format!("<#{id}>"))
        .unwrap_or_else(|| i18n::t(lang, "cmd.config.same_as_trigger").to_string());
    let format_str = match hub.name_template.as_deref() {
        Some(tpl) if !tpl.trim().is_empty() => format!("`{tpl}`"),
        _ => i18n::tf(
            lang,
            "cmd.jtc.default_format_display",
            &[("format", &gs.jtc_name_template)],
        ),
    };
    let limit_str = if hub.default_user_limit == 0 {
        i18n::t(lang, "services.jtc.limit_unlimited").to_string()
    } else {
        let lim_s = hub.default_user_limit.to_string();
        i18n::tf(lang, "services.jtc.limit_max", &[("limit", &lim_s)])
    };
    let lock_str = if hub.default_locked {
        i18n::t(lang, "services.jtc.state_locked")
    } else {
        i18n::t(lang, "services.jtc.state_open")
    };
    let hide_str = if hub.default_hidden {
        i18n::t(lang, "services.jtc.state_hidden")
    } else {
        i18n::t(lang, "services.jtc.state_visible")
    };

    match active_rooms {
        Some(count) => {
            let active_s = count.to_string();
            i18n::tf(
                lang,
                "cmd.jtc.hub_details_with_active",
                &[
                    ("trigger", &trigger),
                    ("category", &category),
                    ("format", &format_str),
                    ("limit", &limit_str),
                    ("lock", lock_str),
                    ("hide", hide_str),
                    ("active", &active_s),
                ],
            )
        }
        None => i18n::tf(
            lang,
            "cmd.jtc.hub_details",
            &[
                ("trigger", &trigger),
                ("category", &category),
                ("format", &format_str),
                ("limit", &limit_str),
                ("lock", lock_str),
                ("hide", hide_str),
            ],
        ),
    }
}

pub async fn execute(ctx: &Context, command: &CommandInteraction, app: &AppState) {
    let lang = ui_ix::resolve_command_lang(app, command);
    let Some(guild_id) = command.guild_id else {
        ui_ix::reply_cmd_ephemeral(ctx, command, i18n::t(lang, "common.guild_only")).await;
        return;
    };
    if !ui_ix::require_manage_guild(ctx, command, lang).await {
        return;
    }

    let options = command.data.options();
    let Some(sub) = options.first() else {
        return;
    };

    let server_name = ui_ix::guild_name_from_cache(ctx, Some(guild_id));

    match (sub.name, &sub.value) {
        ("add", ResolvedValue::SubCommand(sub_opts)) => {
            let gs = app.settings.get(guild_id);
            let lang = gs.language;

            if gs.jtc_hubs.len() >= MAX_JTC_HUBS {
                let max_s = MAX_JTC_HUBS.to_string();
                ui_ix::reply_cmd_ephemeral(
                    ctx,
                    command,
                    &i18n::tf(lang, "cmd.jtc.max_reached", &[("max", &max_s)]),
                )
                .await;
                return;
            }

            let existing_channel = ui_ix::extract_channel_opt(sub_opts, "channel");
            let trigger_name = ui_ix::extract_str_opt(sub_opts, "trigger_name")
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let category_id = ui_ix::extract_channel_opt(sub_opts, "category");
            let name_template = ui_ix::extract_str_opt(sub_opts, "name_template")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let default_user_limit = ui_ix::extract_int_opt(sub_opts, "limit")
                .unwrap_or(0)
                .clamp(0, 99) as u32;
            let default_locked = ui_ix::extract_bool_opt(sub_opts, "locked").unwrap_or(false);
            let default_hidden = ui_ix::extract_bool_opt(sub_opts, "hidden").unwrap_or(false);

            let (trigger_channel_id, auto_created) = match existing_channel {
                Some(ch_id) => {
                    if app.jtc.is_temp_room(ch_id) {
                        ui_ix::reply_cmd_ephemeral(
                            ctx,
                            command,
                            i18n::t(lang, "cmd.jtc.cannot_use_temp_room"),
                        )
                        .await;
                        return;
                    }
                    if gs.is_jtc_trigger(ch_id) {
                        let ch_s = ch_id.get().to_string();
                        ui_ix::reply_cmd_ephemeral(
                            ctx,
                            command,
                            &i18n::tf(lang, "cmd.jtc.already_exists", &[("channel_id", &ch_s)]),
                        )
                        .await;
                        return;
                    }
                    (ch_id, false)
                }
                None => {
                    let ch_name = trigger_name
                        .unwrap_or_else(|| i18n::t(lang, "cmd.jtc.default_trigger_name"));
                    let mut builder = CreateChannel::new(ch_name).kind(ChannelType::Voice);
                    if let Some(cat_id) = category_id {
                        builder = builder.category(cat_id);
                    }
                    match guild_id.create_channel(&ctx.http, builder).await {
                        Ok(ch) => (ch.id, true),
                        Err(err) => {
                            warn!("[/jtc add] Failed creating trigger voice channel: {err}");
                            ui_ix::reply_cmd_ephemeral(
                                ctx,
                                command,
                                i18n::t(lang, "cmd.jtc.create_channel_failed"),
                            )
                            .await;
                            return;
                        }
                    }
                }
            };

            let new_hub = JtcHub {
                trigger_channel_id: trigger_channel_id.get(),
                category_id: category_id.map(ChannelId::get),
                name_template,
                default_user_limit,
                default_locked,
                default_hidden,
            };

            match app.settings.update(guild_id, |s| {
                if !s.is_jtc_trigger(trigger_channel_id) && s.jtc_hubs.len() < MAX_JTC_HUBS {
                    s.jtc_hubs.push(new_hub.clone());
                }
            }) {
                Ok(updated_gs) => {
                    let details = format_hub_summary(lang, &updated_gs, &new_hub, None);
                    let key = if auto_created {
                        "cmd.jtc.added_created"
                    } else {
                        "cmd.jtc.added_existing"
                    };
                    let msg = i18n::tf(lang, key, &[("details", &details)]);
                    ui_ix::reply_cmd_ephemeral(ctx, command, &msg).await;
                }
                Err(err) => {
                    let err_s = err.to_string();
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        &i18n::tf(lang, "common.db_error", &[("err", &err_s)]),
                    )
                    .await;
                }
            }
        }

        ("edit", ResolvedValue::SubCommand(sub_opts)) => {
            let Some(channel_id) = ui_ix::extract_channel_opt(sub_opts, "channel") else {
                return;
            };
            let gs = app.settings.get(guild_id);
            let lang = gs.language;

            if !gs.is_jtc_trigger(channel_id) {
                let ch_s = channel_id.get().to_string();
                ui_ix::reply_cmd_ephemeral(
                    ctx,
                    command,
                    &i18n::tf(lang, "cmd.jtc.not_found", &[("channel_id", &ch_s)]),
                )
                .await;
                return;
            }

            let category_opt = ui_ix::extract_channel_opt(sub_opts, "category");
            let clear_category =
                ui_ix::extract_bool_opt(sub_opts, "clear_category").unwrap_or(false);
            let name_template_opt = ui_ix::extract_str_opt(sub_opts, "name_template")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let clear_name_template =
                ui_ix::extract_bool_opt(sub_opts, "clear_name_template").unwrap_or(false);
            let limit_opt =
                ui_ix::extract_int_opt(sub_opts, "limit").map(|v| v.clamp(0, 99) as u32);
            let locked_opt = ui_ix::extract_bool_opt(sub_opts, "locked");
            let hidden_opt = ui_ix::extract_bool_opt(sub_opts, "hidden");

            let has_any_change = category_opt.is_some()
                || clear_category
                || name_template_opt.is_some()
                || clear_name_template
                || limit_opt.is_some()
                || locked_opt.is_some()
                || hidden_opt.is_some();

            if !has_any_change {
                ui_ix::reply_cmd_ephemeral(ctx, command, i18n::t(lang, "cmd.jtc.no_changes")).await;
                return;
            }

            let mut edited_hub: Option<JtcHub> = None;
            let res = app.settings.update(guild_id, |s| {
                if let Some(hub) = s.find_jtc_hub_mut(channel_id) {
                    if clear_category {
                        hub.category_id = None;
                    } else if let Some(cat) = category_opt {
                        hub.category_id = Some(cat.get());
                    }

                    if clear_name_template {
                        hub.name_template = None;
                    } else if let Some(ref tpl) = name_template_opt {
                        hub.name_template = Some(tpl.clone());
                    }

                    if let Some(lim) = limit_opt {
                        hub.default_user_limit = lim;
                    }
                    if let Some(locked) = locked_opt {
                        hub.default_locked = locked;
                    }
                    if let Some(hidden) = hidden_opt {
                        hub.default_hidden = hidden;
                    }
                    edited_hub = Some(hub.clone());
                }
            });

            match res {
                Ok(updated_gs) => {
                    if let Some(hub) = edited_hub {
                        let details = format_hub_summary(lang, &updated_gs, &hub, None);
                        ui_ix::reply_cmd_ephemeral(
                            ctx,
                            command,
                            &i18n::tf(lang, "cmd.jtc.edited", &[("details", &details)]),
                        )
                        .await;
                    }
                }
                Err(err) => {
                    let err_s = err.to_string();
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        &i18n::tf(lang, "common.db_error", &[("err", &err_s)]),
                    )
                    .await;
                }
            }
        }

        ("remove", ResolvedValue::SubCommand(sub_opts)) => {
            let Some(channel_id) = ui_ix::extract_channel_opt(sub_opts, "channel") else {
                return;
            };
            let delete_channel =
                ui_ix::extract_bool_opt(sub_opts, "delete_channel").unwrap_or(false);

            let gs = app.settings.get(guild_id);
            let lang = gs.language;
            let ch_s = channel_id.get().to_string();

            if !gs.is_jtc_trigger(channel_id) {
                ui_ix::reply_cmd_ephemeral(
                    ctx,
                    command,
                    &i18n::tf(lang, "cmd.jtc.not_found", &[("channel_id", &ch_s)]),
                )
                .await;
                return;
            }

            match app.settings.update(guild_id, |s| {
                s.remove_jtc_hub(channel_id);
            }) {
                Ok(_) => {
                    let msg = if delete_channel {
                        match channel_id.delete(&ctx.http).await {
                            Ok(_) => i18n::tf(
                                lang,
                                "cmd.jtc.removed_and_deleted",
                                &[("channel_id", &ch_s)],
                            ),
                            Err(err) => {
                                warn!(
                                    "[/jtc remove] Could not delete voice channel {channel_id}: {err}"
                                );
                                i18n::tf(
                                    lang,
                                    "cmd.jtc.removed_delete_failed",
                                    &[("channel_id", &ch_s)],
                                )
                            }
                        }
                    } else {
                        i18n::tf(lang, "cmd.jtc.removed", &[("channel_id", &ch_s)])
                    };
                    ui_ix::reply_cmd_ephemeral(ctx, command, &msg).await;
                }
                Err(err) => {
                    let err_s = err.to_string();
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        &i18n::tf(lang, "common.db_error", &[("err", &err_s)]),
                    )
                    .await;
                }
            }
        }

        ("list", _) => {
            let gs = app.settings.get(guild_id);
            let lang = gs.language;

            if gs.jtc_hubs.is_empty() {
                ui_ix::reply_cmd_ephemeral(ctx, command, i18n::t(lang, "cmd.jtc.list_empty")).await;
                return;
            }

            let count_s = gs.jtc_hubs.len().to_string();
            let max_s = MAX_JTC_HUBS.to_string();
            let mut embed = CreateEmbed::new()
                .title(i18n::tf(
                    lang,
                    "cmd.jtc.list_title",
                    &[("server", &server_name)],
                ))
                .description(i18n::tf(
                    lang,
                    "cmd.jtc.list_desc",
                    &[
                        ("count", &count_s),
                        ("max", &max_s),
                        ("default_format", &gs.jtc_name_template),
                    ],
                ))
                .color(COLOR_VOICE)
                .footer(render::footer(&server_name));

            for (idx, hub) in gs.jtc_hubs.iter().take(MAX_JTC_HUBS).enumerate() {
                let num_s = (idx + 1).to_string();
                let active = app
                    .jtc
                    .active_room_count_for_hub(guild_id, hub.trigger_channel());
                let field_title = i18n::tf(lang, "cmd.jtc.list_item_title", &[("index", &num_s)]);
                let field_body = format_hub_summary(lang, &gs, hub, Some(active));
                embed = embed.field(field_title, field_body, false);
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

        ("clear", _) => {
            let gs = app.settings.get(guild_id);
            let lang = gs.language;

            if gs.jtc_hubs.is_empty() {
                ui_ix::reply_cmd_ephemeral(ctx, command, i18n::t(lang, "cmd.jtc.list_empty")).await;
                return;
            }

            let removed_count = gs.jtc_hubs.len();
            match app.settings.update(guild_id, |s| {
                s.jtc_hubs.clear();
            }) {
                Ok(_) => {
                    let count_s = removed_count.to_string();
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        &i18n::tf(lang, "cmd.jtc.cleared", &[("count", &count_s)]),
                    )
                    .await;
                }
                Err(err) => {
                    let err_s = err.to_string();
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        &i18n::tf(lang, "common.db_error", &[("err", &err_s)]),
                    )
                    .await;
                }
            }
        }

        _ => {}
    }
}
