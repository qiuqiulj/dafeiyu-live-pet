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
    /// Enable global gamepad/controller mapping (XInput + DirectInput/WinMM)
    #[serde(default = "default_true")]
    pub gamepad_enabled: bool,
    /// Gamepad button glyph style: "xbox" | "ps" | "switch"
    #[serde(default = "default_gamepad_style")]
    pub gamepad_style: String,
    /// Enable DeepSeek AI Live Assistant auto-reply for incoming danmaku
    #[serde(default = "default_true")]
    pub ai_enabled: bool,
    /// DeepSeek / OpenAI-compatible API key (stored ONLY in local AppData config, never committed to Git)
    #[serde(default)]
    pub ai_api_key: String,
    #[serde(default = "default_ai_base_url")]
    pub ai_base_url: String,
    #[serde(default = "default_ai_model")]
    pub ai_model: String,
    #[serde(default = "default_ai_system_prompt")]
    pub ai_system_prompt: String,
    /// Anti-spam cooldown between AI replies (seconds)
    #[serde(default = "default_ai_cooldown")]
    pub ai_cooldown_sec: u32,
    /// Duration to keep AI reply bubble visible above 大肥鱼 (seconds)
    #[serde(default = "default_ai_bubble_duration")]
    pub ai_bubble_duration_sec: u32,
    /// Head chat bubble font size in px (14..28)
    #[serde(default = "default_bubble_font_size")]
    pub bubble_font_size: u32,
    /// Head chat bubble theme: "classic" | "neon_ocean" | "cream_cute" | "comic_pop" | "minimal_dark"
    #[serde(default = "default_bubble_style")]
    pub bubble_style: String,
    /// Douyin live room ID or full URL for built-in zero-F12 embedded danmaku listener
    #[serde(default)]
    pub douyin_room_url: String,
    /// Auto-open built-in muted Douyin danmaku listener when opening the Douyin capture window
    #[serde(default = "default_true")]
    pub douyin_auto_bridge: bool,
    /// Also auto-post AI replies into live room public chat (default false: Douyin web anti-bot shadow-filters scripted sends)
    #[serde(default)]
    pub ai_auto_send_chat: bool,
    /// Enable desktop-audio TTS voice playback for AI replies (no microphone needed!)
    #[serde(default = "default_true")]
    pub tts_enabled: bool,
    /// "feiyu_voice" | "browser_anime" | "gptsovits" | "openai_tts"
    #[serde(default = "default_tts_provider")]
    pub tts_provider: String,
    #[serde(default = "default_tts_volume")]
    pub tts_volume: f32,
    #[serde(default = "default_tts_rate")]
    pub tts_rate: f32,
    #[serde(default = "default_tts_pitch")]
    pub tts_pitch: f32,
    #[serde(default)]
    pub tts_browser_voice: String,
    /// Local Esmerubphire/FeiyuVoice-CosyVoice3 warm resident HTTP server
    #[serde(default = "default_tts_gptsovits_url")]
    pub tts_feiyu_url: String,
    /// "cute" | "gentle"
    #[serde(default = "default_tts_feiyu_style")]
    pub tts_feiyu_style: String,
    /// Local GPT-SoVITS v2 endpoint (for open-source 大肥鱼 voice models like da-fei-yu-girl-voice-zh)
    #[serde(default = "default_tts_gptsovits_url")]
    pub tts_gptsovits_url: String,
    #[serde(default)]
    pub tts_ref_audio: String,
    #[serde(default)]
    pub tts_ref_text: String,
    /// Cloud OpenAI-compatible TTS (e.g. SiliconFlow CosyVoice2 / Fish-Speech / Doubao)
    #[serde(default = "default_tts_api_url")]
    pub tts_api_url: String,
    #[serde(default)]
    pub tts_api_key: String,
    #[serde(default = "default_tts_api_model")]
    pub tts_api_model: String,
    #[serde(default = "default_tts_api_voice")]
    pub tts_api_voice: String,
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

fn default_true() -> bool {
    true
}

fn default_gamepad_style() -> String {
    "xbox".to_string()
}

