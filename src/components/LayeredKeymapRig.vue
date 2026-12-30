<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import type { LiveInputVisualState } from '../core/petStateMachine';

// Strictly 100% genuine artist-drawn anatomically clean poses (6 keyboard/mouse poses + 4 gamepad poses + clean eye overlay)
import poseIdle from '../assets/pose_idle.png';
import poseKbLeft from '../assets/pose_left.png';
import poseKbRight from '../assets/pose_kb_right.png';
import poseKbBoth from '../assets/pose_kb_both.png';
import poseMouse from '../assets/pose_right.png';
import poseLeftMouse from '../assets/pose_both.png';
import padIdle from '../assets/pad_idle.png';
import padLeft from '../assets/pad_left.png';
import padRight from '../assets/pad_right.png';
import padBoth from '../assets/pad_both.png';
import eyesHappyClean from '../assets/eyes_happy_clean.png';

const props = defineProps<{
  assetsBaseUrl: string;
  keymapFiles: string[];
  input: LiveInputVisualState;
  deskMirrored: boolean;
  privacyMode: boolean;
  showCpsBadge: boolean;
  hideBadge?: boolean;
}>();

type PoseKey =
  | 'idle'
  | 'kb_left'
  | 'kb_right'
  | 'kb_both'
  | 'mouse'
  | 'left_mouse'
  | 'pad_idle'
  | 'pad_left'
  | 'pad_right'
  | 'pad_both';

const POSES: Array<{ key: PoseKey; src: string; alt: string }> = [
  { key: 'idle', src: poseIdle, alt: '大肥鱼待机' },
  { key: 'kb_left', src: poseKbLeft, alt: '大肥鱼左手敲左侧键盘' },
  { key: 'kb_right', src: poseKbRight, alt: '大肥鱼右手敲右侧键盘' },
  { key: 'kb_both', src: poseKbBoth, alt: '大肥鱼双手同时敲键盘' },
  { key: 'mouse', src: poseMouse, alt: '大肥鱼右手点鼠标' },
  { key: 'left_mouse', src: poseLeftMouse, alt: '大肥鱼左手键盘右手鼠标' },
  { key: 'pad_idle', src: padIdle, alt: '大肥鱼双手握柄待机' },
  { key: 'pad_left', src: padLeft, alt: '大肥鱼左手操控摇杆与十字键' },
  { key: 'pad_right', src: padRight, alt: '大肥鱼右手按压手柄功能键' },
  { key: 'pad_both', src: padBoth, alt: '大肥鱼双手激战手柄' },
];

const imgRefs = ref<Record<string, HTMLImageElement | null>>({});
function setImgRef(key: string, el: unknown) {
  imgRefs.value[key] = el as HTMLImageElement | null;
}

const breathPhase = ref(0);
const isBlinking = ref(false);
let rafId: number | null = null;
let blinkTimer: number | null = null;
let blinkReleaseTimer: number | null = null;

function scheduleNextBlink() {
  const waitMs = 2500 + Math.random() * 2800;
  blinkTimer = window.setTimeout(() => {
    isBlinking.value = true;
    blinkReleaseTimer = window.setTimeout(() => {
      isBlinking.value = false;
      scheduleNextBlink();
    }, 130);
  }, waitMs);
}

onMounted(() => {
  const start = performance.now();
  const loop = (now: number) => {
    breathPhase.value = (now - start) / 1000;
    rafId = window.requestAnimationFrame(loop);
  };
  rafId = window.requestAnimationFrame(loop);
  scheduleNextBlink();
});

onBeforeUnmount(() => {
  if (rafId !== null) window.cancelAnimationFrame(rafId);
  if (blinkTimer !== null) window.clearTimeout(blinkTimer);
  if (blinkReleaseTimer !== null) window.clearTimeout(blinkReleaseTimer);
});

const isGamepadMode = computed(() => props.input.activeInputSource === 'gamepad');

