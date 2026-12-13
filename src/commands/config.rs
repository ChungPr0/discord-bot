use serenity::all::{
    ChannelType, CommandInteraction, CommandOptionType, Context, CreateCommand,
    CreateCommandOption, CreateEmbed, CreateInteractionResponseMessage, Permissions, ResolvedValue,
};

use crate::domain::Language;
use crate::i18n;
use crate::services::roles as roles_svc;
use crate::state::AppState;
use crate::ui::{COLOR_PRIMARY, interaction as ui_ix, render};

pub fn definition() -> CreateCommand {
    let view = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "view",
        i18n::en("cmd.config.sub_view"),
    )
    .description_localized("vi", i18n::vi("cmd.config.sub_view"));

    let language = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "language",
        i18n::en("cmd.config.sub_language"),
    )
    .description_localized("vi", i18n::vi("cmd.config.sub_language"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "lang",
            i18n::en("cmd.config.opt_lang"),
        )
        .description_localized("vi", i18n::vi("cmd.config.opt_lang"))
        .add_string_choice("English", "en")
        .add_string_choice("Tiếng Việt", "vi")
        .required(true),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Boolean,
            "reset_templates",
            i18n::en("cmd.config.opt_reset_templates"),
        )
        .description_localized("vi", i18n::vi("cmd.config.opt_reset_templates"))
        .required(false),
    );

    let channels = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "channels",
        i18n::en("cmd.config.sub_channels"),
    )
    .description_localized("vi", i18n::vi("cmd.config.sub_channels"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Channel,
            "welcome",
            i18n::en("cmd.config.opt_welcome"),
        )
        .description_localized("vi", i18n::vi("cmd.config.opt_welcome"))
        .channel_types(vec![ChannelType::Text]),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Channel,
            "farewell",
            i18n::en("cmd.config.opt_farewell"),
        )
        .description_localized("vi", i18n::vi("cmd.config.opt_farewell"))
        .channel_types(vec![ChannelType::Text]),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Channel,
            "boost",
            i18n::en("cmd.config.opt_boost"),
        )
        .description_localized("vi", i18n::vi("cmd.config.opt_boost"))
        .channel_types(vec![ChannelType::Text]),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Channel,
            "roles",
            i18n::en("cmd.config.opt_roles"),
        )
        .description_localized("vi", i18n::vi("cmd.config.opt_roles"))
        .channel_types(vec![ChannelType::Text]),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Channel,
            "jtc_trigger",
            i18n::en("cmd.config.opt_jtc_trigger"),
        )
        .description_localized("vi", i18n::vi("cmd.config.opt_jtc_trigger"))
        .channel_types(vec![ChannelType::Voice]),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Channel,
            "jtc_category",
            i18n::en("cmd.config.opt_jtc_category"),
        )
        .description_localized("vi", i18n::vi("cmd.config.opt_jtc_category"))
        .channel_types(vec![ChannelType::Category]),
    );

    let room_name = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "room-name",
        i18n::en("cmd.config.sub_room_name"),
    )
    .description_localized("vi", i18n::vi("cmd.config.sub_room_name"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "format",
            i18n::en("cmd.config.opt_format"),
        )
        .description_localized("vi", i18n::vi("cmd.config.opt_format"))
        .min_length(1)
        .max_length(50)
        .required(true),
    );

    let toggle = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "toggle",
        i18n::en("cmd.config.sub_toggle"),
    )
    .description_localized("vi", i18n::vi("cmd.config.sub_toggle"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "feature",
            i18n::en("cmd.config.opt_feature"),
        )
        .description_localized("vi", i18n::vi("cmd.config.opt_feature"))
        .add_string_choice("Welcome Channel Message", "welcome")
        .add_string_choice("Welcome Direct Message", "welcome_dm")
        .add_string_choice("Farewell Message", "farewell")
        .add_string_choice("Server Boost Announcement", "boost")
        .required(true),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::Boolean,
            "enabled",
            i18n::en("cmd.config.opt_enabled"),
        )
        .description_localized("vi", i18n::vi("cmd.config.opt_enabled"))
        .required(true),
    );

    let clear = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "clear",
        i18n::en("cmd.config.sub_clear"),
    )
    .description_localized("vi", i18n::vi("cmd.config.sub_clear"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "setting",
            i18n::en("cmd.config.opt_setting"),
        )
        .description_localized("vi", i18n::vi("cmd.config.opt_setting"))
        .add_string_choice("Welcome Channel", "welcome_channel")
        .add_string_choice("Separate Farewell Channel", "farewell_channel")
        .add_string_choice("Separate Boost Channel", "boost_channel")
        .add_string_choice("Roles Channel", "roles_channel")
        .add_string_choice("Join-to-Create Trigger Channel", "jtc_trigger")
        .add_string_choice("Join-to-Create Category", "jtc_category")
        .required(true),
    );

    CreateCommand::new("config")
        .description(i18n::en("cmd.config.desc"))
        .description_localized("vi", i18n::vi("cmd.config.desc"))
        .default_member_permissions(Permissions::MANAGE_GUILD)
        .add_option(view)
        .add_option(language)
        .add_option(channels)
        .add_option(room_name)
        .add_option(toggle)
        .add_option(clear)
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
        ("view", _) => {
            let gs = app.settings.get(guild_id);
            let lang = gs.language;
            let not_set = i18n::t(lang, "common.not_set");
            let fmt_ch = |opt: Option<u64>| {
                opt.map(|id| format!("<#{id}>"))
                    .unwrap_or_else(|| not_set.to_string())
            };
            let fmt_bool = |b: bool| {
                if b {
                    i18n::t(lang, "common.enabled")
                } else {
                    i18n::t(lang, "common.disabled")
                }
            };

            let farewell_display = match gs.farewell_channel_id {
                Some(id) => format!("<#{id}>"),
                None => match gs.welcome_channel_id {
                    Some(wid) => {
                        let wid_s = wid.to_string();
                        i18n::tf(lang, "cmd.config.shared_with", &[("channel_id", &wid_s)])
                    }
                    None => not_set.to_string(),
                },
            };
            let boost_display = match gs.boost_channel_id {
                Some(id) => format!("<#{id}>"),
                None => match gs.welcome_channel_id {
                    Some(wid) => {
                        let wid_s = wid.to_string();
                        i18n::tf(lang, "cmd.config.shared_with", &[("channel_id", &wid_s)])
                    }
                    None => not_set.to_string(),
                },
            };

            let welcome_ch = fmt_ch(gs.welcome_channel_id);
            let roles_ch = fmt_ch(gs.roles_channel_id);
            let trigger_ch = fmt_ch(gs.jtc_trigger_channel_id);
            let category_ch = gs
                .jtc_category_id
                .map(|id| format!("<#{id}>"))
                .unwrap_or_else(|| i18n::t(lang, "cmd.config.same_as_trigger").to_string());
            let bindings_s = gs.role_bindings.len().to_string();
            let panels_s = gs.role_panels.len().to_string();

            let embed = CreateEmbed::new()
                .title(i18n::tf(
                    lang,
                    "cmd.config.view_title",
                    &[("server", &server_name)],
                ))
                .color(COLOR_PRIMARY)
                .field(
                    i18n::t(lang, "cmd.config.view_general"),
                    i18n::tf(
                        lang,
                        "cmd.config.view_language",
                        &[("language", gs.language.display_name())],
                    ),
                    false,
                )
                .field(
                    i18n::t(lang, "cmd.config.view_channels"),
                    i18n::tf(
                        lang,
                        "cmd.config.view_channels_body",
                        &[
                            ("welcome", &welcome_ch),
                            ("farewell", &farewell_display),
                            ("boost", &boost_display),
                            ("roles", &roles_ch),
                        ],
                    ),
                    false,
                )
                .field(
                    i18n::t(lang, "cmd.config.view_jtc"),
                    i18n::tf(
                        lang,
                        "cmd.config.view_jtc_body",
                        &[
                            ("trigger", &trigger_ch),
                            ("category", &category_ch),
                            ("format", &gs.jtc_name_template),
                        ],
                    ),
                    false,
                )
                .field(
                    i18n::t(lang, "cmd.config.view_roles"),
                    i18n::tf(
                        lang,
                        "cmd.config.view_roles_body",
                        &[("bindings", &bindings_s), ("panels", &panels_s)],
                    ),
                    false,
                )
                .field(
                    i18n::t(lang, "cmd.config.view_features"),
                    i18n::tf(
                        lang,
                        "cmd.config.view_features_body",
                        &[
                            ("welcome", fmt_bool(gs.welcome_enabled)),
                            ("welcome_dm", fmt_bool(gs.welcome_dm_enabled)),
                            ("farewell", fmt_bool(gs.farewell_enabled)),
                            ("boost", fmt_bool(gs.boost_enabled)),
                        ],
                    ),
                    false,
                )
                .footer(render::footer(&server_name));

            ui_ix::send_cmd_response(
                ctx,
                command,
                CreateInteractionResponseMessage::new()
                    .embed(embed)
                    .ephemeral(true),
            )
            .await;
        }

        ("language", ResolvedValue::SubCommand(sub_opts)) => {
            let Some(raw_lang) = ui_ix::extract_str_opt(sub_opts, "lang") else {
                return;
            };
            let Some(target_lang) = Language::parse(raw_lang) else {
                ui_ix::reply_cmd_ephemeral(
                    ctx,
                    command,
                    i18n::t(lang, "cmd.config.unsupported_language"),
                )
                .await;
                return;
            };
            let force_reset = ui_ix::extract_bool_opt(sub_opts, "reset_templates").unwrap_or(false);

            let res = app.settings.update(guild_id, |gs| {
                let prev = gs.language;
                gs.language = target_lang;
                gs.templates.switch_language(prev, target_lang, force_reset);
            });

            match res {
                Ok(updated_gs) => {
                    for panel in &updated_gs.role_panels {
                        roles_svc::sync_panel_on_discord(ctx, guild_id, &updated_gs, panel).await;
                    }
                    app.jtc.refresh_all_guild_panels(ctx, guild_id).await;

                    let key = if force_reset {
                        "cmd.config.language_updated_reset"
                    } else {
                        "cmd.config.language_updated"
                    };
                    let msg = i18n::tf(
                        target_lang,
                        key,
                        &[("language", target_lang.display_name())],
                    );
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

        ("channels", ResolvedValue::SubCommand(sub_opts)) => {
            let mut changes = Vec::new();
            let res = app.settings.update(guild_id, |gs| {
                for opt in sub_opts {
                    if let ResolvedValue::Channel(ch) = opt.value {
                        let cid = ch.id.get();
                        match opt.name {
                            "welcome" => {
                                gs.welcome_channel_id = Some(cid);
                                changes.push(format!(
                                    "• {}: <#{cid}>",
                                    i18n::t(lang, "cmd.config.channel_welcome")
                                ));
                            }
                            "farewell" => {
                                gs.farewell_channel_id = Some(cid);
                                changes.push(format!(
                                    "• {}: <#{cid}>",
                                    i18n::t(lang, "cmd.config.channel_farewell")
                                ));
                            }
                            "boost" => {
                                gs.boost_channel_id = Some(cid);
                                changes.push(format!(
                                    "• {}: <#{cid}>",
                                    i18n::t(lang, "cmd.config.channel_boost")
                                ));
                            }
                            "roles" => {
                                gs.roles_channel_id = Some(cid);
                                changes.push(format!(
                                    "• {}: <#{cid}>",
                                    i18n::t(lang, "cmd.config.channel_roles")
                                ));
                            }
                            "jtc_trigger" => {
                                gs.jtc_trigger_channel_id = Some(cid);
                                changes.push(format!(
                                    "• {}: <#{cid}>",
                                    i18n::t(lang, "cmd.config.channel_jtc_trigger")
                                ));
                            }
                            "jtc_category" => {
                                gs.jtc_category_id = Some(cid);
                                changes.push(format!(
                                    "• {}: <#{cid}>",
                                    i18n::t(lang, "cmd.config.channel_jtc_category")
                                ));
                            }
                            _ => {}
                        }
                    }
                }
            });

            match res {
                Ok(_) if changes.is_empty() => {
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        i18n::t(lang, "cmd.config.no_channels"),
                    )
                    .await;
                }
                Ok(_) => {
                    let joined = changes.join("\n");
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        &i18n::tf(lang, "cmd.config.channels_updated", &[("changes", &joined)]),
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

        ("room-name", ResolvedValue::SubCommand(sub_opts)) => {
            let Some(fmt_str) = ui_ix::extract_str_opt(sub_opts, "format") else {
                return;
            };
            let clean = fmt_str.trim().to_string();
            if clean.is_empty() {
                ui_ix::reply_cmd_ephemeral(
                    ctx,
                    command,
                    i18n::t(lang, "cmd.config.room_name_empty"),
                )
                .await;
                return;
            }

            match app
                .settings
                .update(guild_id, |gs| gs.jtc_name_template = clean.clone())
            {
                Ok(_) => {
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        &i18n::tf(lang, "cmd.config.room_name_updated", &[("format", &clean)]),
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

        ("toggle", ResolvedValue::SubCommand(sub_opts)) => {
            let Some(feature) = ui_ix::extract_str_opt(sub_opts, "feature") else {
                return;
            };
            let Some(enabled) = ui_ix::extract_bool_opt(sub_opts, "enabled") else {
                return;
            };

            let label = match feature {
                "welcome" => i18n::t(lang, "cmd.config.feature_welcome"),
                "welcome_dm" => i18n::t(lang, "cmd.config.feature_welcome_dm"),
                "farewell" => i18n::t(lang, "cmd.config.feature_farewell"),
                "boost" => i18n::t(lang, "cmd.config.feature_boost"),
                _ => return,
            };

            let res = app.settings.update(guild_id, |gs| match feature {
                "welcome" => gs.welcome_enabled = enabled,
                "welcome_dm" => gs.welcome_dm_enabled = enabled,
                "farewell" => gs.farewell_enabled = enabled,
                "boost" => gs.boost_enabled = enabled,
                _ => {}
            });

            match res {
                Ok(_) => {
                    let state_word = if enabled {
                        i18n::t(lang, "common.enabled")
                    } else {
                        i18n::t(lang, "common.disabled")
                    };
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        &i18n::tf(
                            lang,
                            "cmd.config.toggle_updated",
                            &[("state", state_word), ("feature", label)],
                        ),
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

        ("clear", ResolvedValue::SubCommand(sub_opts)) => {
            let Some(target) = ui_ix::extract_str_opt(sub_opts, "setting") else {
                return;
            };

            let res = app.settings.update(guild_id, |gs| match target {
                "welcome_channel" => gs.welcome_channel_id = None,
                "farewell_channel" => gs.farewell_channel_id = None,
                "boost_channel" => gs.boost_channel_id = None,
                "roles_channel" => gs.roles_channel_id = None,
                "jtc_trigger" => gs.jtc_trigger_channel_id = None,
                "jtc_category" => gs.jtc_category_id = None,
                _ => {}
            });

            match res {
                Ok(_) => {
                    ui_ix::reply_cmd_ephemeral(ctx, command, i18n::t(lang, "cmd.config.cleared"))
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
