<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import {
  buildAssetUrl,
  dispatchReaction,
  fetchAssetsManifest,
  fetchConfig,
  fetchObsClientCount,
  getLiveCaptureVisible,
  persistConfig,
  setLiveCaptureVisible,
  subscribeCaptureState,
  subscribeRuntimeEvents,
} from '../core/bridge';
import {
  LIFE_CATEGORIES,
  LIVE_REACTION_PRESETS,
  MEME_CATALOG,
} from '../data/dshCatalog';
import {
  DEFAULT_CONFIG,
  type AppConfig,
  type AssetManifest,
  type InputPayload,
  type ReactionPayload,
} from '../types';
import bundledLogo from '../assets/logo.png';

const activeTab = ref<'general' | 'obs' | 'animations' | 'memes'>('general');
const config = ref<AppConfig>({ ...DEFAULT_CONFIG });
const manifest = ref<AssetManifest>({
  webm: [],
  memes: [],
  keymapFiles: [],
  obsUrl: 'http://127.0.0.1:19800/obs',
  assetsBaseUrl: 'http://127.0.0.1:19800/assets',
});
const obsClients = ref(0);
const captureWindowOpen = ref(false);
const lastInputSummary = ref('等待键盘或鼠标输入...');

const CAPTURE_BG_OPTIONS = [
  { key: 'green' as const, label: '🟢 绿幕 #00FF00（推荐）', hex: '#00FF00' },
  { key: 'magenta' as const, label: '🟣 品红 #FF00FF（备选）', hex: '#FF00FF' },
  { key: 'blue' as const, label: '🔵 蓝幕 #0047BB', hex: '#0047BB' },
  { key: 'black' as const, label: '⚫ 纯黑 #000000', hex: '#000000' },
];

async function toggleCaptureWindow() {
  const next = !captureWindowOpen.value;
  captureWindowOpen.value = next;
  await setLiveCaptureVisible(next);
}
const liveCps = ref(0);
const copiedToast = ref('');
const animSearch = ref('');
const selectedCat = ref('全部');
const recordingShortcut = ref(false);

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

  // Require at least one modifier for normal letters/digits so typing doesn't accidentally toggle!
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
  copiedToast.value = `切换形态快捷键已更新为 ${formatted}`;
  window.setTimeout(() => {
    copiedToast.value = '';
  }, 2200);
}

