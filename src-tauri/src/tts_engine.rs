use crate::config::AppConfig;
use base64::Engine as _;
use std::sync::{Arc, RwLock};
use tauri::{AppHandle, Emitter};

#[derive(Clone)]
pub struct TtsEngine {
    app: AppHandle,
    config: Arc<RwLock<AppConfig>>,
}

impl TtsEngine {
    pub fn new(app: AppHandle, config: Arc<RwLock<AppConfig>>) -> Self {
        Self { app, config }
    }

    /// Synthesize and play TTS strictly on the desktop `pet` window (Desktop Audio, zero echo!).
    /// When `bubble_text` is provided, the pet's head chat bubble is strictly bound to speech start & end!
    pub fn speak_async(
        &self,
        text: String,
        bubble_text: Option<String>,
        bubble_meme: Option<String>,
        force: bool,
    ) {
        let cleaned = sanitize_tts_text(&text);
        if cleaned.is_empty() {
            return;
        }
        let cfg = self.config.read().map(|g| g.clone()).unwrap_or_default();
        if !cfg.tts_enabled && !force {
            return;
        }

        let app = self.app.clone();
        tauri::async_runtime::spawn(async move {
            match cfg.tts_provider.as_str() {
                "feiyu_voice" => {
                    let text_c = cleaned.clone();
                    let cfg_c = cfg.clone();
                    let res = tauri::async_runtime::spawn_blocking(move || {
                        synth_feiyu_voice(&cfg_c, &text_c)
                    })
                    .await;
                    match res {
                        Ok(Ok((mime, bytes))) => {
                            emit_audio_to_pet(
                                &app,
                                &mime,
                                &bytes,
                                cfg.tts_volume,
                                bubble_text.as_deref(),
                                bubble_meme.as_deref(),
                            );
                            return;
                        }
                        Ok(Err(e)) => {
                            let _ = app.emit(
                                "fatfish-tts-status",
                                serde_json::json!({ "ok": false, "message": format!("FeiyuVoice 本地服务未就绪（已回退内置调音）: {e}") }),
                            );
                        }
                        Err(_) => {}
                    }
                    emit_browser_tts(
                        &app,
                        &cfg,
                        &cleaned,
                        bubble_text.as_deref(),
                        bubble_meme.as_deref(),
                    );
                }
                "gptsovits" => {
                    let text_c = cleaned.clone();
                    let cfg_c = cfg.clone();
                    let res = tauri::async_runtime::spawn_blocking(move || {
                        synth_gptsovits(&cfg_c, &text_c)
                    })
                    .await;
                    match res {
                        Ok(Ok((mime, bytes))) => {
                            emit_audio_to_pet(
                                &app,
                                &mime,
                                &bytes,
                                cfg.tts_volume,
                                bubble_text.as_deref(),
                                bubble_meme.as_deref(),
                            );
                            return;
                        }
                        Ok(Err(e)) => {
                            let _ = app.emit(
                                "fatfish-tts-status",
                                serde_json::json!({ "ok": false, "message": format!("GPT-SoVITS 连接失败（已自动回退内置调音）: {e}") }),
                            );
                        }
                        Err(_) => {}
                    }
                    emit_browser_tts(
                        &app,
                        &cfg,
                        &cleaned,
                        bubble_text.as_deref(),
                        bubble_meme.as_deref(),
                    );
                }
                "openai_tts" => {
                    let text_c = cleaned.clone();
                    let cfg_c = cfg.clone();
                    let res = tauri::async_runtime::spawn_blocking(move || {
                        synth_openai_tts(&cfg_c, &text_c)
                    })
                    .await;
                    match res {
                        Ok(Ok((mime, bytes))) => {
                            emit_audio_to_pet(
                                &app,
                                &mime,
                                &bytes,
                                cfg.tts_volume,
                                bubble_text.as_deref(),
                                bubble_meme.as_deref(),
                            );
                            return;
                        }
                        Ok(Err(e)) => {
                            let _ = app.emit(
                                "fatfish-tts-status",
                                serde_json::json!({ "ok": false, "message": format!("云端 TTS 调用失败（已自动回退内置调音）: {e}") }),
                            );
                        }
                        Err(_) => {}
                    }
                    emit_browser_tts(
                        &app,
                        &cfg,
                        &cleaned,
                        bubble_text.as_deref(),
                        bubble_meme.as_deref(),
                    );
                }
                _ => {
                    emit_browser_tts(
                        &app,
                        &cfg,
                        &cleaned,
                        bubble_text.as_deref(),
                        bubble_meme.as_deref(),
                    );
                }
            }
        });
    }
}

