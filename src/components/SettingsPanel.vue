<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import {
  buildAssetUrl,
  checkFeiyuVoiceHealth,
  clearAiHistory,
  closeDouyinBridge,
  dispatchReaction,
  fetchAiLogs,
  fetchAssetsManifest,
  fetchConfig,
  fetchGamepadConnected,
  getDouyinBridgeOpen,
  getLiveCaptureVisible,
  openDouyinBridge,
  persistConfig,
  sendTestDanmaku,
  setLiveCaptureVisible,
  startFeiyuVoiceService,
  subscribeAiLogs,
  subscribeCaptureState,
  subscribeDouyinBridgeState,
  subscribeGamepadState,
  subscribeRuntimeEvents,
  subscribeTtsStatus,
  triggerTestTts,
} from '../core/bridge';
import { formatPadButtonLabel } from '../core/petStateMachine';
import { listLocalChineseVoices } from '../core/ttsPlayer';
import { LIFE_CATEGORIES, MEME_CATALOG } from '../data/dshCatalog';
import {
  DEFAULT_CONFIG,
  type AiReplyLog,
  type AppConfig,
  type AssetManifest,
  type BubbleStyle,
  type GamepadStyle,
  type InputPayload,
  type TtsProvider,
} from '../types';
import bundledLogo from '../assets/logo.png';

const activeTab = ref<'general' | 'live' | 'ai' | 'gallery'>('general');
const galleryView = ref<'animations' | 'memes'>('animations');
const config = ref<AppConfig>({ ...DEFAULT_CONFIG });
const manifest = ref<AssetManifest>({
  webm: [],
  memes: [],
  keymapFiles: [],
  obsUrl: 'http://127.0.0.1:19800/obs',
  assetsBaseUrl: 'http://127.0.0.1:19800/assets',
});

const gamepadConnected = ref(false);
const captureWindowOpen = ref(false);
const douyinBridgeOpen = ref(false);
const lastInputSummary = ref('等待键盘、鼠标或手柄输入...');
const liveCps = ref(0);
const toastMsg = ref('');
const animSearch = ref('');
const selectedCat = ref('全部');
const recordingShortcut = ref(false);
const showApiKey = ref(false);
const showTtsKey = ref(false);
const testDanmakuUser = ref('路过老铁');
const testDanmakuText = ref('大肥鱼，主播这波操作怎么样？');
const sendingTestDanmaku = ref(false);
const aiLogs = ref<AiReplyLog[]>([]);
const ttsStatusMsg = ref('');
const localVoices = ref<string[]>([]);
const feiyuVoiceReady = ref(false);
const feiyuVoiceStarting = ref(false);
let feiyuPollTimer: number | null = null;

const BUBBLE_STYLE_OPTIONS: Array<{ key: BubbleStyle; label: string }> = [
  { key: 'classic', label: '🌊 经典白底蓝边' },
  { key: 'neon_ocean', label: '🌌 深海霓虹' },
  { key: 'cream_cute', label: '🍮 奶油软萌' },
  { key: 'comic_pop', label: '💥 漫画撞色' },
  { key: 'minimal_dark', label: '🎬 极简黑底字幕' },
];

const CAPTURE_BG_OPTIONS = [
  { key: 'green' as const, label: '绿幕 #00FF00（推荐）', hex: '#00FF00' },
  { key: 'magenta' as const, label: '品红 #FF00FF', hex: '#FF00FF' },
  { key: 'blue' as const, label: '蓝幕 #0047BB', hex: '#0047BB' },
  { key: 'black' as const, label: '纯黑 #000000', hex: '#000000' },
];

function flashToast(msg: string, ms = 2400) {
  toastMsg.value = msg;
  window.setTimeout(() => {
    if (toastMsg.value === msg) toastMsg.value = '';
  }, ms);
}

const thresholds = computed<[number, number, number]>(() => {
  const t = config.value.heatThresholds;
  if (Array.isArray(t) && t.length === 3) return [t[0], t[1], t[2]];
  return [3.0, 7.0, 12.5];
});

function formatKeyEventToShortcut(ev: KeyboardEvent): string | null {
  const key = ev.key;
  if (['Control', 'Alt', 'Shift', 'Meta'].includes(key)) return null;
  const parts: string[] = [];
  if (ev.ctrlKey) parts.push('Ctrl');
  if (ev.altKey) parts.push('Alt');
  if (ev.shiftKey) parts.push('Shift');

  let main = '';
  if (key === ' ') main = 'Space';
  else if (key === 'Escape') main = 'Esc';
  else if (key === 'Enter') main = 'Enter';
  else if (key === 'Tab') main = 'Tab';
  else if (key === 'Backspace') main = 'Backspace';
  else if (key.startsWith('Arrow')) main = key.replace('Arrow', '');
  else if (/^F([1-9]|1[0-2])$/i.test(key)) main = key.toUpperCase();
  else if (/^[a-zA-Z0-9]$/.test(key)) main = key.toUpperCase();
  else return null;

  if (parts.length === 0 && !main.startsWith('F')) {
    parts.push('Ctrl');
  }
  parts.push(main);
  return parts.join('+');
}

async function onShortcutKeyDown(ev: KeyboardEvent) {
  if (!recordingShortcut.value) return;
  ev.preventDefault();
  ev.stopPropagation();
  if (ev.key === 'Escape' && !ev.ctrlKey && !ev.altKey && !ev.shiftKey) {
    recordingShortcut.value = false;
    return;
  }
  const formatted = formatKeyEventToShortcut(ev);
  if (!formatted) return;
  recordingShortcut.value = false;
  await updateConfig({ toggleShortcut: formatted });
  flashToast(`切换快捷键已更新为 ${formatted}`);
}

async function updateThreshold(idx: 0 | 1 | 2, val: number) {
  const next: [number, number, number] = [...thresholds.value];
  next[idx] = Number(val.toFixed(1));
  if (idx === 0) {
    if (next[1] <= next[0] + 0.5) next[1] = Number((next[0] + 0.5).toFixed(1));
    if (next[2] <= next[1] + 0.5) next[2] = Number((next[1] + 0.5).toFixed(1));
  } else if (idx === 1) {
    if (next[1] <= next[0] + 0.5) next[0] = Number(Math.max(0.5, next[1] - 0.5).toFixed(1));
    if (next[2] <= next[1] + 0.5) next[2] = Number((next[1] + 0.5).toFixed(1));
  } else {
    if (next[2] <= next[1] + 0.5) next[1] = Number(Math.max(1.0, next[2] - 0.5).toFixed(1));
    if (next[1] <= next[0] + 0.5) next[0] = Number(Math.max(0.5, next[1] - 0.5).toFixed(1));
  }
  await updateConfig({ heatThresholds: next });
}

async function resetThresholds() {
  await updateConfig({ heatThresholds: [3.0, 7.0, 12.5] });
}

async function updateConfig(patch: Partial<AppConfig>) {
  const next: AppConfig = { ...config.value, ...patch };
  config.value = next;
  await persistConfig(next);
}