async function updateThreshold(idx: 0 | 1 | 2, val: number) {
  const next: [number, number, number] = [...thresholds.value];
  next[idx] = Number(val.toFixed(1));
  // Enforce strict ascending order with >= 0.5 gap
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

let tapTimes: number[] = [];
let cpsTimer: number | null = null;
let unsub: (() => void) | null = null;
let unsubCapture: (() => void) | null = null;

const logoUrl = computed(() => bundledLogo);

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

const apiCurlExample = computed(
  () =>
    `curl -X POST http://127.0.0.1:${config.value.obsPort}/api/event \\\n  -H "Content-Type: application/json" \\\n  -d '{"kind":"gift","animation":"余额-钱袋满溢","meme":"厉害了我的鲸","text":"谢谢老板送的大火箭！"}'`
);

async function updateConfig(patch: Partial<AppConfig>) {
  const next: AppConfig = { ...config.value, ...patch };
  config.value = next;
  await persistConfig(next);
}

async function copyText(text: string, label: string) {
  try {
    await navigator.clipboard.writeText(text);
    copiedToast.value = `已复制${label}！`;
    window.setTimeout(() => {
      copiedToast.value = '';
    }, 2200);
  } catch {
    copiedToast.value = '复制失败，请手动选中复制';
  }
}

async function playAnimNow(name: string) {
  await dispatchReaction({
    kind: 'animation',
    animation: name,
    text: `正在表演：${name}`,
    durationMs: 8000,
  });
}

async function popMemeNow(name: string) {
  const meta = MEME_CATALOG.find((m) => m.name === name);
  await dispatchReaction({
    kind: 'meme',
    meme: name,
    text: meta?.caption ?? name,
    durationMs: 4800,
  });
}

async function sendLivePreset(payload: ReactionPayload) {
  await dispatchReaction(payload);
}

function handleInputMonitor(ev: InputPayload) {
  if (ev.kind === 'key_down' || ev.kind === 'mouse_down') {
    const now = performance.now();
    tapTimes.push(now);
    tapTimes = tapTimes.filter((t) => t >= now - 1200);
    liveCps.value = Number((tapTimes.length / 1.2).toFixed(1));
  }
  if (ev.kind === 'key_down') {
    const side = ev.hand === 'left' ? '左手区' : ev.hand === 'right' ? '右手区' : '双手(空格)';
    const keyInfo = ev.label ? ` [${ev.label}]` : ' [隐私保护已隐藏字符]';
    lastInputSummary.value = `⌨️ 键盘按下 · ${side}${keyInfo}`;
  } else if (ev.kind === 'mouse_down') {
    lastInputSummary.value = `🖱️ 鼠标点击 · ${ev.button ?? 'left'} 键`;
  } else if (ev.kind === 'mouse_wheel') {
    lastInputSummary.value = `🖱️ 鼠标滚轮 · ${ev.wheel && ev.wheel > 0 ? '向上' : '向下'}`;
  }
}

onMounted(async () => {
  const [cfg, man, count, capVis] = await Promise.all([
    fetchConfig(),
    fetchAssetsManifest(),
    fetchObsClientCount(),
    getLiveCaptureVisible(),
  ]);
  config.value = cfg;
  manifest.value = man;
  obsClients.value = count;
  captureWindowOpen.value = capVis;

  cpsTimer = window.setInterval(() => {
    const now = performance.now();
    tapTimes = tapTimes.filter((t) => t >= now - 1200);
    liveCps.value = Number((tapTimes.length / 1.2).toFixed(1));
  }, 250);

  unsub = subscribeRuntimeEvents({
    onConfig: (next) => {
      config.value = next;
    },
    onInput: handleInputMonitor,
    onStats: (c) => {
      obsClients.value = c;
    },
  });
  unsubCapture = subscribeCaptureState((vis) => {
    captureWindowOpen.value = vis;
  });
});

onBeforeUnmount(() => {
  unsub?.();
  unsubCapture?.();
  if (cpsTimer !== null) window.clearInterval(cpsTimer);
});
</script>

<template>
  <div class="dashboard">
    <!-- Top Header -->
    <header class="dash-header">
      <div class="brand">
        <img :src="logoUrl" alt="logo" class="brand-logo" />
        <div>
          <h1>大肥鱼键鼠桌宠控制台</h1>
          <p class="subtitle">dsh-pet 透明生活流 × BongoCat 全局键鼠映射 × OBS 直播透明源</p>
        </div>
      </div>
      <div class="live-pills">
        <span class="pill">⚡ 手速 {{ liveCps.toFixed(1) }} 次/秒</span>
        <span class="pill" :class="{ online: obsClients > 0 }">
          🎥 OBS 连接数：{{ obsClients }}
        </span>
      </div>
    </header>

    <!-- Navigation Tabs -->
    <nav class="tab-bar">
      <button :class="{ active: activeTab === 'general' }" @click="activeTab = 'general'">
        🎹 键鼠映射与外观
      </button>
      <button :class="{ active: activeTab === 'obs' }" @click="activeTab = 'obs'">
        🎥 直播间接入 (抖音 / OBS)
      </button>
      <button :class="{ active: activeTab === 'animations' }" @click="activeTab = 'animations'">
        🎬 动画点播 ({{ manifest.webm.length }})
      </button>
      <button :class="{ active: activeTab === 'memes' }" @click="activeTab = 'memes'">
        🐳 表情包图库 ({{ manifest.memes.length }})
      </button>
    </nav>

    <div v-if="copiedToast" class="toast">{{ copiedToast }}</div>

    <!-- Main Scrollable Body -->
    <main class="dash-body">
      <!-- TAB 1: General & Keymap -->
      <section v-if="activeTab === 'general'" class="panel-grid">
        <div class="card full-span">
          <div class="card-title">
            键鼠映射视觉模式（全局快捷键 {{ config.toggleShortcut || 'Ctrl+Q' }} 随时切换，鼠标点击不会误切）
          </div>
          <div class="mode-cards">
            <button
              class="mode-card"
              :class="{ selected: config.keymapMode === 'layered' }"
              @click="updateConfig({ keymapMode: 'layered' })"
            >
              <div class="mode-icon">🎹</div>
              <div class="mode-name">一体式 BongoCat Q版大肥鱼</div>
              <div class="mode-desc">
                手部与角色完全一体的 4 帧像素对齐 Q 版大肥鱼，配简约无线鼠标与发光飞出字母，零鬼畜、自然跟手拍打。
              </div>
            </button>
            <button
              class="mode-card"
              :class="{ selected: config.keymapMode === 'video_speed' }"
              @click="updateConfig({ keymapMode: 'video_speed' })"
            >
              <div class="mode-icon">🔥</div>
              <div class="mode-name">渐进冒火敲电脑模式</div>
              <div class="mode-desc">
                检测到键盘输入时自动切入，严格随实时打字速度递增：轻松微笑 → 严肃专注 → 冒小火苗 → 头顶熊熊冒火！停手后自动切回日常大肥鱼动画。
              </div>
            </button>
          </div>
          <div class="monitor-strip">
            <span class="monitor-label">全局 Raw Input 实时监听：</span>
            <span class="monitor-val">{{ lastInputSummary }}</span>
          </div>
        </div>

        <div class="card">
          <div class="card-title">键鼠行为参数</div>

          <label class="switch-row">
            <span>启用全局键鼠映射</span>
            <input
              type="checkbox"
              :checked="config.keymapEnabled"
              @change="updateConfig({ keymapEnabled: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <label class="switch-row">
            <span>
              桌台水平镜像（人物右手握鼠 ↔ 屏幕右侧握鼠）
              <small>开启后按 BongoCat 原版镜像视角，大肥鱼用真实右手握鼠标</small>
            </span>
            <input
              type="checkbox"
              :checked="config.deskMirrored"
              @change="updateConfig({ deskMirrored: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <label class="switch-row">
            <span>
              直播隐私保护模式
              <small>隐藏虚拟键盘具体字符，仅保留可爱拍打与发光区</small>
            </span>
            <input
              type="checkbox"
              :checked="config.privacyMode"
              @change="updateConfig({ privacyMode: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <label class="switch-row">
            <span>显示实时手速 / 连击小徽章</span>
            <input
              type="checkbox"
              :checked="config.showCpsBadge"
              @change="updateConfig({ showCpsBadge: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <label class="switch-row">
            <span>
              敲击彩蛋表情包
              <small>连击或敲回车时偶尔弹出大肥鱼吐槽表情包</small>
            </span>
            <input
              type="checkbox"
              :checked="config.hotkeyMemeEnabled"
              @change="updateConfig({ hotkeyMemeEnabled: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <div class="shortcut-row">
            <div class="shortcut-info">
              <span>切换形态全局快捷键</span>
              <small>点击右侧按钮后直接按下想要的新组合键（支持 Ctrl/Alt/Shift + 字母 或 F1~F12）</small>
            </div>
            <div class="shortcut-actions">
              <button
                class="shortcut-btn"
                :class="{ recording: recordingShortcut }"
                @click="recordingShortcut = !recordingShortcut"
                @keydown="onShortcutKeyDown"
              >
                {{ recordingShortcut ? '请按下新快捷键 (ESC取消)...' : `⌨️ ${config.toggleShortcut || 'Ctrl+Q'}` }}
              </button>
              <button
                v-if="config.toggleShortcut !== 'Ctrl+Q'"
                class="reset-mini-btn"
                @click="updateConfig({ toggleShortcut: 'Ctrl+Q' })"
              >
                恢复默认
              </button>
            </div>
          </div>

          <div class="threshold-box">
            <div class="threshold-head">
              <span>🔥 敲击状态速度阈值（字/秒）</span>
              <button class="reset-mini-btn" @click="resetThresholds">恢复默认</button>
            </div>
            <div class="slider-row compact">
              <div class="slider-head">
                <span>😤 阶段 1 · 表情转严肃</span>
                <strong>≥ {{ thresholds[0].toFixed(1) }} 字/秒</strong>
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
                <span>🔥 阶段 2 · 开始冒小火苗</span>
                <strong>≥ {{ thresholds[1].toFixed(1) }} 字/秒</strong>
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
                <span>🌋 阶段 3 · 头顶熊熊冒大火</span>
                <strong>≥ {{ thresholds[2].toFixed(1) }} 字/秒</strong>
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
              <span>无操作切回「生活流」延迟</span>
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
          <div class="card-title">桌面窗口与生活流设置</div>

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
            <span>
              鼠标穿透（游戏防误触）
              <small>开启后点击穿透桌宠，可随时从这里或托盘关闭</small>
            </span>
            <input
              type="checkbox"
              :checked="config.clickThrough"
              @change="updateConfig({ clickThrough: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <label class="switch-row">
            <span>固定机位（禁止自动漫游走路）</span>
            <input
              type="checkbox"
              :checked="config.fixedPosition"
              @change="updateConfig({ fixedPosition: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <label class="switch-row">
            <span>生活流自动弹出表情包</span>
            <input
              type="checkbox"
              :checked="config.memeEnabled"
              @change="updateConfig({ memeEnabled: ($event.target as HTMLInputElement).checked })"
            />
          </label>

          <label class="switch-row">
            <span>点击大肥鱼音效 (click-duck.wav)</span>
            <input
              type="checkbox"
              :checked="config.clickSoundEnabled"
              @change="updateConfig({ clickSoundEnabled: ($event.target as HTMLInputElement).checked })"
            />
          </label>
        </div>
      </section>

      <!-- TAB 2: Live Stream (Douyin Live Companion + OBS) -->
      <section v-if="activeTab === 'obs'" class="panel-grid">
        <div class="card full-span">
          <div class="card-title">📺 抖音直播伴侣专用捕获窗口（免 OBS · 纯绿幕无杂边）</div>
          <div class="capture-action-row">
            <button
              class="primary-btn capture-toggle-btn"
              :class="{ active: captureWindowOpen }"
              @click="toggleCaptureWindow"
            >
              {{ captureWindowOpen ? '⏹ 关闭抖音直播捕获窗口' : '📺 打开抖音直播捕获窗口' }}
            </button>
            <span class="capture-status-pill" :class="{ open: captureWindowOpen }">
              {{ captureWindowOpen ? '● 捕获窗口运行中（请勿最小化）' : '○ 捕获窗口未开启' }}
            </span>
          </div>

          <div class="bg-swatch-row">
            <span class="swatch-label">抠像背景色：</span>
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

          <ol class="guide-list">
            <li>点击上方按钮开启独立窗口（标题：<strong>大肥鱼直播捕获窗口 (抖音直播伴侣选我)</strong>），可自由拉大窗口提升清晰度。</li>
            <li>在抖音直播伴侣点击 <strong>「添加素材 → 画面捕捉 → 窗口」</strong>，下拉选中该窗口（直播时请保持<strong>不要最小化</strong>，被游戏盖在底层也能正常抓取）。</li>
            <li>选中直播画面中的大肥鱼窗口，打开右侧 <strong>「抠图 / 绿幕抠像」</strong> 选择绿色即可完美透明叠加（已自动关闭外阴影避免绿边）。</li>
          </ol>

          <label class="switch-row obs-toggle">
            <span>
              隐藏本地桌面大肥鱼，仅保留直播捕获窗口 / OBS 推流
              <small>打游戏时避免桌宠挡视线，直播间里的大肥鱼依然实时响应敲键盘与表情包</small>
            </span>
            <input
              type="checkbox"
              :checked="!config.desktopVisible"
              @change="updateConfig({ desktopVisible: !($event.target as HTMLInputElement).checked })"
            />
          </label>
        </div>

        <div class="card full-span">
          <div class="card-title">OBS Studio / B站直播姬 浏览器源一键接入（原生透明通道，免绿幕）</div>
          <div class="obs-url-box">
            <code>{{ manifest.obsUrl }}</code>
            <button class="primary-btn" @click="copyText(manifest.obsUrl, 'OBS 浏览器源地址')">
              📋 复制地址
            </button>
          </div>
          <ul class="guide-list">
            <li>若使用 OBS Studio / B站直播姬，直接添加「浏览器源 (Browser Source)」并粘贴上方 URL。</li>
            <li>建议宽高填 <strong>520 × 440</strong>（或 600 × 500），帧率 <strong>60 FPS</strong>，背景原生 Alpha 透明。</li>
          </ul>
        </div>

        <div class="card">
          <div class="card-title">直播间互动模拟器（点击立即同步到桌面与 OBS）</div>
          <div class="preset-stack">
            <button
              v-for="p in LIVE_REACTION_PRESETS"
              :key="p.id"
              class="preset-btn"
              @click="sendLivePreset(p.payload)"
            >
              {{ p.title }}
            </button>
          </div>
        </div>

        <div class="card">
          <div class="card-title">外部弹幕机 / 礼物机器人 Webhook API</div>
          <p class="api-desc">
            后续接入 B站 / 抖音 / Twitch 弹幕监听工具时，只需向本地接口 POST 一条 JSON，即可触发大肥鱼播动画与弹表情包：
          </p>
          <pre class="code-block">{{ apiCurlExample }}</pre>
          <button class="secondary-btn" @click="copyText(apiCurlExample, 'API 测试命令')">
            📋 复制 curl 测试命令
          </button>
        </div>
      </section>

      <!-- TAB 3: Animations -->
      <section v-if="activeTab === 'animations'" class="card">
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
          <button
            v-for="name in filteredAnims"
            :key="name"
            class="anim-card"
            @click="playAnimNow(name)"
          >
            <span class="play-badge">▶</span>
            <span class="anim-name">{{ name }}</span>
          </button>
        </div>
      </section>

      <!-- TAB 4: Memes -->
      <section v-if="activeTab === 'memes'" class="card">
        <div class="card-title">点击任意表情包立即在大肥鱼头顶弹出（桌面与 OBS 同步）</div>
        <div class="meme-grid">
          <button
            v-for="name in manifest.memes"
            :key="name"
            class="meme-card"
            @click="popMemeNow(name)"
          >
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
  padding: 16px 22px;
  border-bottom: 1px solid rgba(120, 185, 255, 0.2);
  background: rgba(11, 22, 46, 0.72);
}