fn sanitize_tts_text(raw: &str) -> String {
    let mut s = raw
        .replace("🐳", "")
        .replace("🔥", "")
        .replace("✨", "")
        .replace("✦", "")
        .replace('~', "～")
        .trim()
        .to_string();
    if !s.is_empty() {
        let ends_punct = matches!(
            s.chars().last(),
            Some('。' | '！' | '？' | '!' | '?' | '.' | '～' | '…')
        );
        if !ends_punct {
            s.push('。');
        }
    }
    s
}

/// Rebuild a canonical 44-byte PCM WAV (fixing streaming 0xFFFFFF00 headers from SiliconFlow),
/// apply gentle headroom scaling to prevent digital clipping/tearing, fade out the last 10ms,
/// and append trailing zero-PCM silence so Windows audio never cuts off the final syllable.
fn normalize_and_pad_wav(bytes: Vec<u8>, pad_ms: u32) -> Vec<u8> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return bytes;
    }
    let mut offset = 12usize;
    let mut audio_format: u16 = 0;
    let mut channels: u16 = 1;
    let mut sample_rate: u32 = 32000;
    let mut bits_per_sample: u16 = 16;
    let mut pcm_range: Option<(usize, usize)> = None;

    while offset + 8 <= bytes.len() {
        let chunk_id = &bytes[offset..offset + 4];
        let chunk_size = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;
        let payload_start = offset + 8;
        if chunk_id == b"fmt " && payload_start + 16 <= bytes.len() {
            audio_format = u16::from_le_bytes([bytes[payload_start], bytes[payload_start + 1]]);
            channels =
                u16::from_le_bytes([bytes[payload_start + 2], bytes[payload_start + 3]]).max(1);
            sample_rate = u32::from_le_bytes([
                bytes[payload_start + 4],
                bytes[payload_start + 5],
                bytes[payload_start + 6],
                bytes[payload_start + 7],
            ])
            .max(8000);
            bits_per_sample =
                u16::from_le_bytes([bytes[payload_start + 14], bytes[payload_start + 15]]);
        } else if chunk_id == b"data" {
            let remaining = bytes.len().saturating_sub(payload_start);
            // SiliconFlow streaming WAV uses placeholder sizes like 0xFFFFFF00; clamp to actual bytes
            let actual_len = if chunk_size == 0 || chunk_size > remaining {
                remaining
            } else {
                chunk_size
            };
            pcm_range = Some((payload_start, payload_start + actual_len));
            break;
        }
        let step = chunk_size.saturating_add(chunk_size & 1);
        match payload_start.checked_add(step) {
            Some(next) if next > offset => offset = next,
            _ => break,
        }
    }

    let Some((pcm_start, pcm_end)) = pcm_range else {
        return bytes;
    };
    if audio_format != 1 || bits_per_sample != 16 || pcm_end <= pcm_start {
        return bytes;
    }

    let align = (channels as usize) * 2;
    let aligned_len = ((pcm_end - pcm_start) / align) * align;
    let raw_pcm = &bytes[pcm_start..pcm_start + aligned_len];
    let sample_count = aligned_len / 2;
    if sample_count == 0 {
        return bytes;
    }

    let mut samples: Vec<i16> = Vec::with_capacity(sample_count);
    let mut peak: i32 = 0;
    for pair in raw_pcm.chunks_exact(2) {
        let s = i16::from_le_bytes([pair[0], pair[1]]);
        let a = (s as i32).abs();
        if a > peak {
            peak = a;
        }
        samples.push(s);
    }

    // Gentle headroom limiter: prevent 32767 digital clipping / harsh tearing
    if peak > 27000 {
        let scale = 27000.0f32 / (peak as f32);
        for s in &mut samples {
            *s = ((*s as f32) * scale).round().clamp(-32767.0, 32767.0) as i16;
        }
    }

    // 10ms linear fade-out on the last frames to eliminate end-of-stream clicks
    let fade_frames = ((sample_rate / 100) as usize).min(samples.len() / (channels as usize));
    let ch = channels as usize;
    let total_frames = samples.len() / ch;
    for f in 0..fade_frames {
        let gain = (fade_frames - 1 - f) as f32 / (fade_frames.max(1) as f32);
        let frame_idx = total_frames - fade_frames + f;
        for c in 0..ch {
            let idx = frame_idx * ch + c;
            samples[idx] = ((samples[idx] as f32) * gain) as i16;
        }
    }

    // Append trailing zero-PCM silence
    let pad_samples = ((sample_rate as u64 * pad_ms as u64) / 1000) as usize * ch;
    let out_pcm_bytes = (samples.len() + pad_samples) * 2;
    let byte_rate = sample_rate * (channels as u32) * 2;
    let block_align = channels * 2;

    let mut out = Vec::with_capacity(44 + out_pcm_bytes);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36u32.saturating_add(out_pcm_bytes as u32)).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(out_pcm_bytes as u32).to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out.resize(44 + out_pcm_bytes, 0u8);
    out
}