fn default_ai_base_url() -> String {
    "https://api.deepseek.com/chat/completions".to_string()
}

fn default_ai_model() -> String {
    "deepseek-flash".to_string()
}

fn default_ai_system_prompt() -> String {
    "你是主播直播间的桌宠小助手「大肥鱼」，一只呆萌、元气、爱凑热闹又有点嘴贫搞怪的深海小鲸鱼。主播正在专心打游戏或干活没空看弹幕，请你替主播用简短、活泼、俏皮带点幽默梗的语气回复大家。要求：1. 严格控制在 10~24 字以内，短小精悍、方便手机观众一眼看清；2. 绝对禁止喊任何人「主人」！称呼观众用「老铁/小伙伴」或直接叫昵称，称呼主播本人叫「主播/老板」；3. 性格活泼搞怪带点小傲娇，偶尔自称「本鲸」，不要卑微讨好；4. 严禁长篇大论、严禁使用 Markdown 符号、严禁提及自己是 AI 模型。".to_string()
}

fn default_ai_cooldown() -> u32 {
    4
}

fn default_ai_bubble_duration() -> u32 {
    6
}

fn default_bubble_font_size() -> u32 {
    19
}

fn default_bubble_style() -> String {
    "neon_ocean".to_string()
}

fn default_tts_provider() -> String {
    "browser_anime".to_string()
}

fn default_tts_volume() -> f32 {
    0.5
}

fn default_tts_rate() -> f32 {
    1.1
}

fn default_tts_pitch() -> f32 {
    1.28
}

fn default_tts_gptsovits_url() -> String {
    "http://127.0.0.1:9880/tts".to_string()
}

fn default_tts_feiyu_style() -> String {
    "cute".to_string()
}

fn default_tts_api_url() -> String {
    "https://api.siliconflow.cn/v1/audio/speech".to_string()
}

fn default_tts_api_model() -> String {
    "FunAudioLLM/CosyVoice2-0.5B".to_string()
}

fn default_tts_api_voice() -> String {
    "FunAudioLLM/CosyVoice2-0.5B:diana".to_string()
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
            gamepad_enabled: true,
            gamepad_style: default_gamepad_style(),
            ai_enabled: true,
            ai_api_key: String::new(),
            ai_base_url: default_ai_base_url(),
            ai_model: default_ai_model(),
            ai_system_prompt: default_ai_system_prompt(),
            ai_cooldown_sec: default_ai_cooldown(),
            ai_bubble_duration_sec: default_ai_bubble_duration(),
            bubble_font_size: default_bubble_font_size(),
            bubble_style: default_bubble_style(),
            douyin_room_url: String::new(),
            douyin_auto_bridge: true,
            ai_auto_send_chat: false,
            tts_enabled: true,
            tts_provider: default_tts_provider(),
            tts_volume: default_tts_volume(),
            tts_rate: default_tts_rate(),
            tts_pitch: default_tts_pitch(),
            tts_browser_voice: String::new(),
            tts_feiyu_url: default_tts_gptsovits_url(),
            tts_feiyu_style: default_tts_feiyu_style(),
            tts_gptsovits_url: default_tts_gptsovits_url(),
            tts_ref_audio: String::new(),
            tts_ref_text: String::new(),
            tts_api_url: default_tts_api_url(),
            tts_api_key: String::new(),
            tts_api_model: default_tts_api_model(),
            tts_api_voice: default_tts_api_voice(),
            privacy_mode: false,
            show_cps_badge: true,
            meme_enabled: true,
            meme_interval_sec: 35,
            hotkey_meme_enabled: false,
            click_sound_enabled: true,
            pet_scale: 1.1,
            always_on_top: true,
            click_through: false,
            fixed_position: true,
            desktop_visible: true,
            obs_port: 19800,
        }
    }
}

impl AppConfig {
    /// Returns a copy with sensitive API keys stripped for HTTP/WebSocket broadcast.
    pub fn redacted(&self) -> Self {
        let mut copy = self.clone();
        copy.ai_api_key.clear();
        copy.tts_api_key.clear();
        copy
    }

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
