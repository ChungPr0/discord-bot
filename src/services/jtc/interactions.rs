use serenity::all::{
    ChannelId, ComponentInteraction, ComponentInteractionDataKind, Context, CreateActionRow,
    CreateInputText, CreateInteractionResponse, CreateInteractionResponseFollowup,
    CreateInteractionResponseMessage, CreateModal, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption, EditChannel, EditInteractionResponse, GuildId, InputTextStyle,
    ModalInteraction, PermissionOverwrite, PermissionOverwriteType, Permissions, UserId,
};
use tracing::{error, warn};

use super::{JoinToCreateService, RoomState};
use crate::domain::GuildSettings;
use crate::i18n;
use crate::ui::interaction as ui_ix;

impl JoinToCreateService {
    pub async fn handle_component(&self, ctx: &Context, interaction: &ComponentInteraction) {
        let custom_id = interaction.data.custom_id.as_str();
        let Some(guild_id) = interaction.guild_id else {
            return;
        };
        let user_id = interaction.user.id;
        let gs = self.settings.get(guild_id);
        let lang = gs.language;

        let room_channel_id = if self.rooms.contains_key(&interaction.channel_id) {
            interaction.channel_id
        } else if let Some(vc_id) = self.find_member_voice_channel(ctx, guild_id, user_id)
            && self.rooms.contains_key(&vc_id)
        {
            vc_id
        } else {
            ui_ix::reply_component_ephemeral(
                ctx,
                interaction,
                i18n::t(lang, "services.jtc.room_gone"),
            )
            .await;
            return;
        };

        let Some(state) = self.get_room(room_channel_id) else {
            ui_ix::reply_component_ephemeral(
                ctx,
                interaction,
                i18n::t(lang, "services.jtc.state_not_found"),
            )
            .await;
            return;
        };

        if custom_id == "jtc:claim" {
            self.handle_claim_button(ctx, interaction, guild_id, &gs, room_channel_id, &state)
                .await;
            return;
        }

        if state.owner_id != user_id {
            let owner_s = state.owner_id.get().to_string();
            ui_ix::reply_component_ephemeral(
                ctx,
                interaction,
                &i18n::tf(
                    lang,
                    "services.jtc.control_owner_only",
                    &[("owner_id", &owner_s)],
                ),
            )
            .await;
            return;
        }

        match (&interaction.data.kind, custom_id) {
            (
                ComponentInteractionDataKind::Button,
                "jtc:toggle_lock" | "jtc:lock" | "jtc:unlock",
            ) => {
                if let Err(err) = interaction.defer(&ctx.http).await {
                    error!("[JTC] Failed deferring lock button: {err}");
                    return;
                }

                let lock = self.room_lock(room_channel_id);
                let _guard = lock.lock().await;
                let Some(mut latest) = self.get_room(room_channel_id) else {
                    return;
                };

                let target_lock = match custom_id {
                    "jtc:lock" => true,
                    "jtc:unlock" => false,
                    _ => !latest.is_locked,
                };
                if let Err(err) = self
                    .apply_room_visibility_and_lock(
                        ctx,
                        guild_id,
                        room_channel_id,
                        target_lock,
                        latest.is_hidden,
                        latest.owner_id,
                    )
                    .await
                {
                    error!("[JTC] Failed updating lock state for {room_channel_id}: {err:#}");
                    let _ = interaction
                        .create_followup(
                            &ctx.http,
                            CreateInteractionResponseFollowup::new()
                                .content(i18n::t(lang, "cmd.voice.lock_failed"))
                                .ephemeral(true),
                        )
                        .await;
                    return;
                }

                latest.is_locked = target_lock;
                self.rooms.insert(room_channel_id, latest.clone());
                self.persist_room(room_channel_id, &latest);

                let (_, embed) = self.build_panel_embed(ctx, guild_id, &gs, &latest).await;
                let components = Self::build_panel_components(&gs, &latest);
                if let Err(err) = interaction
                    .edit_response(
                        &ctx.http,
                        EditInteractionResponse::new()
                            .embed(embed)
                            .components(components),
                    )
                    .await
                {
                    error!("[JTC] Failed updating panel message: {err}");
                }
            }

            (ComponentInteractionDataKind::Button, "jtc:toggle_hide" | "jtc:hide" | "jtc:show") => {
                if let Err(err) = interaction.defer(&ctx.http).await {
                    error!("[JTC] Failed deferring hide button: {err}");
                    return;
                }

                let lock = self.room_lock(room_channel_id);
                let _guard = lock.lock().await;
                let Some(mut latest) = self.get_room(room_channel_id) else {
                    return;
                };

                let target_hide = match custom_id {
                    "jtc:hide" => true,
                    "jtc:show" => false,
                    _ => !latest.is_hidden,
                };
                if let Err(err) = self
                    .apply_room_visibility_and_lock(
                        ctx,
                        guild_id,
                        room_channel_id,
                        latest.is_locked,
                        target_hide,
                        latest.owner_id,
                    )
                    .await
                {
                    error!("[JTC] Failed updating visibility for {room_channel_id}: {err:#}");
                    let _ = interaction
                        .create_followup(
                            &ctx.http,
                            CreateInteractionResponseFollowup::new()
                                .content(i18n::t(lang, "cmd.voice.visibility_failed"))
                                .ephemeral(true),
                        )
                        .await;
                    return;
                }

                latest.is_hidden = target_hide;
                self.rooms.insert(room_channel_id, latest.clone());
                self.persist_room(room_channel_id, &latest);

                let (_, embed) = self.build_panel_embed(ctx, guild_id, &gs, &latest).await;
                let components = Self::build_panel_components(&gs, &latest);
                if let Err(err) = interaction
                    .edit_response(
                        &ctx.http,
                        EditInteractionResponse::new()
                            .embed(embed)
                            .components(components),
                    )
                    .await
                {
                    error!("[JTC] Failed updating panel message: {err}");
                }
            }

            (ComponentInteractionDataKind::Button, "jtc:rename") => {
                let input = CreateInputText::new(
                    InputTextStyle::Short,
                    i18n::t(lang, "services.jtc.modal_rename_label"),
                    "jtc:rename_input",
                )
                .placeholder(i18n::t(lang, "services.jtc.modal_rename_placeholder"))
                .min_length(1)
                .max_length(50)
                .required(true);

                let modal = CreateModal::new(
                    "jtc:modal_rename",
                    i18n::t(lang, "services.jtc.modal_rename_title"),
                )
                .components(vec![CreateActionRow::InputText(input)]);

                if let Err(err) = interaction
                    .create_response(&ctx.http, CreateInteractionResponse::Modal(modal))
                    .await
                {
                    error!("[JTC] Failed opening rename modal: {err}");
                }
            }

            (ComponentInteractionDataKind::Button, "jtc:limit" | "jtc:set_limit") => {
                let input = CreateInputText::new(
                    InputTextStyle::Short,
                    i18n::t(lang, "services.jtc.modal_limit_label"),
                    "jtc:limit_input",
                )
                .placeholder(i18n::t(lang, "services.jtc.modal_limit_placeholder"))
                .value(state.user_limit.to_string())
                .min_length(1)
                .max_length(2)
                .required(true);

                let modal = CreateModal::new(
                    "jtc:modal_limit",
                    i18n::t(lang, "services.jtc.modal_limit_title"),
                )
                .components(vec![CreateActionRow::InputText(input)]);

                if let Err(err) = interaction
                    .create_response(&ctx.http, CreateInteractionResponse::Modal(modal))
                    .await
                {
                    error!("[JTC] Failed opening limit modal: {err}");
                }
            }

            (ComponentInteractionDataKind::Button, "jtc:permit") => {
                let menu = CreateSelectMenu::new(
                    "jtc:permit_select",
                    CreateSelectMenuKind::User {
                        default_users: None,
                    },
                )
                .placeholder(i18n::t(lang, "services.jtc.permit_placeholder"))
                .min_values(1)
                .max_values(5);

                let msg = CreateInteractionResponseMessage::new()
                    .content(i18n::t(lang, "services.jtc.permit_prompt"))
                    .components(vec![CreateActionRow::SelectMenu(menu)])
                    .ephemeral(true);

                let _ = interaction
                    .create_response(&ctx.http, CreateInteractionResponse::Message(msg))
                    .await;
            }

            (ComponentInteractionDataKind::Button, "jtc:kick") => {
                if let Err(err) = interaction.defer_ephemeral(&ctx.http).await {
                    error!("[JTC] Failed deferring kick button: {err}");
                    return;
                }
                let options = self
                    .build_room_member_options(ctx, guild_id, room_channel_id, user_id)
                    .await;
                if options.is_empty() {
                    let _ = interaction
                        .edit_response(
                            &ctx.http,
                            EditInteractionResponse::new()
                                .content(i18n::t(lang, "services.jtc.kick_no_members")),
                        )
                        .await;
                    return;
                }

                let menu = CreateSelectMenu::new(
                    "jtc:kick_select",
                    CreateSelectMenuKind::String { options },
                )
                .placeholder(i18n::t(lang, "services.jtc.kick_placeholder"));

                let _ = interaction
                    .edit_response(
                        &ctx.http,
                        EditInteractionResponse::new()
                            .content(i18n::t(lang, "services.jtc.kick_prompt"))
                            .components(vec![CreateActionRow::SelectMenu(menu)]),
                    )
                    .await;
            }

            (ComponentInteractionDataKind::Button, "jtc:transfer") => {
                if let Err(err) = interaction.defer_ephemeral(&ctx.http).await {
                    error!("[JTC] Failed deferring transfer button: {err}");
                    return;
                }
                let options = self
                    .build_room_member_options(ctx, guild_id, room_channel_id, user_id)
                    .await;
                if options.is_empty() {
                    let _ = interaction
                        .edit_response(
                            &ctx.http,
                            EditInteractionResponse::new()
                                .content(i18n::t(lang, "services.jtc.transfer_no_members")),
                        )
                        .await;
                    return;
                }

                let menu = CreateSelectMenu::new(
                    "jtc:transfer_select",
                    CreateSelectMenuKind::String { options },
                )
                .placeholder(i18n::t(lang, "services.jtc.transfer_placeholder"));

                let _ = interaction
                    .edit_response(
                        &ctx.http,
                        EditInteractionResponse::new()
                            .content(i18n::t(lang, "services.jtc.transfer_prompt"))
                            .components(vec![CreateActionRow::SelectMenu(menu)]),
                    )
                    .await;
            }

            (ComponentInteractionDataKind::UserSelect { values }, "jtc:permit_select") => {
                if let Err(err) = interaction.defer(&ctx.http).await {
                    error!("[JTC] Failed deferring permit select: {err}");
                    return;
                }

                let targets: Vec<UserId> = values
                    .iter()
                    .copied()
                    .filter(|&uid| uid != user_id)
                    .collect();

                let reply_text = if targets.is_empty() {
                    i18n::t(lang, "services.jtc.permit_none").to_string()
                } else {
                    let lock = self.room_lock(room_channel_id);
                    let _guard = lock.lock().await;
                    match self
                        .grant_members_access(ctx, guild_id, room_channel_id, &targets)
                        .await
                    {
                        Ok(_) => {
                            let members = targets
                                .iter()
                                .map(|id| format!("<@{}>", id.get()))
                                .collect::<Vec<_>>()
                                .join(", ");
                            i18n::tf(
                                lang,
                                "services.jtc.permit_granted",
                                &[("emoji", gs.emojis.get("permit")), ("members", &members)],
                            )
                        }
                        Err(err) => {
                            error!("[JTC] Failed granting access in {room_channel_id}: {err:#}");
                            i18n::t(lang, "services.jtc.permit_none").to_string()
                        }
                    }
                };

                let _ = interaction
                    .edit_response(
                        &ctx.http,
                        EditInteractionResponse::new()
                            .content(reply_text)
                            .components(vec![]),
                    )
                    .await;
            }

            (ComponentInteractionDataKind::StringSelect { values }, "jtc:kick_select") => {
                let Some(target_id) = values
                    .first()
                    .and_then(|v| v.parse::<u64>().ok())
                    .map(UserId::new)
                else {
                    return;
                };

                if let Err(err) = interaction.defer(&ctx.http).await {
                    error!("[JTC] Failed deferring kick select: {err}");
                    return;
                }

                if self.find_member_voice_channel(ctx, guild_id, target_id) != Some(room_channel_id)
                {
                    let _ = interaction
                        .edit_response(
                            &ctx.http,
                            EditInteractionResponse::new()
                                .content(i18n::t(lang, "services.jtc.kick_left"))
                                .components(vec![]),
                        )
                        .await;
                    return;
                }

                let block_ow = PermissionOverwrite {
                    allow: Permissions::empty(),
                    deny: Permissions::CONNECT,
                    kind: PermissionOverwriteType::Member(target_id),
                };

                let (_, disconnect_res) = tokio::join!(
                    room_channel_id.create_permission(&ctx.http, block_ow),
                    guild_id.disconnect_member(&ctx.http, target_id),
                );

                let reply_text = match disconnect_res {
                    Ok(_) => {
                        let uid_s = target_id.get().to_string();
                        i18n::tf(
                            lang,
                            "services.jtc.kick_ok",
                            &[("emoji", gs.emojis.get("kick")), ("user_id", &uid_s)],
                        )
                    }
                    Err(err) => {
                        warn!("[JTC] Failed kicking {target_id}: {err}");
                        i18n::t(lang, "services.jtc.kick_failed").to_string()
                    }
                };

                let _ = interaction
                    .edit_response(
                        &ctx.http,
                        EditInteractionResponse::new()
                            .content(reply_text)
                            .components(vec![]),
                    )
                    .await;
            }

            (ComponentInteractionDataKind::StringSelect { values }, "jtc:transfer_select") => {
                let Some(target_id) = values
                    .first()
                    .and_then(|v| v.parse::<u64>().ok())
                    .map(UserId::new)
                else {
                    return;
                };

                if let Err(err) = interaction.defer(&ctx.http).await {
                    error!("[JTC] Failed deferring transfer select: {err}");
                    return;
                }

                if self.find_member_voice_channel(ctx, guild_id, target_id) != Some(room_channel_id)
                {
                    let _ = interaction
                        .edit_response(
                            &ctx.http,
                            EditInteractionResponse::new()
                                .content(i18n::t(lang, "services.jtc.transfer_left"))
                                .components(vec![]),
                        )
                        .await;
                    return;
                }

                let lock = self.room_lock(room_channel_id);
                let _guard = lock.lock().await;
                self.transfer_ownership_internal(
                    ctx,
                    guild_id,
                    room_channel_id,
                    user_id,
                    target_id,
                    false,
                )
                .await;

                let uid_s = target_id.get().to_string();
                let reply_text = i18n::tf(
                    lang,
                    "services.jtc.transfer_ok",
                    &[("emoji", gs.emojis.get("transfer")), ("user_id", &uid_s)],
                );

                let _ = interaction
                    .edit_response(
                        &ctx.http,
                        EditInteractionResponse::new()
                            .content(reply_text)
                            .components(vec![]),
                    )
                    .await;
            }

            _ => {}
        }
    }