async function saveCurrentConfig() {
  const next: AppConfig = {
    ...config.value,
    douyinRoomUrl: (config.value.douyinRoomUrl || '').trim(),
    aiApiKey: (config.value.aiApiKey || '').trim(),
    aiModel: (config.value.aiModel || '').trim() || 'deepseek-chat',
    aiBaseUrl: (config.value.aiBaseUrl || '').trim() || 'https://api.deepseek.com/chat/completions',
    ttsGptsovitsUrl: (config.value.ttsGptsovitsUrl || '').trim() || 'http://127.0.0.1:9880/tts',
    ttsRefAudio: (config.value.ttsRefAudio || '').trim(),
    ttsRefText: (config.value.ttsRefText || '').trim(),
    ttsApiUrl: (config.value.ttsApiUrl || '').trim() || 'https://api.siliconflow.cn/v1/audio/speech',
    ttsApiKey: (config.value.ttsApiKey || '').trim(),
    ttsApiModel: (config.value.ttsApiModel || '').trim() || 'FunAudioLLM/CosyVoice2-0.5B',
    ttsApiVoice: (config.value.ttsApiVoice || '').trim(),
  };
  config.value = next;
  await persistConfig(next);
}

async function toggleCaptureWindow() {
  const next = !captureWindowOpen.value;
  captureWindowOpen.value = next;
  await setLiveCaptureVisible(next);
}

async function toggleDouyinBridge() {
  if (douyinBridgeOpen.value) {
    await closeDouyinBridge();
    douyinBridgeOpen.value = false;
    return;
  }
  await saveCurrentConfig();
  try {
    await openDouyinBridge(config.value.douyinRoomUrl);
    douyinBridgeOpen.value = true;
    flashToast('已启动抖音只读弹幕监听窗（自动静音）', 2800);
  } catch (err) {
    flashToast(err instanceof Error ? err.message : String(err), 3200);
  }
}

async function handleSendTestDanmaku() {
  if (!testDanmakuText.value.trim()) return;
  await saveCurrentConfig();
  sendingTestDanmaku.value = true;
  try {
    await sendTestDanmaku(testDanmakuUser.value.trim() || '路过老铁', testDanmakuText.value.trim(), true);
    flashToast('已发给大肥鱼思考回复，马上同步弹气泡与语音~');
  } catch (err) {
    flashToast(err instanceof Error ? err.message : String(err), 3200);
  } finally {
    sendingTestDanmaku.value = false;
  }
}

async function handleTestTts() {
  await saveCurrentConfig();
  ttsStatusMsg.value = '正在同步试听头顶气泡与桌面语音...';
  await triggerTestTts('哈喽各位老铁！本鲸大肥鱼上线啦，主播专心打游戏，弹幕交给我来聊！');
}

async function handleStartFeiyuService() {
  try {
    feiyuVoiceStarting.value = true;
    const msg = await startFeiyuVoiceService();
    ttsStatusMsg.value = msg;
    flashToast(msg, 3500);
    if (feiyuPollTimer !== null) window.clearInterval(feiyuPollTimer);
    let tries = 0;
    feiyuPollTimer = window.setInterval(async () => {
      tries += 1;
      const ok = await checkFeiyuVoiceHealth();
      feiyuVoiceReady.value = ok;
      if (ok) {
        feiyuVoiceStarting.value = false;
        ttsStatusMsg.value = '🟢 本地 FeiyuVoice 语音服务已就绪！点击「试听」立即体验';
        if (feiyuPollTimer !== null) {
          window.clearInterval(feiyuPollTimer);
          feiyuPollTimer = null;
        }
      } else if (tries >= 35) {
        feiyuVoiceStarting.value = false;
        if (feiyuPollTimer !== null) {
          window.clearInterval(feiyuPollTimer);
          feiyuPollTimer = null;
        }
      }
    }, 1200);
  } catch (err) {
    feiyuVoiceStarting.value = false;
    ttsStatusMsg.value = `启动失败：${String(err)}`;
  }
}

async function handleResetPrompt() {
  await updateConfig({ aiSystemPrompt: DEFAULT_CONFIG.aiSystemPrompt });
  flashToast('已恢复大肥鱼默认搞怪人设');
}

async function handleClearAiHistory() {
  await clearAiHistory();
  flashToast('已清空近期聊天记忆');
}

async function copyText(text: string, label: string) {
  try {
    await navigator.clipboard.writeText(text);
    flashToast(`已复制${label}`);
  } catch {
    flashToast('复制失败，请手动选中复制');
  }
}

async function playAnimNow(name: string) {
  await dispatchReaction({
    kind: 'animation',
    animation: name,
    text: `正在表演：${name}`,
    durationMs: 7000,
  });
}

async function popMemeNow(name: string) {
  const meta = MEME_CATALOG.find((m) => m.name === name);
  await dispatchReaction({
    kind: 'meme',
    meme: name,
    text: meta?.caption ?? name,
    durationMs: 4500,
  });
}

function formatLogTime(ts: number): string {
  return new Date(ts).toTimeString().slice(0, 8);
}

const categoryTabs = computed(() => ['全部', ...LIFE_CATEGORIES.map((c) => c.id), '互动与事件']);

const filteredAnims = computed(() => {
  const q = animSearch.value.trim().toLowerCase();
  const all = manifest.value.webm;
  let pool = all;
  if (selectedCat.value !== '全部') {
    const cat = LIFE_CATEGORIES.find((c) => c.id === selectedCat.value);
    if (cat) {
      const set = new Set(cat.actions);
      pool = all.filter((name) => set.has(name));
    } else {
      const lifeSet = new Set(LIFE_CATEGORIES.flatMap((c) => c.actions));
      pool = all.filter((name) => !lifeSet.has(name));
    }
  }
  if (!q) return pool;
  return pool.filter((name) => name.toLowerCase().includes(q));
});

let tapTimes: number[] = [];
let cpsTimer: number | null = null;
let unsub: (() => void) | null = null;
let unsubCapture: (() => void) | null = null;
let unsubGamepad: (() => void) | null = null;
let unsubAiLog: (() => void) | null = null;
let unsubDouyinBridge: (() => void) | null = null;
let unsubTtsStatus: (() => void) | null = null;

function handleInputMonitor(ev: InputPayload) {
  if (ev.kind === 'key_down' || ev.kind === 'mouse_down' || ev.kind === 'pad_down') {
    const now = performance.now();
    tapTimes.push(now);
    tapTimes = tapTimes.filter((t) => t >= now - 1200);
    liveCps.value = Number((tapTimes.length / 1.2).toFixed(1));
  }
  if (ev.kind === 'key_down') {
    const side = ev.hand === 'left' ? '左手区' : ev.hand === 'right' ? '右手区' : '双手(空格)';
    const keyInfo = ev.label ? ` [${ev.label}]` : ' [隐私隐藏]';
    lastInputSummary.value = `⌨️ 键盘 · ${side}${keyInfo}`;
  } else if (ev.kind === 'pad_down') {
    gamepadConnected.value = true;
    const side = ev.hand === 'left' ? '左手区' : ev.hand === 'right' ? '右手区' : '双手';
    const padLabel = formatPadButtonLabel(ev.button, config.value.gamepadStyle || 'xbox');
    lastInputSummary.value = `🎮 手柄 · ${side} [${padLabel}]`;
  } else if (ev.kind === 'pad_axis' && ev.hand) {
    gamepadConnected.value = true;
    lastInputSummary.value = `🎮 手柄摇杆 · L(${(ev.lx ?? 0).toFixed(2)}, ${(ev.ly ?? 0).toFixed(2)})`;
  } else if (ev.kind === 'mouse_down') {
    lastInputSummary.value = `🖱️ 鼠标 · ${ev.button ?? 'left'} 键`;
  }
}

