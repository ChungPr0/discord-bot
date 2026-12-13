use serenity::all::{
    Colour, CreateActionRow, CreateButton, CreateEmbed, CreateEmbedAuthor, CreateEmbedFooter,
    CreateMessage, EmojiId, ReactionType,
};

use crate::domain::{EmojiRegistry, MessageTemplate, normalize_emoji_key};
use crate::infra::telemetry;

pub const COLOR_PRIMARY: Colour = Colour::new(0x3B82F6);
pub const COLOR_VOICE: Colour = Colour::new(0x3B82F6);
pub const COLOR_VOICE_LOCKED: Colour = Colour::new(0xF97316);

pub struct RenderedCard {
    pub content: String,
    pub embed: CreateEmbed,
    pub components: Vec<CreateActionRow>,
}

impl RenderedCard {
    pub fn into_create_message(self) -> CreateMessage {
        let mut msg = CreateMessage::new().embed(self.embed);
        if !self.content.trim().is_empty() {
            msg = msg.content(self.content);
        }
        if !self.components.is_empty() {
            msg = msg.components(self.components);
        }
        msg
    }
}

pub fn footer(server_name: &str) -> CreateEmbedFooter {
    let ts = telemetry::now_formatted();
    if server_name.is_empty() {
        CreateEmbedFooter::new(ts)
    } else {
        CreateEmbedFooter::new(format!("{server_name} • {ts}"))
    }
}

pub fn parse_hex_color(raw: &str, fallback: Colour) -> Colour {
    let cleaned = raw
        .trim()
        .trim_start_matches('#')
        .trim_start_matches("0x")
        .trim_start_matches("0X");
    if cleaned.len() == 6
        && let Ok(rgb) = u32::from_str_radix(cleaned, 16)
    {
        return Colour::new(rgb);
    }
    fallback
}

pub fn normalize_hex_color(raw: &str) -> Option<String> {
    let cleaned = raw
        .trim()
        .trim_start_matches('#')
        .trim_start_matches("0x")
        .trim_start_matches("0X");
    if cleaned.len() == 6 && u32::from_str_radix(cleaned, 16).is_ok() {
        Some(format!("#{}", cleaned.to_ascii_uppercase()))
    } else {
        None
    }
}

pub fn parse_emoji(raw: &str) -> Option<ReactionType> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }

    if s.starts_with('<') && s.ends_with('>') {
        let inner = &s[1..s.len() - 1];
        let mut parts = inner.split(':');
        let anim_flag = parts.next()?;
        let name = parts.next()?;
        let id_str = parts.next()?;
        if parts.next().is_some() || name.is_empty() {
            return None;
        }
        let animated = match anim_flag {
            "" => false,
            "a" => true,
            _ => return None,
        };
        let id = id_str.parse::<u64>().ok()?;
        return Some(ReactionType::Custom {
            animated,
            id: EmojiId::new(id),
            name: Some(name.to_string()),
        });
    }

    if !s.chars().any(char::is_whitespace) && (!s.is_ascii() || s.chars().count() <= 2) {
        if s.chars().all(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
        return Some(ReactionType::Unicode(s.to_string()));
    }

    None
}

pub fn resolve_emoji_input(raw: &str, registry: &EmojiRegistry) -> Option<String> {
    let trimmed = raw.trim();
    if parse_emoji(trimmed).is_some() {
        return Some(trimmed.to_string());
    }
    if let Some(key) = normalize_emoji_key(trimmed)
        && let Some(val) = registry.map.get(&key)
        && parse_emoji(val).is_some()
    {
        return Some(val.clone());
    }
    None
}

pub fn reaction_matches(incoming: &ReactionType, configured: &str) -> bool {
    let Some(expected) = parse_emoji(configured) else {
        return false;
    };
    match (incoming, &expected) {
        (ReactionType::Custom { id: id_a, .. }, ReactionType::Custom { id: id_b, .. }) => {
            id_a == id_b
        }
        (ReactionType::Unicode(u_a), ReactionType::Unicode(u_b)) => u_a == u_b,
        _ => false,
    }
}

