use serde::{Deserialize, Serialize};
use serenity::all::{ChannelId, GuildId};

use super::{EmojiRegistry, GuildTemplates, Language, RoleBinding, RolePanelInfo};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GuildSettings {
    pub guild_id: u64,
    pub language: Language,
    pub welcome_channel_id: Option<u64>,
    pub farewell_channel_id: Option<u64>,
    pub boost_channel_id: Option<u64>,
    pub roles_channel_id: Option<u64>,
    pub jtc_trigger_channel_id: Option<u64>,
    pub jtc_category_id: Option<u64>,
    pub jtc_name_template: String,
    pub welcome_enabled: bool,
    pub welcome_dm_enabled: bool,
    pub farewell_enabled: bool,
    pub boost_enabled: bool,
    pub emojis: EmojiRegistry,
    pub templates: GuildTemplates,
    pub role_bindings: Vec<RoleBinding>,
    pub role_panels: Vec<RolePanelInfo>,
    pub active_panel_message_id: Option<u64>,
}

impl Default for GuildSettings {
    fn default() -> Self {
        Self {
            guild_id: 0,
            language: Language::En,
            welcome_channel_id: None,
            farewell_channel_id: None,
            boost_channel_id: None,
            roles_channel_id: None,
            jtc_trigger_channel_id: None,
            jtc_category_id: None,
            jtc_name_template: "┗ {name}".to_string(),
            welcome_enabled: true,
            welcome_dm_enabled: false,
            farewell_enabled: true,
            boost_enabled: true,
            emojis: EmojiRegistry::default(),
            templates: GuildTemplates::default(),
            role_bindings: Vec::new(),
            role_panels: Vec::new(),
            active_panel_message_id: None,
        }
    }
}

impl GuildSettings {
    pub fn new(guild_id: GuildId) -> Self {
        Self {
            guild_id: guild_id.get(),
            ..Self::default()
        }
    }

    pub fn welcome_channel(&self) -> Option<ChannelId> {
        self.welcome_channel_id.map(ChannelId::new)
    }

    pub fn effective_farewell_channel(&self) -> Option<ChannelId> {
        self.farewell_channel_id
            .or(self.welcome_channel_id)
            .map(ChannelId::new)
    }

    pub fn effective_boost_channel(&self) -> Option<ChannelId> {
        self.boost_channel_id
            .or(self.welcome_channel_id)
            .map(ChannelId::new)
    }

    pub fn roles_channel(&self) -> Option<ChannelId> {
        self.roles_channel_id.map(ChannelId::new)
    }

    pub fn jtc_trigger_channel(&self) -> Option<ChannelId> {
        self.jtc_trigger_channel_id.map(ChannelId::new)
    }

    pub fn jtc_category(&self) -> Option<ChannelId> {
        self.jtc_category_id.map(ChannelId::new)
    }

    pub fn bindings_for_message(&self, message_id: u64) -> Vec<&RoleBinding> {
        self.role_bindings
            .iter()
            .filter(|b| b.message_id == message_id)
            .collect()
    }

    pub fn find_panel(&self, message_id: u64) -> Option<&RolePanelInfo> {
        self.role_panels.iter().find(|p| p.message_id == message_id)
    }

    /// Formats a room name from `jtc_name_template`, preventing duplicate prefixing.
    pub fn format_room_name(&self, raw_name: &str) -> String {
        let tpl = if self.jtc_name_template.trim().is_empty() {
            "┗ {name}"
        } else {
            self.jtc_name_template.as_str()
        };

        let mut cleaned_name = raw_name.trim();
        if let Some(prefix_end) = tpl.find("{name}") {
            let prefix = tpl[..prefix_end].trim();
            if !prefix.is_empty()
                && let Some(stripped) = cleaned_name.strip_prefix(prefix)
            {
                let trimmed_after = stripped.trim();
                if !trimmed_after.is_empty() {
                    cleaned_name = trimmed_after;
                }
            }
        }

        let formatted = if tpl.contains("{name}") {
            tpl.replace("{name}", cleaned_name)
        } else {
            format!("{tpl} {cleaned_name}")
        };
        formatted.chars().take(95).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_room_name_without_duplicate_prefix() {
        let gs = GuildSettings {
            jtc_name_template: "┗ {name}".to_string(),
            ..Default::default()
        };
        assert_eq!(gs.format_room_name("Chill"), "┗ Chill");
        assert_eq!(gs.format_room_name("┗ Chill"), "┗ Chill");
        assert_eq!(gs.format_room_name("┗   Gaming"), "┗ Gaming");
    }
}