const padLeftActive = computed(() => {
  const b = props.input.activePadButtons;
  return (
    props.input.leftPawDown ||
    Boolean(b.dpad_up || b.dpad_down || b.dpad_left || b.dpad_right || b.lb || b.lt || b.l3 || b.back) ||
    props.input.padLt >= 0.16 ||
    Math.hypot(props.input.padLx, props.input.padLy) >= 0.22
  );
});

const padRightActive = computed(() => {
  const b = props.input.activePadButtons;
  return (
    props.input.rightPawDown ||
    Boolean(b.a || b.b || b.x || b.y || b.rb || b.rt || b.r3 || b.start) ||
    props.input.padRt >= 0.16 ||
    Math.hypot(props.input.padRx, props.input.padRy) >= 0.22
  );
});

const padShoulderLeft = computed(
  () => Boolean(props.input.activePadButtons.lb || props.input.activePadButtons.lt) || props.input.padLt >= 0.16
);
const padShoulderRight = computed(
  () => Boolean(props.input.activePadButtons.rb || props.input.activePadButtons.rt) || props.input.padRt >= 0.16
);

const activeFaceColor = computed<string | null>(() => {
  const b = props.input.activePadButtons;
  if (b.a) return '#58f29e';
  if (b.b) return '#ff7b82';
  if (b.x) return '#5ce4ff';
  if (b.y) return '#ffe066';
  if (b.r3 || Math.hypot(props.input.padRx, props.input.padRy) >= 0.22) return '#74ebff';
  return null;
});

const activePose = computed<PoseKey>(() => {
  if (isGamepadMode.value) {
    const l = padLeftActive.value;
    const r = padRightActive.value;
    if ((l && r) || ((l || r) && props.input.cps >= 6.5)) return 'pad_both';
    if (l) return 'pad_left';
    if (r) return 'pad_right';
    return 'pad_idle';
  }

  const leftKbDown = props.input.leftPawDown;
  const rightKbDown = props.input.rightPawDown;
  const mouseActive =
    props.input.mouseLeftDown ||
    props.input.mouseRightDown ||
    props.input.mouseMiddleDown ||
    props.input.wheelDir !== 0;

  // 1. Clicking mouse while typing -> left hand keyboard + right hand mouse
  if (mouseActive && (leftKbDown || rightKbDown)) return 'left_mouse';
  // 2. Clicking/scrolling mouse -> right hand mouse
  if (mouseActive) return 'mouse';
  // 3. Both sides of keyboard (or Spacebar) -> BOTH hands pressing keyboard simultaneously
  if (leftKbDown && rightKbDown) return 'kb_both';
  // 4. Left side of keyboard -> left hand
  if (leftKbDown) return 'kb_left';
  // 5. Right side of keyboard -> right hand
  if (rightKbDown) return 'kb_right';
  return 'idle';
});

const showClosedEyes = computed(
  () => !isGamepadMode.value && (props.input.cps >= 6.0 || isBlinking.value)
);

// Smooth whole-character breathing, soft tap bounce, and live analog-stick body lean in gamepad mode
const wholePuppetStyle = computed(() => {
  const t = breathPhase.value;
  const breatheScaleY = 1 + Math.sin(t * 2.3) * 0.009;
  if (isGamepadMode.value) {
    const lx = props.input.padLx;
    const ly = props.input.padLy;
    const rx = props.input.padRx;
    const ry = props.input.padRy;
    // Gentle, damped analog-stick lean with zero abrupt left-right snapping
    const leanX = Math.max(-5, Math.min(5, lx * 4.2 + rx * 1.6));
    const triggerKick = padShoulderLeft.value || padShoulderRight.value ? -1.8 : 0;
    const pressDip =
      activePose.value === 'pad_both'
        ? 2.2
        : activePose.value === 'pad_idle'
          ? 0
          : 1.2;
    const leanY = Math.max(-3, Math.min(4.5, ly * 2.2 + ry * 1.0 + pressDip + triggerKick));
    const tiltDeg = Math.max(-2.6, Math.min(2.6, lx * 2.4 + (props.input.padRt - props.input.padLt) * 1.4));
    return {
      transform: `translate(${leanX.toFixed(2)}px, ${leanY.toFixed(2)}px) rotate(${tiltDeg.toFixed(2)}deg) scaleY(${breatheScaleY.toFixed(4)})`,
    };
  }
  const tapDip =
    activePose.value === 'idle'
      ? 0
      : activePose.value === 'kb_both' || activePose.value === 'left_mouse'
        ? 2.2
        : 1.3;
  const flipX = props.deskMirrored ? -1 : 1;
  return {
    transform: `scaleX(${flipX}) translateY(${tapDip}px) scaleY(${breatheScaleY.toFixed(4)})`,
  };
});

