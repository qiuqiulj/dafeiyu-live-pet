import { computed, onBeforeUnmount, onMounted, reactive, ref } from 'vue';
import {
  CLICK_ANIMS,
  CUSTOM_FX_ANIMS,
  DRAG_ANIMS,
  IDLE_ANIMS,
  LIFE_CATEGORIES,
  MEME_CATALOG,
  MOVE_ANIMS,
  SLEEP_SET,
  TURN_ANIMS,
} from '../data/dshCatalog';
import {
  DEFAULT_CONFIG,
  type AppConfig,
  type AssetManifest,
  type BubbleState,
  type GamepadStyle,
  type InputPayload,
  type PetModeState,
  type ReactionPayload,
} from '../types';
import {
  buildAssetUrl,
  fetchAssetsManifest,
  fetchConfig,
  nudgeDesktopWindow,
  subscribeRuntimeEvents,
} from './bridge';

export interface FloatingKeyParticle {
  id: number;
  label: string;
  startX: number;
  driftX: number;
  rotDeg: number;
  tone: 'cyan' | 'sky' | 'gold' | 'fire';
}

export interface LiveInputVisualState {
  activeInputSource: 'keyboard' | 'gamepad';
  activeSlots: Record<number, boolean>;
  activePadButtons: Record<string, boolean>;
  padLx: number;
  padLy: number;
  padRx: number;
  padRy: number;
  padLt: number;
  padRt: number;
  lastSlot: number | null;
  lastKeyZone: 'left' | 'mid' | 'right' | 'space';
  lastLabel: string;
  recentKeyVisible: boolean;
  leftPawDown: boolean;
  rightPawDown: boolean;
  rightHandOnMouse: boolean;
  mouseLeftDown: boolean;
  mouseRightDown: boolean;
  mouseMiddleDown: boolean;
  wheelDir: number;
  cursorNx: number;
  cursorNy: number;
  cps: number;
  combo: number;
  typingHeat: number;
  heatStage: 0 | 1 | 2 | 3;
  tapPulse: number;
}

const PAD_LABEL_MAP: Record<GamepadStyle, Record<string, string>> = {
  xbox: {
    a: 'A',
    b: 'B',
    x: 'X',
    y: 'Y',
    lb: 'LB',
    rb: 'RB',
    lt: 'LT',
    rt: 'RT',
    l3: 'L3',
    r3: 'R3',
    back: 'VIEW',
    start: 'MENU',
    dpad_up: '↑',
    dpad_down: '↓',
    dpad_left: '←',
    dpad_right: '→',
  },
  ps: {
    a: '✕',
    b: '○',
    x: '□',
    y: '△',
    lb: 'L1',
    rb: 'R1',
    lt: 'L2',
    rt: 'R2',
    l3: 'L3',
    r3: 'R3',
    back: 'SHARE',
    start: 'OPT',
    dpad_up: '↑',
    dpad_down: '↓',
    dpad_left: '←',
    dpad_right: '→',
  },
  switch: {
    a: 'B',
    b: 'A',
    x: 'Y',
    y: 'X',
    lb: 'L',
    rb: 'R',
    lt: 'ZL',
    rt: 'ZR',
    l3: 'LS',
    r3: 'RS',
    back: '−',
    start: '+',
    dpad_up: '↑',
    dpad_down: '↓',
    dpad_left: '←',
    dpad_right: '→',
  },
};

export function formatPadButtonLabel(buttonId: string | undefined, style: GamepadStyle): string {
  if (!buttonId) return '🎮';
  return PAD_LABEL_MAP[style]?.[buttonId] ?? buttonId.toUpperCase();
}

function pickRandom<T>(arr: T[], avoid?: T): T {
  if (arr.length <= 1) return arr[0];
  const filtered = avoid !== undefined ? arr.filter((x) => x !== avoid) : arr;
  const pool = filtered.length > 0 ? filtered : arr;
  return pool[Math.floor(Math.random() * pool.length)];
}

