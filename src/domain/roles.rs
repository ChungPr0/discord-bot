use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RoleBinding {
    pub message_id: u64,
    pub channel_id: Option<u64>,
    pub emoji: String,
    pub role_id: u64,
    pub label: Option<String>,
    pub button_label: Option<String>,
}

impl Default for RoleBinding {
    fn default() -> Self {
        Self {
            message_id: 0,
            channel_id: None,
            emoji: "✅".to_string(),
            role_id: 0,
            label: None,
            button_label: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum PanelMode {
    #[default]
    Reactions,
    Buttons,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RolePanelInfo {
    pub message_id: u64,
    pub channel_id: u64,
    pub mode: PanelMode,
}

impl Default for RolePanelInfo {
    fn default() -> Self {
        Self {
            message_id: 0,
            channel_id: 0,
            mode: PanelMode::Reactions,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedRoleOverwrite {
    pub role_id: u64,
    pub allow_bits: u64,
    pub deny_bits: u64,
}
