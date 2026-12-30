use crate::config::AppConfig;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputPayload {
    /// "key_down" | "key_up" | "mouse_down" | "mouse_up" | "mouse_move" | "mouse_wheel" | "pad_down" | "pad_up" | "pad_axis"
    pub kind: String,
    /// "left" | "right" | "both"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hand: Option<String>,
    /// Visual keyboard slot index (0..28)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<u8>,
    /// Key label (omitted when privacy_mode is enabled)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// "left" | "right" | "middle"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub button: Option<String>,
    /// Normalized screen cursor X (0.0..1.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nx: Option<f32>,
    /// Normalized screen cursor Y (0.0..1.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ny: Option<f32>,
    /// Gamepad analog sticks (-1.0..1.0) and triggers (0.0..1.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lx: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ly: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rx: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ry: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lt: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rt: Option<f32>,
    /// Mouse wheel delta (+1 up / -1 down)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wheel: Option<i16>,
    /// Trigger hint for special keys like Enter / Escape / Combo
    #[serde(skip_serializing_if = "Option::is_none")]
    pub special: Option<String>,
    #[serde(default)]
    pub seq: u64,
    pub ts: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReactionPayload {
    /// "animation" | "meme" | "gift" | "danmaku" | "sleep" | "wake"
    pub kind: String,
    #[serde(default)]
    pub animation: Option<String>,
    #[serde(default)]
    pub meme: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "channel", content = "payload", rename_all = "camelCase")]
pub enum ServerBroadcast {
    Input(InputPayload),
    Config(AppConfig),
    Reaction(ReactionPayload),
    Stats { obs_clients: usize },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetManifest {
    pub webm: Vec<String>,
    pub memes: Vec<String>,
    pub keymap_files: Vec<String>,
    pub obs_url: String,
    pub assets_base_url: String,
}
