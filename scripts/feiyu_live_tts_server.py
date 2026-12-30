"""Warm resident local HTTP TTS server for Esmerubphire/FeiyuVoice-CosyVoice3.

Optimized for low-latency live streaming on NVIDIA RTX GPUs:
- FP16 Tensor Core acceleration + TF32 + cuDNN benchmark
- Pre-cached zero-shot speaker embeddings (zero per-call CPU ONNX overhead)
- Startup CUDA kernel warm-up so even the very first danmaku is fast
"""
import argparse
import io
import json
import os
import sys
import threading
import time
from pathlib import Path

os.environ.setdefault("HF_HUB_OFFLINE", "1")
os.environ.setdefault("TRANSFORMERS_OFFLINE", "1")
os.environ.setdefault("PYTHONDONTWRITEBYTECODE", "1")
os.environ.setdefault("OMP_NUM_THREADS", "4")

SERVER_ROOT = Path(__file__).resolve().parent
PACKAGE_DIR = SERVER_ROOT / "models" / "FeiyuVoice-CosyVoice3"
COSYVOICE_REPO = SERVER_ROOT.parent / "runtime_tts" / "source"

sys.path[:0] = [
    str(SERVER_ROOT),
    str(COSYVOICE_REPO),
    str(COSYVOICE_REPO / "third_party" / "Matcha-TTS"),
]

import numpy as np
import onnxruntime as ort
import soundfile as sf
import torch
import torchaudio
import uvicorn
from fastapi import FastAPI, HTTPException
from fastapi.responses import Response
from pydantic import BaseModel

if torch.cuda.is_available():
    torch.backends.cuda.matmul.allow_tf32 = True
    torch.backends.cudnn.allow_tf32 = True
    # Must be False for variable-length speech tensors (True causes 12s+ autotune stall per length!)
    torch.backends.cudnn.benchmark = False


# Torchaudio 2.11 on Windows routes torchaudio.load -> torchcodec; use soundfile directly!
def _soundfile_torchaudio_load(filepath, *args, **kwargs):
    data, sr = sf.read(str(filepath), dtype="float32", always_2d=True)
    return torch.from_numpy(data.T.copy()), int(sr)


torchaudio.load = _soundfile_torchaudio_load

# Force ONNX sessions to CPU (matches official FeiyuVoice-CosyVoice3 adapter)
_orig_ort_session = ort.InferenceSession


def _cpu_ort_session(path_or_bytes, sess_options=None, providers=None, provider_options=None, **kwargs):
    return _orig_ort_session(
        path_or_bytes,
        sess_options=sess_options,
        providers=["CPUExecutionProvider"],
        **kwargs,
    )


ort.InferenceSession = _cpu_ort_session

from cosyvoice.cli.cosyvoice import AutoModel
from cosyvoice.utils.common import set_all_random_seed


class TtsRequest(BaseModel):
    text: str
    style: str = "cute"
    speed: float = 1.0