pub fn button_with_emoji(btn: CreateButton, raw_emoji: &str, label: &str) -> CreateButton {
    let trimmed = raw_emoji.trim();
    if trimmed.is_empty() {
        return btn.label(label);
    }
    if let Some(emoji) = parse_emoji(trimmed) {
        btn.emoji(emoji).label(label)
    } else {
        btn.label(format!("{trimmed} {label}"))
    }
}

pub fn render_template(template: &str, vars: &[(&str, &str)], emojis: &EmojiRegistry) -> String {
    let mut out = template.to_string();
    for (k, v) in vars {
        let token = format!("{{{k}}}");
        if out.contains(&token) {
            out = out.replace(&token, v);
        }
    }
    expand_named_emojis(&out, emojis)
}

fn expand_named_emojis(input: &str, emojis: &EmojiRegistry) -> String {
    if !input.contains("{emoji_") {
        return input.to_string();
    }

    let mut result = String::with_capacity(input.len() + 16);
    let mut rest = input;

    while let Some(start) = rest.find("{emoji_") {
        result.push_str(&rest[..start]);
        let after_prefix = &rest[start + "{emoji_".len()..];
        if let Some(end) = after_prefix.find('}') {
            let key = &after_prefix[..end];
            if let Some(val) = emojis.map.get(key) {
                result.push_str(val);
            } else {
                result.push_str(&rest[start..start + "{emoji_".len() + end + 1]);
            }
            rest = &after_prefix[end + 1..];
        } else {
            result.push_str(&rest[start..]);
            rest = "";
            break;
        }
    }
    result.push_str(rest);
    result
}

pub fn render_embed_from_template(
    tpl: &MessageTemplate,
    vars: &[(&str, &str)],
    emojis: &EmojiRegistry,
    fallback_color: Colour,
    author: Option<(&str, &str)>,
    thumbnail: Option<&str>,
    server_name: &str,
) -> CreateEmbed {
    let color = parse_hex_color(&tpl.color_hex, fallback_color);
    let title = render_template(&tpl.title, vars, emojis);
    let description = render_template(&tpl.description, vars, emojis);

    let mut embed = CreateEmbed::new().color(color).footer(footer(server_name));

    if !title.trim().is_empty() {
        embed = embed.title(title);
    }
    if !description.trim().is_empty() {
        embed = embed.description(description);
    }
    if let Some((name, icon)) = author {
        embed = embed.author(CreateEmbedAuthor::new(name).icon_url(icon));
    }
    if let Some(thumb) = thumbnail {
        embed = embed.thumbnail(thumb);
    }
    if let Some(ref img) = tpl.image_url
        && (img.starts_with("http://") || img.starts_with("https://"))
    {
        embed = embed.image(img);
    }

    embed
}

pub fn progress_bar(current: usize, target: usize, slots: usize) -> String {
    if target == 0 || slots == 0 {
        return "▰".repeat(slots);
    }
    let ratio = (current as f64 / target as f64).clamp(0.0, 1.0);
    let filled = (ratio * slots as f64).round() as usize;
    let empty = slots.saturating_sub(filled);
    format!("{}{}", "▰".repeat(filled), "▱".repeat(empty))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_named_emojis_and_validates_hex() {
        let mut reg = EmojiRegistry::default();
        reg.set("star".to_string(), "⭐".to_string());
        reg.set("vip".to_string(), "<:vip:123456>".to_string());

        let text = "{emoji_welcome} Hello {user}! Badge: {emoji_vip} {emoji_star} {emoji_unknown}";
        let out = render_template(text, &[("user", "<@99>")], &reg);
        assert_eq!(
            out,
            "🎉 Hello <@99>! Badge: <:vip:123456> ⭐ {emoji_unknown}"
        );

        assert_eq!(
            resolve_emoji_input("{emoji_star}", &reg),
            Some("⭐".to_string())
        );
        assert_eq!(normalize_hex_color("#10b981"), Some("#10B981".to_string()));
        assert_eq!(normalize_hex_color("red"), None);
    }
}
