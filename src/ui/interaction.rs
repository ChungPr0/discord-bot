use serenity::all::{
    ActionRowComponent, ChannelId, CommandInteraction, ComponentInteraction, Context,
    CreateInteractionResponse, CreateInteractionResponseMessage, GuildId, ModalInteraction,
    ResolvedOption, ResolvedValue, RoleId, User,
};
use tracing::error;

use crate::domain::Language;
use crate::i18n;
use crate::state::AppState;

pub async fn reply_cmd_ephemeral(ctx: &Context, command: &CommandInteraction, content: &str) {
    if let Err(err) = command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(content)
                    .ephemeral(true),
            ),
        )
        .await
    {
        error!(
            "[Interaction] Ephemeral command reply failed for /{}: {err}",
            command.data.name
        );
    }
}

pub async fn send_cmd_response(
    ctx: &Context,
    command: &CommandInteraction,
    msg: CreateInteractionResponseMessage,
) {
    if let Err(err) = command
        .create_response(&ctx.http, CreateInteractionResponse::Message(msg))
        .await
    {
        error!(
            "[Interaction] Command response failed for /{}: {err}",
            command.data.name
        );
        let _ = command
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content(format!("Failed rendering response: {err}"))
                        .ephemeral(true),
                ),
            )
            .await;
    }
}

pub async fn reply_component_ephemeral(
    ctx: &Context,
    interaction: &ComponentInteraction,
    content: &str,
) {
    if let Err(err) = interaction
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(content)
                    .ephemeral(true),
            ),
        )
        .await
    {
        error!(
            "[Interaction] Component reply failed for {}: {err}",
            interaction.data.custom_id
        );
    }
}

pub async fn reply_modal_ephemeral(ctx: &Context, modal: &ModalInteraction, content: &str) {
    if let Err(err) = modal
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(content)
                    .ephemeral(true),
            ),
        )
        .await
    {
        error!(
            "[Interaction] Modal reply failed for {}: {err}",
            modal.data.custom_id
        );
    }
}

pub fn extract_modal_input(modal: &ModalInteraction, input_id: &str) -> Option<String> {
    for row in &modal.data.components {
        for comp in &row.components {
            if let ActionRowComponent::InputText(text) = comp
                && text.custom_id == input_id
            {
                return text.value.clone();
            }
        }
    }
    None
}

pub fn extract_int_opt(opts: &[ResolvedOption<'_>], name: &str) -> Option<i64> {
    opts.iter().find_map(|o| match (o.name, &o.value) {
        (n, ResolvedValue::Integer(val)) if n == name => Some(*val),
        _ => None,
    })
}

pub fn extract_str_opt<'a>(opts: &'a [ResolvedOption<'a>], name: &str) -> Option<&'a str> {
    opts.iter().find_map(|o| match (o.name, &o.value) {
        (n, ResolvedValue::String(val)) if n == name => Some(*val),
        _ => None,
    })
}

pub fn extract_bool_opt(opts: &[ResolvedOption<'_>], name: &str) -> Option<bool> {
    opts.iter().find_map(|o| match (o.name, &o.value) {
        (n, ResolvedValue::Boolean(val)) if n == name => Some(*val),
        _ => None,
    })
}

pub fn extract_channel_opt(opts: &[ResolvedOption<'_>], name: &str) -> Option<ChannelId> {
    opts.iter().find_map(|o| match (o.name, &o.value) {
        (n, ResolvedValue::Channel(ch)) if n == name => Some(ch.id),
        _ => None,
    })
}

pub fn extract_role_opt(opts: &[ResolvedOption<'_>], name: &str) -> Option<RoleId> {
    opts.iter().find_map(|o| match (o.name, &o.value) {
        (n, ResolvedValue::Role(role)) if n == name => Some(role.id),
        _ => None,
    })
}

pub fn extract_user_opt<'a>(opts: &'a [ResolvedOption<'a>], name: &str) -> Option<&'a User> {
    opts.iter().find_map(|o| match (o.name, &o.value) {
        (n, ResolvedValue::User(u, _)) if n == name => Some(*u),
        _ => None,
    })
}

pub fn resolve_command_lang(app: &AppState, command: &CommandInteraction) -> Language {
    match command.guild_id {
        Some(gid) => app.settings.get(gid).language,
        None => Language::from_discord_locale(&command.locale),
    }
}

pub async fn require_manage_guild(
    ctx: &Context,
    command: &CommandInteraction,
    lang: Language,
) -> bool {
    let ok = command
        .member
        .as_ref()
        .and_then(|m| m.permissions)
        .is_some_and(|p| p.manage_guild() || p.administrator());
    if !ok {
        reply_cmd_ephemeral(ctx, command, i18n::t(lang, "common.need_manage_guild")).await;
    }
    ok
}

pub async fn require_manage_roles(
    ctx: &Context,
    command: &CommandInteraction,
    lang: Language,
) -> bool {
    let ok = command
        .member
        .as_ref()
        .and_then(|m| m.permissions)
        .is_some_and(|p| p.manage_roles() || p.manage_guild() || p.administrator());
    if !ok {
        reply_cmd_ephemeral(ctx, command, i18n::t(lang, "common.need_manage_roles")).await;
    }
    ok
}

pub fn guild_name_from_cache(ctx: &Context, guild_id: Option<GuildId>) -> String {
    guild_id
        .and_then(|gid| ctx.cache.guild(gid).map(|g| g.name.clone()))
        .unwrap_or_default()
}
