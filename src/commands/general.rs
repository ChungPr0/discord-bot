use std::time::Instant;

use serenity::all::{
    ChannelType, CommandInteraction, CommandOptionType, Context, CreateActionRow, CreateButton,
    CreateCommand, CreateCommandOption, CreateEmbed, CreateEmbedAuthor, CreateInteractionResponse,
    CreateInteractionResponseMessage, EditInteractionResponse, PremiumTier,
};
use tracing::error;

use crate::i18n;
use crate::infra::telemetry;
use crate::state::AppState;
use crate::ui::{COLOR_PRIMARY, interaction as ui_ix, render};

pub fn definitions() -> Vec<CreateCommand> {
    let help = CreateCommand::new("help")
        .description(i18n::en("cmd.help.desc"))
        .description_localized("vi", i18n::vi("cmd.help.desc"));

    let ping = CreateCommand::new("ping")
        .description(i18n::en("cmd.ping.desc"))
        .description_localized("vi", i18n::vi("cmd.ping.desc"));

    let server = CreateCommand::new("server")
        .description(i18n::en("cmd.server.desc"))
        .description_localized("vi", i18n::vi("cmd.server.desc"));

    let userinfo = CreateCommand::new("userinfo")
        .description(i18n::en("cmd.userinfo.desc"))
        .description_localized("vi", i18n::vi("cmd.userinfo.desc"))
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::User,
                "member",
                i18n::en("cmd.userinfo.opt_member"),
            )
            .description_localized("vi", i18n::vi("cmd.userinfo.opt_member"))
            .required(false),
        );

    vec![help, ping, server, userinfo]
}