.brand {
  display: flex;
  align-items: center;
  gap: 12px;
}

.brand-logo {
  width: 42px;
  height: 42px;
  border-radius: 12px;
  background: rgba(255, 255, 255, 0.1);
  padding: 3px;
}

.brand h1 {
  font-size: 18px;
  font-weight: 700;
  letter-spacing: 0.3px;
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
  padding: 5px 12px;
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
  padding: 8px 14px;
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
  top: 70px;
  right: 26px;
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
  padding: 18px 22px 26px;
}

.panel-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 16px;
}

.card {
  background: rgba(20, 38, 76, 0.65);
  border: 1px solid rgba(120, 188, 255, 0.24);
  border-radius: 16px;
  padding: 16px 18px;
  backdrop-filter: blur(8px);
}

.full-span {
  grid-column: 1 / -1;
}

.card-title {
  font-size: 14px;
  font-weight: 700;
  color: #88d4ff;
  margin-bottom: 12px;
}

.mode-cards {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
}

.mode-card {
  text-align: left;
  padding: 14px;
  border-radius: 14px;
  border: 2px solid rgba(120, 186, 255, 0.22);
  background: rgba(13, 27, 56, 0.72);
  color: #eaf4ff;
  cursor: pointer;
  transition: all 150ms ease;
}

