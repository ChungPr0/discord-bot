use serenity::all::{
    CommandInteraction, CommandOptionType, Context, CreateCommand, CreateCommandOption,
    CreateEmbed, CreateInteractionResponseMessage, Permissions, ResolvedValue,
};

use crate::domain::{DEFAULT_EMOJI_ENTRIES, EmojiRegistry, normalize_emoji_key};
use crate::i18n;
use crate::state::AppState;
use crate::ui::{COLOR_PRIMARY, interaction as ui_ix, render};

pub fn definition() -> CreateCommand {
    let list = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "list",
        i18n::en("cmd.emoji.sub_list"),
    )
    .description_localized("vi", i18n::vi("cmd.emoji.sub_list"));

    let set = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "set",
        i18n::en("cmd.emoji.sub_set"),
    )
    .description_localized("vi", i18n::vi("cmd.emoji.sub_set"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "name",
            i18n::en("cmd.emoji.opt_set_name"),
        )
        .description_localized("vi", i18n::vi("cmd.emoji.opt_set_name"))
        .min_length(1)
        .max_length(32)
        .required(true),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "emoji",
            i18n::en("cmd.emoji.opt_set_emoji"),
        )
        .description_localized("vi", i18n::vi("cmd.emoji.opt_set_emoji"))
        .required(true),
    );

    let remove = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "remove",
        i18n::en("cmd.emoji.sub_remove"),
    )
    .description_localized("vi", i18n::vi("cmd.emoji.sub_remove"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "name",
            i18n::en("cmd.emoji.opt_remove_name"),
        )
        .description_localized("vi", i18n::vi("cmd.emoji.opt_remove_name"))
        .required(true),
    );

    let reset = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "reset",
        i18n::en("cmd.emoji.sub_reset"),
    )
    .description_localized("vi", i18n::vi("cmd.emoji.sub_reset"));

    CreateCommand::new("emoji")
        .description(i18n::en("cmd.emoji.desc"))
        .description_localized("vi", i18n::vi("cmd.emoji.desc"))
        .default_member_permissions(Permissions::MANAGE_GUILD)
        .add_option(list)
        .add_option(set)
        .add_option(remove)
        .add_option(reset)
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
        ("list", _) => {
            let gs = app.settings.get(guild_id);

            let mut system_lines = Vec::new();
            for (k, _) in DEFAULT_EMOJI_ENTRIES {
                let val = gs.emojis.get(k);
                system_lines.push(format!("• `{{emoji_{k}}}` → {val}"));
            }

            let custom_lines: Vec<String> = gs
                .emojis
                .map
                .iter()
                .filter(|(k, _)| !EmojiRegistry::is_builtin(k))
                .map(|(k, val)| format!("• `{{emoji_{k}}}` → {val}"))
                .collect();

            let mut embed = CreateEmbed::new()
                .title(i18n::tf(
                    lang,
                    "cmd.emoji.list_title",
                    &[("server", &server_name)],
                ))
                .description(i18n::t(lang, "cmd.emoji.list_desc"))
                .color(COLOR_PRIMARY)
                .field(
                    i18n::t(lang, "cmd.emoji.builtin_field"),
                    system_lines.join("\n"),
                    false,
                )
                .footer(render::footer(&server_name));

            if custom_lines.is_empty() {
                embed = embed.field(
                    i18n::t(lang, "cmd.emoji.custom_field"),
                    i18n::t(lang, "cmd.emoji.custom_empty"),
                    false,
                );
            } else {
                embed = embed.field(
                    i18n::t(lang, "cmd.emoji.custom_field"),
                    custom_lines.join("\n"),
                    false,
                );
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

        ("set", ResolvedValue::SubCommand(sub_opts)) => {
            let Some(raw_name) = ui_ix::extract_str_opt(sub_opts, "name") else {
                return;
            };
            let Some(raw_emoji) = ui_ix::extract_str_opt(sub_opts, "emoji") else {
                return;
            };

            let Some(key) = normalize_emoji_key(raw_name) else {
                ui_ix::reply_cmd_ephemeral(
                    ctx,
                    command,
                    i18n::t(lang, "cmd.emoji.invalid_name_detailed"),
                )
                .await;
                return;
            };

            let trimmed_emoji = raw_emoji.trim();
            if render::parse_emoji(trimmed_emoji).is_none() {
                ui_ix::reply_cmd_ephemeral(ctx, command, i18n::t(lang, "cmd.emoji.invalid_value"))
                    .await;
                return;
            }

            let res = app.settings.update(guild_id, |gs| {
                gs.emojis.set(key.clone(), trimmed_emoji.to_string());
            });

            match res {
                Ok(_) => {
                    let reply = i18n::tf(
                        lang,
                        "cmd.emoji.saved",
                        &[("emoji", trimmed_emoji), ("key", &key)],
                    );
                    let refresh_fut = async {
                        if EmojiRegistry::is_builtin(&key) {
                            app.jtc.refresh_all_guild_panels(ctx, guild_id).await;
                        }
                    };
                    tokio::join!(
                        refresh_fut,
                        ui_ix::reply_cmd_ephemeral(ctx, command, &reply),
                    );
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
            let Some(raw_name) = ui_ix::extract_str_opt(sub_opts, "name") else {
                return;
            };
            let Some(key) = normalize_emoji_key(raw_name) else {
                ui_ix::reply_cmd_ephemeral(ctx, command, i18n::t(lang, "cmd.emoji.invalid_name"))
                    .await;
                return;
            };

            let mut outcome = None;
            let res = app.settings.update(guild_id, |gs| {
                outcome = gs.emojis.remove_or_reset(&key);
            });

            match (res, outcome) {
                (Ok(_), Some(true)) => {
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        &i18n::tf(lang, "cmd.emoji.deleted_custom", &[("key", &key)]),
                    )
                    .await;
                }
                (Ok(_), Some(false)) => {
                    let reply = i18n::tf(lang, "cmd.emoji.restored_builtin", &[("key", &key)]);
                    tokio::join!(
                        app.jtc.refresh_all_guild_panels(ctx, guild_id),
                        ui_ix::reply_cmd_ephemeral(ctx, command, &reply),
                    );
                }
                (Ok(_), None) => {
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        &i18n::tf(lang, "cmd.emoji.not_found", &[("key", &key)]),
                    )
                    .await;
                }
                (Err(err), _) => {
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

        ("reset", _) => {
            let res = app.settings.update(guild_id, |gs| {
                gs.emojis = EmojiRegistry::default();
            });
            match res {
                Ok(_) => {
                    tokio::join!(
                        app.jtc.refresh_all_guild_panels(ctx, guild_id),
                        ui_ix::reply_cmd_ephemeral(
                            ctx,
                            command,
                            i18n::t(lang, "cmd.emoji.reset_done")
                        ),
                    );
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