// Exact bilinear perspective projection onto her drawn slanted keyboard (481x463 art space)
const KB_TL = { x: 84, y: 372 };
const KB_TR = { x: 264, y: 391 };
const KB_BR = { x: 237, y: 427 };
const KB_BL = { x: 42, y: 405 };

function projKb(u: number, v: number): { x: number; y: number } {
  const x =
    (1 - u) * (1 - v) * KB_TL.x +
    u * (1 - v) * KB_TR.x +
    u * v * KB_BR.x +
    (1 - u) * v * KB_BL.x;
  const y =
    (1 - u) * (1 - v) * KB_TL.y +
    u * (1 - v) * KB_TR.y +
    u * v * KB_BR.y +
    (1 - u) * v * KB_BL.y;
  return { x, y };
}

function keyQuad(u0: number, v0: number, u1: number, v1: number) {
  const p0 = projKb(u0, v0);
  const p1 = projKb(u1, v0);
  const p2 = projKb(u1, v1);
  const p3 = projKb(u0, v1);
  const cx = (p0.x + p1.x + p2.x + p3.x) / 4;
  const cy = (p0.y + p1.y + p2.y + p3.y) / 4;
  return {
    points: `${p0.x.toFixed(1)},${p0.y.toFixed(1)} ${p1.x.toFixed(1)},${p1.y.toFixed(1)} ${p2.x.toFixed(1)},${p2.y.toFixed(1)} ${p3.x.toFixed(1)},${p3.y.toFixed(1)}`,
    cx,
    cy,
  };
}

interface ProjectedKey {
  slot: number;
  label: string;
  points: string;
  cx: number;
  cy: number;
}

const PROJECTED_KEYS: ProjectedKey[] = [
  { slot: 29, label: 'ESC', ...keyQuad(0.0, 0.03, 0.09, 0.23) },
  ...['Q', 'W', 'E', 'R', 'T', 'Y', 'U', 'I', 'O', 'P'].map((label, i) => ({
    slot: i,
    label,
    ...keyQuad(0.09 + i * 0.08, 0.03, 0.09 + (i + 0.88) * 0.08, 0.23),
  })),
  { slot: 30, label: '⌫', ...keyQuad(0.89, 0.03, 0.99, 0.23) },

  { slot: 31, label: 'TAB', ...keyQuad(0.0, 0.28, 0.11, 0.48) },
  ...['A', 'S', 'D', 'F', 'G', 'H', 'J', 'K', 'L', ';'].map((label, i) => ({
    slot: 10 + i,
    label,
    ...keyQuad(0.11 + i * 0.078, 0.28, 0.11 + (i + 0.88) * 0.078, 0.48),
  })),

  { slot: 32, label: 'SHIFT', ...keyQuad(0.0, 0.52, 0.14, 0.72) },
  ...['Z', 'X', 'C', 'V', 'B', 'N', 'M', '.'].map((label, i) => ({
    slot: 20 + i,
    label,
    ...keyQuad(0.14 + i * 0.086, 0.52, 0.14 + (i + 0.88) * 0.086, 0.72),
  })),
  { slot: 33, label: '↵', ...keyQuad(0.84, 0.50, 0.99, 0.72) },

  { slot: 34, label: 'CTRL', ...keyQuad(0.0, 0.76, 0.22, 0.96) },
  { slot: 28, label: 'SPACE', ...keyQuad(0.24, 0.76, 0.68, 0.96) },
  { slot: 35, label: 'ARW', ...keyQuad(0.71, 0.76, 0.99, 0.96) },
];