onMounted(async () => {
  const [cfg, man, capVis, padConn, logs, bridgeOpen, voiceOk] = await Promise.all([
    fetchConfig(),
    fetchAssetsManifest(),
    getLiveCaptureVisible(),
    fetchGamepadConnected(),
    fetchAiLogs(),
    getDouyinBridgeOpen(),
    checkFeiyuVoiceHealth(),
  ]);
  config.value = cfg;
  manifest.value = man;
  captureWindowOpen.value = capVis;
  gamepadConnected.value = padConn;
  aiLogs.value = logs;
  douyinBridgeOpen.value = bridgeOpen;
  feiyuVoiceReady.value = voiceOk;

  cpsTimer = window.setInterval(() => {
    const now = performance.now();
    tapTimes = tapTimes.filter((t) => t >= now - 1200);
    liveCps.value = Number((tapTimes.length / 1.2).toFixed(1));
  }, 250);

  unsub = subscribeRuntimeEvents({
    onConfig: (next) => {
      const activeTag = document.activeElement?.tagName;
      const editingText = activeTag === 'INPUT' || activeTag === 'TEXTAREA';
      const keepKey = !next.aiApiKey && config.value.aiApiKey ? config.value.aiApiKey : next.aiApiKey;
      const keepTtsKey = !next.ttsApiKey && config.value.ttsApiKey ? config.value.ttsApiKey : next.ttsApiKey;
      if (editingText) {
        config.value = {
          ...next,
          aiApiKey: config.value.aiApiKey,
          aiModel: config.value.aiModel,
          aiBaseUrl: config.value.aiBaseUrl,
          aiSystemPrompt: config.value.aiSystemPrompt,
          douyinRoomUrl: config.value.douyinRoomUrl,
          ttsGptsovitsUrl: config.value.ttsGptsovitsUrl,
          ttsRefAudio: config.value.ttsRefAudio,
          ttsRefText: config.value.ttsRefText,
          ttsApiUrl: config.value.ttsApiUrl,
          ttsApiKey: config.value.ttsApiKey,
          ttsApiModel: config.value.ttsApiModel,
          ttsApiVoice: config.value.ttsApiVoice,
        };
      } else {
        config.value = { ...next, aiApiKey: keepKey, ttsApiKey: keepTtsKey };
      }
    },
    onInput: handleInputMonitor,
  });
  unsubCapture = subscribeCaptureState((vis) => {
    captureWindowOpen.value = vis;
  });
  unsubGamepad = subscribeGamepadState((conn) => {
    gamepadConnected.value = conn;
  });
  unsubAiLog = subscribeAiLogs((log) => {
    aiLogs.value = [log, ...aiLogs.value.filter((x) => x.id !== log.id)].slice(0, 30);
  });
  unsubDouyinBridge = subscribeDouyinBridgeState((open) => {
    douyinBridgeOpen.value = open;
  });
  unsubTtsStatus = subscribeTtsStatus((st) => {
    ttsStatusMsg.value = st.message;
  });

  const refreshVoices = () => {
    localVoices.value = listLocalChineseVoices();
  };
  refreshVoices();
  if ('speechSynthesis' in window) {
    window.speechSynthesis.onvoiceschanged = refreshVoices;
  }
});

onBeforeUnmount(() => {
  unsub?.();
  unsubCapture?.();
  unsubGamepad?.();
  unsubAiLog?.();
  unsubDouyinBridge?.();
  unsubTtsStatus?.();
  if (cpsTimer !== null) window.clearInterval(cpsTimer);
  if (feiyuPollTimer !== null) window.clearInterval(feiyuPollTimer);
});
</script>

