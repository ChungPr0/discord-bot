use serenity::all::{
    CommandInteraction, CommandOptionType, Context, CreateActionRow, CreateCommand,
    CreateCommandOption, CreateEmbed, CreateInputText, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateModal, InputTextStyle, ModalInteraction, Permissions,
    PremiumTier, ResolvedValue,
};
use tracing::error;

use crate::domain::PanelMode;
use crate::i18n;
use crate::infra::telemetry;
use crate::services::{
    invites::ResolvedJoinInvite,
    jtc::{JtcPanelView, render_jtc_panel_v2},
    roles as roles_svc, welcome,
};
use crate::state::AppState;
use crate::ui::{COLOR_PRIMARY, RenderedCard, interaction as ui_ix, render};

pub fn definition() -> CreateCommand {
    let edit = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "edit",
        i18n::en("cmd.template.sub_edit"),
    )
    .description_localized("vi", i18n::vi("cmd.template.sub_edit"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "type",
            i18n::en("cmd.template.opt_edit_type"),
        )
        .description_localized("vi", i18n::vi("cmd.template.opt_edit_type"))
        .add_string_choice("Welcome Channel Message", "welcome")
        .add_string_choice("Welcome Direct Message", "welcome_dm")
        .add_string_choice("Farewell Message", "farewell")
        .add_string_choice("Server Boost Announcement", "boost")
        .add_string_choice("Roles Selection Panel", "roles")
        .add_string_choice("Voice Room Control Panel", "jtc")
        .required(true),
    );

    let button = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "button",
        i18n::en("cmd.template.sub_button"),
    )
    .description_localized("vi", i18n::vi("cmd.template.sub_button"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "type",
            i18n::en("cmd.template.opt_button_type"),
        )
        .description_localized("vi", i18n::vi("cmd.template.opt_button_type"))
        .add_string_choice("Welcome Card Button", "welcome")
        .add_string_choice("Welcome DM Button", "welcome_dm")
        .required(true),
    )
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "label",
            i18n::en("cmd.template.opt_button_label"),
        )
        .description_localized("vi", i18n::vi("cmd.template.opt_button_label"))
        .min_length(1)
        .max_length(70)
        .required(true),
    );

    let preview = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "preview",
        i18n::en("cmd.template.sub_preview"),
    )
    .description_localized("vi", i18n::vi("cmd.template.sub_preview"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "type",
            i18n::en("cmd.template.opt_preview_type"),
        )
        .description_localized("vi", i18n::vi("cmd.template.opt_preview_type"))
        .add_string_choice("Welcome Channel Message", "welcome")
        .add_string_choice("Welcome Direct Message", "welcome_dm")
        .add_string_choice("Farewell Message", "farewell")
        .add_string_choice("Server Boost Announcement", "boost")
        .add_string_choice("Roles Selection Panel", "roles")
        .add_string_choice("Voice Room Control Panel", "jtc")
        .required(true),
    );

    let variables = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "variables",
        i18n::en("cmd.template.sub_variables"),
    )
    .description_localized("vi", i18n::vi("cmd.template.sub_variables"));

    let reset = CreateCommandOption::new(
        CommandOptionType::SubCommand,
        "reset",
        i18n::en("cmd.template.sub_reset"),
    )
    .description_localized("vi", i18n::vi("cmd.template.sub_reset"))
    .add_sub_option(
        CreateCommandOption::new(
            CommandOptionType::String,
            "type",
            i18n::en("cmd.template.opt_reset_type"),
        )
        .description_localized("vi", i18n::vi("cmd.template.opt_reset_type"))
        .add_string_choice("All Templates", "all")
        .add_string_choice("Welcome Channel Message", "welcome")
        .add_string_choice("Welcome Direct Message", "welcome_dm")
        .add_string_choice("Farewell Message", "farewell")
        .add_string_choice("Server Boost Announcement", "boost")
        .add_string_choice("Roles Selection Panel", "roles")
        .add_string_choice("Voice Room Control Panel", "jtc")
        .required(true),
    );

    CreateCommand::new("template")
        .description(i18n::en("cmd.template.desc"))
        .description_localized("vi", i18n::vi("cmd.template.desc"))
        .default_member_permissions(Permissions::MANAGE_GUILD)
        .add_option(edit)
        .add_option(button)
        .add_option(preview)
        .add_option(variables)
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
        ("edit", ResolvedValue::SubCommand(sub_opts)) => {
            let Some(kind) = ui_ix::extract_str_opt(sub_opts, "type") else {
                return;
            };
            let gs = app.settings.get(guild_id);
            let lang = gs.language;
            let Some(tpl) = gs.templates.get(kind) else {
                return;
            };

            let modal_title_key = match kind {
                "welcome" => "cmd.template.modal_welcome",
                "welcome_dm" => "cmd.template.modal_welcome_dm",
                "farewell" => "cmd.template.modal_farewell",
                "boost" => "cmd.template.modal_boost",
                "roles" => "cmd.template.modal_roles",
                "jtc" => "cmd.template.modal_jtc",
                _ => "cmd.template.modal_default",
            };

            let mut content_input = CreateInputText::new(
                InputTextStyle::Short,
                i18n::t(lang, "cmd.template.input_content"),
                "tpl:content",
            )
            .placeholder(i18n::t(lang, "cmd.template.input_content_placeholder"))
            .max_length(1000)
            .required(false);
            if !tpl.content.is_empty() {
                content_input = content_input.value(&tpl.content);
            }

            let mut title_input = CreateInputText::new(
                InputTextStyle::Short,
                i18n::t(lang, "cmd.template.input_title"),
                "tpl:title",
            )
            .max_length(250)
            .required(false);
            if !tpl.title.is_empty() {
                title_input = title_input.value(&tpl.title);
            }

            let mut desc_input = CreateInputText::new(
                InputTextStyle::Paragraph,
                i18n::t(lang, "cmd.template.input_description"),
                "tpl:description",
            )
            .max_length(3500)
            .required(true);
            if !tpl.description.is_empty() {
                desc_input = desc_input.value(&tpl.description);
            }

            let mut color_input = CreateInputText::new(
                InputTextStyle::Short,
                i18n::t(lang, "cmd.template.input_color"),
                "tpl:color",
            )
            .placeholder("#10B981")
            .min_length(6)
            .max_length(9)
            .required(true);
            if !tpl.color_hex.is_empty() {
                color_input = color_input.value(&tpl.color_hex);
            }

            let mut image_input = CreateInputText::new(
                InputTextStyle::Short,
                i18n::t(lang, "cmd.template.input_image"),
                "tpl:image",
            )
            .placeholder(i18n::t(lang, "cmd.template.input_image_placeholder"))
            .max_length(500)
            .required(false);
            if let Some(ref img) = tpl.image_url
                && !img.is_empty()
            {
                image_input = image_input.value(img);
            }

            let modal =
                CreateModal::new(format!("tpl:save:{kind}"), i18n::t(lang, modal_title_key))
                    .components(vec![
                        CreateActionRow::InputText(content_input),
                        CreateActionRow::InputText(title_input),
                        CreateActionRow::InputText(desc_input),
                        CreateActionRow::InputText(color_input),
                        CreateActionRow::InputText(image_input),
                    ]);

            if let Err(err) = command
                .create_response(&ctx.http, CreateInteractionResponse::Modal(modal))
                .await
            {
                error!("[/template edit] Failed opening modal: {err}");
            }
        }

        ("button", ResolvedValue::SubCommand(sub_opts)) => {
            let Some(kind) = ui_ix::extract_str_opt(sub_opts, "type") else {
                return;
            };
            let Some(label) = ui_ix::extract_str_opt(sub_opts, "label") else {
                return;
            };
            let clean = label.trim().to_string();

            let res = app.settings.update(guild_id, |gs| {
                if let Some(tpl) = gs.templates.get_mut(kind) {
                    tpl.button_label = Some(clean.clone());
                }
            });

            match res {
                Ok(_) => {
                    ui_ix::reply_cmd_ephemeral(
                        ctx,
                        command,
                        &i18n::tf(
                            lang,
                            "cmd.template.button_updated",
                            &[("kind", kind), ("label", &clean)],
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

        ("preview", ResolvedValue::SubCommand(sub_opts)) => {
            let Some(kind) = ui_ix::extract_str_opt(sub_opts, "type") else {
                return;
            };
            let gs = app.settings.get(guild_id);
            let (guild_icon, member_count, boost_count, tier) = ctx
                .cache
                .guild(guild_id)
                .map(|g| {
                    let t = match g.premium_tier {
                        PremiumTier::Tier1 => 1,
                        PremiumTier::Tier2 => 2,
                        PremiumTier::Tier3 => 3,
                        _ => 0,
                    };
                    (
                        g.icon_url(),
                        g.member_count,
                        g.premium_subscription_count.unwrap_or(1) as usize,
                        t,
                    )
                })
                .unwrap_or((None, 100, 2, 1));

            let display_name = command
                .member
                .as_ref()
                .and_then(|m| m.nick.clone())
                .or_else(|| command.user.global_name.clone())
                .unwrap_or_else(|| command.user.name.clone());
            let avatar_url = command.user.face();
            let created_unix = command.user.created_at().unix_timestamp();

            let sample_invite = ResolvedJoinInvite {
                inviter_mention: format!("<@{}>", command.user.id.get()),
                inviter_name: display_name.clone(),
                code: "invite24".to_string(),
                uses: 5,
            };

            let card = match kind {
                "welcome" => welcome::build_welcome_card(
                    &gs,
                    &welcome::MemberWelcomeData {
                        guild_id,
                        server_name: &server_name,
                        member_count,
                        user_id: command.user.id.get(),
                        display_name: &display_name,
                        avatar_url: &avatar_url,
                        created_unix,
                        invite_info: &sample_invite,
                    },
                ),
                "welcome_dm" => welcome::build_welcome_dm_card(
                    &gs,
                    guild_id,
                    &server_name,
                    guild_icon.as_deref(),
                    command.user.id.get(),
                    &display_name,
                ),
                "farewell" => welcome::build_farewell_card(
                    &gs,
                    &server_name,
                    member_count,
                    command.user.id.get(),
                    &display_name,
                    &avatar_url,
                ),
                "boost" => welcome::build_boost_card(
                    &gs,
                    &server_name,
                    command.user.id.get(),
                    &display_name,
                    &avatar_url,
                    boost_count.max(1),
                    tier,
                ),
                "roles" => {
                    let role_names = roles_svc::collect_guild_role_names(ctx, guild_id);
                    let mode = gs
                        .active_panel_message_id
                        .and_then(|mid| gs.find_panel(mid))
                        .map(|p| p.mode)
                        .unwrap_or(PanelMode::Buttons);
                    roles_svc::build_roles_card(
                        &gs,
                        &server_name,
                        guild_icon.as_deref(),
                        gs.active_panel_message_id,
                        mode,
                        &role_names,
                    )
                }
                "jtc" => RenderedCard::v2(render_jtc_panel_v2(
                    &gs,
                    &JtcPanelView {
                        server_name: &server_name,
                        owner_id: command.user.id,
                        owner_name: &display_name,
                        owner_avatar: Some(&avatar_url),
                        is_locked: false,
                        is_hidden: false,
                        user_limit: 0,
                        created_at: telemetry::now_unix(),
                    },
                )),
                _ => return,
            };

            card.respond_command(ctx, command, true).await;
        }

        ("variables", _) => {
            let embed = CreateEmbed::new()
                .title(i18n::t(lang, "cmd.template.vars_title"))
                .color(COLOR_PRIMARY)
                .field(
                    i18n::t(lang, "cmd.template.vars_emojis_field"),
                    i18n::t(lang, "cmd.template.vars_emojis_body"),
                    false,
                )
                .field(
                    i18n::t(lang, "cmd.template.vars_member_field"),
                    i18n::t(lang, "cmd.template.vars_member_body"),
                    false,
                )
                .field(
                    i18n::t(lang, "cmd.template.vars_other_field"),
                    i18n::t(lang, "cmd.template.vars_other_body"),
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

        ("reset", ResolvedValue::SubCommand(sub_opts)) => {
            let Some(kind) = ui_ix::extract_str_opt(sub_opts, "type") else {
                return;
            };
            let res = app.settings.update(guild_id, |gs| {
                let target_lang = gs.language;
                gs.templates.reset(kind, target_lang);
            });
            match res {
                Ok(updated_gs) => {
                    let reply = i18n::tf(lang, "cmd.template.reset_done", &[("kind", kind)]);
                    let roles_fut = async {
                        if kind == "roles" || kind == "all" {
                            roles_svc::sync_all_panels_on_discord(ctx, guild_id, &updated_gs).await;
                        }
                    };
                    let jtc_fut = async {
                        if kind == "jtc" || kind == "all" {
                            app.jtc.refresh_all_guild_panels(ctx, guild_id).await;
                        }
                    };
                    tokio::join!(
                        roles_fut,
                        jtc_fut,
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

        _ => {}
    }
}

pub async fn handle_modal(ctx: &Context, modal: &ModalInteraction, app: &AppState) {
    let Some(guild_id) = modal.guild_id else {
        return;
    };
    let lang = app.settings.get(guild_id).language;
    let Some(kind) = modal.data.custom_id.strip_prefix("tpl:save:") else {
        return;
    };

    let content = ui_ix::extract_modal_input(modal, "tpl:content")
        .unwrap_or_default()
        .trim()
        .to_string();
    let title = ui_ix::extract_modal_input(modal, "tpl:title")
        .unwrap_or_default()
        .trim()
        .to_string();
    let description = ui_ix::extract_modal_input(modal, "tpl:description")
        .unwrap_or_default()
        .trim()
        .to_string();
    let color_raw =
        ui_ix::extract_modal_input(modal, "tpl:color").unwrap_or_else(|| "#3B82F6".to_string());
    let image_raw = ui_ix::extract_modal_input(modal, "tpl:image")
        .unwrap_or_default()
        .trim()
        .to_string();

    let Some(normalized_color) = render::normalize_hex_color(&color_raw) else {
        ui_ix::reply_modal_ephemeral(ctx, modal, i18n::t(lang, "cmd.template.invalid_hex")).await;
        return;
    };

    let image_url = if image_raw.is_empty() {
        None
    } else if image_raw.starts_with("http://") || image_raw.starts_with("https://") {
        Some(image_raw)
    } else {
        ui_ix::reply_modal_ephemeral(ctx, modal, i18n::t(lang, "cmd.template.invalid_image_url"))
            .await;
        return;
    };

    let res = app.settings.update(guild_id, |gs| {
        if let Some(tpl) = gs.templates.get_mut(kind) {
            tpl.content = content;
            tpl.title = title;
            tpl.description = description;
            tpl.color_hex = normalized_color;
            tpl.image_url = image_url;
        }
    });

    match res {
        Ok(updated_gs) => {
            let msg_text = i18n::tf(lang, "cmd.template.saved", &[("kind", kind)]);
            let sync_fut = async {
                if kind == "roles" || kind == "verify" {
                    roles_svc::sync_all_panels_on_discord(ctx, guild_id, &updated_gs).await;
                } else if kind == "jtc" {
                    app.jtc.refresh_all_guild_panels(ctx, guild_id).await;
                }
            };
            tokio::join!(
                sync_fut,
                ui_ix::reply_modal_ephemeral(ctx, modal, &msg_text),
            );
        }
        Err(err) => {
            let err_s = err.to_string();
            let msg_text = i18n::tf(lang, "cmd.template.save_failed", &[("err", &err_s)]);
            ui_ix::reply_modal_ephemeral(ctx, modal, &msg_text).await;
        }
    }
}
