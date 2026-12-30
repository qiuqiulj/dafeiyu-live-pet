<script setup lang="ts">
import { computed } from 'vue';
import type { LiveInputVisualState } from '../core/petStateMachine';
import type { GamepadStyle } from '../types';

const props = defineProps<{
  input: LiveInputVisualState;
  styleMode: GamepadStyle;
}>();

const b = computed(() => props.input.activePadButtons);

const faceLabels = computed(() => {
  if (props.styleMode === 'ps') {
    return { a: '✕', b: '○', x: '□', y: '△', lb: 'L1', rb: 'R1', lt: 'L2', rt: 'R2' };
  }
  if (props.styleMode === 'switch') {
    return { a: 'B', b: 'A', x: 'Y', y: 'X', lb: 'L', rb: 'R', lt: 'ZL', rt: 'ZR' };
  }
  return { a: 'A', b: 'B', x: 'X', y: 'Y', lb: 'LB', rb: 'RB', lt: 'LT', rt: 'RT' };
});

const lsX = computed(() => 34 + props.input.padLx * 6);
const lsY = computed(() => 30 + props.input.padLy * 6);
const rsX = computed(() => 104 + props.input.padRx * 6);
const rsY = computed(() => 41 + props.input.padRy * 6);
const lsActive = computed(
  () => Boolean(b.value.l3) || Math.hypot(props.input.padLx, props.input.padLy) >= 0.22
);
const rsActive = computed(
  () => Boolean(b.value.r3) || Math.hypot(props.input.padRx, props.input.padRy) >= 0.22
);
const ltLit = computed(() => Boolean(b.value.lt) || props.input.padLt >= 0.15);
const rtLit = computed(() => Boolean(b.value.rt) || props.input.padRt >= 0.15);
</script>