<template>
  <div class="dashboard">
    <header class="dash-header">
      <div class="brand">
        <img :src="bundledLogo" alt="logo" class="brand-logo" />
        <div>
          <h1>大肥鱼直播桌宠控制台</h1>
          <p class="subtitle">键鼠手柄映射 · 抖音直播绿幕 · DeepSeek 弹幕语音小助手</p>
        </div>
      </div>
      <div class="live-pills">
        <span class="pill">⚡ {{ liveCps.toFixed(1) }} 次/秒</span>
        <span class="pill" :class="{ online: gamepadConnected }">
          🎮 {{ gamepadConnected ? '手柄已连' : '无手柄' }}
        </span>
        <span class="pill" :class="{ online: douyinBridgeOpen }">
          💬 {{ douyinBridgeOpen ? '弹幕监听中' : '未监听弹幕' }}
        </span>
      </div>
    </header>

    <nav class="tab-bar">
      <button :class="{ active: activeTab === 'general' }" @click="activeTab = 'general'">
        🎹 外观与键鼠
      </button>
      <button :class="{ active: activeTab === 'live' }" @click="activeTab = 'live'">
        📺 抖音直播
      </button>
      <button :class="{ active: activeTab === 'ai' }" @click="activeTab = 'ai'">
        🤖 AI 弹幕语音
      </button>
      <button :class="{ active: activeTab === 'gallery' }" @click="activeTab = 'gallery'">
        🎬 动画与表情包
      </button>
    </nav>

    <div v-if="toastMsg" class="toast">{{ toastMsg }}</div>

    <main class="dash-body">
      <!-- TAB 1: 外观与键鼠 -->
      <section v-if="activeTab === 'general'" class="panel-grid">
        <div class="card full-span">
          <div class="card-title">
            敲击视觉形态（全局快捷键 {{ config.toggleShortcut || 'Ctrl+Q' }} 一键切换）
          </div>
          <div class="mode-cards">
            <button
              class="mode-card"
              :class="{ selected: config.keymapMode === 'layered' }"
              @click="updateConfig({ keymapMode: 'layered' })"
            >
              <div class="mode-name">🎹 Q 版大肥鱼桌台态</div>
              <div class="mode-desc">左右手同步拍打键盘/鼠标/手柄，带按键发光与字母飞出。</div>
            </button>
            <button
              class="mode-card"
              :class="{ selected: config.keymapMode === 'video_speed' }"
              @click="updateConfig({ keymapMode: 'video_speed' })"
            >
              <div class="mode-name">🔥 渐进冒火敲电脑态</div>
              <div class="mode-desc">随手速渐进：轻松 → 严肃 → 冒小火 → 头顶熊熊烈火狂敲。</div>
            </button>
          </div>
          <div class="monitor-strip">
            <span class="monitor-label">实时监听：</span>
            <span class="monitor-val">{{ lastInputSummary }}</span>
          </div>
        </div>

        <div class="card">
          <div class="card-title">键鼠与手柄映射</div>

          <label class="switch-row">
            <span>启用全局键盘映射</span>
            <input
              type="checkbox"
              :checked="config.keymapEnabled"
              @change="updateConfig({ keymapEnabled: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <label class="switch-row">
            <span>启用全局手柄映射（Xbox / PS / Switch）</span>
            <input
              type="checkbox"
              :checked="config.gamepadEnabled"
              @change="updateConfig({ gamepadEnabled: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <div v-if="config.gamepadEnabled" class="field-row">
            <label>手柄按键图标风格</label>
            <select
              class="text-input"
              :value="config.gamepadStyle || 'xbox'"
              @change="updateConfig({ gamepadStyle: ($event.target as HTMLSelectElement).value as GamepadStyle })"
            >
              <option value="xbox">Xbox（A / B / X / Y · LB / RB / LT / RT）</option>
              <option value="ps">PlayStation（✕ / ○ / □ / △ · L1 / R1 / L2 / R2）</option>
              <option value="switch">Switch（B / A / Y / X · L / R / ZL / ZR）</option>
            </select>
          </div>

          <label class="switch-row">
            <span>桌台水平镜像</span>
            <input
              type="checkbox"
              :checked="config.deskMirrored"
              @change="updateConfig({ deskMirrored: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <label class="switch-row">
            <span>显示实时手速 / 连击胶囊</span>
            <input
              type="checkbox"
              :checked="config.showCpsBadge"
              @change="updateConfig({ showCpsBadge: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <label class="switch-row">
            <span>直播隐私保护（隐藏真实键帽字母）</span>
            <input
              type="checkbox"
              :checked="config.privacyMode"
              @change="updateConfig({ privacyMode: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <div class="shortcut-row">
            <span>形态切换快捷键</span>
            <div class="shortcut-actions">
              <button
                class="shortcut-btn"
                :class="{ recording: recordingShortcut }"
                @click="recordingShortcut = !recordingShortcut"
                @keydown="onShortcutKeyDown"
              >
                {{ recordingShortcut ? '请按新组合键 (ESC取消)' : `⌨️ ${config.toggleShortcut || 'Ctrl+Q'}` }}
              </button>
              <button
                v-if="config.toggleShortcut !== 'Ctrl+Q'"
                class="reset-mini-btn"
                @click="updateConfig({ toggleShortcut: 'Ctrl+Q' })"
              >
                默认
              </button>
            </div>
          </div>

          <div class="threshold-box">
            <div class="threshold-head">
              <span>🔥 冒火速度阈值（字/秒）</span>
              <button class="reset-mini-btn" @click="resetThresholds">恢复默认</button>
            </div>
            <div class="slider-row compact">
              <div class="slider-head">
                <span>😤 严肃专注</span>
                <strong>≥ {{ thresholds[0].toFixed(1) }}</strong>
              </div>
              <input
                type="range"
                min="1.0"
                max="8.0"
                step="0.5"
                :value="thresholds[0]"
                @input="updateThreshold(0, Number(($event.target as HTMLInputElement).value))"
              />
            </div>
            <div class="slider-row compact">
              <div class="slider-head">
                <span>🔥 冒小火苗</span>
                <strong>≥ {{ thresholds[1].toFixed(1) }}</strong>
              </div>
              <input
                type="range"
                min="2.0"
                max="12.0"
                step="0.5"
                :value="thresholds[1]"
                @input="updateThreshold(1, Number(($event.target as HTMLInputElement).value))"
              />
            </div>
            <div class="slider-row compact">
              <div class="slider-head">
                <span>🌋 熊熊大火</span>
                <strong>≥ {{ thresholds[2].toFixed(1) }}</strong>
              </div>
              <input
                type="range"
                min="3.0"
                max="16.0"
                step="0.5"
                :value="thresholds[2]"
                @input="updateThreshold(2, Number(($event.target as HTMLInputElement).value))"
              />
            </div>
          </div>

          <div class="slider-row">
            <div class="slider-head">
              <span>停手切回日常延迟</span>
              <strong>{{ config.idleTimeoutSec.toFixed(1) }} 秒</strong>
            </div>
            <input
              type="range"
              min="1.5"
              max="20"
              step="0.5"
              :value="config.idleTimeoutSec"
              @input="updateConfig({ idleTimeoutSec: Number(($event.target as HTMLInputElement).value) })"
            />
          </div>
        </div>

        <div class="card">
          <div class="card-title">桌面外观与互动</div>

          <div class="slider-row">
            <div class="slider-head">
              <span>桌宠缩放比例</span>
              <strong>{{ Math.round(config.petScale * 100) }}%</strong>
            </div>
            <input
              type="range"
              min="0.6"
              max="1.5"
              step="0.05"
              :value="config.petScale"
              @input="updateConfig({ petScale: Number(($event.target as HTMLInputElement).value) })"
            />
          </div>

          <label class="switch-row">
            <span>窗口始终置顶</span>
            <input
              type="checkbox"
              :checked="config.alwaysOnTop"
              @change="updateConfig({ alwaysOnTop: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <label class="switch-row">
            <span>鼠标穿透（游戏防误触）</span>
            <input
              type="checkbox"
              :checked="config.clickThrough"
              @change="updateConfig({ clickThrough: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <label class="switch-row">
            <span>固定机位（禁止漫游走动）</span>
            <input
              type="checkbox"
              :checked="config.fixedPosition"
              @change="updateConfig({ fixedPosition: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <label class="switch-row">
            <span>日常自动弹随机表情包</span>
            <input
              type="checkbox"
              :checked="config.memeEnabled"
              @change="updateConfig({ memeEnabled: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <label class="switch-row">
            <span>点击大肥鱼音效</span>
            <input
              type="checkbox"
              :checked="config.clickSoundEnabled"
              @change="updateConfig({ clickSoundEnabled: ($event.target as HTMLInputElement).checked })"
            />
          </label>
        </div>
      </section>

      <!-- TAB 2: 抖音直播 -->
      <section v-if="activeTab === 'live'" class="panel-grid">
        <div class="card full-span">
          <div class="card-title">📺 抖音直播伴侣 · 绿幕捕获窗口</div>
          <div class="capture-action-row">
            <button
              class="primary-btn capture-toggle-btn"
              :class="{ active: captureWindowOpen }"
              @click="toggleCaptureWindow"
            >
              {{ captureWindowOpen ? '⏹ 关闭绿幕捕获窗口' : '📺 打开绿幕捕获窗口' }}
            </button>
            <span class="capture-status-pill" :class="{ open: captureWindowOpen }">
              {{ captureWindowOpen ? '● 捕获窗口运行中（请勿最小化）' : '○ 未开启' }}
            </span>
          </div>

          <div class="bg-swatch-row">
            <span class="swatch-label">抠像背景：</span>
            <button
              v-for="bg in CAPTURE_BG_OPTIONS"
              :key="bg.key"
              class="swatch-btn"
              :class="{ active: config.captureBg === bg.key }"
              @click="updateConfig({ captureBg: bg.key })"
            >
              <span class="swatch-dot" :style="{ backgroundColor: bg.hex }" />
              {{ bg.label }}
            </button>
          </div>

          <label class="switch-row">
            <span>
              隐藏本地桌面大肥鱼，仅保留直播捕获窗口
              <small>打游戏防遮挡；语音播报与弹幕回复照常生效</small>
            </span>
            <input
              type="checkbox"
              :checked="!config.desktopVisible"
              @change="updateConfig({ desktopVisible: !($event.target as HTMLInputElement).checked })"
            />
          </label>

          <ol class="guide-list">
            <li>点击上方打开捕获窗，在抖音直播伴侣选 <strong>添加素材 → 画面捕捉 → 窗口</strong>，选择 <strong>大肥鱼直播捕获窗口</strong>。</li>
            <li>选中图层开启右侧 <strong>绿幕抠像</strong> 选绿色，即可干净叠加到直播间画面中。</li>
          </ol>
        </div>

        <div class="card full-span">
          <div class="card-title">💬 内置抖音弹幕监听（只读 · 自动静音 · 免 F12）</div>
          <div class="test-dm-box">
            <input
              v-model="config.douyinRoomUrl"
              type="text"
              class="text-input msg-in"
              placeholder="填入抖音直播间号或链接（如 123456789 或 https://live.douyin.com/123456789）"
              @blur="saveCurrentConfig"
              @keydown.enter="toggleDouyinBridge"
            />
            <button
              class="primary-btn"
              :class="{ active: douyinBridgeOpen }"
              @click="toggleDouyinBridge"
            >
              {{ douyinBridgeOpen ? '⏹ 停止监听' : '🚀 启动弹幕监听' }}
            </button>
          </div>

          <label class="switch-row">
            <span>
              打开「绿幕捕获窗口」时自动启动弹幕监听
              <small>收到新弹幕后由 DeepSeek 生成回复，同步在大肥鱼头顶弹出气泡并朗读语音（不向公屏发弹幕，零风控）</small>
            </span>
            <input
              type="checkbox"
              :checked="config.douyinAutoBridge"
              @change="updateConfig({ douyinAutoBridge: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <details class="compact-details">
            <summary>其他平台（OBS / B站直播姬）透明浏览器源地址</summary>
            <div class="obs-inline">
              <code>{{ manifest.obsUrl }}</code>
              <button class="reset-mini-btn" @click="copyText(manifest.obsUrl, 'OBS 透明源地址')">复制</button>
            </div>
          </details>
        </div>
      </section>

      <!-- TAB 3: AI 弹幕与语音 -->
      <section v-if="activeTab === 'ai'" class="panel-grid">
        <div class="card">
          <div class="card-title">🤖 DeepSeek 弹幕回复</div>

          <label class="switch-row">
            <span>启用 AI 自动回复弹幕</span>
            <input
              type="checkbox"
              :checked="config.aiEnabled"
              @change="updateConfig({ aiEnabled: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <div class="field-row">
            <label>DeepSeek API Key（仅存本机）</label>
            <div class="key-input-wrap">
              <input
                v-model="config.aiApiKey"
                :type="showApiKey ? 'text' : 'password'"
                class="text-input"
                placeholder="输入 sk-..."
                @blur="saveCurrentConfig"
              />
              <button class="reset-mini-btn" @click="showApiKey = !showApiKey">
                {{ showApiKey ? '隐藏' : '显示' }}
              </button>
            </div>
          </div>

          <div class="field-row two-col">
            <div>
              <label>DeepSeek 模型</label>
              <select
                class="text-input"
                :value="config.aiModel || 'deepseek-flash'"
                @change="updateConfig({ aiModel: ($event.target as HTMLSelectElement).value })"
              >
                <option value="deepseek-flash">⚡ DeepSeek-V4.1-Flash（极速 · 约 1.2s · 推荐）</option>
                <option value="deepseek-v4-pro">🧠 DeepSeek-V4-Pro（旗舰最强 · 约 4s）</option>
                <option value="deepseek-chat">💬 deepseek-chat（旧版兼容）</option>
              </select>
            </div>
            <div>
              <label>回复冷却间隔：{{ config.aiCooldownSec }} 秒</label>
              <input
                type="range"
                min="2"
                max="30"
                step="1"
                :value="config.aiCooldownSec"
                @input="updateConfig({ aiCooldownSec: Number(($event.target as HTMLInputElement).value) })"
              />
            </div>
          </div>

          <div class="field-row">
            <div class="prompt-head">
              <label>大肥鱼人设提示词</label>
              <div class="prompt-btns">
                <button class="reset-mini-btn" @click="handleClearAiHistory">清空记忆</button>
                <button class="reset-mini-btn" @click="handleResetPrompt">恢复默认</button>
              </div>
            </div>
            <textarea
              v-model="config.aiSystemPrompt"
              class="prompt-area"
              rows="5"
              @blur="saveCurrentConfig"
            />
          </div>
        </div>

        <div class="card">
          <div class="card-title">🎙️ 大肥鱼语音播报（走桌面音频 · 气泡随语音同步生灭）</div>

          <div class="capture-action-row">
            <label class="switch-inline">
              <input
                type="checkbox"
                :checked="config.ttsEnabled"
                @change="updateConfig({ ttsEnabled: ($event.target as HTMLInputElement).checked })"
              />
              <span>开启语音播报（语音结束自动关闭聊天框）</span>
            </label>
            <button class="primary-btn" @click="handleTestTts">🔊 试听</button>
          </div>
          <div v-if="ttsStatusMsg" class="tts-hint">{{ ttsStatusMsg }}</div>

          <div class="field-row">
            <label>语音引擎</label>
            <select
              class="text-input"
              :value="config.ttsProvider || 'browser_anime'"
              @change="updateConfig({ ttsProvider: ($event.target as HTMLSelectElement).value as TtsProvider })"
            >
              <option value="browser_anime">⚡ 内置二次元少女调音（免部署，0 显存 · 默认）</option>
              <option value="feiyu_voice">🐋 本地 FeiyuVoice CosyVoice3（大肥鱼官方开源微调声库）</option>
              <option value="openai_tts">☁️ 云端神经语音（硅基流动 CosyVoice2 / OpenAI TTS）</option>
              <option value="gptsovits">🎛️ 本地 GPT-SoVITS v2（自定义干声）</option>
            </select>
          </div>

          <div class="tts-sliders">
            <div class="slider-row compact">
              <div class="slider-head">
                <span>音量</span>
                <strong>{{ Math.round(config.ttsVolume * 100) }}%</strong>
              </div>
              <input
                type="range"
                min="0.1"
                max="1.0"
                step="0.05"
                :value="config.ttsVolume"
                @input="updateConfig({ ttsVolume: Number(($event.target as HTMLInputElement).value) })"
              />
            </div>
            <div class="slider-row compact">
              <div class="slider-head">
                <span>语速</span>
                <strong>{{ config.ttsRate.toFixed(2) }}x</strong>
              </div>
              <input
                type="range"
                min="0.75"
                max="1.5"
                step="0.05"
                :value="config.ttsRate"
                @input="updateConfig({ ttsRate: Number(($event.target as HTMLInputElement).value) })"
              />
            </div>
            <div v-if="config.ttsProvider === 'browser_anime'" class="slider-row compact">
              <div class="slider-head">
                <span>二次元音调</span>
                <strong>{{ config.ttsPitch.toFixed(2) }}</strong>
              </div>
              <input
                type="range"
                min="0.8"
                max="1.7"
                step="0.04"
                :value="config.ttsPitch"
                @input="updateConfig({ ttsPitch: Number(($event.target as HTMLInputElement).value) })"
              />
            </div>
          </div>

          <div v-if="config.ttsProvider === 'browser_anime' && localVoices.length > 0" class="field-row">
            <label>系统声线</label>
            <select
              class="text-input"
              :value="config.ttsBrowserVoice"
              @change="updateConfig({ ttsBrowserVoice: ($event.target as HTMLSelectElement).value })"
            >
              <option value="">自动优选中文女声</option>
              <option v-for="v in localVoices" :key="v" :value="v">{{ v }}</option>
            </select>
          </div>

          <div v-if="config.ttsProvider === 'feiyu_voice'" class="tts-subbox">
            <div class="field-row">
              <label>大肥鱼声线风格（Esmerubphire/FeiyuVoice-CosyVoice3）</label>
              <div class="cat-chips">
                <button
                  class="chip"
                  :class="{ active: (config.ttsFeiyuStyle || 'cute') === 'cute' }"
                  @click="updateConfig({ ttsFeiyuStyle: 'cute' })"
                >
                  ✨ 活泼可爱（cute · 默认）
                </button>
                <button
                  class="chip"
                  :class="{ active: config.ttsFeiyuStyle === 'gentle' }"
                  @click="updateConfig({ ttsFeiyuStyle: 'gentle' })"
                >
                  🌙 温柔轻声（gentle）
                </button>
              </div>
            </div>
            <div class="field-row">
              <label>本地语音服务地址</label>
              <div class="key-input-wrap">
                <input
                  v-model="config.ttsFeiyuUrl"
                  type="text"
                  class="text-input"
                  placeholder="http://127.0.0.1:9880/tts"
                  @blur="saveCurrentConfig"
                />
                <button
                  class="primary-btn"
                  :class="{ active: feiyuVoiceReady }"
                  @click="handleStartFeiyuService"
                >
                  {{ feiyuVoiceReady ? '🟢 已就绪' : feiyuVoiceStarting ? '🟡 加载中...' : '🚀 启动语音服务' }}
                </button>
              </div>
            </div>
          </div>

          <div v-if="config.ttsProvider === 'gptsovits'" class="tts-subbox">
            <div class="field-row">
              <label>GPT-SoVITS v2 接口地址</label>
              <input
                v-model="config.ttsGptsovitsUrl"
                type="text"
                class="text-input"
                placeholder="http://127.0.0.1:9880/tts"
                @blur="saveCurrentConfig"
              />
            </div>
            <div class="field-row">
              <label>大肥鱼参考干声路径（.wav）</label>
              <input
                v-model="config.ttsRefAudio"
                type="text"
                class="text-input"
                placeholder="例如：D:\GPT-SoVITS\ref\dafeiyu.wav"
                @blur="saveCurrentConfig"
              />
            </div>
            <div class="field-row">
              <label>参考干声台词（prompt_text）</label>
              <input
                v-model="config.ttsRefText"
                type="text"
                class="text-input"
                placeholder="填写该音频对应的中文台词"
                @blur="saveCurrentConfig"
              />
            </div>
          </div>

          <div v-if="config.ttsProvider === 'openai_tts'" class="tts-subbox">
            <div class="field-row">
              <label>云端 TTS 地址</label>
              <input
                v-model="config.ttsApiUrl"
                type="text"
                class="text-input"
                placeholder="https://api.siliconflow.cn/v1/audio/speech"
                @blur="saveCurrentConfig"
              />
            </div>
            <div class="field-row">
              <label>TTS API Key</label>
              <div class="key-input-wrap">
                <input
                  v-model="config.ttsApiKey"
                  :type="showTtsKey ? 'text' : 'password'"
                  class="text-input"
                  placeholder="输入 Key"
                  @blur="saveCurrentConfig"
                />
                <button class="reset-mini-btn" @click="showTtsKey = !showTtsKey">
                  {{ showTtsKey ? '隐藏' : '显示' }}
                </button>
              </div>
            </div>
            <div class="field-row two-col">
              <div>
                <label>模型</label>
                <input
                  v-model="config.ttsApiModel"
                  type="text"
                  class="text-input"
                  placeholder="FunAudioLLM/CosyVoice2-0.5B"
                  @blur="saveCurrentConfig"
                />
              </div>
              <div>
                <label>音色 ID</label>
                <input
                  v-model="config.ttsApiVoice"
                  type="text"
                  class="text-input"
                  placeholder="FunAudioLLM/CosyVoice2-0.5B:anna"
                  @blur="saveCurrentConfig"
                />
              </div>
            </div>
          </div>
        </div>

        <div class="card full-span">
          <div class="card-title">💬 大肥鱼头顶聊天框样式（桌面与绿幕直播窗口同步生效）</div>
          <div class="bubble-custom-grid">
            <div class="bubble-custom-controls">
              <div class="slider-row compact">
                <div class="slider-head">
                  <span>聊天框字体大小</span>
                  <strong>{{ config.bubbleFontSize || 19 }} px</strong>
                </div>
                <input
                  type="range"
                  min="14"
                  max="28"
                  step="1"
                  :value="config.bubbleFontSize || 19"
                  @input="updateConfig({ bubbleFontSize: Number(($event.target as HTMLInputElement).value) })"
                />
              </div>

              <div class="field-row">
                <label>气泡主题样式</label>
                <div class="cat-chips">
                  <button
                    v-for="opt in BUBBLE_STYLE_OPTIONS"
                    :key="opt.key"
                    class="chip"
                    :class="{ active: (config.bubbleStyle || 'classic') === opt.key }"
                    @click="updateConfig({ bubbleStyle: opt.key })"
                  >
                    {{ opt.label }}
                  </button>
                </div>
              </div>
            </div>

            <div class="bubble-preview-stage">
              <div
                class="bubble-preview"
                :class="`preview-${config.bubbleStyle || 'classic'}`"
                :style="{ fontSize: `${config.bubbleFontSize || 19}px` }"
              >
                @老铁：主播这波操作稳了，本鲸先喝口海水压压惊！
              </div>
            </div>
          </div>
        </div>

        <div class="card full-span">
          <div class="card-title">⚡ 模拟弹幕测试 & 回复记录</div>
          <div class="test-dm-box">
            <input v-model="testDanmakuUser" type="text" class="text-input user-in" placeholder="观众昵称" />
            <input
              v-model="testDanmakuText"
              type="text"
              class="text-input msg-in"
              placeholder="输入一句测试弹幕，验证头顶气泡与语音同步生灭..."
              @keydown.enter="handleSendTestDanmaku"
            />
            <button class="primary-btn" :disabled="sendingTestDanmaku" @click="handleSendTestDanmaku">
              {{ sendingTestDanmaku ? '思考中...' : '发送测试' }}
            </button>
          </div>

          <div class="ai-log-list">
            <div v-if="aiLogs.length === 0" class="ai-log-empty">
              暂无记录。点击「发送测试」即可立即验收大肥鱼头顶气泡与语音同步播报效果！
            </div>
            <div v-for="item in aiLogs" :key="item.id" class="ai-log-item" :class="item.status">
              <div class="ai-log-meta">
                <span class="ai-log-user">💬 {{ item.user }}：{{ item.danmaku }}</span>
                <span class="ai-log-time">{{ formatLogTime(item.ts) }}</span>
              </div>
              <div v-if="item.status === 'ok'" class="ai-log-reply">
                🐳 大肥鱼：{{ item.reply }}
                <span v-if="item.meme" class="ai-meme-tag">{{ item.meme }}</span>
              </div>
              <div v-else class="ai-log-err">⚠️ {{ item.error || '回复失败' }}</div>
            </div>
          </div>
        </div>
      </section>

      <!-- TAB 4: 动画与表情包 -->
      <section v-if="activeTab === 'gallery'" class="card">
        <div class="gallery-switch">
          <button
            class="chip"
            :class="{ active: galleryView === 'animations' }"
            @click="galleryView = 'animations'"
          >
            🎬 动画点播 ({{ manifest.webm.length }})
          </button>
          <button
            class="chip"
            :class="{ active: galleryView === 'memes' }"
            @click="galleryView = 'memes'"
          >
            🐳 表情包图库 ({{ manifest.memes.length }})
          </button>
        </div>

        <template v-if="galleryView === 'animations'">
          <div class="toolbar">
            <input
              v-model="animSearch"
              type="text"
              class="search-input"
              placeholder="搜索大肥鱼动画（如：写代码、烟花、吃白饭、跳舞…）"
            />
            <div class="cat-chips">
              <button
                v-for="cat in categoryTabs"
                :key="cat"
                class="chip"
                :class="{ active: selectedCat === cat }"
                @click="selectedCat = cat"
              >
                {{ cat }}
              </button>
            </div>
          </div>
          <div class="anim-grid">
            <button v-for="name in filteredAnims" :key="name" class="anim-card" @click="playAnimNow(name)">
              <span class="play-badge">▶</span>
              <span class="anim-name">{{ name }}</span>
            </button>
          </div>
        </template>

        <div v-else class="meme-grid">
          <button v-for="name in manifest.memes" :key="name" class="meme-card" @click="popMemeNow(name)">
            <img
              :src="buildAssetUrl(manifest.assetsBaseUrl, 'memes', `${name}.png`)"
              :alt="name"
              loading="lazy"
            />
            <span>{{ name }}</span>
          </button>
        </div>
      </section>
    </main>
  </div>