const pressedKeys = computed(() =>
  PROJECTED_KEYS.filter((k) => Boolean(props.input.activeSlots[k.slot]))
);

const mouseGlowPos = computed(() => ({
  x: 326 + (props.input.cursorNx - 0.5) * 32,
  y: 416 + (props.input.cursorNy - 0.5) * 16,
}));

function getHitElements(): HTMLImageElement[] {
  const el = imgRefs.value[activePose.value] ?? imgRefs.value.idle ?? null;
  return el ? [el] : [];
}

defineExpose({ getHitElements });
</script>

<template>
  <div class="bongo-rig">
    <div class="puppet-frame" :style="wholePuppetStyle">
      <img
        v-for="p in POSES"
        :key="p.key"
        :ref="(el) => setImgRef(p.key, el)"
        :src="p.src"
        :alt="p.alt"
        class="sprite-img"
        :class="{ active: activePose === p.key }"
        draggable="false"
      />

      <!-- Seamless Artist-Drawn Closed/Happy Eyes Overlay (Zero glasses/circle artifacts) -->
      <img
        :src="eyesHappyClean"
        alt=""
        class="sprite-img eye-overlay"
        :class="{ active: showClosedEyes }"
        draggable="false"
      />

      <!-- Exact Perspective Keycap Glow & Mouse Button Highlight Overlay -->
      <svg
        class="fx-overlay"
        viewBox="0 0 481 463"
        preserveAspectRatio="xMidYMid meet"
        xmlns="http://www.w3.org/2000/svg"
      >
        <defs>
          <filter id="cyanBloom" x="-50%" y="-50%" width="200%" height="200%">
            <feGaussianBlur stdDeviation="3" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
          <radialGradient id="mouseCursorHalo">
            <stop offset="0%" stop-color="#60ebff" stop-opacity="0.55" />
            <stop offset="100%" stop-color="#60ebff" stop-opacity="0" />
          </radialGradient>
        </defs>

        <g v-if="!isGamepadMode">
          <g v-for="k in pressedKeys" :key="k.slot" filter="url(#cyanBloom)">
            <polygon
              :points="k.points"
              :fill="k.slot === 28 ? 'rgba(255, 224, 92, 0.84)' : 'rgba(84, 238, 255, 0.86)'"
              stroke="#ffffff"
              stroke-width="1.5"
            />
            <circle
              :cx="k.cx"
              :cy="k.cy"
              r="13"
              fill="none"
              stroke="#7df4ff"
              stroke-width="1.8"
              opacity="0.82"
            />
          </g>

          <circle
            v-if="input.rightHandOnMouse"
            :cx="mouseGlowPos.x"
            :cy="mouseGlowPos.y"
            r="18"
            fill="url(#mouseCursorHalo)"
          />

          <g v-if="input.mouseLeftDown" filter="url(#cyanBloom)">
            <ellipse cx="312" cy="410" rx="13" ry="9" fill="rgba(84, 240, 255, 0.82)" stroke="#ffffff" stroke-width="1.5" />
            <circle cx="312" cy="410" r="22" fill="none" stroke="#6ceeff" stroke-width="2" opacity="0.8" />
          </g>

          <g v-if="input.mouseRightDown" filter="url(#cyanBloom)">
            <ellipse cx="337" cy="415" rx="13" ry="9" fill="rgba(255, 148, 224, 0.84)" stroke="#ffffff" stroke-width="1.5" />
            <circle cx="337" cy="415" r="22" fill="none" stroke="#ff9ee4" stroke-width="2" opacity="0.8" />
          </g>

          <ellipse
            v-if="input.mouseMiddleDown || input.wheelDir !== 0"
            cx="316"
            cy="417"
            rx="6"
            ry="9"
            fill="rgba(255, 226, 98, 0.9)"
            filter="url(#cyanBloom)"
          />
        </g>

        <!-- Live Gamepad Action Glows directly on her held blue-and-white controller -->
        <g v-else>
          <g v-if="padLeftActive" filter="url(#cyanBloom)">
            <circle
              :cx="192 + input.padLx * 8"
              :cy="374 + input.padLy * 7"
              r="11"
              fill="rgba(92, 236, 255, 0.52)"
              stroke="#ffffff"
              stroke-width="1.4"
            />
            <circle
              :cx="192 + input.padLx * 8"
              :cy="374 + input.padLy * 7"
              r="19"
              fill="none"
              stroke="#76f2ff"
              stroke-width="1.8"
              opacity="0.72"
            />
          </g>

          <g v-if="padRightActive && activeFaceColor" filter="url(#cyanBloom)">
            <circle
              :cx="252 + input.padRx * 7"
              :cy="370 + input.padRy * 6"
              r="11"
              :fill="activeFaceColor"
              fill-opacity="0.62"
              stroke="#ffffff"
              stroke-width="1.5"
            />
            <circle
              :cx="252 + input.padRx * 7"
              :cy="370 + input.padRy * 6"
              r="19"
              fill="none"
              :stroke="activeFaceColor"
              stroke-width="2"
              opacity="0.78"
            />
          </g>

          <!-- Shoulder trigger sparks (LB/LT on left, RB/RT on right) -->
          <g v-if="padShoulderLeft" filter="url(#cyanBloom)">
            <path d="M170 344 L179 332 M182 340 L187 328 M193 343 L196 333" stroke="#74f2ff" stroke-width="2.6" stroke-linecap="round" />
          </g>
          <g v-if="padShoulderRight" filter="url(#cyanBloom)">
            <path d="M276 344 L267 332 M264 340 L259 328 M253 343 L250 333" stroke="#ffe066" stroke-width="2.6" stroke-linecap="round" />
          </g>
        </g>
      </svg>
    </div>

    <div v-if="showCpsBadge && !hideBadge && (input.cps > 0 || input.combo > 0)" class="cps-badge">
      <span class="cps-dot" />
      <span class="cps-val">{{ input.cps.toFixed(1) }}</span>
      <span class="cps-unit">次/秒</span>
      <span v-if="input.combo >= 5" class="combo-tag">{{ input.combo }} 连击</span>
    </div>
  </div>
