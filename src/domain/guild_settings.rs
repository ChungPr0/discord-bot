use serde::{Deserialize, Serialize};
use serenity::all::{ChannelId, GuildId};

use super::{EmojiRegistry, GuildTemplates, Language, RoleBinding, RolePanelInfo};

pub const MAX_JTC_HUBS: usize = 25;
pub const DEFAULT_JTC_NAME_TEMPLATE: &str = "┗ {name}";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct JtcHub {
    pub trigger_channel_id: u64,
    pub category_id: Option<u64>,
    pub name_template: Option<String>,
    pub default_user_limit: u32,
    pub default_locked: bool,
    pub default_hidden: bool,
}

impl JtcHub {
    pub fn new(trigger_channel_id: u64) -> Self {
        Self {
            trigger_channel_id,
            ..Self::default()
        }
    }

    pub fn trigger_channel(&self) -> ChannelId {
        ChannelId::new(self.trigger_channel_id)
    }

    pub fn category(&self) -> Option<ChannelId> {
        self.category_id.map(ChannelId::new)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GuildSettings {
    pub guild_id: u64,
    pub language: Language,
    pub welcome_channel_id: Option<u64>,
    pub farewell_channel_id: Option<u64>,
    pub boost_channel_id: Option<u64>,
    pub roles_channel_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jtc_trigger_channel_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jtc_category_id: Option<u64>,
    pub jtc_name_template: String,
    pub jtc_hubs: Vec<JtcHub>,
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
            jtc_name_template: DEFAULT_JTC_NAME_TEMPLATE.to_string(),
            jtc_hubs: Vec::new(),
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

    /// Migrates legacy single-JTC fields (`jtc_trigger_channel_id`, `jtc_category_id`)
    /// into `jtc_hubs`. Returns `true` if any field was modified.
    pub fn migrate_legacy_jtc(&mut self) -> bool {
        let legacy_trigger = self.jtc_trigger_channel_id.take();
        let legacy_category = self.jtc_category_id.take();

        if let Some(trigger_id) = legacy_trigger {
            if !self
                .jtc_hubs
                .iter()
                .any(|h| h.trigger_channel_id == trigger_id)
            {
                self.jtc_hubs.push(JtcHub {
                    trigger_channel_id: trigger_id,
                    category_id: legacy_category,
                    name_template: None,
                    default_user_limit: 0,
                    default_locked: false,
                    default_hidden: false,
                });
            }
            return true;
        }

        legacy_category.is_some()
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

    pub fn find_jtc_hub(&self, trigger_channel_id: ChannelId) -> Option<&JtcHub> {
        self.jtc_hubs
            .iter()
            .find(|h| h.trigger_channel_id == trigger_channel_id.get())
    }

    pub fn find_jtc_hub_mut(&mut self, trigger_channel_id: ChannelId) -> Option<&mut JtcHub> {
        self.jtc_hubs
            .iter_mut()
            .find(|h| h.trigger_channel_id == trigger_channel_id.get())
    }

    pub fn is_jtc_trigger(&self, channel_id: ChannelId) -> bool {
        self.find_jtc_hub(channel_id).is_some()
    }

    pub fn remove_jtc_hub(&mut self, trigger_channel_id: ChannelId) -> Option<JtcHub> {
        let pos = self
            .jtc_hubs
            .iter()
            .position(|h| h.trigger_channel_id == trigger_channel_id.get())?;
        Some(self.jtc_hubs.remove(pos))
    }

    pub fn effective_jtc_template(&self, trigger_channel_id: Option<ChannelId>) -> &str {
        if let Some(tid) = trigger_channel_id
            && let Some(hub) = self.find_jtc_hub(tid)
            && let Some(ref tpl) = hub.name_template
            && !tpl.trim().is_empty()
        {
            return tpl.as_str();
        }
        if self.jtc_name_template.trim().is_empty() {
            DEFAULT_JTC_NAME_TEMPLATE
        } else {
            self.jtc_name_template.as_str()
        }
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

    fn format_with_template(
        tpl: &str,
        raw_name: &str,
        room_number: u32,
        is_rename: bool,
    ) -> String {
        let num_str = room_number.max(1).to_string();
        let trimmed_tpl = tpl.trim();
        let has_name = trimmed_tpl.contains("{name}");
        let has_number = trimmed_tpl.contains("{number}");

        let formatted = if has_name {
            let tpl_with_num = trimmed_tpl.replace("{number}", &num_str);
            let mut cleaned_name = raw_name.trim();
            if let Some(prefix_end) = tpl_with_num.find("{name}") {
                let prefix = tpl_with_num[..prefix_end].trim();
                if !prefix.is_empty()
                    && let Some(stripped) = cleaned_name.strip_prefix(prefix)
                {
                    let trimmed_after = stripped.trim();
                    if !trimmed_after.is_empty() {
                        cleaned_name = trimmed_after;
                    }
                }
            }
            tpl_with_num.replace("{name}", cleaned_name)
        } else if has_number {
            if is_rename {
                raw_name.trim().to_string()
            } else {
                trimmed_tpl.replace("{number}", &num_str)
            }
        } else {
            let mut cleaned_name = raw_name.trim();
            if !trimmed_tpl.is_empty()
                && let Some(stripped) = cleaned_name.strip_prefix(trimmed_tpl)
            {
                let trimmed_after = stripped.trim();
                if !trimmed_after.is_empty() {
                    cleaned_name = trimmed_after;
                }
            }
            format!("{trimmed_tpl} {cleaned_name}")
        };

        formatted.chars().take(95).collect()
    }

    /// Formats the initial room name when a member joins a JTC trigger channel.
    pub fn format_room_name_for_create(
        &self,
        trigger_channel_id: Option<ChannelId>,
        owner_name: &str,
        room_number: u32,
    ) -> String {
        let tpl = self.effective_jtc_template(trigger_channel_id);
        Self::format_with_template(tpl, owner_name, room_number, false)
    }

    /// Formats a room name when the room owner renames it.
    /// Templates using only `{number}` without `{name}` preserve the owner's raw input.
    pub fn format_room_name_for_rename(
        &self,
        trigger_channel_id: Option<ChannelId>,
        raw_name: &str,
        room_number: u32,
    ) -> String {
        let tpl = self.effective_jtc_template(trigger_channel_id);
        Self::format_with_template(tpl, raw_name, room_number, true)
    }

    /// Formats a room name using the server default template, preventing duplicate prefixing.
    pub fn format_room_name(&self, raw_name: &str) -> String {
        self.format_room_name_for_rename(None, raw_name, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_room_name_without_duplicate_prefix() {
        let gs = GuildSettings {
            jtc_name_template: DEFAULT_JTC_NAME_TEMPLATE.to_string(),
            ..Default::default()
        };
        assert_eq!(gs.format_room_name("Chill"), "┗ Chill");
        assert_eq!(gs.format_room_name("┗ Chill"), "┗ Chill");
        assert_eq!(gs.format_room_name("┗   Gaming"), "┗ Gaming");
    }

    #[test]
    fn formats_per_hub_templates_with_number_and_name() {
        let tid_duo = ChannelId::new(100);
        let tid_both = ChannelId::new(200);
        let tid_default = ChannelId::new(300);

        let gs = GuildSettings {
            jtc_name_template: DEFAULT_JTC_NAME_TEMPLATE.to_string(),
            jtc_hubs: vec![
                JtcHub {
                    trigger_channel_id: tid_duo.get(),
                    name_template: Some("🎮 Duo #{number}".to_string()),
                    default_user_limit: 2,
                    ..Default::default()
                },
                JtcHub {
                    trigger_channel_id: tid_both.get(),
                    name_template: Some("🔊 #{number} • {name}".to_string()),
                    ..Default::default()
                },
                JtcHub::new(tid_default.get()),
            ],
            ..Default::default()
        };

        // {number}-only hub: numbered on create, raw name preserved on rename
        assert_eq!(
            gs.format_room_name_for_create(Some(tid_duo), "Alice", 2),
            "🎮 Duo #2"
        );
        assert_eq!(
            gs.format_room_name_for_rename(Some(tid_duo), "Leo Rank", 2),
            "Leo Rank"
        );

        // Both {number} and {name}: keeps template and avoids duplicate prefix on rename
        assert_eq!(
            gs.format_room_name_for_create(Some(tid_both), "Bob", 3),
            "🔊 #3 • Bob"
        );
        assert_eq!(
            gs.format_room_name_for_rename(Some(tid_both), "Chill", 3),
            "🔊 #3 • Chill"
        );
        assert_eq!(
            gs.format_room_name_for_rename(Some(tid_both), "🔊 #3 • Chill", 3),
            "🔊 #3 • Chill"
        );

        // Hub without custom template falls back to server default
        assert_eq!(
            gs.format_room_name_for_create(Some(tid_default), "Carol", 1),
            "┗ Carol"
        );
        assert_eq!(
            gs.format_room_name_for_rename(Some(tid_default), "Music", 1),
            "┗ Music"
        );
    }

    #[test]
    fn migrates_legacy_jtc_fields_into_hubs() {
        let mut gs = GuildSettings {
            jtc_trigger_channel_id: Some(111),
            jtc_category_id: Some(222),
            ..Default::default()
        };
        assert!(gs.migrate_legacy_jtc());
        assert!(gs.jtc_trigger_channel_id.is_none());
        assert!(gs.jtc_category_id.is_none());
        assert_eq!(gs.jtc_hubs.len(), 1);
        assert_eq!(gs.jtc_hubs[0].trigger_channel_id, 111);
        assert_eq!(gs.jtc_hubs[0].category_id, Some(222));
        assert!(!gs.migrate_legacy_jtc());
    }
}
