<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import type { LiveInputVisualState } from '../core/petStateMachine';

import fireStage0 from '../assets/fire_stage_0.png';
import fireStage1 from '../assets/fire_stage_1.png';
import fireStage2 from '../assets/fire_stage_2.png';
import fireStage3 from '../assets/fire_stage_3.png';

const props = defineProps<{
  input: LiveInputVisualState;
  showCpsBadge: boolean;
  hidePill?: boolean;
}>();

const STAGES = [
  { idx: 0, src: fireStage0, alt: '大肥鱼轻松敲电脑' },
  { idx: 1, src: fireStage1, alt: '大肥鱼表情严肃敲电脑' },
  { idx: 2, src: fireStage2, alt: '大肥鱼认真冒火苗' },
  { idx: 3, src: fireStage3, alt: '大肥鱼头顶熊熊冒火狂敲' },
] as const;

const imgRefs = ref<Array<HTMLImageElement | null>>([null, null, null, null]);
function setStageRef(idx: number, el: unknown) {
  imgRefs.value[idx] = el as HTMLImageElement | null;
}

const clock = ref(0);
let rafId: number | null = null;

onMounted(() => {
  const t0 = performance.now();
  const tick = (now: number) => {
    clock.value = (now - t0) / 1000;
    rafId = window.requestAnimationFrame(tick);
  };
  rafId = window.requestAnimationFrame(tick);
});

onBeforeUnmount(() => {
  if (rafId !== null) window.cancelAnimationFrame(rafId);
});

const stage = computed(() => props.input.heatStage);

const stageBadgeText = computed(() => {
  const cpsStr = `${props.input.cps.toFixed(1)} 字/秒`;
  if (stage.value === 3) return `🌋 燃爆了 · ${cpsStr}`;
  if (stage.value === 2) return `🔥 开始冒火 · ${cpsStr}`;
  if (stage.value === 1) return `😤 严肃专注 · ${cpsStr}`;
  return `💻 轻松打字 · ${cpsStr}`;
});

// Organic typing motion: calm breathing at Stage 0 -> brisk energetic typing bounce & fiery rumble at Stage 3!
const spriteMotionStyle = computed(() => {
  const t = clock.value;
  const s = stage.value;
  const activeTap = props.input.leftPawDown || props.input.rightPawDown || props.input.mouseLeftDown;

  const breathFreq = 2.4 + s * 1.4;
  const breathAmp = 0.01 + s * 0.004;
  const scaleY = 1 + Math.sin(t * breathFreq) * breathAmp - (activeTap ? 0.018 : 0);
  const scaleX = 1 + (activeTap ? 0.012 : 0);

  // Rhythmic energetic typing bob + subtle intense rumble at Stage 2/3
  const tapDip = activeTap ? 3.2 + s * 0.9 : 0;
  const rumbleX =
    s === 3
      ? Math.sin(t * 48) * 1.9
      : s === 2 && activeTap
        ? Math.sin(t * 34) * 1.1
        : 0;
  const tilt =
    s >= 2
      ? Math.sin(t * (7 + s * 3)) * (0.9 + s * 0.45)
      : Math.sin(t * 2.2) * 0.8;

  return {
    transform: `translate(${rumbleX.toFixed(1)}px, ${tapDip.toFixed(1)}px) rotate(${tilt.toFixed(2)}deg) scale(${scaleX.toFixed(3)}, ${scaleY.toFixed(3)})`,
  };
});

function getHitElements(): HTMLImageElement[] {
  const el = imgRefs.value[stage.value] ?? imgRefs.value[0];
  return el ? [el] : [];
}

defineExpose({ getHitElements });
</script>

<template>
  <div class="fiery-stage" :class="`stage-${stage}`">
    <!-- Warm fiery ambient glow behind her at Stage 2/3 -->
    <div v-if="stage >= 2" class="fire-aura" :class="{ max: stage === 3 }" />

    <!-- Rising animated embers at Stage 2/3 -->
    <div v-if="stage >= 2" class="embers-layer">
      <span
        v-for="n in (stage === 3 ? 12 : 5)"
        :key="n"
        class="ember"
        :style="{
          left: `${28 + ((n * 19) % 44)}%`,
          animationDelay: `${(n * 170) % 1200}ms`,
          animationDuration: `${stage === 3 ? 850 + (n % 4) * 180 : 1350 + (n % 3) * 240}ms`,
        }"
      />
    </div>

    <!-- 4 Pixel-Aligned Artist-Drawn Progressive Sprites (Zero Flicker Crossfade) -->
    <div class="fiery-puppet" :style="spriteMotionStyle">
      <img
        v-for="item in STAGES"
        :key="item.idx"
        :ref="(el) => setStageRef(item.idx, el)"
        :src="item.src"
        :alt="item.alt"
        class="stage-img"
        :class="{ active: stage === item.idx }"
        draggable="false"
      />
    </div>

    <!-- Compact Heat & Speed Indicator Pill (smoothly hides while AI chat bubble is speaking above head) -->
    <div v-if="showCpsBadge && !hidePill" class="heat-pill" :class="`stage-${stage}`">
      <span class="heat-label">{{ stageBadgeText }}</span>
      <div class="heat-bar-track">
        <div class="heat-bar-fill" :style="{ width: `${Math.round(input.typingHeat)}%` }" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.fiery-stage {
  position: relative;
  width: 100%;
  height: 100%;
  user-select: none;
  pointer-events: none;
}

