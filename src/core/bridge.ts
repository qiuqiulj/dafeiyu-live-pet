import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  DEFAULT_CONFIG,
  type AiReplyLog,
  type AppConfig,
  type AssetManifest,
  type InputPayload,
  type ReactionPayload,
  type TtsPlayPayload,
} from '../types';

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
    __FATFISH_FORCE_VIEW__?: string;
    __FATFISH_API_BASE__?: string;
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && Boolean(window.__TAURI_INTERNALS__);
}

export function detectViewMode(): 'pet' | 'obs' | 'capture' | 'settings' {
  if (typeof window !== 'undefined' && window.__FATFISH_FORCE_VIEW__) {
    const v = window.__FATFISH_FORCE_VIEW__;
    if (v === 'obs' || v === 'capture' || v === 'settings' || v === 'pet') return v;
  }
  const params = new URLSearchParams(window.location.search);
  const view = params.get('view');
  if (view === 'obs' || view === 'capture' || view === 'settings' || view === 'pet') return view;
  if (window.location.pathname.startsWith('/obs')) return 'obs';
  return 'pet';
}

export function getApiBaseUrl(): string {
  if (typeof window !== 'undefined' && window.__FATFISH_API_BASE__) {
    return window.__FATFISH_API_BASE__.replace(/\/$/, '');
  }
  const params = new URLSearchParams(window.location.search);
  const api = params.get('api');
  if (api) return api.replace(/\/$/, '');
  if (!isTauriRuntime() && window.location.origin.startsWith('http')) {
    return window.location.origin;
  }
  return 'http://127.0.0.1:19800';
}

export function buildAssetUrl(assetsBaseUrl: string, folder: string, fileName: string): string {
  const base = assetsBaseUrl.replace(/\/$/, '');
  return `${base}/${folder}/${encodeURIComponent(fileName)}`;
}

export async function fetchConfig(): Promise<AppConfig> {
  if (isTauriRuntime()) {
    return invoke<AppConfig>('get_config');
  }
  try {
    const res = await fetch(`${getApiBaseUrl()}/api/config`);
    if (res.ok) return (await res.json()) as AppConfig;
  } catch {
    // fallback to default
  }
  return { ...DEFAULT_CONFIG };
}

export async function persistConfig(config: AppConfig): Promise<AppConfig> {
  if (isTauriRuntime()) {
    return invoke<AppConfig>('save_config', { config });
  }
  return config;
}

export async function fetchAssetsManifest(): Promise<AssetManifest> {
  if (isTauriRuntime()) {
    return invoke<AssetManifest>('get_assets_manifest');
  }
  try {
    const res = await fetch(`${getApiBaseUrl()}/api/assets`);
    if (res.ok) return (await res.json()) as AssetManifest;
  } catch {
    // ignore
  }
  const base = getApiBaseUrl();
  return {
    webm: [],
    memes: [],
    keymapFiles: [],
    obsUrl: `${base}/obs`,
    assetsBaseUrl: `${base}/assets`,
  };
}

export async function fetchObsClientCount(): Promise<number> {
  if (isTauriRuntime()) {
    return invoke<number>('get_obs_clients');
  }
  return 0;
}

export async function fetchGamepadConnected(): Promise<boolean> {
  if (isTauriRuntime()) {
    return invoke<boolean>('get_gamepad_connected');
  }
  return false;
}

export function subscribeGamepadState(onChange: (connected: boolean) => void): () => void {
  if (!isTauriRuntime()) return () => {};
  let unlisten: UnlistenFn | null = null;
  let disposed = false;
  void listen<{ connected: boolean }>('fatfish-gamepad-state', (ev) => {
    onChange(Boolean(ev.payload?.connected));
  })
    .then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    })
    .catch(() => {});
  return () => {
    disposed = true;
    unlisten?.();
  };
}

export async function dispatchReaction(reaction: ReactionPayload): Promise<void> {
  if (isTauriRuntime()) {
    await invoke('trigger_reaction', { reaction });
    return;
  }
  await fetch(`${getApiBaseUrl()}/api/event`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(reaction),
  });
}

export async function sendTestDanmaku(user: string, text: string, force = true): Promise<string> {
  if (isTauriRuntime()) {
    return invoke<string>('send_danmaku', { user, text, force });
  }
  const res = await fetch(`${getApiBaseUrl()}/api/danmaku`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ user, text, force }),
  });
  const data = (await res.json()) as { status?: string; error?: string };
  if (!res.ok) throw new Error(data.error || '请求失败');
  return data.status || 'queued';
}

