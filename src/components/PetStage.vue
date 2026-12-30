<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import {
  buildAssetUrl,
  dispatchReaction,
  openSettingsPanel,
  persistConfig,
  setDynamicPassThrough,
  startWindowDrag,
  subscribeCursorProbe,
} from '../core/bridge';
import { usePetEngine } from '../core/petStateMachine';
import { initDesktopTtsPlayer } from '../core/ttsPlayer';
import LayeredKeymapRig from './LayeredKeymapRig.vue';
import FieryTypingStage from './FieryTypingStage.vue';
import GamepadHud from './GamepadHud.vue';
import bundledBaseImg from '../assets/pose_idle.png';

const props = defineProps<{
  isObs: boolean;
  isCapture?: boolean;
}>();

const CAPTURE_BG_HEX: Record<string, string> = {
  green: '#00FF00',
  magenta: '#FF00FF',
  blue: '#0047BB',
  black: '#000000',
};

const captureShellRef = ref<HTMLElement | null>(null);
const captureScale = ref(1);
let captureResizeObs: ResizeObserver | null = null;
function syncCaptureScale() {
  if (!props.isCapture) return;
  const el = captureShellRef.value;
  const vw = (el?.clientWidth || window.innerWidth) || 560;
  const vh = (el?.clientHeight || window.innerHeight) || 480;
  if (vw > 0 && vh > 0) {
    captureScale.value = Math.max(0.4, Math.min(vw / 460, vh / 380));
  }
}

const {
  config,
  manifest,
  state,
  currentAnim,
  resolvedWebmName,
  isLoopingAnim,
  isMirrored,
  videoPlaybackRate,
  floatingKeys,
  modeToast,
  bubble,
  inputState,
  showLayeredKeymap,
  showFieryTyping,
  handleVideoEnded,
  handlePetClick,
  setDraggingState,
  popRandomMeme,
} = usePetEngine(props.isObs);

// Double-buffered video elements to eliminate black flicker during WebM transitions
const activeSlot = ref<0 | 1>(0);
const hasFirstFrame = ref(false);
const videoRef0 = ref<HTMLVideoElement | null>(null);
const videoRef1 = ref<HTMLVideoElement | null>(null);
const fallbackImgRef = ref<HTMLImageElement | null>(null);
const layeredRigRef = ref<InstanceType<typeof LayeredKeymapRig> | null>(null);
const fieryRigRef = ref<InstanceType<typeof FieryTypingStage> | null>(null);
const hoverBarRef = ref<HTMLElement | null>(null);
const ctxMenuRef = ref<HTMLElement | null>(null);
const slotSrc = ref<[string, string]>(['', '']);
const slotLoop = ref<[boolean, boolean]>([false, false]);

const menuOpen = ref(false);
const menuPos = ref({ x: 0, y: 0 });
const isHoveringPet = ref(false);
const showHoverBar = ref(false);
let hoverBarHideTimer: number | null = null;
let pointerDownAt = 0;

function keepHoverBarAlive() {
  if (hoverBarHideTimer !== null) {
    window.clearTimeout(hoverBarHideTimer);
    hoverBarHideTimer = null;
  }
  showHoverBar.value = true;
}

function scheduleHoverBarHide(delayMs = 2800) {
  if (hoverBarHideTimer !== null) return;
  hoverBarHideTimer = window.setTimeout(() => {
    hoverBarHideTimer = null;
    if (!isHoveringPet.value) {
      showHoverBar.value = false;
    }
  }, delayMs);
}
let pointerStart = { x: 0, y: 0 };
let draggedDuringPress = false;
let retryCount = 0;
let lastDynamicIgnore: boolean | null = null;
let unsubCursorProbe: (() => void) | null = null;
let unsubTtsPlayer: (() => void) | null = null;

// Compact offscreen canvas for <0.25ms razor-sharp 2px-resolution alpha hit testing
const HIT_W = 230;
const HIT_H = 190;
const hitCanvas = document.createElement('canvas');
hitCanvas.width = HIT_W;
hitCanvas.height = HIT_H;
const hitCtx = hitCanvas.getContext('2d', { willReadFrequently: true });

function updateDynamicPassThrough(ignore: boolean) {
  // Always forward to Rust when state changes (or reset); Rust deduplicates with AtomicBool
  if (lastDynamicIgnore === ignore) return;
  lastDynamicIgnore = ignore;
  void setDynamicPassThrough(ignore);
}

function pointInEl(clientX: number, clientY: number, el: HTMLElement | null, pad = 4): boolean {
  if (!el) return false;
  const r = el.getBoundingClientRect();
  return (
    r.width > 0 &&
    r.height > 0 &&
    clientX >= r.left - pad &&
    clientX <= r.right + pad &&
    clientY >= r.top - pad &&
    clientY <= r.bottom + pad
  );
}