fn emit_audio_to_pet(
    app: &AppHandle,
    mime: &str,
    bytes: &[u8],
    volume: f32,
    bubble_text: Option<&str>,
    bubble_meme: Option<&str>,
) {
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    let payload = serde_json::json!({
        "kind": "audio",
        "mime": mime,
        "dataBase64": b64,
        "volume": volume.clamp(0.0, 1.0),
        "bubbleText": bubble_text,
        "bubbleMeme": bubble_meme,
    });
    let _ = app.emit_to("pet", "fatfish-tts-play", payload);
    let _ = app.emit(
        "fatfish-tts-status",
        serde_json::json!({ "ok": true, "message": "专属音色合成成功，气泡与桌面音频同步播报中" }),
    );
}

fn emit_browser_tts(
    app: &AppHandle,
    cfg: &AppConfig,
    text: &str,
    bubble_text: Option<&str>,
    bubble_meme: Option<&str>,
) {
    let payload = serde_json::json!({
        "kind": "browser",
        "text": text,
        "voiceHint": cfg.tts_browser_voice,
        "pitch": cfg.tts_pitch.clamp(0.7, 1.8),
        "rate": cfg.tts_rate.clamp(0.7, 1.6),
        "volume": cfg.tts_volume.clamp(0.0, 1.0),
        "bubbleText": bubble_text,
        "bubbleMeme": bubble_meme,
    });
    let _ = app.emit_to("pet", "fatfish-tts-play", payload);
}

fn synth_feiyu_voice(cfg: &AppConfig, text: &str) -> Result<(String, Vec<u8>), String> {
    let url = if cfg.tts_feiyu_url.trim().is_empty() {
        "http://127.0.0.1:9880/tts"
    } else {
        cfg.tts_feiyu_url.trim()
    };
    let style = if cfg.tts_feiyu_style.trim() == "gentle" {
        "gentle"
    } else {
        "cute"
    };
    let body = serde_json::json!({
        "text": text,
        "style": style,
        "speed": cfg.tts_rate.clamp(0.75, 1.4),
    })
    .to_string();
    let (content_type, bytes) = winhttp_post_bytes(url, None, &body)?;
    let is_wav = content_type.contains("wav") || (bytes.len() >= 12 && &bytes[0..4] == b"RIFF");
    let final_bytes = if is_wav {
        normalize_and_pad_wav(bytes, 120)
    } else {
        bytes
    };
    Ok(("audio/wav".to_string(), final_bytes))
}

