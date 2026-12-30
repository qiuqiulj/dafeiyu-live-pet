export type KeymapVisualMode = 'layered' | 'video_speed';
export type CaptureBgKey = 'green' | 'magenta' | 'blue' | 'black';
export type GamepadStyle = 'xbox' | 'ps' | 'switch';
export type TtsProvider = 'feiyu_voice' | 'browser_anime' | 'gptsovits' | 'openai_tts';
export type BubbleStyle = 'classic' | 'neon_ocean' | 'cream_cute' | 'comic_pop' | 'minimal_dark';

export interface AppConfig {
  keymapMode: KeymapVisualMode;
  keymapEnabled: boolean;
  idleTimeoutSec: number;
  videoSpeedClip: string;
  deskMirrored: boolean;
  toggleShortcut: string;
  heatThresholds: [number, number, number];
  captureBg: CaptureBgKey;
  gamepadEnabled: boolean;
  gamepadStyle: GamepadStyle;
  aiEnabled: boolean;
  aiApiKey: string;
  aiBaseUrl: string;
  aiModel: string;
  aiSystemPrompt: string;
  aiCooldownSec: number;
  aiBubbleDurationSec: number;
  bubbleFontSize: number;
  bubbleStyle: BubbleStyle;
  douyinRoomUrl: string;
  douyinAutoBridge: boolean;
  aiAutoSendChat: boolean;
  ttsEnabled: boolean;
  ttsProvider: TtsProvider;
  ttsVolume: number;
  ttsRate: number;
  ttsPitch: number;
  ttsBrowserVoice: string;
  ttsFeiyuUrl: string;
  ttsFeiyuStyle: 'cute' | 'gentle';
  ttsGptsovitsUrl: string;
  ttsRefAudio: string;
  ttsRefText: string;
  ttsApiUrl: string;
  ttsApiKey: string;
  ttsApiModel: string;
  ttsApiVoice: string;
  privacyMode: boolean;
  showCpsBadge: boolean;
  memeEnabled: boolean;
  memeIntervalSec: number;
  hotkeyMemeEnabled: boolean;
  clickSoundEnabled: boolean;
  petScale: number;
  alwaysOnTop: boolean;
  clickThrough: boolean;
  fixedPosition: boolean;
  desktopVisible: boolean;
  obsPort: number;
}

export const DEFAULT_CONFIG: AppConfig = {
  keymapMode: 'layered',
  keymapEnabled: true,
  idleTimeoutSec: 5.0,
  videoSpeedClip: '🔥 渐进冒火敲电脑',
  deskMirrored: true,
  toggleShortcut: 'Ctrl+Q',
  heatThresholds: [3.0, 7.0, 12.5],
  captureBg: 'green',
  gamepadEnabled: true,
  gamepadStyle: 'xbox',
  aiEnabled: true,
  aiApiKey: '',
  aiBaseUrl: 'https://api.deepseek.com/chat/completions',
  aiModel: 'deepseek-flash',
  aiSystemPrompt:
    '你是主播直播间的桌宠小助手「大肥鱼」，一只呆萌、元气、爱凑热闹又有点嘴贫搞怪的深海小鲸鱼。主播正在专心打游戏或干活没空看弹幕，请你替主播用简短、活泼、俏皮带点幽默梗的语气回复大家。要求：1. 严格控制在 10~24 字以内，短小精悍、方便手机观众一眼看清；2. 绝对禁止喊任何人「主人」！称呼观众用「老铁/小伙伴」或直接叫昵称，称呼主播本人叫「主播/老板」；3. 性格活泼搞怪带点小傲娇，偶尔自称「本鲸」，不要卑微讨好；4. 严禁长篇大论、严禁使用 Markdown 符号、严禁提及自己是 AI 模型。',
  aiCooldownSec: 4,
  aiBubbleDurationSec: 6,
  bubbleFontSize: 19,
  bubbleStyle: 'neon_ocean',
  douyinRoomUrl: '',
  douyinAutoBridge: true,
  aiAutoSendChat: false,
  ttsEnabled: true,
  ttsProvider: 'browser_anime',
  ttsVolume: 0.5,
  ttsRate: 1.1,
  ttsPitch: 1.28,
  ttsBrowserVoice: '',
  ttsFeiyuUrl: 'http://127.0.0.1:9880/tts',
  ttsFeiyuStyle: 'cute',
  ttsGptsovitsUrl: 'http://127.0.0.1:9880/tts',
  ttsRefAudio: '',
  ttsRefText: '',
  ttsApiUrl: 'https://api.siliconflow.cn/v1/audio/speech',
  ttsApiKey: '',
  ttsApiModel: 'FunAudioLLM/CosyVoice2-0.5B',
  ttsApiVoice: 'FunAudioLLM/CosyVoice2-0.5B:diana',
  privacyMode: false,
  showCpsBadge: true,
  memeEnabled: true,
  memeIntervalSec: 35,
  hotkeyMemeEnabled: false,
  clickSoundEnabled: true,
  petScale: 1.1,
  alwaysOnTop: true,
  clickThrough: false,
  fixedPosition: true,
  desktopVisible: true,
  obsPort: 19800,
};

export interface InputPayload {
  kind:
    | 'key_down'
    | 'key_up'
    | 'mouse_down'
    | 'mouse_up'
    | 'mouse_move'
    | 'mouse_wheel'
    | 'pad_down'
    | 'pad_up'
    | 'pad_axis';
  hand?: 'left' | 'right' | 'both';
  slot?: number;
  label?: string;
  button?: string;
  nx?: number;
  ny?: number;
  lx?: number;
  ly?: number;
  rx?: number;
  ry?: number;
  lt?: number;
  rt?: number;
  wheel?: number;
  special?: string;
  seq?: number;
  ts: number;
}

export interface ReactionPayload {
  kind:
    | 'animation'
    | 'meme'
    | 'gift'
    | 'danmaku'
    | 'sleep'
    | 'wake'
    | 'bubble_show'
    | 'bubble_hide';
  animation?: string;
  meme?: string;
  text?: string;
  durationMs?: number;
}

export interface AssetManifest {
  webm: string[];
  memes: string[];
  keymapFiles: string[];
  obsUrl: string;
  assetsBaseUrl: string;
}

export type PetModeState =
  | 'idle_life'
  | 'keymap'
  | 'interact'
  | 'drag'
  | 'sleep'
  | 'live_reaction';

export interface BubbleState {
  visible: boolean;
  meme?: string;
  text?: string;
  isAiReply?: boolean;
}

export interface AiReplyLog {
  id: number;
  ts: number;
  user: string;
  danmaku: string;
  reply: string;
  meme?: string;
  status: 'ok' | 'error' | 'skipped';
  error?: string;
}

export interface TtsPlayPayload {
  kind: 'audio' | 'browser';
  mime?: string;
  dataBase64?: string;
  text?: string;
  voiceHint?: string;
  pitch?: number;
  rate?: number;
  volume?: number;
  bubbleText?: string;
  bubbleMeme?: string;
}