.mode-card:hover {
  border-color: rgba(110, 200, 255, 0.65);
}

.mode-card.selected {
  border-color: #5ee2ff;
  background: linear-gradient(145deg, rgba(35, 79, 158, 0.72), rgba(24, 52, 108, 0.86));
  box-shadow: 0 0 20px rgba(94, 226, 255, 0.22);
}

.mode-icon {
  font-size: 22px;
  margin-bottom: 6px;
}

.mode-name {
  font-size: 14px;
  font-weight: 700;
  margin-bottom: 4px;
}

.mode-desc {
  font-size: 12px;
  line-height: 1.45;
  color: #b4d1f5;
}

.monitor-strip {
  margin-top: 12px;
  padding: 8px 12px;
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
  padding: 9px 0;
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

.switch-row input[type='checkbox'] {
  width: 18px;
  height: 18px;
  accent-color: #46c8ff;
  cursor: pointer;
}

.slider-row {
  padding: 10px 0;
  border-bottom: 1px solid rgba(120, 185, 255, 0.12);
}

.slider-head {
  display: flex;
  justify-content: space-between;
  font-size: 13px;
  margin-bottom: 6px;
}

.slider-row input[type='range'] {
  width: 100%;
  accent-color: #46c8ff;
}

.shortcut-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 10px 0;
  border-bottom: 1px solid rgba(120, 185, 255, 0.14);
}

