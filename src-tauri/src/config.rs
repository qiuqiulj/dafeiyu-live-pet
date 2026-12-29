use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    /// "layered" | "video_speed"
    pub keymap_mode: String,
    pub keymap_enabled: bool,
    pub idle_timeout_sec: f32,
    /// "寫代碼" | "🔥 渐进冒火" | ...
    pub video_speed_clip: String,
    /// Flip BongoCat desk horizontally (mouse on character's true right hand vs screen right)
    #[serde(default)]
    pub desk_mirrored: bool,
    /// Global shortcut to toggle between Q-version desk mode & fiery typing mode (e.g. "Ctrl+Q")
    #[serde(default = "default_toggle_shortcut")]
    pub toggle_shortcut: String,
    /// Typing speed (CPS) thresholds for progressive fiery stages: [serious, small_fire, max_fire]
    #[serde(default = "default_heat_thresholds")]
    pub heat_thresholds: [f32; 3],
    /// Chroma-key background color for Douyin Live Companion capture window ("green" | "magenta" | "blue" | "black")
    #[serde(default = "default_capture_bg")]
    pub capture_bg: String,
    /// Hide exact keycap characters (recommended for streaming)
    pub privacy_mode: bool,
    pub show_cps_badge: bool,
    pub meme_enabled: bool,
    pub meme_interval_sec: u32,
    pub hotkey_meme_enabled: bool,
    pub click_sound_enabled: bool,
    pub pet_scale: f32,
    pub always_on_top: bool,
    pub click_through: bool,
    pub fixed_position: bool,
    pub desktop_visible: bool,
    pub obs_port: u16,
}

fn default_toggle_shortcut() -> String {
    "Ctrl+Q".to_string()
}

fn default_heat_thresholds() -> [f32; 3] {
    [3.0, 7.0, 12.5]
}

fn default_capture_bg() -> String {
    "green".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            keymap_mode: "layered".to_string(),
            keymap_enabled: true,
            idle_timeout_sec: 5.0,
            video_speed_clip: "🔥 渐进冒火敲电脑".to_string(),
            desk_mirrored: true,
            toggle_shortcut: default_toggle_shortcut(),
            heat_thresholds: default_heat_thresholds(),
            capture_bg: default_capture_bg(),
            privacy_mode: false,
            show_cps_badge: true,
            meme_enabled: true,
            meme_interval_sec: 35,
            hotkey_meme_enabled: false,
            click_sound_enabled: true,
            pet_scale: 0.9,
            always_on_top: true,
            click_through: false,
            fixed_position: true,
            desktop_visible: true,
            obs_port: 19800,
        }
    }
}

impl AppConfig {
    pub fn load(path: &PathBuf) -> Self {
        match fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, path: &PathBuf) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let raw = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, raw).map_err(|e| e.to_string())
    }
}