export async function fetchAiLogs(): Promise<AiReplyLog[]> {
  if (isTauriRuntime()) {
    return invoke<AiReplyLog[]>('get_ai_logs');
  }
  return [];
}

export async function clearAiHistory(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke('clear_ai_history');
  }
}

export async function triggerTestTts(text: string): Promise<void> {
  if (isTauriRuntime()) {
    await invoke('test_tts', { text });
  }
}

export function subscribeTtsPlay(onPlay: (payload: TtsPlayPayload) => void): () => void {
  if (!isTauriRuntime()) return () => {};
  let unlisten: UnlistenFn | null = null;
  let disposed = false;
  void listen<TtsPlayPayload>('fatfish-tts-play', (ev) => {
    if (ev.payload) onPlay(ev.payload);
  })
    .then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    })
    .catch(() => {});
  return () => {
    disposed = true;
    unlisten?.();
  };
}

export function subscribeTtsStatus(
  onStatus: (st: { ok: boolean; message: string }) => void
): () => void {
  if (!isTauriRuntime()) return () => {};
  let unlisten: UnlistenFn | null = null;
  let disposed = false;
  void listen<{ ok: boolean; message: string }>('fatfish-tts-status', (ev) => {
    if (ev.payload) onStatus(ev.payload);
  })
    .then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    })
    .catch(() => {});
  return () => {
    disposed = true;
    unlisten?.();
  };
}

export function subscribeAiLogs(onLog: (log: AiReplyLog) => void): () => void {
  if (!isTauriRuntime()) return () => {};
  let unlisten: UnlistenFn | null = null;
  let disposed = false;
  void listen<AiReplyLog>('fatfish-ai-log', (ev) => {
    if (ev.payload) onLog(ev.payload);
  })
    .then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    })
    .catch(() => {});
  return () => {
    disposed = true;
    unlisten?.();
  };
}

export async function openSettingsPanel(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke('open_settings_window');
  }
}

export async function setLiveCaptureVisible(visible: boolean): Promise<void> {
  if (isTauriRuntime()) {
    await invoke('set_live_capture_visible', { visible });
  }
}

export async function getLiveCaptureVisible(): Promise<boolean> {
  if (isTauriRuntime()) {
    return invoke<boolean>('get_live_capture_visible');
  }
  return false;
}

export async function openDouyinBridge(roomUrl?: string): Promise<void> {
  if (isTauriRuntime()) {
    await invoke('open_douyin_bridge', { roomUrl: roomUrl ?? null });
  }
}

export async function closeDouyinBridge(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke('close_douyin_bridge');
  }
}

export async function getDouyinBridgeOpen(): Promise<boolean> {
  if (isTauriRuntime()) {
    return invoke<boolean>('get_douyin_bridge_open');
  }
  return false;
}

export async function startFeiyuVoiceService(): Promise<string> {
  if (isTauriRuntime()) {
    return invoke<string>('start_feiyu_voice_service');
  }
  return '仅桌面端支持一键启动';
}

export async function checkFeiyuVoiceHealth(): Promise<boolean> {
  if (isTauriRuntime()) {
    return invoke<boolean>('check_feiyu_voice_health');
  }
  return false;
}

export function subscribeDouyinBridgeState(onChange: (open: boolean) => void): () => void {
  if (!isTauriRuntime()) return () => {};
  let unlisten: UnlistenFn | null = null;
  let disposed = false;
  void listen<{ open: boolean }>('fatfish-douyin-bridge-state', (ev) => {
    onChange(Boolean(ev.payload?.open));
  })
    .then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    })
    .catch(() => {});
  return () => {
    disposed = true;
    unlisten?.();
  };
}

export function subscribeCaptureState(onChange: (visible: boolean) => void): () => void {
  if (!isTauriRuntime()) return () => {};
  let unlisten: UnlistenFn | null = null;
  let disposed = false;
  void listen<{ visible: boolean }>('fatfish-capture-state', (ev) => {
    onChange(Boolean(ev.payload?.visible));
  })
    .then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    })
    .catch(() => {});
  return () => {
    disposed = true;
    unlisten?.();
  };
}

export async function startWindowDrag(): Promise<void> {
  if (isTauriRuntime()) {
    await getCurrentWindow().startDragging();
  }
}

