use crate::config::AppConfig;
use crate::events::{ReactionPayload, ServerBroadcast};
use crate::tts_engine::TtsEngine;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use tokio::sync::broadcast;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DanmakuInput {
    #[serde(default, alias = "nickname", alias = "author", alias = "uname")]
    pub user: String,
    #[serde(default, alias = "content", alias = "message", alias = "msg")]
    pub text: String,
    /// True when the streamer themselves sent this message (priority reply + host banter)
    #[serde(default)]
    pub is_host: bool,
    /// When true (manual test or host/mention priority), bypasses cooldown
    #[serde(default)]
    pub force: bool,
    /// When true (browser bridge), awaits DeepSeek reply and returns it in HTTP response
    #[serde(default)]
    pub sync: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DanmakuReplyResult {
    pub status: String,
    pub user: String,
    pub reply: Option<String>,
    pub chat_text: Option<String>,
    pub meme: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiReplyLog {
    pub id: u64,
    pub ts: u64,
    pub user: String,
    pub danmaku: String,
    pub reply: String,
    pub meme: Option<String>,
    /// "ok" | "error" | "skipped"
    pub status: String,
    pub error: Option<String>,
}

#[derive(Clone)]
struct ChatTurn {
    role: String,
    content: String,
}

struct AiRuntimeState {
    in_flight: bool,
    last_reply_at: Option<Instant>,
    recent_msgs: HashMap<String, Instant>,
    history: VecDeque<ChatTurn>,
    logs: VecDeque<AiReplyLog>,
    next_id: u64,
}

impl Default for AiRuntimeState {
    fn default() -> Self {
        Self {
            in_flight: false,
            last_reply_at: None,
            recent_msgs: HashMap::new(),
            history: VecDeque::with_capacity(14),
            logs: VecDeque::with_capacity(30),
            next_id: 1,
        }
    }
}

#[derive(Clone)]
pub struct AiAssistant {
    app: AppHandle,
    config: Arc<RwLock<AppConfig>>,
    tx: broadcast::Sender<ServerBroadcast>,
    tts: TtsEngine,
    rt: Arc<Mutex<AiRuntimeState>>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn pick_reply_meme(danmaku: &str, reply: &str, seq: u64) -> String {
    let combined = format!("{} {}", danmaku, reply);
    if combined.contains("礼")
        || combined.contains("钱")
        || combined.contains("老板")
        || combined.contains("大气")
        || combined.contains("厉害")
        || combined.contains("牛")
        || combined.contains("666")
    {
        return "厉害了我的鲸".to_string();
    }
    if combined.contains("寄")
        || combined.contains("死")
        || combined.contains("菜")
        || combined.contains("血压")
        || combined.contains("难")
        || combined.contains("红温")
        || combined.contains("破防")
    {
        return "压力一只大肥鱼".to_string();
    }
    if combined.contains("睡") || combined.contains("困") || combined.contains("晚安") {
        return "深度睡眠".to_string();
    }
    if combined.contains("吃") || combined.contains("饿") || combined.contains("饭") || combined.contains("夜宵") {
        return "吃白饭的大肥鱼".to_string();
    }
    if combined.contains("可爱") || combined.contains("萌") || combined.contains("贴贴") || combined.contains("喜欢") {
        return "可爱".to_string();
    }
    let pool = [
        "可爱",
        "哦鲸鲸",
        "Ciallo",
        "厉害了我的鲸",
        "吃饱饱摸肚子",
        "先养着吧",
    ];
    pool[(seq as usize) % pool.len()].to_string()
}

fn sanitize_reply(raw: &str) -> String {
    let cleaned = raw
        .replace("**", "")
        .replace("__", "")
        .replace('`', "")
        .replace('\r', " ")
        .replace('\n', " ");
    let trimmed = cleaned.trim().trim_matches('"').trim_matches('“').trim_matches('”');
    // Keep concise (<= 28 chars) so both large-font head bubble AND Douyin 35-char public chat stay clean & un-truncated
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() > 28 {
        let mut s: String = chars[..27].iter().collect();
        s.push('…');
        s
    } else {
        trimmed.to_string()
    }
}

impl AiAssistant {
    pub fn new(
        app: AppHandle,
        config: Arc<RwLock<AppConfig>>,
        tx: broadcast::Sender<ServerBroadcast>,
        tts: TtsEngine,
    ) -> Self {
        Self {
            app,
            config,
            tx,
            tts,
            rt: Arc::new(Mutex::new(AiRuntimeState::default())),
        }
    }

    pub fn get_logs(&self) -> Vec<AiReplyLog> {
        self.rt
            .lock()
            .map(|g| g.logs.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn clear_history(&self) {
        if let Ok(mut g) = self.rt.lock() {
            g.history.clear();
        }
    }

    fn record_log(&self, log: AiReplyLog) {
        if let Ok(mut g) = self.rt.lock() {
            g.logs.push_front(log.clone());
            while g.logs.len() > 30 {
                g.logs.pop_back();
            }
        }
        let _ = self.app.emit("fatfish-ai-log", &log);
    }

    /// Process incoming danmaku asynchronously; returns immediately (used by Tauri command & GIF beacon).
    pub fn handle_danmaku(&self, input: DanmakuInput) -> Result<String, String> {
        let this = self.clone();
        let (tx, _) = tokio::sync::oneshot::channel::<DanmakuReplyResult>();
        this.spawn_danmaku_task(input, Some(tx))
    }

    /// Process incoming danmaku and await the DeepSeek reply so browser bridge can post it to live chat!
    pub async fn handle_danmaku_sync(&self, input: DanmakuInput) -> Result<DanmakuReplyResult, String> {
        let (tx, rx) = tokio::sync::oneshot::channel::<DanmakuReplyResult>();
        let status = self.spawn_danmaku_task(input.clone(), Some(tx))?;
        if status != "queued" {
            return Ok(DanmakuReplyResult {
                status,
                user: input.user,
                reply: None,
                chat_text: None,
                meme: None,
                error: None,
            });
        }
        rx.await
            .map_err(|_| "AI 回复任务已取消".to_string())
    }

    fn spawn_danmaku_task(
        &self,
        input: DanmakuInput,
        reply_tx: Option<tokio::sync::oneshot::Sender<DanmakuReplyResult>>,
    ) -> Result<String, String> {
        let user = {
            let u = input.user.trim();
            if u.is_empty() {
                "热心观众".to_string()
            } else {
                u.chars().take(20).collect()
            }
        };
        let text = input.text.trim().to_string();
        if text.is_empty() {
            return Err("弹幕内容为空".to_string());
        }
        // Prevent self-reply infinite loop when 大肥鱼 posts her own reply to live chat
        if text.starts_with("[大肥鱼]")
            || text.starts_with("【大肥鱼】")
            || text.starts_with("大肥鱼：")
            || text.starts_with("大肥鱼:")
            || text.starts_with("🐳")
        {
            return Ok("self_ignored".to_string());
        }

        let cfg = self.config.read().map(|g| g.clone()).unwrap_or_default();
        if !cfg.ai_enabled && !input.force {
            return Ok("disabled".to_string());
        }
        let api_key = cfg.ai_api_key.trim().to_string();
        if api_key.is_empty() {
            let msg = "尚未配置 DeepSeek API Key，请先在控制台填入".to_string();
            if input.force {
                let id = self.next_log_id();
                self.record_log(AiReplyLog {
                    id,
                    ts: now_ms(),
                    user,
                    danmaku: text,
                    reply: String::new(),
                    meme: None,
                    status: "error".to_string(),
                    error: Some(msg.clone()),
                });
            }
            return Err(msg);
        }

        let cooldown = Duration::from_secs(cfg.ai_cooldown_sec.clamp(2, 60) as u64);
        let dedup_key = format!("{}::{}", user, text);
        let history_snapshot: Vec<ChatTurn>;
        let log_id: u64;

        {
            let mut g = self.rt.lock().map_err(|e| e.to_string())?;
            let now = Instant::now();
            g.recent_msgs
                .retain(|_, seen| now.duration_since(*seen) < Duration::from_secs(20));

            if !input.force {
                if g.recent_msgs.contains_key(&dedup_key) {
                    return Ok("duplicate".to_string());
                }
                if g.in_flight {
                    return Ok("busy".to_string());
                }
                if let Some(last) = g.last_reply_at {
                    if now.duration_since(last) < cooldown {
                        return Ok("cooldown".to_string());
                    }
                }
            }

            g.recent_msgs.insert(dedup_key, now);
            g.in_flight = true;
            g.last_reply_at = Some(now);
            log_id = g.next_id;
            g.next_id += 1;
            history_snapshot = g.history.iter().cloned().collect();
        }

        let this = self.clone();
        let is_host = input.is_host;
        let tts_enabled = cfg.tts_enabled;
        let base_url = cfg.ai_base_url.clone();
        let model = cfg.ai_model.clone();
        let system_prompt = cfg.ai_system_prompt.clone();
        let bubble_ms = (cfg.ai_bubble_duration_sec.clamp(3, 20) as u64) * 1000;

        tauri::async_runtime::spawn(async move {
            let mut messages = vec![serde_json::json!({
                "role": "system",
                "content": system_prompt,
            })];
            for turn in history_snapshot {
                messages.push(serde_json::json!({
                    "role": turn.role,
                    "content": turn.content,
                }));
            }
            let user_msg = if is_host {
                format!("主播本人「{}」亲自发弹幕说：{}", user, text)
            } else {
                format!("观众「{}」发弹幕说：{}", user, text)
            };
            messages.push(serde_json::json!({
                "role": "user",
                "content": user_msg.clone(),
            }));

            let body = serde_json::json!({
                "model": if model.trim().is_empty() { "deepseek-v4-pro" } else { model.trim() },
                "messages": messages,
                "temperature": 0.9,
                "max_tokens": 2048,
                "stream": false
            })
            .to_string();

            let url_clone = base_url.clone();
            let key_clone = api_key.clone();
            let result = tauri::async_runtime::spawn_blocking(move || {
                call_openai_compat_http(&url_clone, &key_clone, &body)
            })
            .await;

            match result {
                Ok(Ok(raw_reply)) => {
                    let reply = sanitize_reply(&raw_reply);
                    let meme = pick_reply_meme(&text, &reply, log_id);
                    let short_user: String = user.chars().take(6).collect();
                    let display_text = format!("@{}：{}", short_user, reply);
                    // Clean short format (no spammy square brackets, <= 36 chars) so Douyin mobile viewers receive it cleanly!
                    let chat_text = if is_host {
                        format!("大肥鱼：{}", reply)
                    } else {
                        format!("大肥鱼回{}：{}", short_user, reply)
                    };

                    if let Ok(mut g) = this.rt.lock() {
                        g.in_flight = false;
                        g.last_reply_at = Some(Instant::now());
                        g.history.push_back(ChatTurn {
                            role: "user".to_string(),
                            content: user_msg,
                        });
                        g.history.push_back(ChatTurn {
                            role: "assistant".to_string(),
                            content: reply.clone(),
                        });
                        while g.history.len() > 10 {
                            g.history.pop_front();
                        }
                    }

                    if tts_enabled {
                        // Sync head chat bubble lifecycle strictly with TTS audio start & end!
                        this.tts.speak_async(
                            reply.clone(),
                            Some(display_text),
                            Some(meme.clone()),
                            false,
                        );
                    } else {
                        // Silent fallback: show head bubble for configured duration
                        let reaction = ReactionPayload {
                            kind: "danmaku".to_string(),
                            animation: None,
                            meme: Some(meme.clone()),
                            text: Some(display_text),
                            duration_ms: Some(bubble_ms),
                        };
                        let _ = this.app.emit("fatfish-reaction", &reaction);
                        let _ = this.tx.send(ServerBroadcast::Reaction(reaction));
                    }

                    this.record_log(AiReplyLog {
                        id: log_id,
                        ts: now_ms(),
                        user: user.clone(),
                        danmaku: text,
                        reply: reply.clone(),
                        meme: Some(meme.clone()),
                        status: "ok".to_string(),
                        error: None,
                    });

                    if let Some(tx) = reply_tx {
                        let _ = tx.send(DanmakuReplyResult {
                            status: "ok".to_string(),
                            user,
                            reply: Some(reply),
                            chat_text: Some(chat_text),
                            meme: Some(meme),
                            error: None,
                        });
                    }
                }
                Ok(Err(err)) => {
                    if let Ok(mut g) = this.rt.lock() {
                        g.in_flight = false;
                    }
                    this.record_log(AiReplyLog {
                        id: log_id,
                        ts: now_ms(),
                        user: user.clone(),
                        danmaku: text,
                        reply: String::new(),
                        meme: None,
                        status: "error".to_string(),
                        error: Some(err.clone()),
                    });
                    if let Some(tx) = reply_tx {
                        let _ = tx.send(DanmakuReplyResult {
                            status: "error".to_string(),
                            user,
                            reply: None,
                            chat_text: None,
                            meme: None,
                            error: Some(err),
                        });
                    }
                }
                Err(join_err) => {
                    if let Ok(mut g) = this.rt.lock() {
                        g.in_flight = false;
                    }
                    let err_str = join_err.to_string();
                    this.record_log(AiReplyLog {
                        id: log_id,
                        ts: now_ms(),
                        user: user.clone(),
                        danmaku: text,
                        reply: String::new(),
                        meme: None,
                        status: "error".to_string(),
                        error: Some(err_str.clone()),
                    });
                    if let Some(tx) = reply_tx {
                        let _ = tx.send(DanmakuReplyResult {
                            status: "error".to_string(),
                            user,
                            reply: None,
                            chat_text: None,
                            meme: None,
                            error: Some(err_str),
                        });
                    }
                }
            }
        });

        Ok("queued".to_string())
    }

    fn next_log_id(&self) -> u64 {
        if let Ok(mut g) = self.rt.lock() {
            let id = g.next_id;
            g.next_id += 1;
            id
        } else {
            now_ms()
        }
    }
}

fn parse_https_url(raw: &str) -> Result<(bool, String, u16, String), String> {
    let trimmed = raw.trim();
    let (secure, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        (false, r)
    } else {
        (true, trimmed)
    };
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], rest[idx..].to_string()),
        None => (rest, "/chat/completions".to_string()),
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
        return Err("无效的 API 地址".to_string());
    }
    Ok((secure, host, port, path))
}

#[cfg(target_os = "windows")]
fn call_openai_compat_http(url: &str, api_key: &str, json_body: &str) -> Result<String, String> {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use windows::core::{s, w};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    type HInternet = *mut c_void;
    type FnWinHttpOpen = unsafe extern "system" fn(*const u16, u32, *const u16, *const u16, u32) -> HInternet;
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
    type FnWinHttpAddRequestHeaders = unsafe extern "system" fn(HInternet, *const u16, u32, u32) -> i32;
    type FnWinHttpSendRequest =
        unsafe extern "system" fn(HInternet, *const u16, u32, *const c_void, u32, u32, usize) -> i32;
    type FnWinHttpReceiveResponse = unsafe extern "system" fn(HInternet, *mut c_void) -> i32;
    type FnWinHttpQueryHeaders =
        unsafe extern "system" fn(HInternet, u32, *const u16, *mut c_void, *mut u32, *mut u32) -> i32;
    type FnWinHttpQueryDataAvailable = unsafe extern "system" fn(HInternet, *mut u32) -> i32;
    type FnWinHttpReadData = unsafe extern "system" fn(HInternet, *mut c_void, u32, *mut u32) -> i32;
    type FnWinHttpCloseHandle = unsafe extern "system" fn(HInternet) -> i32;

    const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
    const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
    const WINHTTP_ADDREQ_FLAG_ADD: u32 = 0x2000_0000;
    const WINHTTP_ADDREQ_FLAG_REPLACE: u32 = 0x8000_0000;
    const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
    const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let (secure, host, port, path) = parse_https_url(url)?;

    unsafe {
        let dll = LoadLibraryW(w!("winhttp.dll")).map_err(|e| format!("无法加载 winhttp.dll: {e}"))?;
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
        let winhttp_query_avail = load_fn!("WinHttpQueryDataAvailable", FnWinHttpQueryDataAvailable);
        let winhttp_read = load_fn!("WinHttpReadData", FnWinHttpReadData);
        let winhttp_close = load_fn!("WinHttpCloseHandle", FnWinHttpCloseHandle);

        let agent = to_wide("DaFeiYuLivePet/1.0");
        let mut h_session = winhttp_open(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        );
        if h_session.is_null() {
            // Fallback to default WinHTTP proxy (0) if automatic proxy service is unavailable
            h_session = winhttp_open(agent.as_ptr(), 0, null(), null(), 0);
        }
        if h_session.is_null() {
            return Err("WinHttpOpen 初始化失败".to_string());
        }
        winhttp_set_timeouts(h_session, 8000, 10000, 20000, 45000);

        let host_w = to_wide(&host);
        let h_connect = winhttp_connect(h_session, host_w.as_ptr(), port, 0);
        if h_connect.is_null() {
            winhttp_close(h_session);
            return Err(format!("无法连接服务器 {}", host));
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
            return Err("WinHttpOpenRequest 创建请求失败".to_string());
        }

        let headers = format!(
            "Content-Type: application/json\r\nAuthorization: Bearer {}\r\nAccept: application/json\r\n",
            api_key
        );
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
        if sent == 0 {
            winhttp_close(h_request);
            winhttp_close(h_connect);
            winhttp_close(h_session);
            return Err("发送请求到 DeepSeek 失败（请检查网络/代理）".to_string());
        }

        if winhttp_recv(h_request, null_mut()) == 0 {
            winhttp_close(h_request);
            winhttp_close(h_connect);
            winhttp_close(h_session);
            return Err("接收 DeepSeek 响应超时或失败".to_string());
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
            if resp_bytes.len() > 512 * 1024 {
                break;
            }
        }

        winhttp_close(h_request);
        winhttp_close(h_connect);
        winhttp_close(h_session);

        let resp_str = String::from_utf8_lossy(&resp_bytes).to_string();
        if status_code < 200 || status_code >= 300 {
            let snippet: String = resp_str.chars().take(180).collect();
            return Err(format!("DeepSeek API 返回 HTTP {}: {}", status_code, snippet));
        }

        let v: serde_json::Value =
            serde_json::from_str(&resp_str).map_err(|e| format!("解析 DeepSeek JSON 失败: {e}"))?;
        let content = v["choices"][0]["message"]["content"]
            .as_str()
            .ok_or_else(|| "DeepSeek 返回格式中未找到回复内容".to_string())?;
        Ok(content.to_string())
    }
}

#[cfg(not(target_os = "windows"))]
fn call_openai_compat_http(_url: &str, _api_key: &str, _json_body: &str) -> Result<String, String> {
    Err("仅支持 Windows 平台内置 WinHTTP 调用".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn live_winhttp_smoke() {
        let appdata = std::env::var("APPDATA").expect("APPDATA");
        let cfg_path = std::path::PathBuf::from(appdata)
            .join("com.fatfish.pet")
            .join("fatfish-config.json");
        let cfg = AppConfig::load(&cfg_path);
        assert!(!cfg.ai_api_key.is_empty(), "missing local ai_api_key");
        let body = serde_json::json!({
            "model": cfg.ai_model,
            "messages": [
                { "role": "system", "content": cfg.ai_system_prompt },
                { "role": "user", "content": "观众「测试员」发弹幕说：大肥鱼在不在呀？" }
            ],
            "max_tokens": 80
        })
        .to_string();
        let reply = call_openai_compat_http(&cfg.ai_base_url, &cfg.ai_api_key, &body)
            .expect("winhttp call should succeed");
        println!("WINHTTP_LIVE_REPLY: {}", reply);
        assert!(!reply.trim().is_empty());
    }
}