function testElementAlpha(
  mediaEl: HTMLImageElement | HTMLVideoElement,
  naturalW: number,
  naturalH: number,
  mirrored: boolean,
  clientX: number,
  clientY: number,
  winW: number,
  winH: number
): boolean {
  if (!hitCtx || naturalW === 0 || naturalH === 0) return false;
  const rect = mediaEl.getBoundingClientRect();
  if (rect.width <= 0 || rect.height <= 0) return false;

  const scale = Math.min(rect.width / naturalW, rect.height / naturalH);
  const drawW = naturalW * scale;
  const drawH = naturalH * scale;
  const drawX = rect.left + (rect.width - drawW) / 2;
  const drawY = rect.top + (rect.height - drawH) / 2;

  if (
    clientX < drawX - 2 ||
    clientX > drawX + drawW + 2 ||
    clientY < drawY - 2 ||
    clientY > drawY + drawH + 2
  ) {
    return false;
  }

  hitCtx.clearRect(0, 0, HIT_W, HIT_H);
  const sx = HIT_W / winW;
  const sy = HIT_H / winH;
  try {
    hitCtx.save();
    if (mirrored) {
      hitCtx.translate((drawX + drawW / 2) * sx, 0);
      hitCtx.scale(-1, 1);
      hitCtx.drawImage(mediaEl, (-drawW / 2) * sx, drawY * sy, drawW * sx, drawH * sy);
    } else {
      hitCtx.drawImage(mediaEl, drawX * sx, drawY * sy, drawW * sx, drawH * sy);
    }
    hitCtx.restore();

    const px = Math.max(0, Math.min(HIT_W - 1, Math.round(clientX * sx)));
    const py = Math.max(0, Math.min(HIT_H - 1, Math.round(clientY * sy)));
    const alpha = hitCtx.getImageData(px, py, 1, 1).data[3];
    return alpha >= 110;
  } catch {
    // Never turn the whole transparent window solid on transient video decode errors
    return false;
  }
}

function testPixelHit(rx: number, ry: number): boolean {
  const winW = window.innerWidth || 460;
  const winH = window.innerHeight || 380;
  const clientX = rx * winW;
  const clientY = ry * winH;

  // Safety guard: never allow a missed pointerup/drag to trap the whole transparent box clickable
  if (pointerDownAt > 0 && Date.now() - pointerDownAt > 1200 && !draggedDuringPress) {
    pointerDownAt = 0;
  }
  if (pointerDownAt > 0 || draggedDuringPress) return true;
  if (menuOpen.value && pointInEl(clientX, clientY, ctxMenuRef.value, 6)) {
    return true;
  }
  if (showHoverBar.value && pointInEl(clientX, clientY, hoverBarRef.value, 8)) {
    return true;
  }

  if (showLayeredKeymap.value) {
    const els = layeredRigRef.value?.getHitElements() ?? [];
    const rigMirrored = inputState.activeInputSource === 'gamepad' ? false : config.value.deskMirrored;
    for (const el of els) {
      if (
        el.complete &&
        testElementAlpha(el, el.naturalWidth, el.naturalHeight, rigMirrored, clientX, clientY, winW, winH)
      ) {
        return true;
      }
    }
    return false;
  }

  if (showFieryTyping.value) {
    const els = fieryRigRef.value?.getHitElements() ?? [];
    for (const el of els) {
      if (
        el.complete &&
        testElementAlpha(el, el.naturalWidth, el.naturalHeight, false, clientX, clientY, winW, winH)
      ) {
        return true;
      }
    }
    return false;
  }

  if (!hasFirstFrame.value && fallbackImgRef.value && fallbackImgRef.value.complete) {
    return testElementAlpha(
      fallbackImgRef.value,
      fallbackImgRef.value.naturalWidth,
      fallbackImgRef.value.naturalHeight,
      false,
      clientX,
      clientY,
      winW,
      winH
    );
  }

  const v = activeSlot.value === 0 ? videoRef0.value : videoRef1.value;
  if (v && v.readyState >= 2 && v.videoWidth > 0) {
    return testElementAlpha(v, v.videoWidth, v.videoHeight, isMirrored.value, clientX, clientY, winW, winH);
  }
  return false;
}

const captureBgHex = computed(() =>
  props.isCapture ? (CAPTURE_BG_HEX[config.value.captureBg] ?? '#00FF00') : 'transparent'
);

const captureStageStyle = computed(() =>
  props.isCapture
    ? {
        width: '460px',
        height: '380px',
        transform: `scale(${captureScale.value.toFixed(4)})`,
      }
    : undefined
);

const currentVideoUrl = computed(() =>
  buildAssetUrl(manifest.value.assetsBaseUrl, 'webm', `${resolvedWebmName.value}.webm`)
);

const fallbackImgUrl = computed(() => bundledBaseImg);

const memeImgUrl = computed(() =>
  bubble.meme
    ? buildAssetUrl(manifest.value.assetsBaseUrl, 'memes', `${bubble.meme}.png`)
    : ''
);

