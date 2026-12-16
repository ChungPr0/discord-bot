pub mod config;
pub mod emoji;
pub mod general;
pub mod jtc;
pub mod roles;
pub mod template;
pub mod voice;

use serenity::all::{CommandInteraction, Context, CreateCommand};
use tracing::info;

use crate::i18n;
use crate::state::AppState;
use crate::ui::interaction as ui_ix;

pub fn register_all() -> Vec<CreateCommand> {
    let mut cmds = general::definitions();
    cmds.push(voice::definition());
    cmds.push(config::definition());
    cmds.push(jtc::definition());
    cmds.push(roles::definition());
    cmds.push(emoji::definition());
    cmds.push(template::definition());
    cmds
}

pub async fn dispatch(ctx: &Context, command: &CommandInteraction, state: &AppState) {
    info!(
        "[Command] /{} by {} id={}",
        command.data.name, command.user.name, command.user.id
    );

    match command.data.name.as_str() {
        "help" => general::cmd_help(ctx, command, state).await,
        "ping" => general::cmd_ping(ctx, command, state).await,
        "server" => general::cmd_server(ctx, command, state).await,
        "userinfo" => general::cmd_userinfo(ctx, command, state).await,
        "voice" => voice::execute(ctx, command, state).await,
        "config" => config::execute(ctx, command, state).await,
        "jtc" => jtc::execute(ctx, command, state).await,
        "roles" => roles::execute(ctx, command, state).await,
        "emoji" => emoji::execute(ctx, command, state).await,
        "template" => template::execute(ctx, command, state).await,
        _ => {
            let lang = ui_ix::resolve_command_lang(state, command);
            ui_ix::reply_cmd_ephemeral(ctx, command, i18n::t(lang, "common.unknown_command")).await;
        }
    }
}
