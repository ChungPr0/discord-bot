use serenity::all::{
    CommandInteraction, CommandOptionType, Context, CreateCommand, CreateCommandOption,
    CreateEmbed, CreateInteractionResponseMessage, EditChannel, EditInteractionResponse,
    ResolvedValue,
};
use tracing::{error, warn};

use crate::i18n;
use crate::state::AppState;
use crate::ui::{COLOR_VOICE, interaction as ui_ix, render};

pub fn definition() -> CreateCommand {
    CreateCommand::new("voice")
        .description(i18n::en("cmd.voice.desc"))
        .description_localized("vi", i18n::vi("cmd.voice.desc"))
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::SubCommand,
                "info",
                i18n::en("cmd.voice.sub_info"),
            )
            .description_localized("vi", i18n::vi("cmd.voice.sub_info")),
        )
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::SubCommand,
                "lock",
                i18n::en("cmd.voice.sub_lock"),
            )
            .description_localized("vi", i18n::vi("cmd.voice.sub_lock")),
        )
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::SubCommand,
                "unlock",
                i18n::en("cmd.voice.sub_unlock"),
            )
            .description_localized("vi", i18n::vi("cmd.voice.sub_unlock")),
        )
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::SubCommand,
                "hide",
                i18n::en("cmd.voice.sub_hide"),
            )
            .description_localized("vi", i18n::vi("cmd.voice.sub_hide")),
        )
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::SubCommand,
                "show",
                i18n::en("cmd.voice.sub_show"),
            )
            .description_localized("vi", i18n::vi("cmd.voice.sub_show")),
        )
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::SubCommand,
                "limit",
                i18n::en("cmd.voice.sub_limit"),
            )
            .description_localized("vi", i18n::vi("cmd.voice.sub_limit"))
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::Integer,
                    "count",
                    i18n::en("cmd.voice.opt_limit_count"),
                )
                .description_localized("vi", i18n::vi("cmd.voice.opt_limit_count"))
                .min_int_value(0)
                .max_int_value(99)
                .required(true),
            ),
        )
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::SubCommand,
                "rename",
                i18n::en("cmd.voice.sub_rename"),
            )
            .description_localized("vi", i18n::vi("cmd.voice.sub_rename"))
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "name",
                    i18n::en("cmd.voice.opt_rename_name"),
                )
                .description_localized("vi", i18n::vi("cmd.voice.opt_rename_name"))
                .min_length(1)
                .max_length(50)
                .required(true),
            ),
        )
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::SubCommand,
                "claim",
                i18n::en("cmd.voice.sub_claim"),
            )
            .description_localized("vi", i18n::vi("cmd.voice.sub_claim")),
        )
}