    async fn handle_claim_button(
        &self,
        ctx: &Context,
        interaction: &ComponentInteraction,
        guild_id: GuildId,
        gs: &GuildSettings,
        room_channel_id: ChannelId,
        state: &RoomState,
    ) {
        let lang = gs.language;
        let user_id = interaction.user.id;
        if state.owner_id == user_id {
            ui_ix::reply_component_ephemeral(
                ctx,
                interaction,
                i18n::t(lang, "services.jtc.claim_already_owner"),
            )
            .await;
            return;
        }

        if self.find_member_voice_channel(ctx, guild_id, user_id) != Some(room_channel_id) {
            ui_ix::reply_component_ephemeral(
                ctx,
                interaction,
                i18n::t(lang, "services.jtc.claim_must_connect"),
            )
            .await;
            return;
        }

        let humans = self.human_members_in_channel(ctx, guild_id, room_channel_id);
        if humans.contains(&state.owner_id) {
            let owner_s = state.owner_id.get().to_string();
            ui_ix::reply_component_ephemeral(
                ctx,
                interaction,
                &i18n::tf(
                    lang,
                    "services.jtc.claim_owner_present",
                    &[("owner_id", &owner_s)],
                ),
            )
            .await;
            return;
        }

        if let Err(err) = interaction.defer_ephemeral(&ctx.http).await {
            error!("[JTC] Failed deferring claim button: {err}");
            return;
        }

        let lock = self.room_lock(room_channel_id);
        let _guard = lock.lock().await;
        self.transfer_ownership_internal(
            ctx,
            guild_id,
            room_channel_id,
            state.owner_id,
            user_id,
            false,
        )
        .await;

        let _ = interaction
            .edit_response(
                &ctx.http,
                EditInteractionResponse::new().content(i18n::tf(
                    lang,
                    "services.jtc.claim_ok",
                    &[("emoji", gs.emojis.get("claim"))],
                )),
            )
            .await;
    }