fn synth_gptsovits(cfg: &AppConfig, text: &str) -> Result<(String, Vec<u8>), String> {
    let url = if cfg.tts_gptsovits_url.trim().is_empty() {
        "http://127.0.0.1:9880/tts"
    } else {
        cfg.tts_gptsovits_url.trim()
    };
    let mut body_obj = serde_json::json!({
        "text": text,
        "text_lang": "zh",
        "prompt_lang": "zh",
        "media_type": "wav",
        "streaming_mode": false,
        "speed_factor": cfg.tts_rate.clamp(0.75, 1.5),
    });
    if !cfg.tts_ref_audio.trim().is_empty() {
        body_obj["ref_audio_path"] = serde_json::json!(cfg.tts_ref_audio.trim());
    }
    if !cfg.tts_ref_text.trim().is_empty() {
        body_obj["prompt_text"] = serde_json::json!(cfg.tts_ref_text.trim());
    }
    let body = body_obj.to_string();
    let (content_type, bytes) = winhttp_post_bytes(url, None, &body)?;
    let mime = if content_type.contains("mpeg") || content_type.contains("mp3") {
        "audio/mpeg"
    } else if content_type.contains("ogg") {
        "audio/ogg"
    } else {
        "audio/wav"
    };
    let final_bytes = if mime == "audio/wav" {
        normalize_and_pad_wav(bytes, 450)
    } else {
        bytes
    };
    Ok((mime.to_string(), final_bytes))
}

fn synth_openai_tts(cfg: &AppConfig, text: &str) -> Result<(String, Vec<u8>), String> {
    let url = cfg.tts_api_url.trim();
    if url.is_empty() {
        return Err("尚未填写云端 TTS API 地址".to_string());
    }
    let key = cfg.tts_api_key.trim();
    if key.is_empty() {
        return Err("尚未填写云端 TTS API Key".to_string());
    }
    let model = if cfg.tts_api_model.trim().is_empty() {
        "FunAudioLLM/CosyVoice2-0.5B"
    } else {
        cfg.tts_api_model.trim()
    };
    let voice = if cfg.tts_api_voice.trim().is_empty() {
        "FunAudioLLM/CosyVoice2-0.5B:diana"
    } else {
        cfg.tts_api_voice.trim()
    };
    let body = serde_json::json!({
        "model": model,
        "input": text,
        "voice": voice,
        "response_format": "wav",
        "sample_rate": 32000,
        "speed": cfg.tts_rate.clamp(0.7, 1.6),
    })
    .to_string();
    let (content_type, bytes) = winhttp_post_bytes(url, Some(key), &body)?;
    let is_wav = content_type.contains("wav") || (bytes.len() >= 12 && &bytes[0..4] == b"RIFF");
    let mime = if is_wav {
        "audio/wav"
    } else if content_type.contains("ogg") {
        "audio/ogg"
    } else {
        "audio/mpeg"
    };
    let final_bytes = if is_wav {
        normalize_and_pad_wav(bytes, 450)
    } else {
        bytes
    };
    Ok((mime.to_string(), final_bytes))
}

fn parse_url_parts(raw: &str) -> Result<(bool, String, u16, String), String> {
    let trimmed = raw.trim();
    let (secure, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        (false, r)
    } else {
        (false, trimmed)
    };
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], rest[idx..].to_string()),
        None => (rest, "/".to_string()),
    };
    let (host, port) = match host_port.rfind(':') {
        Some(idx) => {
            let p = host_port[idx + 1..]
                .parse::<u16>()
                .unwrap_or(if secure { 443 } else { 80 });
            (host_port[..idx].to_string(), p)
        }
        None => (host_port.to_string(), if secure { 443 } else { 80 }),
    };
    if host.is_empty() {
        return Err("无效的 TTS 服务地址".to_string());
    }
    Ok((secure, host, port, path))
}