.fiery-puppet {
  position: absolute;
  left: 50%;
  bottom: 72px;
  width: 48%;
  height: 59%;
  margin-left: -24%;
  transform-origin: 50% 92%;
  transition: transform 65ms cubic-bezier(0.22, 1, 0.36, 1);
  will-change: transform;
}

.stage-img {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: contain;
  opacity: 0;
  transition: opacity 180ms ease;
  pointer-events: none;
  filter: drop-shadow(0 5px 10px rgba(14, 28, 60, 0.25));
}

.stage-img.active {
  opacity: 1;
}

.stage-3 .stage-img.active {
  filter: drop-shadow(0 0 14px rgba(255, 130, 38, 0.65)) drop-shadow(0 5px 10px rgba(14, 28, 60, 0.28));
}

.fire-aura {
  position: absolute;
  left: 50%;
  top: 22%;
  width: 170px;
  height: 170px;
  margin-left: -85px;
  border-radius: 50%;
  background: radial-gradient(circle, rgba(255, 160, 50, 0.28) 0%, rgba(255, 84, 24, 0.1) 45%, transparent 72%);
  animation: auraPulse 900ms ease-in-out infinite alternate;
}

.fire-aura.max {
  width: 205px;
  height: 205px;
  margin-left: -102.5px;
  background: radial-gradient(circle, rgba(255, 186, 56, 0.44) 0%, rgba(255, 72, 18, 0.2) 48%, transparent 74%);
  animation-duration: 420ms;
}

@keyframes auraPulse {
  0% { transform: scale(0.92); opacity: 0.72; }
  100% { transform: scale(1.08); opacity: 1; }
}

.embers-layer {
  position: absolute;
  inset: 0;
  overflow: hidden;
  z-index: 6;
}

.ember {
  position: absolute;
  top: 44%;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: radial-gradient(circle, #fff4a8 0%, #ff8a24 65%, #ff3b14 100%);
  box-shadow: 0 0 8px #ff7b1c;
  animation: emberRise 1s ease-out infinite;
}

@keyframes emberRise {
  0% { transform: translate(0, 12px) scale(0.6); opacity: 0; }
  20% { opacity: 1; }
  80% { opacity: 0.85; }
  100% { transform: translate(14px, -110px) scale(1.1); opacity: 0; }
}

.heat-pill {
  position: absolute;
  left: 50%;
  top: 44px;
  transform: translateX(-50%);
  z-index: 15;
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 124px;
  padding: 4px 10px;
  border-radius: 12px;
  background: rgba(16, 32, 68, 0.84);
  border: 1.5px solid rgba(114, 200, 255, 0.65);
  color: #eaf6ff;
  font-size: 11px;
  font-weight: 700;
  white-space: nowrap;
  box-shadow: 0 4px 14px rgba(10, 22, 52, 0.35);
  backdrop-filter: blur(6px);
  transition: border-color 180ms ease, background 180ms ease;
}

.heat-pill.stage-2 {
  border-color: #ffab40;
  background: rgba(54, 24, 16, 0.86);
  color: #ffe8b8;
}

.heat-pill.stage-3 {
  border-color: #ff5722;
  background: rgba(78, 18, 12, 0.9);
  color: #fff0a8;
  box-shadow: 0 0 16px rgba(255, 87, 34, 0.55);
}

.heat-bar-track {
  width: 100%;
  height: 4px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.16);
  overflow: hidden;
}

.heat-bar-fill {
  height: 100%;
  border-radius: 999px;
  background: linear-gradient(90deg, #52d8ff 0%, #ffd24d 55%, #ff4f1f 100%);
  transition: width 120ms ease-out;
}
</style>