    async fn build_room_member_options(
        &self,
        ctx: &Context,
        guild_id: GuildId,
        channel_id: ChannelId,
        exclude_owner: UserId,
    ) -> Vec<CreateSelectMenuOption> {
        let humans: Vec<UserId> = self
            .human_members_in_channel(ctx, guild_id, channel_id)
            .into_iter()
            .filter(|&id| id != exclude_owner)
            .take(25)
            .collect();

        let mut options = Vec::with_capacity(humans.len());
        for uid in humans {
            let (name, _) = self.resolve_user_profile(ctx, guild_id, uid).await;
            let label: String = name.chars().take(95).collect();
            options.push(CreateSelectMenuOption::new(label, uid.get().to_string()));
        }

        options
    }

    pub async fn handle_modal(&self, ctx: &Context, modal: &ModalInteraction) {
        let custom_id = modal.data.custom_id.as_str();
        let Some(guild_id) = modal.guild_id else {
            return;
        };
        let gs = self.settings.get(guild_id);
        let lang = gs.language;

        let room_channel_id = if self.rooms.contains_key(&modal.channel_id) {
            modal.channel_id
        } else if let Some(vc_id) = self.find_member_voice_channel(ctx, guild_id, modal.user.id)
            && self.rooms.contains_key(&vc_id)
        {
            vc_id
        } else {
            ui_ix::reply_modal_ephemeral(
                ctx,
                modal,
                i18n::t(lang, "services.jtc.modal_room_not_found"),
            )
            .await;
            return;
        };

        let Some(state) = self.get_room(room_channel_id) else {
            return;
        };

        if state.owner_id != modal.user.id {
            ui_ix::reply_modal_ephemeral(
                ctx,
                modal,
                i18n::t(lang, "services.jtc.modal_owner_only"),
            )
            .await;
            return;
        }

        match custom_id {
            "jtc:modal_rename" => {
                let Some(raw_name) = ui_ix::extract_modal_input(modal, "jtc:rename_input") else {
                    return;
                };
                let trimmed = raw_name.trim();
                if trimmed.is_empty() {
                    ui_ix::reply_modal_ephemeral(
                        ctx,
                        modal,
                        i18n::t(lang, "cmd.voice.rename_empty"),
                    )
                    .await;
                    return;
                }

                if let Err(unlock_ts) = self.check_and_record_rename(room_channel_id) {
                    let ts_s = unlock_ts.to_string();
                    ui_ix::reply_modal_ephemeral(
                        ctx,
                        modal,
                        &i18n::tf(
                            lang,
                            "cmd.voice.rename_rate_limited",
                            &[("unlock_ts", &ts_s)],
                        ),
                    )
                    .await;
                    return;
                }

                if let Err(err) = modal.defer_ephemeral(&ctx.http).await {
                    error!("[JTC] Failed deferring rename modal: {err}");
                    return;
                }

                let formatted = gs.format_room_name(trimmed);
                let reply = match room_channel_id
                    .edit(&ctx.http, EditChannel::new().name(&formatted))
                    .await
                {
                    Ok(_) => i18n::tf(
                        lang,
                        "cmd.voice.renamed_ok",
                        &[("emoji", gs.emojis.get("rename")), ("name", &formatted)],
                    ),
                    Err(err) => {
                        warn!("[JTC] Failed renaming room {room_channel_id}: {err}");
                        i18n::t(lang, "cmd.voice.rename_failed").to_string()
                    }
                };

                let _ = modal
                    .edit_response(&ctx.http, EditInteractionResponse::new().content(reply))
                    .await;
            }

            "jtc:modal_limit" => {
                let Some(raw_limit) = ui_ix::extract_modal_input(modal, "jtc:limit_input") else {
                    return;
                };
                let Ok(limit) = raw_limit.trim().parse::<u32>() else {
                    ui_ix::reply_modal_ephemeral(
                        ctx,
                        modal,
                        i18n::t(lang, "services.jtc.limit_invalid"),
                    )
                    .await;
                    return;
                };
                if limit > 99 {
                    ui_ix::reply_modal_ephemeral(
                        ctx,
                        modal,
                        i18n::t(lang, "services.jtc.limit_max_exceeded"),
                    )
                    .await;
                    return;
                }

                if let Err(err) = modal.defer_ephemeral(&ctx.http).await {
                    error!("[JTC] Failed deferring limit modal: {err}");
                    return;
                }

                let lock = self.room_lock(room_channel_id);
                let _guard = lock.lock().await;

                let reply = match room_channel_id
                    .edit(&ctx.http, EditChannel::new().user_limit(limit))
                    .await
                {
                    Ok(_) => {
                        if let Some(updated) =
                            self.update_room_state(room_channel_id, |s| s.user_limit = limit)
                        {
                            self.refresh_panel_message(ctx, guild_id, room_channel_id, &updated)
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
                        warn!("[JTC] Failed setting user limit for {room_channel_id}: {err}");
                        i18n::t(lang, "services.jtc.limit_update_failed").to_string()
                    }
                };

                let _ = modal
                    .edit_response(&ctx.http, EditInteractionResponse::new().content(reply))
                    .await;
            }

            _ => {}
        }
    }
}