#[cfg(target_os = "windows")]
fn winhttp_post_bytes(
    url: &str,
    bearer_key: Option<&str>,
    json_body: &str,
) -> Result<(String, Vec<u8>), String> {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use windows::core::{s, w};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    type HInternet = *mut c_void;
    type FnWinHttpOpen =
        unsafe extern "system" fn(*const u16, u32, *const u16, *const u16, u32) -> HInternet;
    type FnWinHttpSetTimeouts = unsafe extern "system" fn(HInternet, i32, i32, i32, i32) -> i32;
    type FnWinHttpConnect = unsafe extern "system" fn(HInternet, *const u16, u16, u32) -> HInternet;
    type FnWinHttpOpenRequest = unsafe extern "system" fn(
        HInternet,
        *const u16,
        *const u16,
        *const u16,
        *const u16,
        *const *const u16,
        u32,
    ) -> HInternet;
    type FnWinHttpAddRequestHeaders =
        unsafe extern "system" fn(HInternet, *const u16, u32, u32) -> i32;
    type FnWinHttpSendRequest = unsafe extern "system" fn(
        HInternet,
        *const u16,
        u32,
        *const c_void,
        u32,
        u32,
        usize,
    ) -> i32;
    type FnWinHttpReceiveResponse = unsafe extern "system" fn(HInternet, *mut c_void) -> i32;
    type FnWinHttpQueryHeaders = unsafe extern "system" fn(
        HInternet,
        u32,
        *const u16,
        *mut c_void,
        *mut u32,
        *mut u32,
    ) -> i32;
    type FnWinHttpQueryDataAvailable = unsafe extern "system" fn(HInternet, *mut u32) -> i32;
    type FnWinHttpReadData =
        unsafe extern "system" fn(HInternet, *mut c_void, u32, *mut u32) -> i32;
    type FnWinHttpCloseHandle = unsafe extern "system" fn(HInternet) -> i32;

    const WINHTTP_ACCESS_TYPE_NO_PROXY: u32 = 1;
    const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
    const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
    const WINHTTP_ADDREQ_FLAG_ADD: u32 = 0x2000_0000;
    const WINHTTP_ADDREQ_FLAG_REPLACE: u32 = 0x8000_0000;
    const WINHTTP_QUERY_CONTENT_TYPE: u32 = 1;
    const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
    const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let (secure, host, port, path) = parse_url_parts(url)?;
    let is_local = host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost");

    unsafe {
        let dll =
            LoadLibraryW(w!("winhttp.dll")).map_err(|e| format!("无法加载 winhttp.dll: {e}"))?;
        macro_rules! load_fn {
            ($name:literal, $ty:ty) => {{
                let p = GetProcAddress(dll, s!($name))
                    .ok_or_else(|| format!("winhttp 缺少符号 {}", $name))?;
                std::mem::transmute::<*const c_void, $ty>(p as *const c_void)
            }};
        }

        let winhttp_open = load_fn!("WinHttpOpen", FnWinHttpOpen);
        let winhttp_set_timeouts = load_fn!("WinHttpSetTimeouts", FnWinHttpSetTimeouts);
        let winhttp_connect = load_fn!("WinHttpConnect", FnWinHttpConnect);
        let winhttp_open_request = load_fn!("WinHttpOpenRequest", FnWinHttpOpenRequest);
        let winhttp_add_headers = load_fn!("WinHttpAddRequestHeaders", FnWinHttpAddRequestHeaders);
        let winhttp_send = load_fn!("WinHttpSendRequest", FnWinHttpSendRequest);
        let winhttp_recv = load_fn!("WinHttpReceiveResponse", FnWinHttpReceiveResponse);
        let winhttp_query_headers = load_fn!("WinHttpQueryHeaders", FnWinHttpQueryHeaders);
        let winhttp_query_avail =
            load_fn!("WinHttpQueryDataAvailable", FnWinHttpQueryDataAvailable);
        let winhttp_read = load_fn!("WinHttpReadData", FnWinHttpReadData);
        let winhttp_close = load_fn!("WinHttpCloseHandle", FnWinHttpCloseHandle);

        let agent = to_wide("DaFeiYuLivePet-TTS/1.0");
        // Never send localhost GPT-SoVITS traffic through a system proxy!
        let access_type = if is_local {
            WINHTTP_ACCESS_TYPE_NO_PROXY
        } else {
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY
        };
        let mut h_session = winhttp_open(agent.as_ptr(), access_type, null(), null(), 0);
        if h_session.is_null() {
            h_session = winhttp_open(agent.as_ptr(), 0, null(), null(), 0);
        }
        if h_session.is_null() {
            return Err("WinHttpOpen 初始化失败".to_string());
        }
        winhttp_set_timeouts(h_session, 6000, 8000, 20000, 45000);

        let host_w = to_wide(&host);
        let h_connect = winhttp_connect(h_session, host_w.as_ptr(), port, 0);
        if h_connect.is_null() {
            winhttp_close(h_session);
            return Err(format!("无法连接 TTS 服务 {}:{}", host, port));
        }

        let verb_w = to_wide("POST");
        let path_w = to_wide(&path);
        let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 };
        let h_request = winhttp_open_request(
            h_connect,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            null(),
            null(),
            null(),
            flags,
        );
        if h_request.is_null() {
            winhttp_close(h_connect);
            winhttp_close(h_session);
            return Err("创建 TTS HTTP 请求失败".to_string());
        }

        let mut headers = String::from("Content-Type: application/json\r\n");
        if let Some(k) = bearer_key {
            headers.push_str(&format!("Authorization: Bearer {}\r\n", k));
        }
        let headers_w = to_wide(&headers);
        winhttp_add_headers(
            h_request,
            headers_w.as_ptr(),
            u32::MAX,
            WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
        );

        let body_bytes = json_body.as_bytes();
        let sent = winhttp_send(
            h_request,
            null(),
            0,
            body_bytes.as_ptr() as *const c_void,
            body_bytes.len() as u32,
            body_bytes.len() as u32,
            0,
        );
        if sent == 0 || winhttp_recv(h_request, null_mut()) == 0 {
            winhttp_close(h_request);
            winhttp_close(h_connect);
            winhttp_close(h_session);
            return Err(format!("连接 {}:{} 失败（请确认服务已启动）", host, port));
        }

        let mut status_code: u32 = 0;
        let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
        winhttp_query_headers(
            h_request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            &mut status_code as *mut u32 as *mut c_void,
            &mut status_len,
            null_mut(),
        );

        let mut ct_buf = vec![0u16; 128];
        let mut ct_bytes = (ct_buf.len() * 2) as u32;
        let content_type = if winhttp_query_headers(
            h_request,
            WINHTTP_QUERY_CONTENT_TYPE,
            null(),
            ct_buf.as_mut_ptr() as *mut c_void,
            &mut ct_bytes,
            null_mut(),
        ) != 0
        {
            String::from_utf16_lossy(&ct_buf[..(ct_bytes as usize / 2)])
                .trim_end_matches('\0')
                .to_lowercase()
        } else {
            String::new()
        };

        let mut resp_bytes: Vec<u8> = Vec::new();
        loop {
            let mut avail: u32 = 0;
            if winhttp_query_avail(h_request, &mut avail) == 0 || avail == 0 {
                break;
            }
            let mut chunk = vec![0u8; avail as usize];
            let mut read: u32 = 0;
            if winhttp_read(
                h_request,
                chunk.as_mut_ptr() as *mut c_void,
                avail,
                &mut read,
            ) == 0
                || read == 0
            {
                break;
            }
            resp_bytes.extend_from_slice(&chunk[..read as usize]);
            if resp_bytes.len() > 8 * 1024 * 1024 {
                break;
            }
        }

        winhttp_close(h_request);
        winhttp_close(h_connect);
        winhttp_close(h_session);

        if status_code < 200 || status_code >= 300 {
            let snippet: String = String::from_utf8_lossy(&resp_bytes)
                .chars()
                .take(160)
                .collect();
            return Err(format!("HTTP {}: {}", status_code, snippet));
        }
        if resp_bytes.len() < 128 {
            return Err("TTS 返回的音频内容为空".to_string());
        }
        Ok((content_type, resp_bytes))
    }
}

#[cfg(not(target_os = "windows"))]
fn winhttp_post_bytes(
    _url: &str,
    _bearer_key: Option<&str>,
    _json_body: &str,
) -> Result<(String, Vec<u8>), String> {
    Err("仅支持 Windows 平台".to_string())
}