const videoLayerStyle = computed(() => {
  const scaleX = isMirrored.value ? -1 : 1;
  const pulse =
    state.value === 'keymap' && config.value.keymapMode === 'video_speed' && inputState.cps > 0.5
      ? 1 + Math.min(0.055, inputState.cps * 0.008)
      : 1;
  return {
    transform: `scaleX(${scaleX}) scale(${pulse.toFixed(3)})`,
  };
});

function loadIntoInactiveVideo(url: string, loop: boolean) {
  const nextSlot: 0 | 1 = activeSlot.value === 0 ? 1 : 0;
  slotSrc.value[nextSlot] = url;
  slotLoop.value[nextSlot] = loop;

  const targetEl = nextSlot === 0 ? videoRef0.value : videoRef1.value;
  if (!targetEl) {
    activeSlot.value = nextSlot;
    return;
  }

  targetEl.crossOrigin = 'anonymous';
  targetEl.src = url;
  targetEl.loop = loop;
  targetEl.playbackRate = videoPlaybackRate.value;

  const onReady = () => {
    targetEl.removeEventListener('canplay', onReady);
    targetEl.removeEventListener('error', onError);
    retryCount = 0;
    hasFirstFrame.value = true;
    targetEl.playbackRate = videoPlaybackRate.value;
    void targetEl.play().catch(() => {});
    activeSlot.value = nextSlot;
  };
  const onError = () => {
    targetEl.removeEventListener('canplay', onReady);
    targetEl.removeEventListener('error', onError);
    if (retryCount < 6) {
      retryCount += 1;
      window.setTimeout(() => {
        loadIntoInactiveVideo(url, loop);
      }, 300);
    }
  };
  targetEl.addEventListener('canplay', onReady, { once: true });
  targetEl.addEventListener('error', onError, { once: true });
  targetEl.load();
}

watch(
  [currentVideoUrl, isLoopingAnim],
  ([url, loop]) => {
    if (!url || !manifest.value.assetsBaseUrl) return;
    loadIntoInactiveVideo(url, loop);
  },
  { immediate: false }
);

watch(videoPlaybackRate, (rate) => {
  const el = activeSlot.value === 0 ? videoRef0.value : videoRef1.value;
  if (el) el.playbackRate = rate;
});

// Explicitly pause/resume video hardware layer when switching to Layered or Fiery sprite stages
watch([showLayeredKeymap, showFieryTyping], ([isLayered, isFiery]) => {
  const hideVideo = isLayered || isFiery;
  const v0 = videoRef0.value;
  const v1 = videoRef1.value;
  if (hideVideo) {
    v0?.pause();
    v1?.pause();
  } else {
    const activeEl = activeSlot.value === 0 ? v0 : v1;
    if (activeEl && activeEl.src) {
      void activeEl.play().catch(() => {});
    }
  }
});

function resetPointerState() {
  pointerDownAt = 0;
  draggedDuringPress = false;
  lastDynamicIgnore = null;
}

onMounted(() => {
  if (props.isCapture) {
    syncCaptureScale();
    window.addEventListener('resize', syncCaptureScale);
    if (captureShellRef.value && typeof ResizeObserver !== 'undefined') {
      captureResizeObs = new ResizeObserver(syncCaptureScale);
      captureResizeObs.observe(captureShellRef.value);
    }
  }
  window.setTimeout(() => {
    if (currentVideoUrl.value) {
      loadIntoInactiveVideo(currentVideoUrl.value, isLoopingAnim.value);
    }
  }, 150);

  if (!props.isObs) {
    unsubTtsPlayer = initDesktopTtsPlayer();
    window.addEventListener('blur', resetPointerState);
    window.addEventListener('pointerup', resetPointerState);
    unsubCursorProbe = subscribeCursorProbe(
      ({ rx, ry }) => {
        const hit = testPixelHit(rx, ry);
        isHoveringPet.value = hit;
        if (hit) {
          keepHoverBarAlive();
        } else if (showHoverBar.value) {
          scheduleHoverBarHide(2800);
        }
        updateDynamicPassThrough(!hit);
      },
      () => {
        isHoveringPet.value = false;
        if (showHoverBar.value) {
          scheduleHoverBarHide(2800);
        }
        pointerDownAt = 0;
        draggedDuringPress = false;
        lastDynamicIgnore = null;
        if (!menuOpen.value) {
          updateDynamicPassThrough(true);
        }
      }
    );
  }
});

onBeforeUnmount(() => {
  if (hoverBarHideTimer !== null) window.clearTimeout(hoverBarHideTimer);
  if (props.isCapture) {
    window.removeEventListener('resize', syncCaptureScale);
    captureResizeObs?.disconnect();
  }
  window.removeEventListener('blur', resetPointerState);
  window.removeEventListener('pointerup', resetPointerState);
  unsubCursorProbe?.();
  unsubTtsPlayer?.();
});

function onSlotEnded(slot: 0 | 1) {
  if (slot !== activeSlot.value) return;
  if (slotLoop.value[slot]) return;
  handleVideoEnded();
}

