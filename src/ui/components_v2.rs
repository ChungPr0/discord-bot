use serde_json::{Map, Value, json};
use serenity::all::{
    ChannelId, Colour, CommandInteraction, ComponentInteraction, CreateActionRow, CreateButton,
    Http, Message, MessageId, User,
};

pub const FLAG_EPHEMERAL: u64 = 1 << 6;
pub const FLAG_SUPPRESS_NOTIFICATIONS: u64 = 1 << 12;
pub const FLAG_IS_COMPONENTS_V2: u64 = 1 << 15;

#[derive(Clone, Debug)]
pub enum V2Accessory {
    Thumbnail { url: String },
    Button(CreateButton),
}

impl V2Accessory {
    fn to_json(&self) -> Value {
        match self {
            Self::Thumbnail { url } => json!({
                "type": 11,
                "media": { "url": url }
            }),
            Self::Button(btn) => serde_json::to_value(btn).unwrap_or_else(|_| json!({})),
        }
    }
}

#[derive(Clone, Debug)]
pub enum V2ContainerItem {
    TextDisplay(String),
    Separator {
        divider: bool,
        spacing: u8,
    },
    Section {
        texts: Vec<String>,
        accessory: V2Accessory,
    },
    MediaGallery {
        urls: Vec<String>,
    },
    ActionRow(CreateActionRow),
}

impl V2ContainerItem {
    fn to_json(&self) -> Value {
        match self {
            Self::TextDisplay(content) => json!({
                "type": 10,
                "content": clamp_text(content)
            }),
            Self::Separator { divider, spacing } => json!({
                "type": 14,
                "divider": divider,
                "spacing": spacing
            }),
            Self::Section { texts, accessory } => {
                let text_items: Vec<Value> = texts
                    .iter()
                    .take(3)
                    .map(|t| {
                        json!({
                            "type": 10,
                            "content": clamp_text(t)
                        })
                    })
                    .collect();
                json!({
                    "type": 9,
                    "components": text_items,
                    "accessory": accessory.to_json()
                })
            }
            Self::MediaGallery { urls } => {
                let items: Vec<Value> = urls
                    .iter()
                    .take(10)
                    .map(|url| {
                        json!({
                            "media": { "url": url }
                        })
                    })
                    .collect();
                json!({
                    "type": 12,
                    "items": items
                })
            }
            Self::ActionRow(row) => serde_json::to_value(row).unwrap_or_else(|_| json!({})),
        }
    }
}

#[derive(Clone, Debug)]
pub struct V2Container {
    pub accent_color: Option<Colour>,
    pub items: Vec<V2ContainerItem>,
}

impl V2Container {
    pub fn new(color: Colour) -> Self {
        Self {
            accent_color: Some(color),
            items: Vec::new(),
        }
    }

    pub fn add_text(&mut self, content: impl Into<String>) {
        let s = content.into();
        if !s.trim().is_empty() {
            self.items.push(V2ContainerItem::TextDisplay(s));
        }
    }

    pub fn add_divider(&mut self) {
        self.items.push(V2ContainerItem::Separator {
            divider: true,
            spacing: 1,
        });
    }

    pub fn add_section_thumbnail(
        &mut self,
        content: impl Into<String>,
        thumbnail_url: Option<&str>,
    ) {
        let s = content.into();
        let text = if s.trim().is_empty() {
            "\u{200b}".to_string()
        } else {
            s
        };

        if let Some(url) = thumbnail_url.filter(|u| is_http_url(u)) {
            self.items.push(V2ContainerItem::Section {
                texts: vec![text],
                accessory: V2Accessory::Thumbnail {
                    url: url.to_string(),
                },
            });
        } else if !text.trim().is_empty() {
            self.items.push(V2ContainerItem::TextDisplay(text));
        }
    }

    pub fn add_section_button(&mut self, content: impl Into<String>, button: CreateButton) {
        let s = content.into();
        let text = if s.trim().is_empty() {
            "\u{200b}".to_string()
        } else {
            s
        };
        self.items.push(V2ContainerItem::Section {
            texts: vec![text],
            accessory: V2Accessory::Button(button),
        });
    }

    pub fn add_banner(&mut self, image_url: Option<&str>) {
        if let Some(url) = image_url.filter(|u| is_http_url(u)) {
            self.items.push(V2ContainerItem::MediaGallery {
                urls: vec![url.to_string()],
            });
        }
    }

    #[allow(dead_code)]
    pub fn add_action_row(&mut self, row: CreateActionRow) {
        self.items.push(V2ContainerItem::ActionRow(row));
    }

    fn to_json(&self) -> Value {
        let children: Vec<Value> = if self.items.is_empty() {
            vec![json!({ "type": 10, "content": "\u{200b}" })]
        } else {
            self.items.iter().map(V2ContainerItem::to_json).collect()
        };

        let mut map = Map::new();
        map.insert("type".to_string(), json!(17));
        if let Some(color) = self.accent_color {
            map.insert("accent_color".to_string(), json!(color.0));
        }
        map.insert("components".to_string(), Value::Array(children));
        Value::Object(map)
    }
}

