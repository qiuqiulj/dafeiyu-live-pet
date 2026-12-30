import { dispatchReaction, subscribeTtsPlay } from './bridge';
import type { TtsPlayPayload } from '../types';

function pickBestChineseVoice(hint?: string): SpeechSynthesisVoice | null {
  if (typeof window === 'undefined' || !('speechSynthesis' in window)) return null;
  const voices = window.speechSynthesis.getVoices();
  if (!voices.length) return null;

  if (hint) {
    const exact = voices.find((v) => v.name === hint);
    if (exact) return exact;
  }

  // Prefer cute / lively Chinese neural & female voices in priority order
  const preferredKeywords = [
    'Xiaoyi',
    'Xiaoshuang',
    'Xiaomeng',
    'Xiaoxiao',
    'Xiaohan',
    'Yaoyao',
    'Xiaochen',
    'Huihui',
  ];
  for (const kw of preferredKeywords) {
    const found = voices.find((v) => v.name.toLowerCase().includes(kw.toLowerCase()));
    if (found) return found;
  }
  const anyZh = voices.find((v) => v.lang.toLowerCase().startsWith('zh'));
  return anyZh ?? voices[0] ?? null;
}

export function listLocalChineseVoices(): string[] {
  if (typeof window === 'undefined' || !('speechSynthesis' in window)) return [];
  const voices = window.speechSynthesis.getVoices();
  const zh = voices.filter((v) => v.lang.toLowerCase().startsWith('zh')).map((v) => v.name);
  return zh.length > 0 ? zh : voices.map((v) => v.name);
}

