use std::collections::HashMap;
use std::sync::LazyLock;

use serde_json::Value;

use crate::domain::Language;

const EN_JSON: &str = include_str!("../locales/en.json");
const VI_JSON: &str = include_str!("../locales/vi.json");

static EN_BUNDLE: LazyLock<HashMap<String, String>> = LazyLock::new(|| load_bundle(EN_JSON, "en"));
static VI_BUNDLE: LazyLock<HashMap<String, String>> = LazyLock::new(|| load_bundle(VI_JSON, "vi"));

fn load_bundle(raw: &str, locale: &str) -> HashMap<String, String> {
    let root: Value = serde_json::from_str(raw)
        .unwrap_or_else(|err| panic!("Invalid JSON in locales/{locale}.json: {err}"));
    let mut out = HashMap::new();
    flatten_json("", &root, &mut out);
    out
}

fn flatten_json(prefix: &str, value: &Value, out: &mut HashMap<String, String>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let next = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten_json(&next, v, out);
            }
        }
        Value::String(s) => {
            out.insert(prefix.to_string(), s.clone());
        }
        other => {
            panic!("Unsupported non-string value at locale key '{prefix}': {other}");
        }
    }
}

fn bundle(lang: Language) -> &'static HashMap<String, String> {
    match lang {
        Language::En => &EN_BUNDLE,
        Language::Vi => &VI_BUNDLE,
    }
}

/// Looks up a localized string by dotted key, falling back to English, then to the key itself.
pub fn t(lang: Language, key: &str) -> &'static str {
    if let Some(val) = bundle(lang).get(key) {
        return val.as_str();
    }
    if lang != Language::En
        && let Some(val) = EN_BUNDLE.get(key)
    {
        return val.as_str();
    }
    debug_assert!(false, "Missing i18n key: {key}");
    ""
}

/// Convenience lookup for English strings (commonly used for Discord command defaults).
pub fn en(key: &str) -> &'static str {
    t(Language::En, key)
}

/// Convenience lookup for Vietnamese strings (commonly used for Discord `.description_localized("vi", ...)`).
pub fn vi(key: &str) -> &'static str {
    t(Language::Vi, key)
}

/// Formats a localized string by replacing `{placeholder}` tokens with provided key-value pairs.
pub fn tf(lang: Language, key: &str, args: &[(&str, &str)]) -> String {
    let mut text = t(lang, key).to_string();
    for (name, value) in args {
        let token = format!("{{{name}}}");
        if text.contains(&token) {
            text = text.replace(&token, value);
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn extract_placeholders(text: &str) -> BTreeSet<String> {
        let mut set = BTreeSet::new();
        let bytes = text.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'{'
                && let Some(rel_end) = text[i + 1..].find('}')
            {
                let token = &text[i + 1..i + 1 + rel_end];
                if !token.is_empty()
                    && !token.contains('{')
                    && token
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '<' || c == '>')
                {
                    set.insert(token.to_string());
                    i = i + 1 + rel_end + 1;
                    continue;
                }
            }
            i += 1;
        }
        set
    }

    #[test]
    fn locales_have_exact_key_and_placeholder_parity() {
        let en_keys: BTreeSet<&String> = EN_BUNDLE.keys().collect();
        let vi_keys: BTreeSet<&String> = VI_BUNDLE.keys().collect();

        let missing_in_vi: Vec<&&String> = en_keys.difference(&vi_keys).collect();
        let extra_in_vi: Vec<&&String> = vi_keys.difference(&en_keys).collect();

        assert!(
            missing_in_vi.is_empty(),
            "Keys present in en.json but missing in vi.json: {missing_in_vi:?}"
        );
        assert!(
            extra_in_vi.is_empty(),
            "Keys present in vi.json but missing in en.json: {extra_in_vi:?}"
        );

        for key in &en_keys {
            let en_val = &EN_BUNDLE[*key];
            let vi_val = &VI_BUNDLE[*key];
            assert!(!en_val.trim().is_empty(), "Empty en.json value for '{key}'");
            assert!(!vi_val.trim().is_empty(), "Empty vi.json value for '{key}'");

            let en_vars = extract_placeholders(en_val);
            let vi_vars = extract_placeholders(vi_val);
            assert_eq!(
                en_vars, vi_vars,
                "Placeholder mismatch for key '{key}': en={en_vars:?}, vi={vi_vars:?}"
            );
        }
    }

    #[test]
    fn formats_localized_placeholders() {
        assert_eq!(
            tf(
                Language::En,
                "cmd.config.room_name_updated",
                &[("format", "┗ {name}")]
            ),
            "Updated voice room naming format to `┗ {name}`."
        );
        assert_eq!(
            tf(
                Language::Vi,
                "cmd.config.room_name_updated",
                &[("format", "┗ {name}")]
            ),
            "Đã cập nhật mẫu tên phòng voice thành `┗ {name}`."
        );
    }
}