#[derive(Clone, Debug)]
pub enum V2TopLevel {
    TextDisplay(String),
    Container(V2Container),
    ActionRow(CreateActionRow),
}

impl V2TopLevel {
    fn to_json(&self) -> Value {
        match self {
            Self::TextDisplay(content) => json!({
                "type": 10,
                "content": clamp_text(content)
            }),
            Self::Container(container) => container.to_json(),
            Self::ActionRow(row) => serde_json::to_value(row).unwrap_or_else(|_| json!({})),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub enum MentionPolicy {
    #[default]
    Default,
    None,
    Users(Vec<u64>),
}

impl MentionPolicy {
    fn to_json(&self) -> Option<Value> {
        match self {
            Self::Default => None,
            Self::None => Some(json!({ "parse": [] })),
            Self::Users(ids) => {
                let users: Vec<String> = ids.iter().map(u64::to_string).collect();
                Some(json!({ "parse": [], "users": users }))
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct V2Message {
    pub components: Vec<V2TopLevel>,
    pub silent: bool,
    pub mentions: MentionPolicy,
}

impl V2Message {
    pub fn new() -> Self {
        Self {
            components: Vec::new(),
            silent: false,
            mentions: MentionPolicy::Default,
        }
    }

    pub fn with_container(container: V2Container) -> Self {
        let mut msg = Self::new();
        msg.components.push(V2TopLevel::Container(container));
        msg
    }

    pub fn silent(mut self, silent: bool) -> Self {
        self.silent = silent;
        self
    }

    pub fn suppress_mentions(mut self, suppress: bool) -> Self {
        self.mentions = if suppress {
            MentionPolicy::None
        } else {
            MentionPolicy::Default
        };
        self
    }

    pub fn allow_only_users(mut self, users: Vec<u64>) -> Self {
        self.mentions = if users.is_empty() {
            MentionPolicy::None
        } else {
            MentionPolicy::Users(users)
        };
        self
    }

    pub fn prepend_text_if_non_empty(&mut self, text: impl Into<String>) {
        let s = text.into();
        if !s.trim().is_empty() {
            self.components.insert(0, V2TopLevel::TextDisplay(s));
        }
    }

    pub fn push_action_rows(&mut self, rows: impl IntoIterator<Item = CreateActionRow>) {
        for row in rows {
            self.components.push(V2TopLevel::ActionRow(row));
        }
    }

    fn components_json(&self) -> Vec<Value> {
        self.components.iter().map(V2TopLevel::to_json).collect()
    }

    pub fn to_create_payload(&self) -> Value {
        let mut flags = FLAG_IS_COMPONENTS_V2;
        if self.silent {
            flags |= FLAG_SUPPRESS_NOTIFICATIONS;
        }

        let mut map = Map::new();
        map.insert("flags".to_string(), json!(flags));
        map.insert(
            "components".to_string(),
            Value::Array(self.components_json()),
        );
        if let Some(am) = self.mentions.to_json() {
            map.insert("allowed_mentions".to_string(), am);
        }
        Value::Object(map)
    }

    pub fn to_edit_payload(&self) -> Value {
        let mut map = Map::new();
        map.insert("flags".to_string(), json!(FLAG_IS_COMPONENTS_V2));
        map.insert("content".to_string(), Value::Null);
        map.insert("embeds".to_string(), json!([]));
        map.insert(
            "components".to_string(),
            Value::Array(self.components_json()),
        );
        if let Some(am) = self.mentions.to_json() {
            map.insert("allowed_mentions".to_string(), am);
        }
        Value::Object(map)
    }

    pub fn to_interaction_message_payload(&self, ephemeral: bool) -> Value {
        let mut flags = FLAG_IS_COMPONENTS_V2;
        if ephemeral {
            flags |= FLAG_EPHEMERAL;
        } else if self.silent {
            flags |= FLAG_SUPPRESS_NOTIFICATIONS;
        }

        let mut data = Map::new();
        data.insert("flags".to_string(), json!(flags));
        data.insert(
            "components".to_string(),
            Value::Array(self.components_json()),
        );
        if let Some(am) = self.mentions.to_json() {
            data.insert("allowed_mentions".to_string(), am);
        }

        json!({
            "type": 4,
            "data": Value::Object(data)
        })
    }

    pub fn to_interaction_update_payload(&self) -> Value {
        json!({
            "type": 7,
            "data": self.to_edit_payload()
        })
    }

    pub async fn send(&self, http: &Http, channel_id: ChannelId) -> serenity::Result<Message> {
        http.send_message(channel_id, Vec::new(), &self.to_create_payload())
            .await
    }

    pub async fn send_dm(&self, http: &Http, user: &User) -> serenity::Result<Message> {
        let dm = user.create_dm_channel(http).await?;
        self.send(http, dm.id).await
    }

    pub async fn edit(
        &self,
        http: &Http,
        channel_id: ChannelId,
        message_id: MessageId,
    ) -> serenity::Result<Message> {
        http.edit_message(channel_id, message_id, &self.to_edit_payload(), Vec::new())
            .await
    }

    pub async fn respond_command(
        &self,
        http: &Http,
        command: &CommandInteraction,
        ephemeral: bool,
    ) -> serenity::Result<()> {
        http.create_interaction_response(
            command.id,
            &command.token,
            &self.to_interaction_message_payload(ephemeral),
            Vec::new(),
        )
        .await
    }

    pub async fn respond_component_update(
        &self,
        http: &Http,
        interaction: &ComponentInteraction,
    ) -> serenity::Result<()> {
        http.create_interaction_response(
            interaction.id,
            &interaction.token,
            &self.to_interaction_update_payload(),
            Vec::new(),
        )
        .await
    }

    pub async fn edit_component_response(
        &self,
        http: &Http,
        interaction: &ComponentInteraction,
    ) -> serenity::Result<Message> {
        http.edit_original_interaction_response(
            &interaction.token,
            &self.to_edit_payload(),
            Vec::new(),
        )
        .await
    }
}

impl Default for V2Message {
    fn default() -> Self {
        Self::new()
    }
}

pub async fn send_silent_text(
    http: &Http,
    channel_id: ChannelId,
    content: &str,
    suppress_mentions: bool,
) -> serenity::Result<Message> {
    let mut map = Map::new();
    map.insert("content".to_string(), json!(content));
    map.insert("flags".to_string(), json!(FLAG_SUPPRESS_NOTIFICATIONS));
    if suppress_mentions {
        map.insert("allowed_mentions".to_string(), json!({ "parse": [] }));
    }
    http.send_message(channel_id, Vec::new(), &Value::Object(map))
        .await
}

pub fn is_http_url(raw: &str) -> bool {
    raw.starts_with("http://") || raw.starts_with("https://")
}

fn clamp_text(s: &str) -> String {
    if s.trim().is_empty() {
        return "\u{200b}".to_string();
    }
    if s.chars().count() <= 4000 {
        s.to_string()
    } else {
        s.chars().take(4000).collect()
    }
}

#[cfg(test)]
mod tests {
    use serenity::all::ButtonStyle;

    use super::*;

    #[test]
    fn builds_silent_v2_payload_with_inline_sections_and_external_rows() {
        let mut container = V2Container::new(Colour::new(0x3B82F6));
        container.add_text("### Room Controls • Alice");
        container.add_divider();
        container.add_section_thumbnail(
            "• **Owner:** <@42>",
            Some("https://cdn.discordapp.com/avatars/42/a.png"),
        );
        container.add_section_button(
            "**Access:** Open",
            CreateButton::new("jtc:toggle_lock")
                .label("Lock")
                .style(ButtonStyle::Secondary),
        );

        let mut msg = V2Message::with_container(container)
            .silent(true)
            .suppress_mentions(true);
        msg.push_action_rows(vec![CreateActionRow::Buttons(vec![
            CreateButton::new("jtc:rename")
                .label("Rename")
                .style(ButtonStyle::Secondary),
        ])]);

        let create_json = msg.to_create_payload();
        assert_eq!(
            create_json["flags"],
            json!(FLAG_IS_COMPONENTS_V2 | FLAG_SUPPRESS_NOTIFICATIONS)
        );
        assert_eq!(create_json["allowed_mentions"], json!({ "parse": [] }));
        assert_eq!(create_json["components"][0]["type"], json!(17));
        assert_eq!(create_json["components"][1]["type"], json!(1));

        // Edit payloads must carry IS_COMPONENTS_V2 (not SUPPRESS_NOTIFICATIONS)
        // and explicitly clear legacy content & embeds.
        let edit_json = msg.to_edit_payload();
        assert_eq!(edit_json["flags"], json!(FLAG_IS_COMPONENTS_V2));
        assert!(edit_json["content"].is_null());
        assert_eq!(edit_json["embeds"], json!([]));
    }

    #[test]
    fn ephemeral_interaction_payload_combines_v2_and_ephemeral_flags() {
        let mut container = V2Container::new(Colour::new(0x10B981));
        container.add_text("### Preview");
        let msg = V2Message::with_container(container).allow_only_users(vec![99]);

        let ix_json = msg.to_interaction_message_payload(true);
        assert_eq!(ix_json["type"], json!(4));
        assert_eq!(
            ix_json["data"]["flags"],
            json!(FLAG_IS_COMPONENTS_V2 | FLAG_EPHEMERAL)
        );
        assert_eq!(
            ix_json["data"]["allowed_mentions"],
            json!({ "parse": [], "users": ["99"] })
        );
    }
}
