use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const DEFAULT_EMOJI_ENTRIES: [(&str, &str); 14] = [
    ("verify", "✅"),
    ("welcome", "🎉"),
    ("farewell", "👋"),
    ("boost", "🚀"),
    ("lock", "🔒"),
    ("unlock", "🔓"),
    ("hide", "👁️"),
    ("show", "🌐"),
    ("rename", "✏️"),
    ("limit", "👥"),
    ("permit", "➕"),
    ("kick", "👢"),
    ("transfer", "👑"),
    ("claim", "🙋"),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EmojiRegistry {
    pub map: BTreeMap<String, String>,
}

impl Default for EmojiRegistry {
    fn default() -> Self {
        let mut map = BTreeMap::new();
        for (k, v) in DEFAULT_EMOJI_ENTRIES {
            map.insert(k.to_string(), v.to_string());
        }
        Self { map }
    }
}

impl EmojiRegistry {
    pub fn ensure_defaults(&mut self) {
        for (k, v) in DEFAULT_EMOJI_ENTRIES {
            self.map
                .entry(k.to_string())
                .or_insert_with(|| v.to_string());
        }
    }

    pub fn get<'a>(&'a self, key: &str) -> &'a str {
        if let Some(val) = self.map.get(key) {
            return val.as_str();
        }
        for (dk, dv) in DEFAULT_EMOJI_ENTRIES {
            if dk == key {
                return dv;
            }
        }
        ""
    }

    pub fn set(&mut self, key: String, emoji: String) {
        self.map.insert(key, emoji);
    }

    /// Removes a custom key (`Some(true)`), resets a built-in key (`Some(false)`), or returns `None`.
    pub fn remove_or_reset(&mut self, key: &str) -> Option<bool> {
        for (dk, dv) in DEFAULT_EMOJI_ENTRIES {
            if dk == key {
                self.map.insert(dk.to_string(), dv.to_string());
                return Some(false);
            }
        }
        self.map.remove(key).map(|_| true)
    }

    pub fn is_builtin(key: &str) -> bool {
        DEFAULT_EMOJI_ENTRIES.iter().any(|(dk, _)| *dk == key)
    }
}

/// Normalizes user input such as `welcome`, `emoji_welcome`, `{emoji_welcome}`, or `VIP_Star` -> `vip_star`.
pub fn normalize_emoji_key(raw: &str) -> Option<String> {
    let trimmed = raw
        .trim()
        .trim_start_matches('{')
        .trim_end_matches('}')
        .trim();
    let stripped = trimmed.strip_prefix("emoji_").unwrap_or(trimmed);
    let lower = stripped.trim().to_ascii_lowercase();

    if lower.is_empty() || lower.len() > 32 {
        return None;
    }
    if !lower
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return None;
    }
    if lower.starts_with('_') || lower.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(lower)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_emoji_keys_and_manages_registry() {
        assert_eq!(
            normalize_emoji_key("{emoji_Welcome}"),
            Some("welcome".to_string())
        );
        assert_eq!(
            normalize_emoji_key("emoji_vip_1"),
            Some("vip_1".to_string())
        );
        assert_eq!(normalize_emoji_key("123bad"), None);

        let mut reg = EmojiRegistry::default();
        reg.set("gamer".to_string(), "🎮".to_string());
        assert_eq!(reg.remove_or_reset("gamer"), Some(true));
        assert!(!reg.map.contains_key("gamer"));

        reg.set("lock".to_string(), "🔐".to_string());
        assert_eq!(reg.remove_or_reset("lock"), Some(false));
        assert_eq!(reg.get("lock"), "🔒");
    }
}