</template>

<style scoped>
.bongo-rig {
  position: relative;
  width: 100%;
  height: 100%;
  user-select: none;
  pointer-events: none;
}

.puppet-frame {
  position: absolute;
  left: 50%;
  bottom: 68px;
  width: 48%;
  height: 50%;
  margin-left: -24%;
  transform-origin: 50% 88%;
  transition: transform 75ms cubic-bezier(0.22, 1, 0.36, 1);
  will-change: transform;
}

.sprite-img {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: contain;
  opacity: 0;
  pointer-events: none;
  filter: drop-shadow(0 4px 8px rgba(13, 29, 64, 0.22));
}

.sprite-img.active {
  opacity: 1;
}

.eye-overlay {
  z-index: 3;
  filter: none;
}

.fx-overlay {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  z-index: 4;
  pointer-events: none;
}

.cps-badge {
  position: absolute;
  left: 50%;
  top: 86px;
  transform: translateX(-50%);
  z-index: 6;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 3px 10px;
  border-radius: 999px;
  background: rgba(18, 36, 74, 0.84);
  border: 1.5px solid rgba(114, 198, 255, 0.72);
  color: #e9f6ff;
  font-size: 11px;
  white-space: nowrap;
  box-shadow: 0 4px 14px rgba(11, 24, 54, 0.32);
  backdrop-filter: blur(6px);
}

.cps-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: #5be6ff;
  box-shadow: 0 0 8px #5be6ff;
}

.cps-val {
  font-size: 13px;
  font-weight: 700;
  color: #79eeff;
}

.cps-unit {
  opacity: 0.85;
  font-size: 10px;
}

.combo-tag {
  margin-left: 3px;
  padding: 1px 6px;
  border-radius: 999px;
  background: linear-gradient(135deg, #3c8eff, #64d2ff);
  color: #0b1c3d;
  font-weight: 700;
  font-size: 10px;
}
</style>