pub async fn execute(ctx: &Context, command: &CommandInteraction, app: &AppState) {
    let lang = ui_ix::resolve_command_lang(app, command);
    let Some(guild_id) = command.guild_id else {
        ui_ix::reply_cmd_ephemeral(ctx, command, i18n::t(lang, "common.guild_only")).await;
        return;
    };

    let options = command.data.options();
    let Some(sub) = options.first() else {
        return;
    };

    let Some(vc_id) = app
        .jtc
        .find_member_voice_channel(ctx, guild_id, command.user.id)
    else {
        ui_ix::reply_cmd_ephemeral(ctx, command, i18n::t(lang, "cmd.voice.must_be_in_temp")).await;
        return;
    };

    let Some(room) = app.jtc.get_room(vc_id) else {
        ui_ix::reply_cmd_ephemeral(ctx, command, i18n::t(lang, "cmd.voice.permanent_channel"))
            .await;
        return;
    };

    let gs = app.settings.get(guild_id);
    let lang = gs.language;
    let server_name = ui_ix::guild_name_from_cache(ctx, Some(guild_id));

    match (sub.name, &sub.value) {
        ("info", _) => {
            let humans = app.jtc.human_members_in_channel(ctx, guild_id, vc_id);
            let access_str = if room.is_locked {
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
            let visibility_str = if room.is_hidden {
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
            let limit_str = if room.user_limit == 0 {
                i18n::t(lang, "services.jtc.limit_unlimited").to_string()
            } else {
                let lim_s = room.user_limit.to_string();
                i18n::tf(lang, "services.jtc.limit_max", &[("limit", &lim_s)])
            };

            let ch_s = vc_id.get().to_string();
            let owner_s = room.owner_id.get().to_string();
            let connected_s = humans.len().to_string();
            let created_s = room.created_at.to_string();

            let desc = i18n::tf(
                lang,
                "cmd.voice.status_body",
                &[
                    ("channel_id", &ch_s),
                    ("owner_id", &owner_s),
                    ("access", &access_str),
                    ("visibility", &visibility_str),
                    ("connected", &connected_s),
                    ("limit", &limit_str),
                    ("created", &created_s),
                ],
            );

            let embed = CreateEmbed::new()
                .title(i18n::t(lang, "cmd.voice.status_title"))
                .color(COLOR_VOICE)
                .description(desc)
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

        ("claim", _) => {
            if let Err(err) = command.defer_ephemeral(&ctx.http).await {
                error!("[/voice claim] Defer failed: {err}");
                return;
            }
            let msg = match app
                .jtc
                .claim_room_for_user(ctx, guild_id, vc_id, command.user.id)
                .await
            {
                Ok(m) | Err(m) => m,
            };
            let _ = command
                .edit_response(&ctx.http, EditInteractionResponse::new().content(msg))
                .await;
        }

        (action, sub_val) => {
            if room.owner_id != command.user.id {
                let owner_s = room.owner_id.get().to_string();
                ui_ix::reply_cmd_ephemeral(
                    ctx,
                    command,
                    &i18n::tf(lang, "cmd.voice.owner_only", &[("owner_id", &owner_s)]),
                )
                .await;
                return;
            }

            match (action, sub_val) {
                ("lock" | "unlock", _) => {
                    if let Err(err) = command.defer_ephemeral(&ctx.http).await {
                        error!("[/voice {action}] Defer failed: {err}");
                        return;
                    }
                    let lock = app.jtc.room_lock(vc_id);
                    let _guard = lock.lock().await;
                    let Some(latest) = app.jtc.get_room(vc_id) else {
                        return;
                    };
                    let target_lock = action == "lock";
                    let reply = if app
                        .jtc
                        .apply_room_visibility_and_lock(
                            ctx,
                            guild_id,
                            vc_id,
                            target_lock,
                            latest.is_hidden,
                            latest.owner_id,
                        )
                        .await
                        .is_err()
                    {
                        i18n::t(lang, "cmd.voice.lock_failed").to_string()
                    } else {
                        if let Some(updated) = app
                            .jtc
                            .update_room_state(vc_id, |s| s.is_locked = target_lock)
                        {
                            app.jtc
                                .refresh_panel_message(ctx, guild_id, vc_id, &updated)
                                .await;
                        }
                        if target_lock {
                            i18n::tf(
                                lang,
                                "cmd.voice.locked_ok",
                                &[("emoji", gs.emojis.get("lock"))],
                            )
                        } else {
                            i18n::tf(
                                lang,
                                "cmd.voice.unlocked_ok",
                                &[("emoji", gs.emojis.get("unlock"))],
                            )
                        }
                    };
                    let _ = command
                        .edit_response(&ctx.http, EditInteractionResponse::new().content(reply))
                        .await;
                }

                ("hide" | "show", _) => {
                    if let Err(err) = command.defer_ephemeral(&ctx.http).await {
                        error!("[/voice {action}] Defer failed: {err}");
                        return;
                    }
                    let lock = app.jtc.room_lock(vc_id);
                    let _guard = lock.lock().await;
                    let Some(latest) = app.jtc.get_room(vc_id) else {
                        return;
                    };
                    let target_hide = action == "hide";
                    let reply = if app
                        .jtc
                        .apply_room_visibility_and_lock(
                            ctx,
                            guild_id,
                            vc_id,
                            latest.is_locked,
                            target_hide,
                            latest.owner_id,
                        )
                        .await
                        .is_err()
                    {
                        i18n::t(lang, "cmd.voice.visibility_failed").to_string()
                    } else {
                        if let Some(updated) = app
                            .jtc
                            .update_room_state(vc_id, |s| s.is_hidden = target_hide)
                        {
                            app.jtc
                                .refresh_panel_message(ctx, guild_id, vc_id, &updated)
                                .await;
                        }
                        if target_hide {
                            i18n::tf(
                                lang,
                                "cmd.voice.hidden_ok",
                                &[("emoji", gs.emojis.get("hide"))],
                            )
                        } else {
                            i18n::tf(
                                lang,
                                "cmd.voice.shown_ok",
                                &[("emoji", gs.emojis.get("show"))],
                            )
                        }
                    };
                    let _ = command
                        .edit_response(&ctx.http, EditInteractionResponse::new().content(reply))
                        .await;
                }

                ("limit", ResolvedValue::SubCommand(sub_opts)) => {
                    if let Err(err) = command.defer_ephemeral(&ctx.http).await {
                        error!("[/voice limit] Defer failed: {err}");
                        return;
                    }
                    let limit = ui_ix::extract_int_opt(sub_opts, "count")
                        .unwrap_or(0)
                        .clamp(0, 99) as u32;
                    let reply = match vc_id
                        .edit(&ctx.http, EditChannel::new().user_limit(limit))
                        .await
                    {
                        Ok(_) => {
                            if let Some(updated) =
                                app.jtc.update_room_state(vc_id, |s| s.user_limit = limit)
                            {
                                app.jtc
                                    .refresh_panel_message(ctx, guild_id, vc_id, &updated)
                                    .await;
                            }
                            if limit == 0 {
                                i18n::tf(
                                    lang,
                                    "cmd.voice.limit_removed",
                                    &[("emoji", gs.emojis.get("limit"))],
                                )
                            } else {
                                let lim_s = limit.to_string();
                                i18n::tf(
                                    lang,
                                    "cmd.voice.limit_set",
                                    &[("emoji", gs.emojis.get("limit")), ("limit", &lim_s)],
                                )
                            }
                        }
                        Err(err) => {
                            warn!("[/voice limit] Failed: {err}");
                            i18n::t(lang, "cmd.voice.limit_failed").to_string()
                        }
                    };
                    let _ = command
                        .edit_response(&ctx.http, EditInteractionResponse::new().content(reply))
                        .await;
                }

                ("rename", ResolvedValue::SubCommand(sub_opts)) => {
                    let raw_name = ui_ix::extract_str_opt(sub_opts, "name")
                        .unwrap_or("")
                        .trim();
                    if raw_name.is_empty() {
                        ui_ix::reply_cmd_ephemeral(
                            ctx,
                            command,
                            i18n::t(lang, "cmd.voice.rename_empty"),
                        )
                        .await;
                        return;
                    }

                    if let Err(unlock_ts) = app.jtc.check_and_record_rename(vc_id) {
                        let ts_s = unlock_ts.to_string();
                        ui_ix::reply_cmd_ephemeral(
                            ctx,
                            command,
                            &i18n::tf(
                                lang,
                                "cmd.voice.rename_rate_limited",
                                &[("unlock_ts", &ts_s)],
                            ),
                        )
                        .await;
                        return;
                    }

                    if let Err(err) = command.defer_ephemeral(&ctx.http).await {
                        error!("[/voice rename] Defer failed: {err}");
                        return;
                    }

                    let formatted = gs.format_room_name(raw_name);
                    let reply = match vc_id
                        .edit(&ctx.http, EditChannel::new().name(&formatted))
                        .await
                    {
                        Ok(_) => i18n::tf(
                            lang,
                            "cmd.voice.renamed_ok",
                            &[("emoji", gs.emojis.get("rename")), ("name", &formatted)],
                        ),
                        Err(err) => {
                            warn!("[/voice rename] Failed: {err}");
                            i18n::t(lang, "cmd.voice.rename_failed").to_string()
                        }
                    };
                    let _ = command
                        .edit_response(&ctx.http, EditInteractionResponse::new().content(reply))
                        .await;
                }

                _ => {}
            }
        }
    }
}