</template>

<style scoped>
.dashboard {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  background: radial-gradient(circle at top right, #1b3668 0%, #0d1933 58%, #091225 100%);
  color: #eaf4ff;
  font-family: 'Microsoft YaHei UI', 'PingFang SC', system-ui, sans-serif;
}

.dash-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 14px 22px;
  border-bottom: 1px solid rgba(120, 185, 255, 0.2);
  background: rgba(11, 22, 46, 0.72);
}

.brand {
  display: flex;
  align-items: center;
  gap: 12px;
}

.brand-logo {
  width: 40px;
  height: 40px;
  border-radius: 12px;
  background: rgba(255, 255, 255, 0.1);
  padding: 3px;
}

.brand h1 {
  font-size: 17px;
  font-weight: 700;
}

.subtitle {
  font-size: 12px;
  color: #9dc2f0;
  margin-top: 2px;
}

.live-pills {
  display: flex;
  gap: 8px;
}

.pill {
  padding: 4px 11px;
  border-radius: 999px;
  font-size: 12px;
  background: rgba(34, 62, 114, 0.7);
  border: 1px solid rgba(115, 184, 255, 0.35);
}

.pill.online {
  background: rgba(20, 110, 102, 0.72);
  border-color: #4ef2c9;
  color: #ccfff1;
}