// Desktop mouse interaction: click vs drag
function onPointerDown(ev: PointerEvent) {
  if (props.isObs || ev.button !== 0) return;
  menuOpen.value = false;
  pointerDownAt = Date.now();
  pointerStart = { x: ev.clientX, y: ev.clientY };
  draggedDuringPress = false;
}

async function onPointerMove(ev: PointerEvent) {
  if (props.isObs || pointerDownAt === 0 || draggedDuringPress) return;
  const dist = Math.hypot(ev.clientX - pointerStart.x, ev.clientY - pointerStart.y);
  if (dist > 6) {
    draggedDuringPress = true;
    setDraggingState(true);
    try {
      await startWindowDrag();
    } finally {
      setDraggingState(false);
      pointerDownAt = 0;
      draggedDuringPress = false;
      lastDynamicIgnore = null;
    }
  }
}

function onPointerUp(ev: PointerEvent) {
  if (props.isObs || ev.button !== 0) return;
  if (pointerDownAt > 0 && !draggedDuringPress && Date.now() - pointerDownAt < 450) {
    handlePetClick();
  }
  pointerDownAt = 0;
  draggedDuringPress = false;
}

function onContextMenu(ev: MouseEvent) {
  if (props.isObs) return;
  ev.preventDefault();
  menuPos.value = {
    x: Math.min(ev.clientX, window.innerWidth - 185),
    y: Math.min(ev.clientY, window.innerHeight - 210),
  };
  menuOpen.value = true;
}

async function toggleKeymapMode() {
  menuOpen.value = false;
  const next = {
    ...config.value,
    keymapMode: config.value.keymapMode === 'layered' ? ('video_speed' as const) : ('layered' as const),
  };
  await persistConfig(next);
}

async function toggleClickThrough() {
  menuOpen.value = false;
  await persistConfig({ ...config.value, clickThrough: !config.value.clickThrough });
}

async function toggleSleep() {
  menuOpen.value = false;
  await dispatchReaction({ kind: 'sleep' });
}

function triggerRandomMeme() {
  menuOpen.value = false;
  popRandomMeme(4500);
}

async function openControlPanel() {
  menuOpen.value = false;
  await openSettingsPanel();
}
</script>