pub async fn cmd_help(ctx: &Context, command: &CommandInteraction, state: &AppState) {
    let lang = ui_ix::resolve_command_lang(state, command);
    let server_name = ui_ix::guild_name_from_cache(ctx, command.guild_id);

    let embed = CreateEmbed::new()
        .title(i18n::t(lang, "cmd.help.title"))
        .color(COLOR_PRIMARY)
        .field(
            i18n::t(lang, "cmd.help.member_field"),
            i18n::t(lang, "cmd.help.member_body"),
            false,
        )
        .field(
            i18n::t(lang, "cmd.help.admin_field"),
            i18n::t(lang, "cmd.help.admin_body"),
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

pub async fn cmd_ping(ctx: &Context, command: &CommandInteraction, state: &AppState) {
    let lang = ui_ix::resolve_command_lang(state, command);
    let t0 = Instant::now();
    if let Err(err) = command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Defer(
                CreateInteractionResponseMessage::new().ephemeral(true),
            ),
        )
        .await
    {
        error!("[/ping] Defer failed: {err}");
        return;
    }
    let rest_ms = t0.elapsed().as_millis();

    let ram_str = match telemetry::process_memory_mb() {
        Some(mb) => format!("`{mb:.2} MB`"),
        None => "`N/A`".to_string(),
    };
    let uptime_str = telemetry::format_uptime(state.started_at.elapsed().as_secs());
    let active_rooms = state.jtc.active_room_count();
    let server_name = ui_ix::guild_name_from_cache(ctx, command.guild_id);

    let embed = CreateEmbed::new()
        .title(i18n::t(lang, "cmd.ping.title"))
        .color(COLOR_PRIMARY)
        .field(
            i18n::t(lang, "cmd.ping.latency"),
            format!("`{rest_ms} ms`"),
            true,
        )
        .field(i18n::t(lang, "cmd.ping.memory"), ram_str, true)
        .field(
            i18n::t(lang, "cmd.ping.uptime"),
            format!("`{uptime_str}`"),
            true,
        )
        .field(
            i18n::t(lang, "cmd.ping.active_rooms"),
            format!("`{active_rooms}`"),
            true,
        )
        .field(
            i18n::t(lang, "cmd.ping.engine"),
            format!("`Rust v{}`", env!("CARGO_PKG_VERSION")),
            true,
        )
        .footer(render::footer(&server_name));

    if let Err(err) = command
        .edit_response(&ctx.http, EditInteractionResponse::new().embed(embed))
        .await
    {
        error!("[/ping] Edit response failed: {err}");
    }
}

pub async fn cmd_server(ctx: &Context, command: &CommandInteraction, state: &AppState) {
    let lang = ui_ix::resolve_command_lang(state, command);
    let Some(guild_id) = command.guild_id else {
        ui_ix::reply_cmd_ephemeral(ctx, command, i18n::t(lang, "common.guild_only")).await;
        return;
    };

    let snapshot = ctx.cache.guild(guild_id).map(|g| {
        let tier = match g.premium_tier {
            PremiumTier::Tier1 => 1,
            PremiumTier::Tier2 => 2,
            PremiumTier::Tier3 => 3,
            _ => 0,
        };
        let text_channels = g
            .channels
            .values()
            .filter(|c| c.kind == ChannelType::Text)
            .count();
        let voice_channels = g
            .channels
            .values()
            .filter(|c| c.kind == ChannelType::Voice)
            .count();
        let in_voice_count = g
            .voice_states
            .values()
            .filter(|vs| vs.channel_id.is_some())
            .count();

        (
            g.name.clone(),
            g.icon_url(),
            g.owner_id,
            g.member_count,
            g.premium_subscription_count.unwrap_or(0) as usize,
            tier,
            text_channels,
            voice_channels,
            g.roles.len(),
            in_voice_count,
        )
    });

    let Some((
        name,
        icon,
        owner_id,
        member_count,
        boost_count,
        tier,
        text_channels,
        voice_channels,
        role_count,
        in_voice_count,
    )) = snapshot
    else {
        ui_ix::reply_cmd_ephemeral(ctx, command, i18n::t(lang, "cmd.server.syncing")).await;
        return;
    };

    let created_unix = guild_id.created_at().unix_timestamp();
    let next_target = if boost_count < 2 {
        2
    } else if boost_count < 7 {
        7
    } else {
        14
    };
    let boost_bar = render::progress_bar(boost_count, next_target, 10);

    let total_s = member_count.to_string();
    let in_voice_s = in_voice_count.to_string();
    let tier_s = tier.to_string();
    let boost_s = boost_count.to_string();
    let target_s = next_target.to_string();
    let text_s = text_channels.to_string();
    let voice_s = voice_channels.to_string();
    let roles_s = role_count.to_string();

    let mut embed = CreateEmbed::new()
        .title(i18n::tf(lang, "cmd.server.title", &[("name", &name)]))
        .color(COLOR_PRIMARY)
        .field(
            i18n::t(lang, "cmd.server.owner"),
            format!("<@{}>", owner_id.get()),
            true,
        )
        .field(
            i18n::t(lang, "cmd.server.created"),
            format!("<t:{created_unix}:D>"),
            true,
        )
        .field(
            i18n::t(lang, "cmd.server.members"),
            i18n::tf(
                lang,
                "cmd.server.members_value",
                &[("total", &total_s), ("in_voice", &in_voice_s)],
            ),
            true,
        )
        .field(
            i18n::t(lang, "cmd.server.boosts"),
            i18n::tf(
                lang,
                "cmd.server.boosts_value",
                &[
                    ("tier", &tier_s),
                    ("count", &boost_s),
                    ("target", &target_s),
                    ("bar", &boost_bar),
                ],
            ),
            true,
        )
        .field(
            i18n::t(lang, "cmd.server.structure"),
            i18n::tf(
                lang,
                "cmd.server.structure_value",
                &[("text", &text_s), ("voice", &voice_s), ("roles", &roles_s)],
            ),
            true,
        )
        .field(
            i18n::t(lang, "cmd.server.temp_rooms"),
            format!("**{}**", state.jtc.active_room_count_for_guild(guild_id)),
            true,
        )
        .footer(render::footer(&name));

    if let Some(url) = icon {
        embed = embed.thumbnail(url);
    }

    ui_ix::send_cmd_response(
        ctx,
        command,
        CreateInteractionResponseMessage::new().embed(embed),
    )
    .await;
}

pub async fn cmd_userinfo(ctx: &Context, command: &CommandInteraction, state: &AppState) {
    let lang = ui_ix::resolve_command_lang(state, command);
    let options = command.data.options();
    let target_user = ui_ix::extract_user_opt(&options, "member").unwrap_or(&command.user);

    let guild_id = command.guild_id;
    let server_name = ui_ix::guild_name_from_cache(ctx, guild_id);

    // Resolve member profile from interaction payload or Serenity cache first
    // (0 extra REST calls); only fall back to HTTP if all local sources miss.
    let mut member_opt = if target_user.id == command.user.id {
        command.member.as_deref().cloned()
    } else {
        None
    };
    if member_opt.is_none()
        && let Some(gid) = guild_id
    {
        member_opt = ctx
            .cache
            .guild(gid)
            .and_then(|g| g.members.get(&target_user.id).cloned());
    }
    let resolved_partial = if member_opt.is_none() {
        command.data.resolved.members.get(&target_user.id)
    } else {
        None
    };
    if member_opt.is_none()
        && resolved_partial.is_none()
        && let Some(gid) = guild_id
    {
        member_opt = gid.member(&ctx.http, target_user.id).await.ok();
    }

    let display_name = member_opt
        .as_ref()
        .map(|m| m.display_name().to_string())
        .or_else(|| resolved_partial.and_then(|pm| pm.nick.clone()))
        .or_else(|| target_user.global_name.clone())
        .unwrap_or_else(|| target_user.name.clone());

    let avatar_url = member_opt
        .as_ref()
        .map(|m| m.face())
        .unwrap_or_else(|| target_user.face());

    let created_unix = target_user.created_at().unix_timestamp();

    let joined_at = member_opt
        .as_ref()
        .and_then(|m| m.joined_at)
        .or_else(|| resolved_partial.and_then(|pm| pm.joined_at));
    let joined_text = joined_at
        .map(|ts| format!("<t:{}:D>", ts.unix_timestamp()))
        .unwrap_or_else(|| i18n::t(lang, "common.unknown").to_string());

    let premium_since = member_opt
        .as_ref()
        .and_then(|m| m.premium_since)
        .or_else(|| resolved_partial.and_then(|pm| pm.premium_since));
    let boost_text = premium_since
        .map(|ts| {
            let ts_s = ts.unix_timestamp().to_string();
            i18n::tf(lang, "cmd.userinfo.boosting_since", &[("ts", &ts_s)])
        })
        .unwrap_or_else(|| i18n::t(lang, "cmd.userinfo.not_boosting").to_string());

    let voice_text = guild_id
        .and_then(|gid| {
            ctx.cache.guild(gid).and_then(|g| {
                g.voice_states
                    .get(&target_user.id)
                    .and_then(|vs| vs.channel_id)
                    .map(|cid| {
                        let cid_s = cid.get().to_string();
                        i18n::tf(lang, "cmd.userinfo.in_voice", &[("channel_id", &cid_s)])
                    })
            })
        })
        .unwrap_or_else(|| i18n::t(lang, "cmd.userinfo.not_in_voice").to_string());

    let roles_slice = member_opt
        .as_ref()
        .map(|m| m.roles.as_slice())
        .or_else(|| resolved_partial.map(|pm| pm.roles.as_slice()));
    let roles_text = roles_slice
        .map(|roles| {
            if roles.is_empty() {
                i18n::t(lang, "common.none").to_string()
            } else {
                roles
                    .iter()
                    .take(15)
                    .map(|rid| format!("<@&{}>", rid.get()))
                    .collect::<Vec<_>>()
                    .join(" ")
            }
        })
        .unwrap_or_else(|| i18n::t(lang, "common.unavailable").to_string());

    let embed = CreateEmbed::new()
        .author(CreateEmbedAuthor::new(&display_name).icon_url(&avatar_url))
        .title(i18n::tf(
            lang,
            "cmd.userinfo.title",
            &[("name", &display_name)],
        ))
        .color(COLOR_PRIMARY)
        .thumbnail(&avatar_url)
        .field(
            i18n::t(lang, "cmd.userinfo.account"),
            format!("`@{}` • <@{}>", target_user.name, target_user.id.get()),
            true,
        )
        .field(i18n::t(lang, "cmd.userinfo.boost"), boost_text, true)
        .field(i18n::t(lang, "cmd.userinfo.voice"), voice_text, false)
        .field(
            i18n::t(lang, "cmd.userinfo.created"),
            format!("<t:{created_unix}:D>"),
            true,
        )
        .field(i18n::t(lang, "cmd.userinfo.joined"), joined_text, true)
        .field(i18n::t(lang, "cmd.userinfo.roles"), roles_text, false)
        .footer(render::footer(&server_name));

    let btn = CreateButton::new_link(&avatar_url).label(i18n::t(lang, "cmd.userinfo.open_avatar"));

    ui_ix::send_cmd_response(
        ctx,
        command,
        CreateInteractionResponseMessage::new()
            .embed(embed)
            .components(vec![CreateActionRow::Buttons(vec![btn])]),
    )
    .await;
}