export async function nudgeDesktopWindow(dx: number, dy: number): Promise<void> {
  if (isTauriRuntime()) {
    await invoke('move_pet_by', { dx: Math.round(dx), dy: Math.round(dy) });
  }
}

export async function setDynamicPassThrough(ignore: boolean): Promise<void> {
  if (isTauriRuntime()) {
    await invoke('set_dynamic_pass_through', { ignore });
  }
}

export function subscribeCursorProbe(
  onProbe: (pos: { rx: number; ry: number }) => void,
  onLeave: () => void
): () => void {
  if (!isTauriRuntime()) return () => {};
  const unlisteners: UnlistenFn[] = [];
  let disposed = false;

  const reg = async <T>(name: string, cb: (p: T) => void) => {
    try {
      const un = await listen<T>(name, (ev) => cb(ev.payload));
      if (disposed) un();
      else unlisteners.push(un);
    } catch {
      // ignore
    }
  };

  void reg<{ rx: number; ry: number }>('pet-cursor-probe', onProbe);
  void reg<unknown>('pet-cursor-leave', () => onLeave());

  return () => {
    disposed = true;
    for (const un of unlisteners) un();
  };
}

export interface EventHandlers {
  onInput?: (payload: InputPayload) => void;
  onConfig?: (config: AppConfig) => void;
  onReaction?: (reaction: ReactionPayload) => void;
  onStats?: (obsClients: number) => void;
}

export function subscribeRuntimeEvents(handlers: EventHandlers): () => void {
  let disposed = false;
  let lastInputSeq = 0;

  const emitInputDeduped = (payload: InputPayload) => {
    if (typeof payload.seq === 'number' && payload.seq > 0) {
      if (payload.seq <= lastInputSeq) return;
      lastInputSeq = payload.seq;
    }
    handlers.onInput?.(payload);
  };

  const unlisteners: UnlistenFn[] = [];
  if (isTauriRuntime()) {
    const add = async <T>(eventName: string, cb?: (p: T) => void) => {
      if (!cb) return;
      try {
        const un = await listen<T>(eventName, (ev) => cb(ev.payload));
        if (disposed) {
          un();
        } else {
          unlisteners.push(un);
        }
      } catch {
        // WebSocket channel below acts as full redundant transport
      }
    };

    void add<InputPayload>('fatfish-input', emitInputDeduped);
    void add<AppConfig>('fatfish-config', handlers.onConfig);
    void add<ReactionPayload>('fatfish-reaction', handlers.onReaction);
    void add<{ obsClients: number }>('fatfish-stats', (p) => handlers.onStats?.(p.obsClients));
  }

  // Always connect to local WebSocket server too (role=desktop in Tauri so OBS count stays accurate).
  // Guarantees sub-millisecond input delivery even on unfocused transparent desktop windows.
  let ws: WebSocket | null = null;
  let reconnectTimer: number | null = null;

  const connect = () => {
    if (disposed) return;
    const roleSuffix = isTauriRuntime() ? '?role=desktop' : '';
    const wsUrl = getApiBaseUrl().replace(/^http/, 'ws') + '/ws' + roleSuffix;
    try {
      ws = new WebSocket(wsUrl);
      ws.onmessage = (ev) => {
        try {
          const msg = JSON.parse(ev.data as string) as {
            channel: string;
            payload: unknown;
          };
          if (msg.channel === 'input') {
            emitInputDeduped(msg.payload as InputPayload);
          } else if (msg.channel === 'config') {
            handlers.onConfig?.(msg.payload as AppConfig);
          } else if (msg.channel === 'reaction') {
            handlers.onReaction?.(msg.payload as ReactionPayload);
          } else if (msg.channel === 'stats') {
            const p = msg.payload as { obs_clients?: number; obsClients?: number };
            handlers.onStats?.(p.obsClients ?? p.obs_clients ?? 0);
          }
        } catch {
          // ignore malformed frames
        }
      };
      ws.onclose = () => {
        if (!disposed) {
          reconnectTimer = window.setTimeout(connect, 1200);
        }
      };
      ws.onerror = () => {
        ws?.close();
      };
    } catch {
      reconnectTimer = window.setTimeout(connect, 1800);
    }
  };

  connect();

  return () => {
    disposed = true;
    for (const un of unlisteners) un();
    if (reconnectTimer !== null) window.clearTimeout(reconnectTimer);
    ws?.close();
  };
}
