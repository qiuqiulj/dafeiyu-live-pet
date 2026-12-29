export type KeymapVisualMode = 'layered' | 'video_speed';
export type CaptureBgKey = 'green' | 'magenta' | 'blue' | 'black';

export interface AppConfig {
  keymapMode: KeymapVisualMode;
  keymapEnabled: boolean;
  idleTimeoutSec: number;
  videoSpeedClip: string;
  deskMirrored: boolean;
  toggleShortcut: string;
  heatThresholds: [number, number, number];
  captureBg: CaptureBgKey;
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
  privacyMode: false,
  showCpsBadge: true,
  memeEnabled: true,
  memeIntervalSec: 35,
  hotkeyMemeEnabled: false,
  clickSoundEnabled: true,
  petScale: 0.9,
  alwaysOnTop: true,
  clickThrough: false,
  fixedPosition: true,
  desktopVisible: true,
  obsPort: 19800,
};

export interface InputPayload {
  kind: 'key_down' | 'key_up' | 'mouse_down' | 'mouse_up' | 'mouse_move' | 'mouse_wheel';
  hand?: 'left' | 'right' | 'both';
  slot?: number;
  label?: string;
  button?: 'left' | 'right' | 'middle';
  nx?: number;
  ny?: number;
  wheel?: number;
  special?: string;
  seq?: number;
  ts: number;
}

export interface ReactionPayload {
  kind: 'animation' | 'meme' | 'gift' | 'danmaku' | 'sleep' | 'wake';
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
}