.tab-bar {
  display: flex;
  gap: 8px;
  padding: 10px 22px;
  background: rgba(10, 20, 42, 0.55);
  border-bottom: 1px solid rgba(120, 185, 255, 0.16);
}

.tab-bar button {
  padding: 8px 15px;
  border-radius: 10px;
  border: 1px solid transparent;
  background: transparent;
  color: #a8c7ee;
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
  transition: all 140ms ease;
}

.tab-bar button:hover {
  background: rgba(88, 158, 255, 0.15);
  color: #ffffff;
}

.tab-bar button.active {
  background: linear-gradient(135deg, #2d6ce0, #38a8ff);
  color: #ffffff;
  box-shadow: 0 4px 14px rgba(56, 168, 255, 0.35);
}

.toast {
  position: fixed;
  top: 68px;
  right: 24px;
  z-index: 50;
  padding: 8px 16px;
  border-radius: 10px;
  background: #23b996;
  color: #06211a;
  font-weight: 700;
  font-size: 13px;
  box-shadow: 0 8px 20px rgba(0, 0, 0, 0.35);
}

.dash-body {
  flex: 1;
  overflow-y: auto;
  padding: 16px 22px 24px;
}

.panel-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 14px;
}

.card {
  background: rgba(20, 38, 76, 0.65);
  border: 1px solid rgba(120, 188, 255, 0.24);
  border-radius: 16px;
  padding: 15px 18px;
  backdrop-filter: blur(8px);
}