class FeiyuResidentEngine:
    def __init__(self, package_dir: Path, default_style: str = "cute", use_fp16: bool = False):
        self.package_dir = package_dir.resolve()
        self.manifest = json.loads((self.package_dir / "manifest.json").read_text(encoding="utf-8"))
        self.lock = threading.Lock()
        self.current_style = None
        self.use_fp16 = bool(use_fp16 and torch.cuda.is_available())
        self.device_name = torch.cuda.get_device_name(0) if torch.cuda.is_available() else "CPU"
        base_dir = self.package_dir / self.manifest["base_model_dir"]
        t0 = time.perf_counter()
        print(
            f"[FeiyuVoice] Loading CosyVoice3 ({'FP16' if self.use_fp16 else 'FP32'}) on {self.device_name}...",
            flush=True,
        )
        os.chdir(COSYVOICE_REPO)
        self.voice = AutoModel(
            model_dir=str(base_dir),
            fp16=self.use_fp16,
            load_trt=False,
            load_vllm=False,
        )
        self.base_llm_path = (base_dir / "llm.pt").resolve()

        # Pre-compute and cache speaker embeddings for ALL styles once (eliminates CPU ONNX per call!)
        params = self.manifest["inference"]
        self.spk_ids: dict[str, str] = {}
        for style_name, meta in self.manifest["styles"].items():
            ref_wav = str((self.package_dir / meta["reference_audio"]).resolve())
            prompt_text = params["prompt_prefix"] + meta["reference_text"]
            spk_id = f"feiyu_{style_name}"
            self.voice.add_zero_shot_spk(prompt_text, ref_wav, spk_id)
            self.spk_ids[style_name] = spk_id
            print(f"[FeiyuVoice] Cached speaker embedding: {spk_id}", flush=True)

        self._switch_style_locked(default_style)

        # Warm up CUDA kernels so the very first live danmaku has zero JIT lag
        try:
            _ = self.synth_wav_bytes("大肥鱼就绪啦！", style=default_style, speed=1.0)
        except Exception as exc:
            print(f"[FeiyuVoice] Warmup skipped: {exc}", flush=True)

        print(
            f"[FeiyuVoice] Ready in {time.perf_counter() - t0:.2f}s "
            f"(style={self.current_style}, fp16={self.use_fp16}, sr={self.voice.sample_rate})",
            flush=True,
        )

    def _switch_style_locked(self, style: str):
        styles = self.manifest["styles"]
        if style not in styles:
            style = self.manifest.get("default_style", "cute")
        if self.current_style == style:
            return
        selected = styles[style]
        ckpt = (self.package_dir / selected["llm_checkpoint"]).resolve()
        print(f"[FeiyuVoice] Switching style -> {style} ({ckpt.name})", flush=True)
        state = torch.load(ckpt, map_location="cpu", weights_only=True)
        self.voice.model.llm.load_state_dict(state, strict=True)
        del state
        if self.use_fp16:
            self.voice.model.llm.half()
        self.voice.model.llm.eval()
        self.current_style = style

    def synth_wav_bytes(self, text: str, style: str = "cute", speed: float = 1.0) -> bytes:
        cleaned = (text or "").strip()
        if not cleaned:
            raise ValueError("Empty text")
        if cleaned[-1] not in "。！？!?.,～…":
            cleaned += "。"

        with self.lock:
            self._switch_style_locked(style)
            params = self.manifest["inference"]
            spk_id = self.spk_ids[self.current_style]
            use_speed = float(max(0.75, min(1.4, speed or params.get("speed", 1.0))))
            set_all_random_seed(int(params.get("seed", 42)))

            t0 = time.perf_counter()
            with torch.inference_mode():
                chunks = [
                    x["tts_speech"].detach().cpu().numpy()[0]
                    for x in self.voice.inference_zero_shot(
                        cleaned,
                        "",
                        "",
                        zero_shot_spk_id=spk_id,
                        stream=False,
                        speed=use_speed,
                        text_frontend=True,
                    )
                ]
            if not chunks:
                raise RuntimeError("CosyVoice3 returned empty audio")
            audio = np.concatenate(chunks).astype(np.float32)
            peak = float(np.max(np.abs(audio)))
            if peak <= 1e-4 or not np.isfinite(audio).all():
                raise RuntimeError("Invalid audio output")

            # Gentle headroom scaling + 10ms fade-out + 300ms trailing silence
            gain = min(1.0, 0.90 / peak)
            audio = audio * gain
            sr = int(self.voice.sample_rate)
            fade = min(int(sr * 0.01), len(audio))
            if fade > 1:
                audio[-fade:] *= np.linspace(1.0, 0.0, fade, dtype=np.float32)
            pad = np.zeros(int(sr * 0.30), dtype=np.float32)
            audio = np.concatenate([audio, pad])

            buf = io.BytesIO()
            sf.write(buf, audio, sr, format="WAV", subtype="PCM_16")
            dt = time.perf_counter() - t0
            print(
                f"[FeiyuVoice] Synthesized {len(cleaned)} chars ({self.current_style}, fp16={self.use_fp16}) "
                f"-> {len(audio)/sr:.2f}s audio in {dt:.2f}s",
                flush=True,
            )
            return buf.getvalue()


engine: FeiyuResidentEngine | None = None
app = FastAPI(title="FeiyuVoice CosyVoice3 Live TTS")


@app.get("/health")
def health():
    return {
        "status": "ok" if engine is not None else "loading",
        "engine": "FeiyuVoice-CosyVoice3",
        "fp16": engine.use_fp16 if engine else None,
        "style": engine.current_style if engine else None,
        "device": engine.device_name if engine else None,
    }


@app.post("/tts")
def tts_endpoint(req: TtsRequest):
    if engine is None:
        raise HTTPException(503, "FeiyuVoice model is still loading")
    try:
        wav_bytes = engine.synth_wav_bytes(req.text, style=req.style, speed=req.speed)
        return Response(content=wav_bytes, media_type="audio/wav")
    except Exception as exc:
        raise HTTPException(500, f"TTS synthesis failed: {exc}")


def main():
    global engine
    parser = argparse.ArgumentParser()
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=9880)
    parser.add_argument("--style", default="cute", choices=("cute", "gentle"))
    parser.add_argument("--fp16", action="store_true", help="Enable FP16 mode")
    args = parser.parse_args()
    engine = FeiyuResidentEngine(PACKAGE_DIR, default_style=args.style, use_fp16=args.fp16)
    uvicorn.run(app, host=args.host, port=args.port, log_level="warning")


if __name__ == "__main__":
    main()
