use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Vi,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Vi => "vi",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Vi => "Tiếng Việt",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "en" | "en-us" | "en-gb" | "english" => Some(Self::En),
            "vi" | "vi-vn" | "vietnamese" | "tieng viet" => Some(Self::Vi),
            _ => None,
        }
    }

    pub fn from_discord_locale(locale: &str) -> Self {
        if locale.to_ascii_lowercase().starts_with("vi") {
            Self::Vi
        } else {
            Self::En
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_language_codes() {
        assert_eq!(Language::parse("en"), Some(Language::En));
        assert_eq!(Language::parse("vi"), Some(Language::Vi));
        assert_eq!(Language::parse("VI-VN"), Some(Language::Vi));
        assert_eq!(Language::parse("fr"), None);
        assert_eq!(Language::from_discord_locale("vi"), Language::Vi);
        assert_eq!(Language::from_discord_locale("en-US"), Language::En);
    }
}