export function initDesktopTtsPlayer(): () => void {
  const queue: TtsPlayPayload[] = [];
  let playing = false;
  let currentAudio: HTMLAudioElement | null = null;
  let currentUrl: string | null = null;
  let audioCtx: AudioContext | null = null;
  let currentSource: AudioBufferSourceNode | null = null;
  let safetyTimer: number | null = null;
  let hideTailTimer: number | null = null;
  let disposed = false;

  // Warm up WebView2 speechSynthesis voice list
  if (typeof window !== 'undefined' && 'speechSynthesis' in window) {
    window.speechSynthesis.getVoices();
  }

  const clearTimers = () => {
    if (safetyTimer !== null) {
      window.clearTimeout(safetyTimer);
      safetyTimer = null;
    }
    if (hideTailTimer !== null) {
      window.clearTimeout(hideTailTimer);
      hideTailTimer = null;
    }
  };

  const cleanupAudio = () => {
    if (currentSource) {
      try {
        currentSource.onended = null;
        currentSource.stop();
        currentSource.disconnect();
      } catch {
        // Ignore already-stopped AudioBufferSourceNode
      }
      currentSource = null;
    }
    if (currentAudio) {
      currentAudio.pause();
      currentAudio.onended = null;
      currentAudio.onerror = null;
      currentAudio = null;
    }
    if (currentUrl) {
      URL.revokeObjectURL(currentUrl);
      currentUrl = null;
    }
  };

  const syncBubbleShow = (item: TtsPlayPayload) => {
    if (hideTailTimer !== null) {
      window.clearTimeout(hideTailTimer);
      hideTailTimer = null;
    }
    if (!item.bubbleText) return;
    void dispatchReaction({
      kind: 'bubble_show',
      meme: item.bubbleMeme,
      text: item.bubbleText,
      durationMs: 22000, // Hard safety cap; normally closed immediately on voice end
    });
  };

  const syncBubbleHideIfIdle = () => {
    if (queue.length > 0) return; // Next queued utterance will replace bubble seamlessly
    if (hideTailTimer !== null) window.clearTimeout(hideTailTimer);
    hideTailTimer = window.setTimeout(() => {
      hideTailTimer = null;
      if (!playing && queue.length === 0) {
        void dispatchReaction({ kind: 'bubble_hide' });
      }
    }, 320);
  };

  const pumpNext = () => {
    if (disposed || playing) return;
    const item = queue.shift();
    if (!item) return;
    playing = true;

    let finished = false;
    const finishItem = () => {
      if (finished) return;
      finished = true;
      if (safetyTimer !== null) {
        window.clearTimeout(safetyTimer);
        safetyTimer = null;
      }
      cleanupAudio();
      playing = false;
      if (queue.length > 0) {
        pumpNext();
      } else {
        syncBubbleHideIfIdle();
      }
    };

    // Safety cap (20s) so a stalled speech engine can never leave the bubble stuck forever
    safetyTimer = window.setTimeout(finishItem, 20000);

    if (item.kind === 'audio' && item.dataBase64) {
      try {
        const bin = atob(item.dataBase64);
        const bytes = new Uint8Array(bin.length);
        for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
        const vol = Math.max(0, Math.min(1, item.volume ?? 0.85));

        const playViaHtmlAudio = () => {
          const blob = new Blob([bytes], { type: item.mime || 'audio/wav' });
          const url = URL.createObjectURL(blob);
          cleanupAudio();
          currentUrl = url;
          const audio = new Audio(url);
          audio.volume = vol;
          currentAudio = audio;
          audio.onended = () => {
            window.setTimeout(finishItem, 120);
          };
          audio.onerror = () => {
            // Even if audio fails, keep bubble visible briefly instead of vanishing at 0ms
            window.setTimeout(finishItem, 4500);
          };
          syncBubbleShow(item);
          void audio.play().catch(() => {
            window.setTimeout(finishItem, 4500);
          });
        };

        // Prefer Web Audio API (sample-accurate full-buffer PCM playback, zero stutter/tail-cut),
        // but NEVER hang on a suspended AudioContext waiting for a user gesture!
        const Ctx = window.AudioContext || (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
        if (Ctx) {
          if (!audioCtx || audioCtx.state === 'closed') {
            audioCtx = new Ctx();
          }
          const ctx = audioCtx;
          const bufCopy = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
          const ensureRunning =
            ctx.state === 'running'
              ? Promise.resolve(true)
              : Promise.race([
                  ctx.resume().then(() => ctx.state === 'running').catch(() => false),
                  new Promise<boolean>((resolve) => window.setTimeout(() => resolve(ctx.state === 'running'), 220)),
                ]);
          void ensureRunning
            .then((running) => {
              if (!running) {
                throw new Error('AudioContext suspended');
              }
              return ctx.decodeAudioData(bufCopy);
            })
            .then((decoded) => {
              if (finished || disposed) return;
              cleanupAudio();
              const src = ctx.createBufferSource();
              src.buffer = decoded;
              const gain = ctx.createGain();
              gain.gain.value = vol;
              src.connect(gain);
              gain.connect(ctx.destination);
              currentSource = src;
              src.onended = () => {
                window.setTimeout(finishItem, 60);
              };
              syncBubbleShow(item);
              src.start(0);
            })
            .catch(() => {
              if (!finished && !disposed) playViaHtmlAudio();
            });
          return;
        }

        playViaHtmlAudio();
        return;
      } catch {
        finishItem();
        return;
      }
    }

    if (item.kind === 'browser' && item.text && 'speechSynthesis' in window) {
      try {
        window.speechSynthesis.cancel();
        const utter = new SpeechSynthesisUtterance(item.text);
        utter.lang = 'zh-CN';
        const voice = pickBestChineseVoice(item.voiceHint);
        if (voice) utter.voice = voice;
        utter.pitch = Math.max(0.6, Math.min(2.0, item.pitch ?? 1.28));
        utter.rate = Math.max(0.6, Math.min(1.8, item.rate ?? 1.12));
        utter.volume = Math.max(0, Math.min(1, item.volume ?? 0.85));
        utter.onstart = () => syncBubbleShow(item);
        utter.onend = finishItem;
        utter.onerror = finishItem;
        // Show immediately in case WebView2 fires onstart late or skips it
        syncBubbleShow(item);
        window.speechSynthesis.speak(utter);
        return;
      } catch {
        finishItem();
        return;
      }
    }

    finishItem();
  };

  const unsub = subscribeTtsPlay((payload) => {
    if (disposed) return;
    if (queue.length >= 2) {
      queue.shift();
    }
    queue.push(payload);
    pumpNext();
  });

  return () => {
    disposed = true;
    unsub();
    clearTimers();
    cleanupAudio();
    if (typeof window !== 'undefined' && 'speechSynthesis' in window) {
      window.speechSynthesis.cancel();
    }
  };
}