.shortcut-info {
  font-size: 13px;
}

.shortcut-info small {
  display: block;
  font-size: 11px;
  color: #93b7e3;
  margin-top: 2px;
}

.shortcut-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}

.shortcut-btn {
  padding: 6px 12px;
  border-radius: 10px;
  border: 1.5px solid rgba(114, 200, 255, 0.55);
  background: rgba(12, 26, 56, 0.85);
  color: #7eeeff;
  font-size: 12px;
  font-weight: 700;
  cursor: pointer;
  transition: all 140ms ease;
}

.shortcut-btn.recording {
  border-color: #ffd56b;
  background: rgba(74, 48, 14, 0.88);
  color: #fff0ad;
  box-shadow: 0 0 12px rgba(255, 213, 107, 0.45);
}

.reset-mini-btn {
  padding: 4px 8px;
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
  padding: 10px 12px;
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

.slider-row.compact {
  padding: 6px 0;
  border-bottom: 1px solid rgba(120, 185, 255, 0.08);
}

.slider-row.compact:last-child {
  border-bottom: none;
}

.select-row {
  padding-top: 10px;
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 13px;
}

.select-row select {
  padding: 8px 10px;
  border-radius: 10px;
  border: 1px solid rgba(120, 186, 255, 0.35);
  background: #102145;
  color: #eaf4ff;
  font-size: 12px;
}

.capture-action-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 12px;
  margin-bottom: 12px;
}