.full-span {
  grid-column: 1 / -1;
}

.card-title {
  font-size: 14px;
  font-weight: 700;
  color: #88d4ff;
  margin-bottom: 11px;
}

.mode-cards {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
}

.mode-card {
  text-align: left;
  padding: 12px 14px;
  border-radius: 13px;
  border: 2px solid rgba(120, 186, 255, 0.22);
  background: rgba(13, 27, 56, 0.72);
  color: #eaf4ff;
  cursor: pointer;
  transition: all 140ms ease;
}

.mode-card:hover {
  border-color: rgba(110, 200, 255, 0.65);
}

.mode-card.selected {
  border-color: #5ee2ff;
  background: linear-gradient(145deg, rgba(35, 79, 158, 0.72), rgba(24, 52, 108, 0.86));
}

.mode-name {
  font-size: 14px;
  font-weight: 700;
  margin-bottom: 4px;
}

.mode-desc {
  font-size: 12px;
  line-height: 1.4;
  color: #b4d1f5;
}

.monitor-strip {
  margin-top: 10px;
  padding: 7px 12px;
  border-radius: 10px;
  background: rgba(9, 20, 42, 0.68);
  font-size: 12px;
  display: flex;
  gap: 8px;
  align-items: center;
}

.monitor-label {
  color: #84b4ea;
}

.monitor-val {
  color: #79f0ff;
  font-weight: 600;
}

.switch-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 0;
  border-bottom: 1px solid rgba(120, 185, 255, 0.12);
  font-size: 13px;
  cursor: pointer;
}

.switch-row small {
  display: block;
  font-size: 11px;
  color: #93b7e3;
  margin-top: 2px;
}

.switch-row input[type='checkbox'],
.switch-inline input[type='checkbox'] {
  width: 17px;
  height: 17px;
  accent-color: #46c8ff;
  cursor: pointer;
}

.switch-inline {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
  cursor: pointer;
}

.slider-row {
  padding: 9px 0;
  border-bottom: 1px solid rgba(120, 185, 255, 0.12);
}

.slider-row.compact {
  padding: 5px 0;
  border-bottom: none;
}

.slider-head {
  display: flex;
  justify-content: space-between;
  font-size: 12px;
  margin-bottom: 4px;
}

input[type='range'] {
  width: 100%;
  accent-color: #46c8ff;
}

.shortcut-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 9px 0;
  border-bottom: 1px solid rgba(120, 185, 255, 0.12);
  font-size: 13px;
}

.shortcut-actions {
  display: flex;
  align-items: center;
  gap: 6px;
}

.shortcut-btn {
  padding: 5px 11px;
  border-radius: 9px;
  border: 1.5px solid rgba(114, 200, 255, 0.55);
  background: rgba(12, 26, 56, 0.85);
  color: #7eeeff;
  font-size: 12px;
  font-weight: 700;
  cursor: pointer;
}

.shortcut-btn.recording {
  border-color: #ffd56b;
  background: rgba(74, 48, 14, 0.88);
  color: #fff0ad;
}

.reset-mini-btn {
  padding: 4px 9px;
  border-radius: 8px;
  border: 1px solid rgba(120, 185, 255, 0.32);
  background: rgba(24, 46, 88, 0.72);
  color: #b7d7fb;
  font-size: 11px;
  cursor: pointer;
}

.reset-mini-btn:hover {
  border-color: #6ce3ff;
  color: #ffffff;
}

.threshold-box {
  margin-top: 8px;
  padding: 9px 12px;
  border-radius: 12px;
  background: rgba(11, 23, 48, 0.6);
  border: 1px solid rgba(120, 185, 255, 0.2);
}

.threshold-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 12px;
  font-weight: 700;
  color: #ffd37a;
  margin-bottom: 4px;
}

.field-row {
  padding: 7px 0;
  display: flex;
  flex-direction: column;
  gap: 5px;
  font-size: 12px;
  color: #b7d7fb;
}

.field-row.two-col {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
}

.key-input-wrap {
  display: flex;
  gap: 6px;
}

.text-input,
.prompt-area,
.search-input {
  width: 100%;
  padding: 7px 10px;
  border-radius: 9px;
  border: 1px solid rgba(120, 186, 255, 0.35);
  background: rgba(10, 21, 46, 0.85);
  color: #eaf5ff;
  font-size: 12px;
  font-family: inherit;
}