<template>
  <div
    ref="captureShellRef"
    class="capture-shell"
    :class="{ 'is-capture': isCapture }"
    :style="{ backgroundColor: captureBgHex }"
  >
    <div
      class="pet-stage"
      :class="{ 'is-obs': isObs, 'is-capture-stage': isCapture }"
      :style="captureStageStyle"
      @pointerdown="onPointerDown"
      @pointermove="onPointerMove"
      @pointerup="onPointerUp"
      @pointercancel="resetPointerState"
      @contextmenu="onContextMenu"
    >
    <!-- Mode Switch Toast (e.g., Ctrl+Q) -->
    <Transition name="bubble-pop">
      <div v-if="modeToast" class="mode-toast">{{ modeToast }}</div>
    </Transition>

    <!-- Floating Upward Keycap Letters Layer (works in both modes!) -->
    <div class="flying-keys-layer">
      <span
        v-for="p in floatingKeys"
        :key="p.id"
        class="flying-key"
        :class="`tone-${p.tone}`"
        :style="{
          left: `${p.startX}%`,
          '--drift-x': `${p.driftX}px`,
          '--rot-deg': `${p.rotDeg}deg`,
        }"
      >
        {{ p.label }}
      </span>
    </div>

    <!-- Floating 大肥鱼 Meme & AI Chat Speech Bubble (Works across ALL 3 forms!) -->
    <Transition name="bubble-pop">
      <div
        v-if="bubble.visible"
        class="meme-bubble"
        :class="[
          `style-${config.bubbleStyle || 'classic'}`,
          {
            'is-ai-reply': bubble.isAiReply,
            'over-layered': showLayeredKeymap,
            'over-fiery': showFieryTyping,
          },
        ]"
        :style="{ '--bubble-font-size': `${config.bubbleFontSize || 19}px` }"
      >
        <img
          v-if="memeImgUrl"
          :src="memeImgUrl"
          :alt="bubble.meme"
          class="bubble-meme-img"
          draggable="false"
        />
        <p v-if="bubble.text" class="bubble-text">{{ bubble.text }}</p>
      </div>
    </Transition>

    <!-- Layer A: dsh-pet Transparent WebM Double-Buffered Video Stage -->
    <div
      v-show="!showLayeredKeymap && !showFieryTyping"
      class="video-stage"
      :style="videoLayerStyle"
    >
      <img
        v-if="!hasFirstFrame"
        ref="fallbackImgRef"
        :src="fallbackImgUrl"
        alt="大肥鱼"
        class="pet-video active"
        draggable="false"
      />
      <video
        ref="videoRef0"
        crossorigin="anonymous"
        class="pet-video"
        :class="{ active: activeSlot === 0 }"
        muted
        playsinline
        autoplay
        @ended="onSlotEnded(0)"
      />
      <video
        ref="videoRef1"
        crossorigin="anonymous"
        class="pet-video"
        :class="{ active: activeSlot === 1 }"
        muted
        playsinline
        autoplay
        @ended="onSlotEnded(1)"
      />
    </div>

    <!-- Layer B: BongoCat-style Unified One-Piece Q-Version 大肥鱼 -->
    <div v-show="showLayeredKeymap" class="keymap-stage visible">
      <LayeredKeymapRig
        ref="layeredRigRef"
        :assets-base-url="manifest.assetsBaseUrl"
        :keymap-files="manifest.keymapFiles"
        :input="inputState"
        :desk-mirrored="config.deskMirrored"
        :privacy-mode="config.privacyMode"
        :show-cps-badge="config.showCpsBadge"
        :hide-badge="bubble.visible"
      />
    </div>

    <!-- Layer C: Progressive Serious -> Head-On-Fire Laptop Typing Stage -->
    <div v-show="showFieryTyping" class="keymap-stage visible">
      <FieryTypingStage
        ref="fieryRigRef"
        :input="inputState"
        :show-cps-badge="config.showCpsBadge"
        :hide-pill="bubble.visible"
      />
    </div>

    <!-- Live Mini Gamepad Visualizer HUD (automatically appears when using a controller!) -->
    <GamepadHud
      v-if="state === 'keymap' && inputState.activeInputSource === 'gamepad'"
      :input="inputState"
      :style-mode="config.gamepadStyle || 'xbox'"
    />

    <!-- Video Speed Mode Live Synced Mini Keyboard/Mouse HUD (shown when typing on keyboard) -->
    <div
      v-if="
        state === 'keymap' &&
        config.keymapMode === 'video_speed' &&
        inputState.activeInputSource !== 'gamepad'
      "
      class="video-keymap-hud"
    >
      <span class="hud-hand" :class="{ lit: inputState.leftPawDown }">👈 左手</span>
      <span class="hud-key" :class="{ lit: inputState.recentKeyVisible }">
        {{ inputState.recentKeyVisible && inputState.lastLabel ? inputState.lastLabel : '⌨️ 同步敲击中' }}
      </span>
      <span class="hud-hand" :class="{ lit: inputState.rightPawDown }">👉 右手</span>
      <span
        class="hud-mouse"
        :class="{ lit: inputState.mouseLeftDown || inputState.mouseRightDown }"
      >
        🖱️ {{ inputState.mouseLeftDown ? '左键' : inputState.mouseRightDown ? '右键' : '鼠标' }}
      </span>
    </div>

    <!-- Video Speed Mode Live Badge (hidden in Fiery mode which has its own Heat Pill) -->
    <div
      v-if="
        state === 'keymap' &&
        config.keymapMode === 'video_speed' &&
        !showFieryTyping &&
        config.showCpsBadge &&
        inputState.cps > 0
      "
      class="speed-pill"
    >
      ⚡ {{ videoPlaybackRate.toFixed(2) }}x · {{ inputState.cps.toFixed(1) }} 次/秒
    </div>

    <!-- Desktop Hover Quick Controls (stays visible for 2.8s after leaving pet so it's effortless to click!) -->
    <div
      v-if="!isObs"
      ref="hoverBarRef"
      class="hover-bar"
      :class="{ show: showHoverBar }"
      @pointerdown.stop
    >
      <button
        class="mini-btn"
        :title="`打开控制台与 OBS 直播配置（切换形态请按 ${config.toggleShortcut || 'Ctrl+Q'}）`"
        @click.stop="openControlPanel"
      >
        ⚙ 控制台
      </button>
    </div>

    <!-- Desktop Right-Click Context Menu -->
    <div
      v-if="!isObs && menuOpen"
      ref="ctxMenuRef"
      class="ctx-menu"
      :style="{ left: `${menuPos.x}px`, top: `${menuPos.y}px` }"
      @pointerdown.stop
    >
      <button class="ctx-item" @click="toggleKeymapMode">
        {{ config.keymapMode === 'layered' ? '🎬 切到：视频动态变速模式' : '🎹 切到：分层贴图键鼠模式' }}
      </button>
      <button class="ctx-item" @click="triggerRandomMeme">🐳 弹一张大肥鱼表情包</button>
      <button class="ctx-item" @click="toggleSleep">
        {{ state === 'sleep' ? '☀️ 叫醒大肥鱼' : '🌙 哄大肥鱼睡觉' }}
      </button>
      <button class="ctx-item" @click="toggleClickThrough">🖱️ 开启鼠标穿透（托盘可恢复）</button>
      <div class="ctx-sep" />
      <button class="ctx-item highlight" @click="openControlPanel">⚙️ 打开控制台 / OBS 直播设置</button>
    </div>
    </div>
  </div>
</template>

<style scoped>
.capture-shell {
  width: 100%;
  height: 100%;
  background: transparent;
}

.capture-shell.is-capture {
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
}

/* Eliminate semi-transparent drop-shadow & green-spill aura in chroma-key capture window */
.capture-shell.is-capture :deep(.sprite-img),
.capture-shell.is-capture :deep(.stage-img) {
  filter: none !important;
}

.capture-shell.is-capture :deep(.fire-aura) {
  display: none !important;
}

.capture-shell.is-capture :deep(.cps-badge),
.capture-shell.is-capture :deep(.heat-pill),
.capture-shell.is-capture .video-keymap-hud,
.capture-shell.is-capture .mode-toast {
  backdrop-filter: none !important;
  box-shadow: none !important;
  background: #102044 !important;
}

.capture-shell.is-capture :deep(.heat-pill.stage-2) {
  background: #361810 !important;
}

.capture-shell.is-capture :deep(.heat-pill.stage-3) {
  background: #4e120c !important;
}

.capture-shell.is-capture .meme-bubble {
  background: #ffffff !important;
  box-shadow: none !important;
}

.pet-stage {
  position: relative;
  width: 100%;
  height: 100%;
  overflow: hidden;
  user-select: none;
  cursor: grab;
  background: transparent;
}

.pet-stage.is-capture-stage {
  flex: none;
  transform-origin: center center;
}

.pet-stage.is-obs {
  cursor: default;
}

.video-stage {
  position: absolute;
  inset: 0;
  transition: opacity 160ms ease, transform 90ms ease-out;
  will-change: transform, opacity;
}

.video-stage.hidden {
  opacity: 0;
  pointer-events: none;
}

.pet-video {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: contain;
  opacity: 0;
  transition: opacity 90ms linear;
  pointer-events: none;
}

.pet-video.active {
  opacity: 1;
}

.keymap-stage {
  position: absolute;
  inset: 0;
  z-index: 10;
  pointer-events: none;
}

.mode-toast {
  position: absolute;
  left: 50%;
  top: 12px;
  transform: translateX(-50%);
  z-index: 30;
  padding: 5px 14px;
  border-radius: 999px;
  background: rgba(16, 36, 76, 0.92);
  border: 1.5px solid #6ae6ff;
  color: #e8f8ff;
  font-size: 12px;
  font-weight: 700;
  white-space: nowrap;
  box-shadow: 0 6px 18px rgba(8, 20, 48, 0.45);
  pointer-events: none;
}

.flying-keys-layer {
  position: absolute;
  inset: 0;
  z-index: 18;
  overflow: hidden;
  pointer-events: none;
}

.flying-key {
  position: absolute;
  top: 28%;
  transform: translate(-50%, 0);
  padding: 2px 8px;
  border-radius: 10px;
  font-size: 13px;
  font-weight: 800;
  letter-spacing: 0.3px;
  white-space: nowrap;
  box-shadow: 0 4px 12px rgba(10, 28, 66, 0.32);
  animation: flyUpFade 900ms cubic-bezier(0.16, 0.85, 0.32, 1) forwards;
  will-change: transform, opacity;
}

.flying-key.tone-cyan {
  background: linear-gradient(135deg, #68f0ff, #38b6ff);
  color: #0b1c3d;
  border: 1.5px solid #ffffff;
}

.flying-key.tone-sky {
  background: linear-gradient(135deg, #eef8ff, #bfe4ff);
  color: #193b75;
  border: 1.5px solid #5bb0ff;
}

.flying-key.tone-gold {
  background: linear-gradient(135deg, #fff3c4, #ffd873);
  color: #4a2d08;
  border: 1.5px solid #ffffff;
}

.flying-key.tone-fire {
  background: linear-gradient(135deg, #ffe47a, #ff7026);
  color: #3d0c00;
  border: 1.5px solid #fff6c2;
  box-shadow: 0 0 12px rgba(255, 96, 28, 0.72);
}

@keyframes flyUpFade {
  0% {
    opacity: 0;
    transform: translate(-50%, 8px) scale(0.72) rotate(0deg);
  }
  18% {
    opacity: 1;
    transform: translate(calc(-50% + var(--drift-x) * 0.25), -18px) scale(1.1) rotate(calc(var(--rot-deg) * 0.5));
  }
  75% {
    opacity: 0.92;
    transform: translate(calc(-50% + var(--drift-x) * 0.82), -68px) scale(1) rotate(var(--rot-deg));
  }
  100% {
    opacity: 0;
    transform: translate(calc(-50% + var(--drift-x)), -96px) scale(0.84) rotate(calc(var(--rot-deg) * 1.2));
  }
}

.custom-fx-layer {
  position: absolute;
  inset: 0;
  z-index: 14;
  pointer-events: none;
}

.music-notes {
  position: absolute;
  left: 50%;
  top: 18%;
  width: 190px;
  height: 90px;
  margin-left: -95px;
}

.note {
  position: absolute;
  font-size: 20px;
  font-weight: 900;
  color: #70f0ff;
  text-shadow: 0 0 10px rgba(72, 224, 255, 0.85), 0 2px 4px rgba(12, 32, 74, 0.5);
  animation: noteFloat 2.1s ease-in-out infinite;
}

.note.n1 { left: 14px; top: 44px; animation-delay: 0ms; color: #70f0ff; }
.note.n2 { right: 16px; top: 34px; animation-delay: 650ms; color: #ffe078; }
.note.n3 { left: 82px; top: 18px; animation-delay: 1200ms; color: #ffa6e8; }

@keyframes noteFloat {
  0% { opacity: 0; transform: translateY(14px) scale(0.75) rotate(-10deg); }
  25% { opacity: 1; transform: translateY(-6px) scale(1.08) rotate(8deg); }
  80% { opacity: 0.9; transform: translateY(-32px) scale(1) rotate(-6deg); }
  100% { opacity: 0; transform: translateY(-48px) scale(0.85) rotate(12deg); }
}

.eq-bars {
  position: absolute;
  left: 50%;
  bottom: 72px;
  transform: translateX(-50%);
  display: flex;
  align-items: flex-end;
  gap: 4px;
  height: 22px;
  padding: 3px 8px;
  border-radius: 999px;
  background: rgba(14, 30, 66, 0.65);
  border: 1px solid rgba(108, 212, 255, 0.55);
}

.eq-bar {
  width: 4px;
  height: 8px;
  border-radius: 3px;
  background: linear-gradient(to top, #3c8eff, #72f4ff);
  animation: eqBounce 520ms ease-in-out infinite alternate;
}

@keyframes eqBounce {
  0% { height: 5px; opacity: 0.7; }
  100% { height: calc(15px * var(--beat, 1)); opacity: 1; }
}

.grind-badges {
  position: absolute;
  left: 50%;
  top: 22%;
  width: 230px;
  height: 90px;
  margin-left: -115px;
}

.grind-tag {
  position: absolute;
  padding: 2px 8px;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 800;
  background: rgba(20, 38, 76, 0.88);
  border: 1.3px solid #ffd56b;
  color: #fff3c7;
  box-shadow: 0 4px 12px rgba(10, 22, 52, 0.35);
  animation: noteFloat 2.6s ease-in-out infinite;
}

.grind-tag.t1 { left: 4px; top: 46px; animation-delay: 0ms; }
.grind-tag.t2 { right: 8px; top: 26px; animation-delay: 850ms; border-color: #69efff; color: #d6fbff; }
.grind-tag.t3 { left: 74px; top: 12px; animation-delay: 1650ms; border-color: #7dffb3; color: #dcffeb; }

.video-keymap-hud {
  position: absolute;
  left: 50%;
  bottom: 14px;
  transform: translateX(-50%);
  z-index: 16;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 5px 10px;
  border-radius: 999px;
  background: rgba(14, 28, 60, 0.84);
  border: 1.5px solid rgba(108, 198, 255, 0.72);
  color: #dff4ff;
  font-size: 11px;
  white-space: nowrap;
  box-shadow: 0 6px 18px rgba(8, 18, 42, 0.4);
  backdrop-filter: blur(6px);
  pointer-events: none;
}

.hud-hand,
.hud-key,
.hud-mouse {
  padding: 2px 7px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.1);
  transition: all 80ms ease;
}

.hud-hand.lit,
.hud-key.lit,
.hud-mouse.lit {
  background: #5be6ff;
  color: #0b1c3d;
  font-weight: 800;
  transform: scale(1.08);
}

.meme-bubble {
  position: absolute;
  left: 50%;
  top: 8px;
  transform: translateX(-50%);
  z-index: 32;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 5px;
  max-width: 240px;
  padding: 8px 12px;
  border-radius: 18px;
  background: rgba(255, 255, 255, 0.96);
  border: 2px solid #59a6ff;
  box-shadow: 0 8px 24px rgba(15, 34, 72, 0.28);
  pointer-events: none;
}

/* Big, bold, high-contrast horizontal AI chat bubble: crystal clear even on phone stream corners in ALL 3 modes! */
.meme-bubble.is-ai-reply {
  flex-direction: row;
  align-items: center;
  gap: 10px;
  max-width: 444px;
  min-width: 220px;
  padding: 10px 15px 10px 11px;
  border-radius: 18px;
  border: 3px solid #38b6ff;
  background: #ffffff;
}

.meme-bubble.is-ai-reply.over-layered {
  top: 10px;
}

.meme-bubble.is-ai-reply.over-fiery {
  top: 6px;
  border-color: #ff8a24;
}

.meme-bubble.is-ai-reply .bubble-meme-img {
  width: 48px;
  height: 48px;
  flex-shrink: 0;
  border-radius: 10px;
}

.meme-bubble.is-ai-reply .bubble-text {
  font-size: var(--bubble-font-size, 19px);
  font-weight: 900;
  line-height: 1.32;
  letter-spacing: 0.2px;
  text-align: left;
  color: #0b1936;
}

.meme-bubble::after {
  content: '';
  position: absolute;
  bottom: -10px;
  left: 50%;
  transform: translateX(-50%);
  border-left: 10px solid transparent;
  border-right: 10px solid transparent;
  border-top: 10px solid #38b6ff;
}

.meme-bubble.over-fiery::after {
  border-top-color: #ff8a24;
}

/* Theme 2: Deep Sea Neon Ocean (dark solid navy + cyan glow border + crisp white text) */
.meme-bubble.style-neon_ocean {
  background: #0d1c3c;
  border-color: #5ae8ff;
  box-shadow: 0 8px 24px rgba(8, 20, 48, 0.55);
}
.meme-bubble.style-neon_ocean .bubble-text {
  color: #f0faff;
}
.meme-bubble.style-neon_ocean::after {
  border-top-color: #5ae8ff;
}

/* Theme 3: Cream Cute (warm cream pastel + pink-coral rounded border + cocoa text) */
.meme-bubble.style-cream_cute {
  background: #fff9f2;
  border-color: #ff9ec4;
  border-radius: 24px;
}
.meme-bubble.style-cream_cute .bubble-text {
  color: #4f2a3d;
}
.meme-bubble.style-cream_cute::after {
  border-top-color: #ff9ec4;
}

/* Theme 4: Comic Pop (bold manga speech bubble with crisp dark outline & offset shadow) */
.meme-bubble.style-comic_pop {
  background: #fff8d6;
  border: 3.5px solid #121826;
  border-radius: 14px;
  box-shadow: 5px 5px 0 #121826;
}
.meme-bubble.style-comic_pop .bubble-text {
  color: #121826;
}
.meme-bubble.style-comic_pop::after {
  border-top-color: #121826;
}

/* Theme 5: Minimal Dark Subtitle Bar (pro livestream subtitle card) */
.meme-bubble.style-minimal_dark {
  background: #141822;
  border: 2px solid #88b8ff;
  border-radius: 12px;
}
.meme-bubble.style-minimal_dark .bubble-text {
  color: #ffffff;
}
.meme-bubble.style-minimal_dark::after {
  border-top-color: #88b8ff;
}

.bubble-meme-img {
  width: 72px;
  height: 72px;
  object-fit: contain;
  border-radius: 10px;
}

.bubble-text {
  font-size: 16px;
  font-weight: 800;
  line-height: 1.35;
  color: #102448;
  text-align: center;
  word-break: break-word;
}

.bubble-pop-enter-active,
.bubble-pop-leave-active {
  transition: opacity 220ms ease, transform 220ms cubic-bezier(0.22, 1.3, 0.36, 1);
}

.bubble-pop-enter-from,
.bubble-pop-leave-to {
  opacity: 0;
  transform: translateX(-50%) translateY(8px) scale(0.88);
}

.speed-pill {
  position: absolute;
  left: 50%;
  top: 52px;
  transform: translateX(-50%);
  z-index: 15;
  padding: 4px 11px;
  border-radius: 999px;
  background: rgba(16, 34, 72, 0.84);
  border: 1.5px solid rgba(114, 212, 255, 0.72);
  color: #dff5ff;
  font-size: 12px;
  white-space: nowrap;
  pointer-events: none;
}

.hover-bar {
  position: absolute;
  left: 50%;
  bottom: 50px;
  transform: translateX(-50%);
  z-index: 28;
  display: flex;
  justify-content: center;
  gap: 6px;
  padding-top: 8px;
  opacity: 0;
  pointer-events: none;
  transition: opacity 180ms ease;
}

.hover-bar.show {
  opacity: 1;
  pointer-events: auto;
}

.mini-btn {
  padding: 4px 9px;
  border-radius: 999px;
  border: 1px solid rgba(121, 194, 255, 0.65);
  background: rgba(18, 35, 72, 0.86);
  color: #eaf5ff;
  font-size: 11px;
  font-family: inherit;
  cursor: pointer;
  backdrop-filter: blur(6px);
  transition: transform 120ms ease, background 120ms ease;
}

.mini-btn:hover {
  background: rgba(39, 77, 152, 0.94);
  transform: translateY(-1px);
}

.ctx-menu {
  position: fixed;
  z-index: 40;
  width: 196px;
  padding: 6px;
  border-radius: 14px;
  background: rgba(16, 29, 58, 0.95);
  border: 1.5px solid rgba(110, 186, 255, 0.5);
  box-shadow: 0 12px 30px rgba(6, 14, 34, 0.55);
  display: flex;
  flex-direction: column;
  gap: 3px;
  backdrop-filter: blur(10px);
}

.ctx-item {
  width: 100%;
  text-align: left;
  padding: 7px 10px;
  border: none;
  border-radius: 9px;
  background: transparent;
  color: #e6f2ff;
  font-size: 12px;
  font-family: inherit;
  cursor: pointer;
  transition: background 120ms ease;
}

.ctx-item:hover {
  background: rgba(82, 159, 255, 0.25);
}

.ctx-item.highlight {
  color: #7ee8ff;
  font-weight: 700;
}

.ctx-sep {
  height: 1px;
  margin: 3px 6px;
  background: rgba(124, 184, 255, 0.22);
}
</style>