.capture-toggle-btn {
  padding: 10px 18px;
  font-size: 13px;
}

.capture-toggle-btn.active {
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
  margin-bottom: 12px;
}

.swatch-label {
  font-size: 12px;
  color: #9ec0ea;
}

.swatch-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 6px 11px;
  border-radius: 10px;
  border: 1.5px solid rgba(120, 186, 255, 0.25);
  background: rgba(13, 27, 56, 0.78);
  color: #d6e9ff;
  font-size: 12px;
  cursor: pointer;
  transition: all 130ms ease;
}

.swatch-btn:hover {
  border-color: rgba(110, 200, 255, 0.65);
}

.swatch-btn.active {
  border-color: #5ee2ff;
  background: rgba(34, 78, 152, 0.8);
  color: #ffffff;
  font-weight: 700;
}

.swatch-dot {
  width: 11px;
  height: 11px;
  border-radius: 50%;
  border: 1px solid rgba(255, 255, 255, 0.7);
}

.obs-url-box {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 14px;
  border-radius: 12px;
  background: rgba(9, 18, 38, 0.85);
  border: 1px solid rgba(94, 214, 255, 0.4);
  margin-bottom: 12px;
}

.obs-url-box code {
  font-size: 14px;
  color: #76eeff;
}

.primary-btn,
.secondary-btn {
  padding: 8px 14px;
  border-radius: 10px;
  border: none;
  font-size: 12px;
  font-weight: 700;
  cursor: pointer;
}

