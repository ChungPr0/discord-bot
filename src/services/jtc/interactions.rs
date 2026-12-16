use std::sync::Arc;

use serenity::all::{
    ChannelId, ComponentInteraction, ComponentInteractionDataKind, Context, CreateActionRow,
    CreateInputText, CreateInteractionResponse, CreateInteractionResponseFollowup,
    CreateInteractionResponseMessage, CreateModal, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption, EditChannel, EditInteractionResponse, GuildId, InputTextStyle,
    ModalInteraction, PermissionOverwrite, PermissionOverwriteType, Permissions, UserId,
};
use tokio::task::JoinSet;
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
                self.handle_toggle_room_flag(
                    ctx,
                    interaction,
                    guild_id,
                    &gs,
                    room_channel_id,
                    custom_id,
                    true,
                )
                .await;
            }

            (ComponentInteractionDataKind::Button, "jtc:toggle_hide" | "jtc:hide" | "jtc:show") => {
                self.handle_toggle_room_flag(
                    ctx,
                    interaction,
                    guild_id,
                    &gs,
                    room_channel_id,
                    custom_id,
                    false,
                )
                .await;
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
                self.send_room_member_selector(
                    ctx,
                    interaction,
                    guild_id,
                    room_channel_id,
                    user_id,
                    "jtc:kick_select",
                    i18n::t(lang, "services.jtc.kick_no_members"),
                    i18n::t(lang, "services.jtc.kick_prompt"),
                    i18n::t(lang, "services.jtc.kick_placeholder"),
                )
                .await;
            }

            (ComponentInteractionDataKind::Button, "jtc:transfer") => {
                self.send_room_member_selector(
                    ctx,
                    interaction,
                    guild_id,
                    room_channel_id,
                    user_id,
                    "jtc:transfer_select",
                    i18n::t(lang, "services.jtc.transfer_no_members"),
                    i18n::t(lang, "services.jtc.transfer_prompt"),
                    i18n::t(lang, "services.jtc.transfer_placeholder"),
                )
                .await;
            }

            (ComponentInteractionDataKind::UserSelect { values }, "jtc:permit_select") => {
                let targets: Vec<UserId> = values
                    .iter()
                    .copied()
                    .filter(|&uid| uid != user_id)
                    .collect();

                if targets.is_empty() {
                    let _ = interaction
                        .create_response(
                            &ctx.http,
                            CreateInteractionResponse::UpdateMessage(
                                CreateInteractionResponseMessage::new()
                                    .content(i18n::t(lang, "services.jtc.permit_none"))
                                    .components(vec![]),
                            ),
                        )
                        .await;
                    return;
                }

                let members = targets
                    .iter()
                    .map(|id| format!("<@{}>", id.get()))
                    .collect::<Vec<_>>()
                    .join(", ");
                let success_text = i18n::tf(
                    lang,
                    "services.jtc.permit_granted",
                    &[("emoji", gs.emojis.get("permit")), ("members", &members)],
                );

                let lock = self.room_lock(room_channel_id);
                if let Ok(_guard) = lock.try_lock() {
                    let (grant_res, ui_res) = tokio::join!(
                        self.grant_members_access(ctx, guild_id, room_channel_id, &targets),
                        interaction.create_response(
                            &ctx.http,
                            CreateInteractionResponse::UpdateMessage(
                                CreateInteractionResponseMessage::new()
                                    .content(&success_text)
                                    .components(vec![]),
                            ),
                        ),
                    );
                    if let Err(err) = grant_res {
                        error!("[JTC] Failed granting access in {room_channel_id}: {err:#}");
                        let fail_text = i18n::t(lang, "services.jtc.permit_none");
                        if ui_res.is_ok() {
                            let _ = interaction
                                .edit_response(
                                    &ctx.http,
                                    EditInteractionResponse::new()
                                        .content(fail_text)
                                        .components(vec![]),
                                )
                                .await;
                        } else {
                            ui_ix::reply_component_ephemeral(ctx, interaction, fail_text).await;
                        }
                    }
                    return;
                }

                if let Err(err) = interaction.defer(&ctx.http).await {
                    error!("[JTC] Failed deferring permit select: {err}");
                    return;
                }
                let _guard = lock.lock().await;
                let reply_text = match self
                    .grant_members_access(ctx, guild_id, room_channel_id, &targets)
                    .await
                {
                    Ok(_) => success_text,
                    Err(err) => {
                        error!("[JTC] Failed granting access in {room_channel_id}: {err:#}");
                        i18n::t(lang, "services.jtc.permit_none").to_string()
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

                if self.find_member_voice_channel(ctx, guild_id, target_id) != Some(room_channel_id)
                {
                    let _ = interaction
                        .create_response(
                            &ctx.http,
                            CreateInteractionResponse::UpdateMessage(
                                CreateInteractionResponseMessage::new()
                                    .content(i18n::t(lang, "services.jtc.kick_left"))
                                    .components(vec![]),
                            ),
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
                    .create_response(
                        &ctx.http,
                        CreateInteractionResponse::UpdateMessage(
                            CreateInteractionResponseMessage::new()
                                .content(reply_text)
                                .components(vec![]),
                        ),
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

                if self.find_member_voice_channel(ctx, guild_id, target_id) != Some(room_channel_id)
                {
                    let _ = interaction
                        .create_response(
                            &ctx.http,
                            CreateInteractionResponse::UpdateMessage(
                                CreateInteractionResponseMessage::new()
                                    .content(i18n::t(lang, "services.jtc.transfer_left"))
                                    .components(vec![]),
                            ),
                        )
                        .await;
                    return;
                }

                let uid_s = target_id.get().to_string();
                let reply_text = i18n::tf(
                    lang,
                    "services.jtc.transfer_ok",
                    &[("emoji", gs.emojis.get("transfer")), ("user_id", &uid_s)],
                );

                let lock = self.room_lock(room_channel_id);
                if let Ok(_guard) = lock.try_lock() {
                    let _ = tokio::join!(
                        self.transfer_ownership_internal(
                            ctx,
                            guild_id,
                            room_channel_id,
                            user_id,
                            target_id,
                            false,
                        ),
                        interaction.create_response(
                            &ctx.http,
                            CreateInteractionResponse::UpdateMessage(
                                CreateInteractionResponseMessage::new()
                                    .content(&reply_text)
                                    .components(vec![]),
                            ),
                        ),
                    );
                    return;
                }

                if let Err(err) = interaction.defer(&ctx.http).await {
                    error!("[JTC] Failed deferring transfer select: {err}");
                    return;
                }
                let _guard = lock.lock().await;
                let _ = tokio::join!(
                    self.transfer_ownership_internal(
                        ctx,
                        guild_id,
                        room_channel_id,
                        user_id,
                        target_id,
                        false,
                    ),
                    interaction.edit_response(
                        &ctx.http,
                        EditInteractionResponse::new()
                            .content(reply_text)
                            .components(vec![]),
                    ),
                );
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

        let claim_ok = i18n::tf(
            lang,
            "services.jtc.claim_ok",
            &[("emoji", gs.emojis.get("claim"))],
        );

        let lock = self.room_lock(room_channel_id);
        if let Ok(_guard) = lock.try_lock() {
            tokio::join!(
                self.transfer_ownership_internal(
                    ctx,
                    guild_id,
                    room_channel_id,
                    state.owner_id,
                    user_id,
                    false,
                ),
                ui_ix::reply_component_ephemeral(ctx, interaction, &claim_ok),
            );
            return;
        }

        if let Err(err) = interaction.defer_ephemeral(&ctx.http).await {
            error!("[JTC] Failed deferring claim button: {err}");
            return;
        }

        let _guard = lock.lock().await;
        let _ = tokio::join!(
            self.transfer_ownership_internal(
                ctx,
                guild_id,
                room_channel_id,
                state.owner_id,
                user_id,
                false,
            ),
            interaction.edit_response(&ctx.http, EditInteractionResponse::new().content(claim_ok)),
        );
    }

    fn component_user_profile(interaction: &ComponentInteraction) -> (String, Option<String>) {
        if let Some(ref member) = interaction.member {
            (member.display_name().to_string(), Some(member.face()))
        } else {
            let name = interaction
                .user
                .global_name
                .clone()
                .unwrap_or_else(|| interaction.user.name.clone());
            (name, Some(interaction.user.face()))
        }
    }

    fn modal_user_profile(modal: &ModalInteraction) -> (String, Option<String>) {
        if let Some(ref member) = modal.member {
            (member.display_name().to_string(), Some(member.face()))
        } else {
            let name = modal
                .user
                .global_name
                .clone()
                .unwrap_or_else(|| modal.user.name.clone());
            (name, Some(modal.user.face()))
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn handle_toggle_room_flag(
        &self,
        ctx: &Context,
        interaction: &ComponentInteraction,
        guild_id: GuildId,
        gs: &GuildSettings,
        room_channel_id: ChannelId,
        custom_id: &str,
        is_lock_action: bool,
    ) {
        let lang = gs.language;
        let fail_key = if is_lock_action {
            "cmd.voice.lock_failed"
        } else {
            "cmd.voice.visibility_failed"
        };
        let (owner_name, owner_avatar) = Self::component_user_profile(interaction);
        let lock = self.room_lock(room_channel_id);

        if let Ok(_guard) = lock.try_lock() {
            // Fast path (uncontended): run `PATCH /channels/{id}` AND `UpdateMessage`
            // concurrently in 1 single HTTP round-trip instead of 3-4 sequential RTTs.
            let Some(latest) = self.get_room(room_channel_id) else {
                ui_ix::reply_component_ephemeral(
                    ctx,
                    interaction,
                    i18n::t(lang, "services.jtc.state_not_found"),
                )
                .await;
                return;
            };

            let mut target = latest.clone();
            if is_lock_action {
                target.is_locked = match custom_id {
                    "jtc:lock" => true,
                    "jtc:unlock" => false,
                    _ => !latest.is_locked,
                };
            } else {
                target.is_hidden = match custom_id {
                    "jtc:hide" => true,
                    "jtc:show" => false,
                    _ => !latest.is_hidden,
                };
            }

            let (_, embed) = self.build_panel_embed_with_profile(
                ctx,
                guild_id,
                gs,
                &target,
                &owner_name,
                owner_avatar.as_deref(),
            );
            let components = Self::build_panel_components(gs, &target);
            let ui_resp = CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(embed)
                    .components(components),
            );

            if target.is_locked == latest.is_locked && target.is_hidden == latest.is_hidden {
                let _ = interaction.create_response(&ctx.http, ui_resp).await;
                return;
            }

            let (perm_res, ui_res) = tokio::join!(
                self.apply_room_visibility_and_lock(
                    ctx,
                    guild_id,
                    room_channel_id,
                    target.is_locked,
                    target.is_hidden,
                    target.owner_id,
                ),
                interaction.create_response(&ctx.http, ui_resp),
            );

            match perm_res {
                Ok(new_overwrites) => {
                    target.cached_overwrites = new_overwrites;
                    self.rooms.insert(room_channel_id, target.clone());
                    self.persist_room(room_channel_id, &target);

                    if let Err(err) = ui_res {
                        warn!(
                            "[JTC] Direct UpdateMessage failed for {room_channel_id}, refreshing panel: {err}"
                        );
                        self.refresh_panel_message_with_profile(
                            ctx,
                            guild_id,
                            room_channel_id,
                            &target,
                            &owner_name,
                            owner_avatar.as_deref(),
                        )
                        .await;
                    }
                }
                Err(err) => {
                    error!("[JTC] Failed updating room state for {room_channel_id}: {err:#}");
                    let fail_msg = i18n::t(lang, fail_key);
                    if ui_res.is_ok() {
                        let (_, old_embed) = self.build_panel_embed_with_profile(
                            ctx,
                            guild_id,
                            gs,
                            &latest,
                            &owner_name,
                            owner_avatar.as_deref(),
                        );
                        let old_components = Self::build_panel_components(gs, &latest);
                        let _ = tokio::join!(
                            interaction.edit_response(
                                &ctx.http,
                                EditInteractionResponse::new()
                                    .embed(old_embed)
                                    .components(old_components),
                            ),
                            interaction.create_followup(
                                &ctx.http,
                                CreateInteractionResponseFollowup::new()
                                    .content(fail_msg)
                                    .ephemeral(true),
                            ),
                        );
                    } else {
                        ui_ix::reply_component_ephemeral(ctx, interaction, fail_msg).await;
                    }
                }
            }
            return;
        }

        // Contended path (rapid repeat click while a previous PATCH is still in-flight):
        // defer immediately to avoid Discord's 3s interaction timeout, then serialize.
        if let Err(err) = interaction.defer(&ctx.http).await {
            error!("[JTC] Failed deferring room toggle button: {err}");
            return;
        }

        let _guard = lock.lock().await;
        let Some(mut latest) = self.get_room(room_channel_id) else {
            return;
        };

        if is_lock_action {
            latest.is_locked = match custom_id {
                "jtc:lock" => true,
                "jtc:unlock" => false,
                _ => !latest.is_locked,
            };
        } else {
            latest.is_hidden = match custom_id {
                "jtc:hide" => true,
                "jtc:show" => false,
                _ => !latest.is_hidden,
            };
        }

        match self
            .apply_room_visibility_and_lock(
                ctx,
                guild_id,
                room_channel_id,
                latest.is_locked,
                latest.is_hidden,
                latest.owner_id,
            )
            .await
        {
            Ok(new_overwrites) => {
                latest.cached_overwrites = new_overwrites;
                self.rooms.insert(room_channel_id, latest.clone());
                self.persist_room(room_channel_id, &latest);

                let (_, embed) = self.build_panel_embed_with_profile(
                    ctx,
                    guild_id,
                    gs,
                    &latest,
                    &owner_name,
                    owner_avatar.as_deref(),
                );
                let components = Self::build_panel_components(gs, &latest);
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
            Err(err) => {
                error!("[JTC] Failed updating room state for {room_channel_id}: {err:#}");
                let _ = interaction
                    .create_followup(
                        &ctx.http,
                        CreateInteractionResponseFollowup::new()
                            .content(i18n::t(lang, fail_key))
                            .ephemeral(true),
                    )
                    .await;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn send_room_member_selector(
        &self,
        ctx: &Context,
        interaction: &ComponentInteraction,
        guild_id: GuildId,
        room_channel_id: ChannelId,
        exclude_owner: UserId,
        select_id: &str,
        empty_msg: &str,
        prompt_msg: &str,
        placeholder: &str,
    ) {
        let humans: Vec<UserId> = self
            .human_members_in_channel(ctx, guild_id, room_channel_id)
            .into_iter()
            .filter(|&id| id != exclude_owner)
            .take(25)
            .collect();

        if humans.is_empty() {
            ui_ix::reply_component_ephemeral(ctx, interaction, empty_msg).await;
            return;
        }

        let mut cached_options = Vec::with_capacity(humans.len());
        let mut missing_cache = false;
        for &uid in &humans {
            if let Some((name, _)) = self.resolve_user_profile_cached(ctx, guild_id, uid) {
                let label: String = name.chars().take(95).collect();
                cached_options.push(CreateSelectMenuOption::new(label, uid.get().to_string()));
            } else {
                missing_cache = true;
                break;
            }
        }

        if !missing_cache {
            let menu = CreateSelectMenu::new(
                select_id,
                CreateSelectMenuKind::String {
                    options: cached_options,
                },
            )
            .placeholder(placeholder);
            let msg = CreateInteractionResponseMessage::new()
                .content(prompt_msg)
                .components(vec![CreateActionRow::SelectMenu(menu)])
                .ephemeral(true);
            let _ = interaction
                .create_response(&ctx.http, CreateInteractionResponse::Message(msg))
                .await;
            return;
        }

        if let Err(err) = interaction.defer_ephemeral(&ctx.http).await {
            error!("[JTC] Failed deferring member selector button: {err}");
            return;
        }

        let mut tasks = JoinSet::new();
        for (idx, uid) in humans.into_iter().enumerate() {
            if let Some((name, _)) = self.resolve_user_profile_cached(ctx, guild_id, uid) {
                tasks.spawn(async move { (idx, uid, name) });
            } else {
                let http = Arc::clone(&ctx.http);
                tasks.spawn(async move {
                    let name = match guild_id.member(&http, uid).await {
                        Ok(member) => member.display_name().to_string(),
                        Err(_) => match uid.to_user(&http).await {
                            Ok(user) => user.global_name.unwrap_or(user.name),
                            Err(_) => format!("User {}", uid.get()),
                        },
                    };
                    (idx, uid, name)
                });
            }
        }

        let mut resolved = Vec::new();
        while let Some(res) = tasks.join_next().await {
            if let Ok(item) = res {
                resolved.push(item);
            }
        }
        resolved.sort_by_key(|(idx, _, _)| *idx);

        let options: Vec<CreateSelectMenuOption> = resolved
            .into_iter()
            .map(|(_, uid, name)| {
                let label: String = name.chars().take(95).collect();
                CreateSelectMenuOption::new(label, uid.get().to_string())
            })
            .collect();

        let menu = CreateSelectMenu::new(select_id, CreateSelectMenuKind::String { options })
            .placeholder(placeholder);
        let _ = interaction
            .edit_response(
                &ctx.http,
                EditInteractionResponse::new()
                    .content(prompt_msg)
                    .components(vec![CreateActionRow::SelectMenu(menu)]),
            )
            .await;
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

                let formatted = gs.format_room_name_for_rename(
                    state.trigger_channel_id,
                    trimmed,
                    state.room_number,
                );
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

                ui_ix::reply_modal_ephemeral(ctx, modal, &reply).await;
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

                let (owner_name, owner_avatar) = Self::modal_user_profile(modal);
                let lock = self.room_lock(room_channel_id);
                let (deferred, _guard) = match lock.try_lock() {
                    Ok(g) => (false, g),
                    Err(_) => {
                        if let Err(err) = modal.defer_ephemeral(&ctx.http).await {
                            error!("[JTC] Failed deferring limit modal: {err}");
                            return;
                        }
                        (true, lock.lock().await)
                    }
                };

                match room_channel_id
                    .edit(&ctx.http, EditChannel::new().user_limit(limit))
                    .await
                {
                    Ok(_) => {
                        let updated =
                            self.update_room_state(room_channel_id, |s| s.user_limit = limit);
                        let reply = if limit == 0 {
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
                        };

                        let panel_fut = async {
                            if let Some(ref st) = updated {
                                self.refresh_panel_message_with_profile(
                                    ctx,
                                    guild_id,
                                    room_channel_id,
                                    st,
                                    &owner_name,
                                    owner_avatar.as_deref(),
                                )
                                .await;
                            }
                        };
                        let reply_fut = async {
                            if deferred {
                                let _ = modal
                                    .edit_response(
                                        &ctx.http,
                                        EditInteractionResponse::new().content(&reply),
                                    )
                                    .await;
                            } else {
                                ui_ix::reply_modal_ephemeral(ctx, modal, &reply).await;
                            }
                        };
                        tokio::join!(panel_fut, reply_fut);
                    }
                    Err(err) => {
                        warn!("[JTC] Failed setting user limit for {room_channel_id}: {err}");
                        let reply = i18n::t(lang, "services.jtc.limit_update_failed");
                        if deferred {
                            let _ = modal
                                .edit_response(
                                    &ctx.http,
                                    EditInteractionResponse::new().content(reply),
                                )
                                .await;
                        } else {
                            ui_ix::reply_modal_ephemeral(ctx, modal, reply).await;
                        }
                    }
                }
            }

            _ => {}
        }
    }
}
