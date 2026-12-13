use serde::{Deserialize, Serialize};

use super::Language;
use crate::i18n;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MessageTemplate {
    pub content: String,
    pub title: String,
    pub description: String,
    pub color_hex: String,
    pub image_url: Option<String>,
    pub button_label: Option<String>,
}

impl Default for MessageTemplate {
    fn default() -> Self {
        Self {
            content: String::new(),
            title: String::new(),
            description: String::new(),
            color_hex: "#3B82F6".to_string(),
            image_url: None,
            button_label: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GuildTemplates {
    pub welcome: MessageTemplate,
    pub welcome_dm: MessageTemplate,
    pub farewell: MessageTemplate,
    pub boost: MessageTemplate,
    /// Kept serialized under `"verify"` for seamless SQLite JSON backward compatibility.
    pub verify: MessageTemplate,
    pub jtc_panel: MessageTemplate,
}

impl Default for GuildTemplates {
    fn default() -> Self {
        Self::default_for(Language::En)
    }
}

impl GuildTemplates {
    pub fn default_for(lang: Language) -> Self {
        Self {
            welcome: Self::default_welcome(lang),
            welcome_dm: Self::default_welcome_dm(lang),
            farewell: Self::default_farewell(lang),
            boost: Self::default_boost(lang),
            verify: Self::default_roles_panel(lang),
            jtc_panel: Self::default_jtc_panel(lang),
        }
    }

    pub fn default_welcome(lang: Language) -> MessageTemplate {
        MessageTemplate {
            content: "{user}".to_string(),
            title: i18n::t(lang, "templates.welcome.title").to_string(),
            description: i18n::t(lang, "templates.welcome.description").to_string(),
            color_hex: "#10B981".to_string(),
            image_url: None,
            button_label: Some(i18n::t(lang, "templates.welcome.button").to_string()),
        }
    }

    pub fn default_welcome_dm(lang: Language) -> MessageTemplate {
        MessageTemplate {
            content: String::new(),
            title: i18n::t(lang, "templates.welcome_dm.title").to_string(),
            description: i18n::t(lang, "templates.welcome_dm.description").to_string(),
            color_hex: "#3B82F6".to_string(),
            image_url: None,
            button_label: Some(i18n::t(lang, "templates.welcome_dm.button").to_string()),
        }
    }

    pub fn default_farewell(lang: Language) -> MessageTemplate {
        MessageTemplate {
            content: String::new(),
            title: i18n::t(lang, "templates.farewell.title").to_string(),
            description: i18n::t(lang, "templates.farewell.description").to_string(),
            color_hex: "#EF4444".to_string(),
            image_url: None,
            button_label: None,
        }
    }

    pub fn default_boost(lang: Language) -> MessageTemplate {
        MessageTemplate {
            content: "{user}".to_string(),
            title: i18n::t(lang, "templates.boost.title").to_string(),
            description: i18n::t(lang, "templates.boost.description").to_string(),
            color_hex: "#F47FFF".to_string(),
            image_url: None,
            button_label: None,
        }
    }

    pub fn default_roles_panel(lang: Language) -> MessageTemplate {
        MessageTemplate {
            content: String::new(),
            title: i18n::t(lang, "templates.roles.title").to_string(),
            description: i18n::t(lang, "templates.roles.description").to_string(),
            color_hex: "#22C55E".to_string(),
            image_url: None,
            button_label: Some(i18n::t(lang, "templates.roles.button").to_string()),
        }
    }

    pub fn default_jtc_panel(lang: Language) -> MessageTemplate {
        MessageTemplate {
            content: String::new(),
            title: i18n::t(lang, "templates.jtc.title").to_string(),
            description: i18n::t(lang, "templates.jtc.description").to_string(),
            color_hex: "#3B82F6".to_string(),
            image_url: None,
            button_label: None,
        }
    }

    pub fn get(&self, kind: &str) -> Option<&MessageTemplate> {
        match kind {
            "welcome" => Some(&self.welcome),
            "welcome_dm" => Some(&self.welcome_dm),
            "farewell" => Some(&self.farewell),
            "boost" => Some(&self.boost),
            "roles" | "verify" => Some(&self.verify),
            "jtc" => Some(&self.jtc_panel),
            _ => None,
        }
    }

    pub fn get_mut(&mut self, kind: &str) -> Option<&mut MessageTemplate> {
        match kind {
            "welcome" => Some(&mut self.welcome),
            "welcome_dm" => Some(&mut self.welcome_dm),
            "farewell" => Some(&mut self.farewell),
            "boost" => Some(&mut self.boost),
            "roles" | "verify" => Some(&mut self.verify),
            "jtc" => Some(&mut self.jtc_panel),
            _ => None,
        }
    }

    pub fn reset(&mut self, kind: &str, lang: Language) -> bool {
        match kind {
            "welcome" => self.welcome = Self::default_welcome(lang),
            "welcome_dm" => self.welcome_dm = Self::default_welcome_dm(lang),
            "farewell" => self.farewell = Self::default_farewell(lang),
            "boost" => self.boost = Self::default_boost(lang),
            "roles" | "verify" => self.verify = Self::default_roles_panel(lang),
            "jtc" => self.jtc_panel = Self::default_jtc_panel(lang),
            "all" => *self = Self::default_for(lang),
            _ => return false,
        }
        true
    }

    /// Updates templates when switching server language.
    /// When `force_all` is false, only templates still matching the previous language default
    /// are switched, preserving custom edits made by server admins.
    pub fn switch_language(&mut self, from: Language, to: Language, force_all: bool) {
        if force_all {
            *self = Self::default_for(to);
            return;
        }
        if self.welcome == Self::default_welcome(from) {
            self.welcome = Self::default_welcome(to);
        }
        if self.welcome_dm == Self::default_welcome_dm(from) {
            self.welcome_dm = Self::default_welcome_dm(to);
        }
        if self.farewell == Self::default_farewell(from) {
            self.farewell = Self::default_farewell(to);
        }
        if self.boost == Self::default_boost(from) {
            self.boost = Self::default_boost(to);
        }
        if self.verify == Self::default_roles_panel(from) {
            self.verify = Self::default_roles_panel(to);
        }
        if self.jtc_panel == Self::default_jtc_panel(from) {
            self.jtc_panel = Self::default_jtc_panel(to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_unmodified_defaults_and_preserves_custom_templates() {
        let mut templates = GuildTemplates::default_for(Language::En);
        templates.welcome.title = "Custom Welcome".to_string();

        templates.switch_language(Language::En, Language::Vi, false);

        assert_eq!(templates.welcome.title, "Custom Welcome");
        assert_eq!(
            templates.farewell,
            GuildTemplates::default_farewell(Language::Vi)
        );
        assert_eq!(
            templates.jtc_panel,
            GuildTemplates::default_jtc_panel(Language::Vi)
        );
    }
}