.prompt-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.prompt-btns {
  display: flex;
  gap: 6px;
}

.prompt-area {
  resize: vertical;
  line-height: 1.5;
}

.capture-action-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 10px;
  margin-bottom: 10px;
}

.primary-btn {
  padding: 8px 15px;
  border-radius: 10px;
  border: none;
  font-size: 12px;
  font-weight: 700;
  cursor: pointer;
  background: linear-gradient(135deg, #2d8eff, #53d9ff);
  color: #071936;
}

.primary-btn.active {
  background: linear-gradient(135deg, #ff6b6b, #ff965a);
  color: #2c0808;
}

.capture-status-pill {
  padding: 5px 12px;
  border-radius: 999px;
  font-size: 12px;
  background: rgba(20, 38, 76, 0.78);
  border: 1px solid rgba(120, 186, 255, 0.3);
  color: #9ec0ea;
}

.capture-status-pill.open {
  background: rgba(16, 108, 72, 0.72);
  border-color: #4ef2a8;
  color: #d6ffec;
  font-weight: 600;
}

.bg-swatch-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  margin-bottom: 10px;
}

.swatch-label {
  font-size: 12px;
  color: #9ec0ea;
}

.swatch-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 5px 10px;
  border-radius: 9px;
  border: 1.5px solid rgba(120, 186, 255, 0.25);
  background: rgba(13, 27, 56, 0.78);
  color: #d6e9ff;
  font-size: 12px;
  cursor: pointer;
}

.swatch-btn.active {
  border-color: #5ee2ff;
  background: rgba(34, 78, 152, 0.8);
  color: #ffffff;
  font-weight: 700;
}

.swatch-dot {
  width: 10px;
  height: 10px;
  border-radius: 50%;
  border: 1px solid rgba(255, 255, 255, 0.7);
}

.guide-list {
  margin-top: 8px;
  padding-left: 18px;
  font-size: 12px;
  line-height: 1.7;
  color: #bdd8f8;
}

.compact-details {
  margin-top: 10px;
  padding-top: 8px;
  border-top: 1px dashed rgba(120, 186, 255, 0.22);
}

.compact-details summary {
  font-size: 12px;
  color: #8eb8e8;
  cursor: pointer;
}

.obs-inline {
  margin-top: 8px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 7px 10px;
  border-radius: 9px;
  background: rgba(9, 18, 38, 0.85);
}

.obs-inline code {
  font-size: 12px;
  color: #76eeff;
}

.tts-hint {
  margin-bottom: 8px;
  padding: 6px 10px;
  border-radius: 9px;
  background: rgba(9, 20, 42, 0.68);
  font-size: 12px;
  color: #79f0ff;
}

.tts-sliders {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px;
  margin-top: 4px;
}

.tts-subbox {
  margin-top: 6px;
  padding: 8px 10px;
  border-radius: 10px;
  background: rgba(9, 20, 42, 0.58);
  border: 1px solid rgba(120, 186, 255, 0.2);
}

.test-dm-box {
  display: flex;
  gap: 8px;
  margin-bottom: 10px;
}

.test-dm-box .user-in {
  width: 110px;
  flex-shrink: 0;
}

.test-dm-box .msg-in {
  flex: 1;
}

.ai-log-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  max-height: 240px;
  overflow-y: auto;
}

.ai-log-empty {
  padding: 16px;
  text-align: center;
  font-size: 12px;
  color: #8ab0de;
  border: 1px dashed rgba(120, 186, 255, 0.25);
  border-radius: 10px;
}

.ai-log-item {
  padding: 8px 11px;
  border-radius: 10px;
  background: rgba(10, 22, 48, 0.78);
  border: 1px solid rgba(120, 186, 255, 0.24);
  font-size: 12px;
}

.ai-log-item.error {
  border-color: rgba(255, 118, 118, 0.5);
}

.ai-log-meta {
  display: flex;
  justify-content: space-between;
  font-size: 11px;
  color: #9ec4ee;
  margin-bottom: 4px;
}

.ai-log-reply {
  color: #79f2ff;
  font-weight: 600;
}

.ai-meme-tag {
  margin-left: 6px;
  padding: 1px 6px;
  border-radius: 999px;
  font-size: 10px;
  background: rgba(88, 178, 255, 0.22);
  color: #c9ecff;
}

.ai-log-err {
  color: #ff9c9c;
  font-size: 11px;
}

.gallery-switch {
  display: flex;
  gap: 8px;
  margin-bottom: 12px;
}

.toolbar {
  display: flex;
  flex-direction: column;
  gap: 10px;
  margin-bottom: 12px;
}

.cat-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.chip {
  padding: 5px 12px;
  border-radius: 999px;
  border: 1px solid rgba(120, 186, 255, 0.3);
  background: rgba(16, 33, 68, 0.7);
  color: #bed7f7;
  font-size: 12px;
  cursor: pointer;
}

.chip.active {
  background: #3aa0ff;
  color: #071936;
  border-color: #7ee8ff;
  font-weight: 700;
}

.anim-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(170px, 1fr));
  gap: 8px;
}

.anim-card {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 11px;
  border-radius: 10px;
  border: 1px solid rgba(120, 186, 255, 0.22);
  background: rgba(13, 28, 58, 0.72);
  color: #e6f3ff;
  font-size: 12px;
  text-align: left;
  cursor: pointer;
}

.bubble-custom-grid {
  display: grid;
  grid-template-columns: 1.25fr 1fr;
  gap: 14px;
  align-items: center;
}

.bubble-custom-controls {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.bubble-preview-stage {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 92px;
  padding: 14px;
  border-radius: 12px;
  background: rgba(8, 18, 40, 0.65);
  border: 1px dashed rgba(120, 186, 255, 0.28);
}

.bubble-preview {
  max-width: 100%;
  padding: 10px 14px;
  border-radius: 16px;
  font-weight: 900;
  line-height: 1.32;
  word-break: break-word;
  transition: all 140ms ease;
}

.bubble-preview.preview-classic {
  background: #ffffff;
  border: 3px solid #38b6ff;
  color: #0b1936;
}

.bubble-preview.preview-neon_ocean {
  background: #0d1c3c;
  border: 3px solid #5ae8ff;
  color: #f0faff;
}

.bubble-preview.preview-cream_cute {
  background: #fff9f2;
  border: 3px solid #ff9ec4;
  border-radius: 22px;
  color: #4f2a3d;
}

.bubble-preview.preview-comic_pop {
  background: #fff8d6;
  border: 3px solid #121826;
  border-radius: 12px;
  box-shadow: 4px 4px 0 #121826;
  color: #121826;
}

.bubble-preview.preview-minimal_dark {
  background: #141822;
  border: 2px solid #88b8ff;
  border-radius: 10px;
  color: #ffffff;
}

.anim-card:hover {
  border-color: #6ce3ff;
  background: rgba(42, 92, 184, 0.45);
}

.play-badge {
  color: #6ce3ff;
  font-size: 10px;
}

.anim-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.meme-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(120px, 1fr));
  gap: 10px;
}

.meme-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  padding: 10px 8px;
  border-radius: 12px;
  border: 1px solid rgba(120, 186, 255, 0.24);
  background: rgba(13, 28, 58, 0.72);
  color: #e6f3ff;
  font-size: 11px;
  cursor: pointer;
}

.meme-card:hover {
  border-color: #6ce3ff;
}

.meme-card img {
  width: 74px;
  height: 74px;
  object-fit: contain;
}
</style>