<template>
  <div class="gamepad-hud">
    <svg viewBox="0 0 168 62" width="164" height="60" xmlns="http://www.w3.org/2000/svg">
      <!-- Triggers LT / RT -->
      <rect
        x="16"
        y="3"
        width="26"
        height="8"
        rx="4"
        :fill="ltLit ? '#64f0ff' : '#1b315e'"
        :stroke="ltLit ? '#ffffff' : '#4a7ec7'"
        stroke-width="1.2"
      />
      <text x="29" y="9.5" text-anchor="middle" class="lbl-sm" :class="{ dark: ltLit }">
        {{ faceLabels.lt }}
      </text>

      <rect
        x="126"
        y="3"
        width="26"
        height="8"
        rx="4"
        :fill="rtLit ? '#64f0ff' : '#1b315e'"
        :stroke="rtLit ? '#ffffff' : '#4a7ec7'"
        stroke-width="1.2"
      />
      <text x="139" y="9.5" text-anchor="middle" class="lbl-sm" :class="{ dark: rtLit }">
        {{ faceLabels.rt }}
      </text>

      <!-- Bumpers LB / RB -->
      <rect
        x="45"
        y="5"
        width="22"
        height="8"
        rx="4"
        :fill="b.lb ? '#70e8ff' : '#1d3669'"
        :stroke="b.lb ? '#ffffff' : '#4e84ce'"
        stroke-width="1.2"
      />
      <text x="56" y="11.2" text-anchor="middle" class="lbl-sm" :class="{ dark: b.lb }">
        {{ faceLabels.lb }}
      </text>

      <rect
        x="101"
        y="5"
        width="22"
        height="8"
        rx="4"
        :fill="b.rb ? '#70e8ff' : '#1d3669'"
        :stroke="b.rb ? '#ffffff' : '#4e84ce'"
        stroke-width="1.2"
      />
      <text x="112" y="11.2" text-anchor="middle" class="lbl-sm" :class="{ dark: b.rb }">
        {{ faceLabels.rb }}
      </text>

      <!-- Controller Body Shell -->
      <path
        d="M32 14 H136 C150 14 159 24 159 38 C159 50 151 58 140 58 C130 58 124 52 117 48 H51 C44 52 38 58 28 58 C17 58 9 50 9 38 C9 24 18 14 32 14 Z"
        fill="#102044"
        stroke="#62b4ff"
        stroke-width="1.6"
      />

      <!-- Center Back / Start -->
      <rect
        x="71"
        y="25"
        width="9"
        height="5"
        rx="2.5"
        :fill="b.back ? '#72f2ff' : '#24417a'"
        stroke="#5a94dc"
        stroke-width="0.9"
      />
      <rect
        x="88"
        y="25"
        width="9"
        height="5"
        rx="2.5"
        :fill="b.start ? '#72f2ff' : '#24417a'"
        stroke="#5a94dc"
        stroke-width="0.9"
      />

      <!-- Left Analog Stick -->
      <circle cx="34" cy="30" r="10.5" fill="#0a1632" stroke="#3f6eb4" stroke-width="1.2" />
      <circle
        :cx="lsX"
        :cy="lsY"
        r="6.2"
        :fill="lsActive ? '#60eeff' : '#2d5399'"
        :stroke="lsActive ? '#ffffff' : '#7cb8ff'"
        stroke-width="1.3"
      />

      <!-- D-Pad -->
      <g transform="translate(61, 41)">
        <rect
          x="-3.5"
          y="-10"
          width="7"
          height="8"
          rx="1.5"
          :fill="b.dpad_up ? '#66f2ff' : '#1f3a70'"
          stroke="#548ad4"
          stroke-width="0.9"
        />
        <rect
          x="-3.5"
          y="2"
          width="7"
          height="8"
          rx="1.5"
          :fill="b.dpad_down ? '#66f2ff' : '#1f3a70'"
          stroke="#548ad4"
          stroke-width="0.9"
        />
        <rect
          x="-10"
          y="-3.5"
          width="8"
          height="7"
          rx="1.5"
          :fill="b.dpad_left ? '#66f2ff' : '#1f3a70'"
          stroke="#548ad4"
          stroke-width="0.9"
        />
        <rect
          x="2"
          y="-3.5"
          width="8"
          height="7"
          rx="1.5"
          :fill="b.dpad_right ? '#66f2ff' : '#1f3a70'"
          stroke="#548ad4"
          stroke-width="0.9"
        />
        <rect x="-3.2" y="-3.2" width="6.4" height="6.4" fill="#183060" />
      </g>

      <!-- Right Analog Stick -->
      <circle cx="104" cy="41" r="9.5" fill="#0a1632" stroke="#3f6eb4" stroke-width="1.2" />
      <circle
        :cx="rsX"
        :cy="rsY"
        r="5.6"
        :fill="rsActive ? '#60eeff' : '#2d5399'"
        :stroke="rsActive ? '#ffffff' : '#7cb8ff'"
        stroke-width="1.3"
      />

      <!-- 4 Face Buttons (Y top, X left, B right, A bottom) -->
      <g>
        <!-- Y (top) -->
        <circle
          cx="134"
          cy="22"
          r="5.6"
          :fill="b.y ? '#ffe066' : '#233b6e'"
          :stroke="b.y ? '#ffffff' : '#d6b85a'"
          stroke-width="1.2"
        />
        <text x="134" y="24.5" text-anchor="middle" class="lbl-btn" :class="{ dark: b.y }">
          {{ faceLabels.y }}
        </text>

        <!-- X (left) -->
        <circle
          cx="123"
          cy="31"
          r="5.6"
          :fill="b.x ? '#5ce4ff' : '#233b6e'"
          :stroke="b.x ? '#ffffff' : '#58b4e8'"
          stroke-width="1.2"
        />
        <text x="123" y="33.5" text-anchor="middle" class="lbl-btn" :class="{ dark: b.x }">
          {{ faceLabels.x }}
        </text>

        <!-- B (right) -->
        <circle
          cx="145"
          cy="31"
          r="5.6"
          :fill="b.b ? '#ff7b82' : '#233b6e'"
          :stroke="b.b ? '#ffffff' : '#e0727a'"
          stroke-width="1.2"
        />
        <text x="145" y="33.5" text-anchor="middle" class="lbl-btn" :class="{ dark: b.b }">
          {{ faceLabels.b }}
        </text>

        <!-- A (bottom) -->
        <circle
          cx="134"
          cy="40"
          r="5.6"
          :fill="b.a ? '#58f29e' : '#233b6e'"
          :stroke="b.a ? '#ffffff' : '#58c98a'"
          stroke-width="1.2"
        />
        <text x="134" y="42.5" text-anchor="middle" class="lbl-btn" :class="{ dark: b.a }">
          {{ faceLabels.a }}
        </text>
      </g>
    </svg>
  </div>
</template>

<style scoped>
.gamepad-hud {
  position: absolute;
  left: 50%;
  bottom: 6px;
  transform: translateX(-50%);
  z-index: 16;
  pointer-events: none;
  display: flex;
  align-items: center;
  justify-content: center;
}

.lbl-sm {
  font-size: 6px;
  font-weight: 800;
  fill: #cfe8ff;
  font-family: system-ui, -apple-system, sans-serif;
}

.lbl-btn {
  font-size: 7.2px;
  font-weight: 900;
  fill: #e8f5ff;
  font-family: system-ui, -apple-system, sans-serif;
}

.lbl-sm.dark,
.lbl-btn.dark {
  fill: #081833;
}
</style>