.primary-btn {
  background: linear-gradient(135deg, #2d8eff, #53d9ff);
  color: #071936;
}

.secondary-btn {
  margin-top: 10px;
  background: rgba(92, 166, 255, 0.22);
  color: #d7eeff;
  border: 1px solid rgba(120, 186, 255, 0.4);
}

.guide-list {
  padding-left: 18px;
  font-size: 12px;
  line-height: 1.7;
  color: #bdd8f8;
  margin-bottom: 10px;
}

.obs-toggle {
  border-bottom: none;
  padding-top: 12px;
  border-top: 1px solid rgba(120, 185, 255, 0.16);
}

.preset-stack {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.preset-btn {
  text-align: left;
  padding: 10px 12px;
  border-radius: 10px;
  border: 1px solid rgba(120, 186, 255, 0.28);
  background: rgba(15, 31, 64, 0.75);
  color: #eaf5ff;
  font-size: 13px;
  cursor: pointer;
  transition: all 130ms ease;
}

.preset-btn:hover {
  background: rgba(45, 108, 224, 0.42);
  border-color: #66d9ff;
}

.api-desc {
  font-size: 12px;
  line-height: 1.5;
  color: #b4d1f5;
  margin-bottom: 10px;
}

.code-block {
  padding: 10px 12px;
  border-radius: 10px;
  background: rgba(7, 15, 32, 0.88);
  border: 1px solid rgba(110, 175, 255, 0.25);
  font-size: 11px;
  line-height: 1.55;
  color: #8eeeff;
  overflow-x: auto;
  white-space: pre-wrap;
  word-break: break-all;
}

.toolbar {
  display: flex;
  flex-direction: column;
  gap: 10px;
  margin-bottom: 14px;
}

.search-input {
  width: 100%;
  padding: 9px 12px;
  border-radius: 10px;
  border: 1px solid rgba(120, 186, 255, 0.35);
  background: rgba(10, 21, 46, 0.8);
  color: #ffffff;
  font-size: 13px;
}

.cat-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.chip {
  padding: 5px 11px;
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
  grid-template-columns: repeat(auto-fill, minmax(175px, 1fr));
  gap: 8px;
}

.anim-card {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 9px 11px;
  border-radius: 10px;
  border: 1px solid rgba(120, 186, 255, 0.22);
  background: rgba(13, 28, 58, 0.72);
  color: #e6f3ff;
  font-size: 12px;
  text-align: left;
  cursor: pointer;
  transition: all 120ms ease;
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
  grid-template-columns: repeat(auto-fill, minmax(124px, 1fr));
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
  transition: transform 130ms ease, border-color 130ms ease;
}

.meme-card:hover {
  transform: translateY(-2px);
  border-color: #6ce3ff;
}

.meme-card img {
  width: 78px;
  height: 78px;
  object-fit: contain;
}
</style>