export function usePetEngine(isObs: boolean) {
  const config = ref<AppConfig>({ ...DEFAULT_CONFIG });
  const manifest = ref<AssetManifest>({
    webm: [],
    memes: [],
    keymapFiles: [],
    obsUrl: 'http://127.0.0.1:19800/obs',
    assetsBaseUrl: 'http://127.0.0.1:19800/assets',
  });

  const state = ref<PetModeState>('idle_life');
  const currentAnim = ref<string>('待机呼吸休闲');
  const isLoopingAnim = ref<boolean>(false);
  const isMirrored = ref<boolean>(false);
  const videoPlaybackRate = ref<number>(1.0);
  const sleepPhase = ref<'none' | 'start' | 'loop' | 'end'>('none');
  const floatingKeys = ref<FloatingKeyParticle[]>([]);
  const modeToast = ref<string>('');

  const bubble = reactive<BubbleState>({
    visible: false,
    meme: undefined,
    text: undefined,
    isAiReply: false,
  });

  const inputState = reactive<LiveInputVisualState>({
    activeInputSource: 'keyboard',
    activeSlots: {},
    activePadButtons: {},
    padLx: 0,
    padLy: 0,
    padRx: 0,
    padRy: 0,
    padLt: 0,
    padRt: 0,
    lastSlot: null,
    lastKeyZone: 'left',
    lastLabel: '',
    recentKeyVisible: false,
    leftPawDown: false,
    rightPawDown: false,
    rightHandOnMouse: false,
    mouseLeftDown: false,
    mouseRightDown: false,
    mouseMiddleDown: false,
    wheelDir: 0,
    cursorNx: 0.5,
    cursorNy: 0.5,
    cps: 0,
    combo: 0,
    typingHeat: 0,
    heatStage: 0,
    tapPulse: 0,
  });

  const availableWebmSet = computed(() => new Set(manifest.value.webm));
  const availableMemesSet = computed(() => new Set(manifest.value.memes));

  const showLayeredKeymap = computed(
    () => state.value === 'keymap' && config.value.keymapMode === 'layered'
  );

  // Timers & rolling metrics
  let idleReturnTimer: number | null = null;
  let bubbleTimer: number | null = null;
  let memeCycleTimer: number | null = null;
  let reactionTimer: number | null = null;
  let leftPawReleaseTimer: number | null = null;
  let rightPawReleaseTimer: number | null = null;
  let wheelResetTimer: number | null = null;
  let recentKeyTimer: number | null = null;
  let modeToastTimer: number | null = null;
  let dragSafetyTimer: number | null = null;
  let moveStepTimer: number | null = null;
  let cpsDecayInterval: number | null = null;
  let lastClickSoundAt = 0;
  let lastHotkeyMemeAt = 0;
  let lastMoveTime = 0;
  let floatingKeySeq = 1;
  let hasInitializedConfig = false;
  let tapTimestamps: number[] = [];
  let smoothedCps = 0;
  const PRIVACY_SYMBOLS = ['✦', '🫧', '🐳', '♪', '★'];

  function getHeatThresholds(): [number, number, number] {
    const t = config.value.heatThresholds;
    if (Array.isArray(t) && t.length === 3 && t[0] > 0 && t[1] > t[0] && t[2] > t[1]) {
      return [t[0], t[1], t[2]];
    }
    return [3.0, 7.0, 12.5];
  }

  function computeHeatStage(cps: number): 0 | 1 | 2 | 3 {
    const [t1, t2, t3] = getHeatThresholds();
    if (cps >= t3) return 3;
    if (cps >= t2) return 2;
    if (cps >= t1) return 1;
    return 0;
  }

  function updateSpeedHeat(instantCps: number) {
    // Smooth EMA so single stray taps never spike straight into fire
    smoothedCps = smoothedCps * 0.72 + instantCps * 0.28;
    if (instantCps === 0 && smoothedCps < 0.15) smoothedCps = 0;
    const [, , t3] = getHeatThresholds();
    inputState.cps = Number(smoothedCps.toFixed(1));
    inputState.typingHeat = Math.min(100, Math.round((smoothedCps / (t3 * 1.15)) * 100));
    inputState.heatStage = computeHeatStage(smoothedCps);
  }

  function spawnFloatingKey(label: string, hand: 'left' | 'right' | 'both', slot?: number) {
    const id = floatingKeySeq++;
    // Launch along the left & right flanks above her head so letters NEVER cover her eyes/face!
    const isLeftFlank = hand === 'left' || (hand === 'both' && id % 2 === 0);
    let basePct = isLeftFlank ? 20 : 80;
    if (typeof slot === 'number' && slot !== 28) {
      basePct = isLeftFlank ? 15 + (slot % 5) * 3 : 74 + (slot % 5) * 3;
    }
    const jitter = (Math.random() - 0.5) * 8;
    const driftX = Math.round((isLeftFlank ? -14 : 14) + (Math.random() - 0.5) * 28);
    const rotDeg = Math.round((Math.random() - 0.5) * 22);
    const tones: Array<'cyan' | 'sky' | 'gold'> = ['cyan', 'sky', 'gold'];
    const tone: 'cyan' | 'sky' | 'gold' | 'fire' =
      inputState.heatStage >= 2 ? 'fire' : tones[id % tones.length];

    floatingKeys.value.push({
      id,
      label,
      startX: Math.max(10, Math.min(90, basePct + jitter)),
      driftX,
      rotDeg,
      tone,
    });
    if (floatingKeys.value.length > 20) {
      floatingKeys.value.shift();
    }
    window.setTimeout(() => {
      floatingKeys.value = floatingKeys.value.filter((p) => p.id !== id);
    }, 920);
  }

  function showModeToast(text: string) {
    modeToast.value = text;
    if (modeToastTimer !== null) window.clearTimeout(modeToastTimer);
    modeToastTimer = window.setTimeout(() => {
      modeToast.value = '';
    }, 2000);
  }
  let clickAudio: HTMLAudioElement | null = null;
  let unsubscribeEvents: (() => void) | null = null;

  const activeCustomFx = computed<'fiery_progressive' | null>(() => {
    const def = CUSTOM_FX_ANIMS[currentAnim.value];
    return def ? def.fx : null;
  });

  // Strictly active ONLY while in keymap state + video_speed mode (guarantees clean return to idle_life!)
  const showFieryTyping = computed(
    () => state.value === 'keymap' && config.value.keymapMode === 'video_speed'
  );

  const resolvedWebmName = computed(() => {
    const def = CUSTOM_FX_ANIMS[currentAnim.value];
    return def ? def.baseWebm : currentAnim.value;
  });

  function hasWebm(name: string): boolean {
    if (name in CUSTOM_FX_ANIMS) return true;
    return availableWebmSet.value.size === 0 || availableWebmSet.value.has(name);
  }

  function showBubble(opts: { meme?: string; text?: string; durationMs?: number; isAiReply?: boolean }) {
    if (bubbleTimer !== null) window.clearTimeout(bubbleTimer);
    bubble.meme = opts.meme;
    bubble.text = opts.text;
    bubble.isAiReply = Boolean(opts.isAiReply);
    bubble.visible = Boolean(opts.meme || opts.text);
    const duration = opts.durationMs ?? 4500;
    bubbleTimer = window.setTimeout(() => {
      bubble.visible = false;
      bubble.isAiReply = false;
    }, duration);
  }

  function popRandomMeme(durationMs = 4500) {
    const valid = MEME_CATALOG.filter(
      (m) => availableMemesSet.value.size === 0 || availableMemesSet.value.has(m.name)
    );
    if (valid.length === 0) return;
    const chosen = pickRandom(valid);
    showBubble({ meme: chosen.name, text: chosen.caption, durationMs });
  }

  function stopMoveNudge() {
    if (moveStepTimer !== null) {
      window.clearInterval(moveStepTimer);
      moveStepTimer = null;
    }
  }

  function playAnimation(name: string, opts?: { loop?: boolean; rate?: number }) {
    const target = hasWebm(name) ? name : IDLE_ANIMS[0];
    currentAnim.value = target;
    isLoopingAnim.value = Boolean(opts?.loop);
    videoPlaybackRate.value = opts?.rate ?? 1.0;
  }

  function rollNextLifeAnimation() {
    if (state.value !== 'idle_life') return;
    stopMoveNudge();

    const fixed = isObs || config.value.fixedPosition;
    const idleW = 12;
    const turnW = fixed ? 0 : 6;
    const moveW = fixed ? 0 : 6;
    const categories = LIFE_CATEGORIES.filter((c) => !(c.noMirror && isMirrored.value));
    const catTotal = categories.reduce((sum, c) => sum + c.weight, 0);
    const total = idleW + turnW + moveW + catTotal;
    let roll = Math.random() * total;

    if (roll < idleW) {
      playAnimation(pickRandom(IDLE_ANIMS));
      return;
    }
    roll -= idleW;

    if (roll < turnW) {
      isMirrored.value = !isMirrored.value;
      playAnimation(pickRandom(TURN_ANIMS));
      return;
    }
    roll -= turnW;

    if (roll < moveW) {
      const moveClip = pickRandom(MOVE_ANIMS);
      playAnimation(moveClip);
      // Gentle screen wandering on desktop
      const dir = isMirrored.value ? 1 : -1;
      let steps = 0;
      moveStepTimer = window.setInterval(() => {
        steps += 1;
        if (state.value !== 'idle_life' || steps > 22) {
          stopMoveNudge();
          return;
        }
        if (steps >= 5 && steps <= 18) {
          void nudgeDesktopWindow(dir * 6, 0);
        }
      }, 120);
      return;
    }
    roll -= moveW;

    for (const cat of categories) {
      if (roll < cat.weight) {
        const pool = cat.actions.filter(hasWebm);
        if (pool.length > 0) {
          playAnimation(pickRandom(pool, currentAnim.value));
          return;
        }
      }
      roll -= cat.weight;
    }

    playAnimation(IDLE_ANIMS[0]);
  }

  function enterIdleLife() {
    if (state.value === 'sleep' || state.value === 'drag' || state.value === 'live_reaction') {
      return;
    }
    state.value = 'idle_life';
    videoPlaybackRate.value = 1.0;
    inputState.combo = 0;
    tapTimestamps = [];
    smoothedCps = 0;
    inputState.cps = 0;
    inputState.typingHeat = 0;
    inputState.heatStage = 0;
    for (const k of Object.keys(inputState.activeSlots)) {
      delete inputState.activeSlots[Number(k)];
    }
    for (const k of Object.keys(inputState.activePadButtons)) {
      delete inputState.activePadButtons[k];
    }
    inputState.padLx = 0;
    inputState.padLy = 0;
    inputState.padRx = 0;
    inputState.padRy = 0;
    inputState.padLt = 0;
    inputState.padRt = 0;
    inputState.recentKeyVisible = false;
    inputState.leftPawDown = false;
    inputState.rightPawDown = false;
    inputState.rightHandOnMouse = false;
    inputState.mouseLeftDown = false;
    inputState.mouseRightDown = false;
    inputState.mouseMiddleDown = false;
    inputState.wheelDir = 0;
    rollNextLifeAnimation();
  }

  function classifyKeyZone(slot: number, hand: 'left' | 'right' | 'both'): 'left' | 'mid' | 'right' | 'space' {
    if (slot === 28 || hand === 'both') return 'space';
    if (hand === 'right' || slot === 30 || slot === 33 || slot === 35) return 'right';
    if ([2, 3, 4, 12, 13, 14, 22, 23, 24].includes(slot)) return 'mid';
    return 'left';
  }

  function resetIdleReturnTimer() {
    if (idleReturnTimer !== null) window.clearTimeout(idleReturnTimer);
    const delayMs = Math.max(1000, Math.round(config.value.idleTimeoutSec * 1000));
    idleReturnTimer = window.setTimeout(() => {
      if (state.value === 'keymap') {
        enterIdleLife();
      }
    }, delayMs);
  }

  function recordTap() {
    const now = performance.now();
    tapTimestamps.push(now);
    const cutoff = now - 2000;
    tapTimestamps = tapTimestamps.filter((t) => t >= cutoff);
    const instantCps = tapTimestamps.length / 2.0;
    updateSpeedHeat(instantCps);
    inputState.combo += 1;
    inputState.tapPulse += 1;
  }

  function handleGlobalInput(payload: InputPayload) {
    if (typeof payload.nx === 'number' && typeof payload.ny === 'number') {
      inputState.cursorNx = payload.nx;
      inputState.cursorNy = payload.ny;
    }

    if (!config.value.keymapEnabled) return;
    if (state.value === 'sleep' || state.value === 'drag' || state.value === 'live_reaction') {
      return;
    }

    const isKey = payload.kind === 'key_down' || payload.kind === 'key_up';
    const isPadBtn = payload.kind === 'pad_down' || payload.kind === 'pad_up';
    const isPadAxis = payload.kind === 'pad_axis';
    const isMouseBtn = payload.kind === 'mouse_down' || payload.kind === 'mouse_up';
    const isWheel = payload.kind === 'mouse_wheel';
    const isMove = payload.kind === 'mouse_move';

    // Handle Gamepad input (buttons + analog sticks/triggers)
    if (isPadBtn || isPadAxis) {
      if (!config.value.gamepadEnabled) return;

      if (typeof payload.lx === 'number') inputState.padLx = payload.lx;
      if (typeof payload.ly === 'number') inputState.padLy = payload.ly;
      if (typeof payload.rx === 'number') inputState.padRx = payload.rx;
      if (typeof payload.ry === 'number') inputState.padRy = payload.ry;
      if (typeof payload.lt === 'number') inputState.padLt = payload.lt;
      if (typeof payload.rt === 'number') inputState.padRt = payload.rt;

      if (isPadAxis) {
        const leftStickMoved = Math.hypot(inputState.padLx, inputState.padLy) >= 0.25;
        const rightStickMoved = Math.hypot(inputState.padRx, inputState.padRy) >= 0.25;
        if (!leftStickMoved && !rightStickMoved) {
          return;
        }
        inputState.activeInputSource = 'gamepad';
        if (state.value !== 'keymap') {
          stopMoveNudge();
          state.value = 'keymap';
          isMirrored.value = false;
          tapTimestamps = [];
          smoothedCps = 0;
          inputState.cps = 0;
          inputState.typingHeat = 0;
          inputState.heatStage = 0;
        }
        resetIdleReturnTimer();
        if (leftStickMoved) {
          inputState.leftPawDown = true;
          if (leftPawReleaseTimer !== null) window.clearTimeout(leftPawReleaseTimer);
          leftPawReleaseTimer = window.setTimeout(() => {
            inputState.leftPawDown = false;
          }, 160);
        }
        if (rightStickMoved) {
          inputState.rightHandOnMouse = false;
          inputState.rightPawDown = true;
          if (rightPawReleaseTimer !== null) window.clearTimeout(rightPawReleaseTimer);
          rightPawReleaseTimer = window.setTimeout(() => {
            inputState.rightPawDown = false;
          }, 160);
        }
        return;
      }

      // Ignore lone pad_up when already idle
      if (payload.kind === 'pad_up' && state.value !== 'keymap') {
        return;
      }

      const btnId = payload.button ?? '';
      const slot = payload.slot ?? 0;
      if (payload.kind === 'pad_down') {
        inputState.activeInputSource = 'gamepad';
        if (state.value !== 'keymap') {
          stopMoveNudge();
          state.value = 'keymap';
          isMirrored.value = false;
          tapTimestamps = [];
          smoothedCps = 0;
          inputState.cps = 0;
          inputState.typingHeat = 0;
          inputState.heatStage = 0;
        }
        resetIdleReturnTimer();
        recordTap();
        if (btnId) inputState.activePadButtons[btnId] = true;
        inputState.activeSlots[slot] = true;
        inputState.lastSlot = slot;
        const hand = payload.hand ?? 'right';
        inputState.lastKeyZone = classifyKeyZone(slot, hand);
        const displayLabel = config.value.privacyMode
          ? PRIVACY_SYMBOLS[inputState.tapPulse % PRIVACY_SYMBOLS.length]
          : formatPadButtonLabel(btnId, config.value.gamepadStyle || 'xbox');
        inputState.lastLabel = displayLabel;
        inputState.recentKeyVisible = true;
        spawnFloatingKey(displayLabel, hand, slot);
        if (recentKeyTimer !== null) window.clearTimeout(recentKeyTimer);
        recentKeyTimer = window.setTimeout(() => {
          inputState.recentKeyVisible = false;
        }, 650);

        if (hand === 'left' || hand === 'both') {
          inputState.leftPawDown = true;
          if (leftPawReleaseTimer !== null) window.clearTimeout(leftPawReleaseTimer);
          leftPawReleaseTimer = window.setTimeout(() => {
            inputState.leftPawDown = false;
          }, 150);
        }
        if (hand === 'right' || hand === 'both') {
          inputState.rightHandOnMouse = false;
          inputState.rightPawDown = true;
          if (rightPawReleaseTimer !== null) window.clearTimeout(rightPawReleaseTimer);
          rightPawReleaseTimer = window.setTimeout(() => {
            inputState.rightPawDown = false;
          }, 150);
        }
      } else {
        if (btnId) delete inputState.activePadButtons[btnId];
        delete inputState.activeSlots[slot];
      }

      if (config.value.keymapMode === 'video_speed') {
        videoPlaybackRate.value = Math.min(2.2, Math.max(0.95, 1.0 + inputState.cps * 0.16));
      }
      return;
    }

    // ONLY keyboard (or gamepad above) enters or holds typing keymap state.
    // Clicking, scrolling, or moving the mouse NEVER switches away from daily idle form!
    if (!isKey) {
      if (config.value.keymapMode !== 'layered' || state.value !== 'keymap') {
        return;
      }
      if (isMove) {
        inputState.rightHandOnMouse = true;
        const now = performance.now();
        if (now - lastMoveTime > 900) {
          lastMoveTime = now;
        }
        return;
      }
      if (isMouseBtn) {
        inputState.rightHandOnMouse = true;
        const pressed = payload.kind === 'mouse_down';
        if (payload.button === 'left') inputState.mouseLeftDown = pressed;
        if (payload.button === 'right') inputState.mouseRightDown = pressed;
        if (payload.button === 'middle') inputState.mouseMiddleDown = pressed;
      } else if (isWheel) {
        inputState.rightHandOnMouse = true;
        inputState.wheelDir = payload.wheel ?? 1;
        if (wheelResetTimer !== null) window.clearTimeout(wheelResetTimer);
        wheelResetTimer = window.setTimeout(() => {
          inputState.wheelDir = 0;
        }, 180);
      }
      return;
    }

    // Ignore lone key_up when already idle so releasing a key never re-triggers keymap
    if (payload.kind === 'key_up' && state.value !== 'keymap') {
      return;
    }

    // Enter or stay in keymap mode strictly on keyboard key_down
    if (payload.kind === 'key_down') {
      inputState.activeInputSource = 'keyboard';
      if (state.value !== 'keymap') {
        stopMoveNudge();
        state.value = 'keymap';
        isMirrored.value = false;
        // Start fresh at Stage 0 calm smile on entry!
        tapTimestamps = [];
        smoothedCps = 0;
        inputState.cps = 0;
        inputState.typingHeat = 0;
        inputState.heatStage = 0;
      }
      resetIdleReturnTimer();
    }

    const slot = payload.slot ?? 0;
    if (payload.kind === 'key_down') {
      recordTap();
      inputState.activeSlots[slot] = true;
      inputState.lastSlot = slot;
      const hand = payload.hand ?? 'left';
      inputState.lastKeyZone = classifyKeyZone(slot, hand);
      const displayLabel = config.value.privacyMode
        ? PRIVACY_SYMBOLS[inputState.tapPulse % PRIVACY_SYMBOLS.length]
        : payload.label || '✦';
      inputState.lastLabel = displayLabel;
      inputState.recentKeyVisible = true;
      spawnFloatingKey(displayLabel, hand, slot);
      if (recentKeyTimer !== null) window.clearTimeout(recentKeyTimer);
      recentKeyTimer = window.setTimeout(() => {
        inputState.recentKeyVisible = false;
      }, 650);

      if (hand === 'left' || hand === 'both') {
        inputState.leftPawDown = true;
        if (leftPawReleaseTimer !== null) window.clearTimeout(leftPawReleaseTimer);
        leftPawReleaseTimer = window.setTimeout(() => {
          inputState.leftPawDown = false;
        }, 145);
      }
      if (hand === 'right' || hand === 'both') {
        inputState.rightHandOnMouse = false;
        inputState.rightPawDown = true;
        if (rightPawReleaseTimer !== null) window.clearTimeout(rightPawReleaseTimer);
        rightPawReleaseTimer = window.setTimeout(() => {
          inputState.rightPawDown = false;
        }, 145);
      }

      // Fun hotkey / combo meme easter egg
      const now = Date.now();
      if (
        config.value.hotkeyMemeEnabled &&
        now - lastHotkeyMemeAt > 16000 &&
        ((payload.special === 'enter' && inputState.combo >= 12) ||
          (inputState.combo > 0 && inputState.combo % 45 === 0))
      ) {
        lastHotkeyMemeAt = now;
        if (inputState.cps >= 6) {
          showBubble({
            meme: '压力一只大肥鱼',
            text: `手速 ${inputState.cps} 次/秒！大肥鱼跟不上了！`,
            durationMs: 3200,
          });
        } else {
          popRandomMeme(3200);
        }
      }
    } else {
      delete inputState.activeSlots[slot];
    }

    // Smoothly update speed in video_speed mode
    if (config.value.keymapMode === 'video_speed') {
      videoPlaybackRate.value = Math.min(2.2, Math.max(0.95, 1.0 + inputState.cps * 0.16));
    }
  }

  function handleVideoEnded() {
    if (state.value === 'keymap') {
      return;
    }
    if (state.value === 'sleep') {
      if (sleepPhase.value === 'start') {
        sleepPhase.value = 'loop';
        playAnimation(SLEEP_SET.loop, { loop: true });
      } else if (sleepPhase.value === 'end') {
        sleepPhase.value = 'none';
        state.value = 'idle_life';
        rollNextLifeAnimation();
      }
      return;
    }

    if (state.value === 'interact') {
      state.value = 'idle_life';
      rollNextLifeAnimation();
      return;
    }

    if (state.value === 'live_reaction') {
      // Wait for reaction timer or end smoothly
      if (reactionTimer === null) {
        state.value = 'idle_life';
        rollNextLifeAnimation();
      }
      return;
    }

    if (state.value === 'idle_life') {
      rollNextLifeAnimation();
    }
  }

  function handleReaction(reaction: ReactionPayload) {
    if (reaction.kind === 'sleep') {
      if (state.value === 'sleep') {
        // Wake up
        sleepPhase.value = 'end';
        showBubble({ text: '睡饱啦，大肥鱼满血复活！', durationMs: 3200 });
        playAnimation(SLEEP_SET.end, { loop: false });
      } else {
        stopMoveNudge();
        state.value = 'sleep';
        sleepPhase.value = 'start';
        showBubble({ meme: '深度睡眠', text: '好困……我先睡一会儿~', durationMs: 4000 });
        playAnimation(SLEEP_SET.start, { loop: false });
      }
      return;
    }

    if (reaction.kind === 'wake') {
      if (state.value === 'sleep') {
        sleepPhase.value = 'end';
        showBubble({ text: '唔……我醒啦！', durationMs: 3000 });
        playAnimation(SLEEP_SET.end, { loop: false });
      }
      return;
    }

    if (reaction.kind === 'meme') {
      if (reaction.meme) {
        const meta = MEME_CATALOG.find((m) => m.name === reaction.meme);
        showBubble({
          meme: reaction.meme,
          text: reaction.text ?? meta?.caption,
          durationMs: reaction.durationMs ?? 4500,
        });
      } else {
        popRandomMeme(reaction.durationMs ?? 4500);
      }
      return;
    }

    // Strict TTS-synchronized AI reply bubble lifecycle (opens on voice start, closes on voice end!)
    if (reaction.kind === 'bubble_show') {
      showBubble({
        meme: reaction.meme,
        text: reaction.text,
        durationMs: reaction.durationMs ?? 22000,
        isAiReply: true,
      });
      return;
    }

    if (reaction.kind === 'bubble_hide') {
      if (bubbleTimer !== null) {
        window.clearTimeout(bubbleTimer);
        bubbleTimer = null;
      }
      bubble.visible = false;
      bubble.isAiReply = false;
      return;
    }

    // AI Danmaku reply (silent mode fallback): pop up bubble without interrupting keyboard/gamepad poses
    if (reaction.kind === 'danmaku' && !reaction.animation) {
      showBubble({
        meme: reaction.meme,
        text: reaction.text,
        durationMs: reaction.durationMs ?? 6500,
        isAiReply: true,
      });
      return;
    }

    // High-priority live reaction or manual animation playback
    stopMoveNudge();
    if (reactionTimer !== null) window.clearTimeout(reactionTimer);
    state.value = 'live_reaction';
    sleepPhase.value = 'none';
    isMirrored.value = false;

    if (reaction.animation && hasWebm(reaction.animation)) {
      playAnimation(reaction.animation, { loop: false });
    } else if (reaction.kind === 'gift') {
      playAnimation('余额-钱袋满溢', { loop: false });
    }

    if (reaction.meme || reaction.text) {
      showBubble({
        meme: reaction.meme,
        text: reaction.text,
        durationMs: reaction.durationMs ?? 6500,
      });
    }

    const duration = reaction.durationMs ?? 7000;
    reactionTimer = window.setTimeout(() => {
      reactionTimer = null;
      if (state.value === 'live_reaction') {
        state.value = 'idle_life';
        rollNextLifeAnimation();
      }
    }, duration);
  }

  function handlePetClick() {
    if (isObs) return;
    if (state.value === 'sleep') {
      showBubble({ meme: '深度睡眠', text: '呼……别戳我，在睡觉呢~', durationMs: 2800 });
      return;
    }

    if (config.value.clickSoundEnabled) {
      const now = Date.now();
      if (now - lastClickSoundAt > 120) {
        lastClickSoundAt = now;
        if (!clickAudio) {
          clickAudio = new Audio(
            buildAssetUrl(manifest.value.assetsBaseUrl, 'sound', 'click-duck.wav')
          );
          clickAudio.volume = 0.45;
        }
        clickAudio.currentTime = 0;
        void clickAudio.play().catch(() => {});
      }
    }

    stopMoveNudge();
    state.value = 'interact';
    playAnimation(pickRandom(CLICK_ANIMS), { loop: false });
    if (config.value.memeEnabled) {
      popRandomMeme(3600);
    }
  }

  function setDraggingState(dragging: boolean) {
    if (isObs || state.value === 'sleep') return;
    if (dragSafetyTimer !== null) {
      window.clearTimeout(dragSafetyTimer);
      dragSafetyTimer = null;
    }
    if (dragging) {
      stopMoveNudge();
      state.value = 'drag';
      playAnimation(DRAG_ANIMS[0], { loop: true });
      dragSafetyTimer = window.setTimeout(() => {
        if (state.value === 'drag') {
          state.value = 'idle_life';
          rollNextLifeAnimation();
        }
      }, 6000);
    } else if (state.value === 'drag') {
      state.value = 'idle_life';
      rollNextLifeAnimation();
    }
  }

  function applyConfig(next: AppConfig) {
    const prevMode = config.value.keymapMode;
    config.value = { ...next };

    if (!next.keymapEnabled && state.value === 'keymap') {
      enterIdleLife();
    } else if (hasInitializedConfig && prevMode !== next.keymapMode) {
      // Reset typing speed/heat cleanly to Stage 0 calm on mode switch!
      tapTimestamps = [];
      smoothedCps = 0;
      inputState.cps = 0;
      inputState.typingHeat = 0;
      inputState.heatStage = 0;

      const scLabel = next.toggleShortcut || 'Ctrl+Q';
      showModeToast(
        next.keymapMode === 'layered'
          ? `🎹 已切换：Q版桌台键鼠态 (${scLabel})`
          : `🔥 已切换：渐进冒火敲电脑态 (${scLabel})`
      );
      if (next.keymapEnabled && state.value !== 'sleep' && state.value !== 'drag') {
        stopMoveNudge();
        state.value = 'keymap';
        isMirrored.value = false;
        resetIdleReturnTimer();
      }
    }

    hasInitializedConfig = true;
    scheduleMemeCycle();
  }

  function scheduleMemeCycle() {
    if (memeCycleTimer !== null) window.clearInterval(memeCycleTimer);
    if (!config.value.memeEnabled) return;
    const ms = Math.max(12, config.value.memeIntervalSec) * 1000;
    memeCycleTimer = window.setInterval(() => {
      if (state.value === 'idle_life' && config.value.memeEnabled && !bubble.visible) {
        if (Math.random() < 0.72) {
          popRandomMeme(4200);
        }
      }
    }, ms);
  }

  onMounted(async () => {
    // Subscribe immediately so no input events are missed during initial asset scan
    unsubscribeEvents = subscribeRuntimeEvents({
      onInput: handleGlobalInput,
      onConfig: applyConfig,
      onReaction: handleReaction,
    });

    const [cfg, man] = await Promise.all([fetchConfig(), fetchAssetsManifest()]);
    manifest.value = man;
    applyConfig(cfg);
    if (state.value === 'idle_life') {
      rollNextLifeAnimation();
    }

    cpsDecayInterval = window.setInterval(() => {
      const now = performance.now();
      const cutoff = now - 2000;
      tapTimestamps = tapTimestamps.filter((t) => t >= cutoff);
      const instantCps = tapTimestamps.length / 2.0;
      updateSpeedHeat(instantCps);
      if (state.value === 'keymap' && config.value.keymapMode === 'video_speed') {
        videoPlaybackRate.value = Math.min(2.2, Math.max(0.95, 1.0 + inputState.cps * 0.16));
      }
    }, 150);
  });

  onBeforeUnmount(() => {
    unsubscribeEvents?.();
    if (idleReturnTimer !== null) window.clearTimeout(idleReturnTimer);
    if (bubbleTimer !== null) window.clearTimeout(bubbleTimer);
    if (memeCycleTimer !== null) window.clearInterval(memeCycleTimer);
    if (reactionTimer !== null) window.clearTimeout(reactionTimer);
    if (leftPawReleaseTimer !== null) window.clearTimeout(leftPawReleaseTimer);
    if (rightPawReleaseTimer !== null) window.clearTimeout(rightPawReleaseTimer);
    if (wheelResetTimer !== null) window.clearTimeout(wheelResetTimer);
    if (recentKeyTimer !== null) window.clearTimeout(recentKeyTimer);
    if (modeToastTimer !== null) window.clearTimeout(modeToastTimer);
    if (dragSafetyTimer !== null) window.clearTimeout(dragSafetyTimer);
    if (cpsDecayInterval !== null) window.clearInterval(cpsDecayInterval);
    stopMoveNudge();
  });

  return {
    config,
    manifest,
    state,
    currentAnim,
    resolvedWebmName,
    activeCustomFx,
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
    handleReaction,
    popRandomMeme,
  };
}
