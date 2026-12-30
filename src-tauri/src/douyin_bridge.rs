use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

pub const DOUYIN_BRIDGE_LABEL: &str = "douyin_bridge";

/// Normalize either a room number ("12345678") or full URL ("https://live.douyin.com/12345678")
pub fn normalize_live_url(raw: &str) -> Result<tauri::Url, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("请先填写你的抖音直播间号或直播间网址（如 123456789）".to_string());
    }
    let full = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else if trimmed.chars().all(|c| c.is_ascii_digit()) {
        format!("https://live.douyin.com/{}", trimmed)
    } else {
        format!("https://{}", trimmed)
    };
    tauri::Url::parse(&full).map_err(|e| format!("直播间网址格式无效: {e}"))
}

/// Pure read-only muted danmaku listener injected into the built-in Douyin WebView2 window.
/// Never touches or writes to the Douyin chat input box (zero anti-bot risk!).
pub fn build_bridge_init_script(port: u16) -> String {
    format!(
        r#"
(() => {{
  if (window.top !== window.self) return;
  if (window.__fatfishEmbeddedBridgeLoaded) return;
  window.__fatfishEmbeddedBridgeLoaded = true;

  const URL = 'http://127.0.0.1:{port}/api/danmaku';
  const bootAt = Date.now();
  const recentSigs = new Map();
  const sysIgnore = /^(欢迎来到直播间|系统提示)|((加入了直播间|为主播点赞了|关注了主播|分享了直播间|送出了|^\S+\s+来了)$)/;
  let capturedCount = 0;
  let initializedChat = false;
  let statusSpan = null;

  const setStatus = (txt) => {{
    if (statusSpan) statusSpan.textContent = txt;
  }};

  const muteMedia = () => {{
    document.querySelectorAll('video, audio').forEach((m) => {{
      try {{
        m.muted = true;
        m.volume = 0;
      }} catch {{}}
    }});
  }};

  const detectHostName = () => {{
    const el =
      document.querySelector('[data-e2e="live-room-nickname"]') ||
      document.querySelector('[class*="anchor-name"], [class*="nickname"], h1');
    return (el?.innerText || '').trim().slice(0, 20);
  }};

  const findChatRoot = () => {{
    const direct =
      document.querySelector('[class*="chatroom___items"]') ||
      document.querySelector('[class*="webcast-chatroom___list"]') ||
      document.querySelector('#chat-items') ||
      document.querySelector('[class*="chatroom"]');
    if (direct) return {{ root: direct, ready: true }};
    const notice = Array.from(document.querySelectorAll('div, span')).find((el) =>
      (el.innerText || '').includes('欢迎来到直播间') && (el.innerText || '').length < 180
    );
    if (notice) return {{ root: notice.parentElement?.parentElement || document.body, ready: true }};
    return {{ root: document.body, ready: Date.now() - bootAt >= 2600 }};
  }};

  const parseNode = (el) => {{
    const raw = (el.innerText || '').replace(/\s+/g, ' ').trim();
    if (!raw || raw.length < 3 || raw.length > 180 || sysIgnore.test(raw)) return null;
    const idx = raw.indexOf('：') !== -1 ? raw.indexOf('：') : raw.indexOf(':');
    if (idx <= 0 || idx > 40) return null;
    const rawUser = raw.slice(0, idx).trim();
    const text = raw.slice(idx + 1).trim();
    if (!text) return null;
    const user = rawUser
      .replace(/^(?:\d+\s*|主播\s*|房管\s*|VIP\s*|粉丝团\s*)+/g, '')
      .replace(/\s*我$/, '')
      .trim();
    if (!user || user.length > 24) return null;
    const hostName = detectHostName();
    const hasHostBadge = Boolean(el.querySelector?.('img[alt*="主播"], [class*="anchor"], [class*="host"]'));
    const isHost =
      hasHostBadge ||
      /(?:^|\s)(?:主播|我)(?:\s|$)/.test(rawUser) ||
      rawUser.endsWith('我') ||
      (Boolean(hostName) && user === hostName);
    return {{ user, text, isHost }};
  }};

  const collectNodes = (root) => {{
    const primary = Array.from(
      root.querySelectorAll('[class*="chatroom___item"], [class*="chat-item"], [data-e2e="chat-message"]')
    );
    if (primary.length > 0) return primary;
    return Array.from(root.querySelectorAll('div, li')).filter((el) => {{
      if (el.children.length > 8) return false;
      const t = (el.innerText || '').trim();
      return t.length >= 4 && t.length <= 180 && (t.includes('：') || t.includes(':'));
    }});
  }};

  const forward = ({{ user, text, isHost }}) => {{
    capturedCount += 1;
    const mentionsBot = text.includes('大肥鱼');
    const force = Boolean(isHost || mentionsBot);
    setStatus('已收 ' + capturedCount + ' 条 · 正在请求大肥鱼回复...');
    fetch(URL, {{
      method: 'POST',
      headers: {{ 'Content-Type': 'text/plain' }},
      body: JSON.stringify({{ user, text, isHost, force }}),
    }})
      .then((res) => res.json())
      .then((data) => {{
        if (data && data.ok) {{
          if (data.status === 'queued' || data.status === 'ok') {{
            setStatus('监听中 · 已收 ' + capturedCount + ' 条 · 大肥鱼已触发语音回复');
          }} else {{
            setStatus('监听中 · 已收 ' + capturedCount + ' 条 · 状态: ' + data.status);
          }}
        }} else {{
          setStatus('监听中 · 已收 ' + capturedCount + ' 条 · 失败: ' + (data?.error || '未知'));
        }}
      }})
      .catch(() => {{
        setStatus('监听中 · 已收 ' + capturedCount + ' 条 · 备用通道已发送');
        new Image().src =
          URL +
          '?user=' + encodeURIComponent(user) +
          '&text=' + encodeURIComponent(text) +
          '&isHost=' + (isHost ? 'true' : 'false') +
          '&force=' + (force ? 'true' : 'false') +
          '&_t=' + Date.now();
      }});
  }};

  const mountStatusBar = () => {{
    if (!document.body || document.getElementById('fatfish-bridge-hud')) return;
    const bar = document.createElement('div');
    bar.id = 'fatfish-bridge-hud';
    bar.style.cssText =
      'position:fixed;left:12px;bottom:12px;z-index:2147483647;display:flex;align-items:center;gap:8px;' +
      'padding:7px 14px;border-radius:999px;background:rgba(12,26,56,0.92);color:#e8f6ff;' +
      'border:1.5px solid #5ee2ff;font:600 12px/1.2 "Microsoft YaHei",sans-serif;box-shadow:0 6px 20px rgba(0,0,0,0.45);';
    const dot = document.createElement('span');
    dot.textContent = '🐳 大肥鱼弹幕监听(已静音)';
    dot.style.color = '#6cf0ff';
    statusSpan = document.createElement('span');
    statusSpan.textContent = '等待弹幕区加载...';
    bar.append(dot, statusSpan);
    document.body.appendChild(bar);
  }};

  const scan = () => {{
    muteMedia();
    mountStatusBar();
    const {{ root, ready }} = findChatRoot();
    const nodes = collectNodes(root);
    if (!initializedChat) {{
      if (!ready) return;
      // Mark any historical messages already on screen at room open, then immediately go live
      // (Even if the room has 0 messages yet, so the VERY FIRST message is never swallowed!)
      for (const el of nodes) {{
        const p = parseNode(el);
        if (p) el.dataset.ffSig = p.user + '::' + p.text;
      }}
      initializedChat = true;
      setStatus('监听就绪 · 收到新弹幕将同步大肥鱼气泡与语音');
      return;
    }}
    const now = Date.now();
    for (const [k, t] of recentSigs) {{
      if (now - t > 3500) recentSigs.delete(k);
    }}
    for (const el of nodes) {{
      const p = parseNode(el);
      if (!p) continue;
      const sig = p.user + '::' + p.text;
      if (el.dataset.ffSig === sig) continue;
      el.dataset.ffSig = sig;
      if (recentSigs.has(sig)) continue;
      recentSigs.set(sig, now);
      forward(p);
    }}
  }};

  const boot = () => {{
    mountStatusBar();
    setTimeout(scan, 1200);
    const obs = new MutationObserver(scan);
    if (document.body) {{
      obs.observe(document.body, {{ childList: true, subtree: true, characterData: true }});
    }}
    setInterval(scan, 650);
  }};

  if (document.readyState === 'loading') {{
    document.addEventListener('DOMContentLoaded', boot);
  }} else {{
    boot();
  }}
}})();
"#
    )
}

pub fn open_douyin_bridge_window(
    app: &AppHandle,
    room_url: &str,
    port: u16,
    focus: bool,
) -> Result<(), String> {
    let url = normalize_live_url(room_url)?;

    if let Some(existing) = app.get_webview_window(DOUYIN_BRIDGE_LABEL) {
        let _ = existing.show();
        let _ = existing.unminimize();
        if focus {
            let _ = existing.set_focus();
        }
        let _ = app.emit("fatfish-douyin-bridge-state", serde_json::json!({ "open": true }));
        return Ok(());
    }

    let init_js = build_bridge_init_script(port);
    let win = WebviewWindowBuilder::new(app, DOUYIN_BRIDGE_LABEL, WebviewUrl::External(url))
        .title("大肥鱼抖音弹幕监听窗（只读 · 自动静音）")
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0")
        .inner_size(980.0, 680.0)
        .min_inner_size(640.0, 460.0)
        .resizable(true)
        .initialization_script(&init_js)
        .build()
        .map_err(|e| format!("创建抖音弹幕监听窗失败: {e}"))?;

    if !focus {
        let _ = win.show();
    }

    let app_clone = app.clone();
    win.on_window_event(move |ev| {
        if let WindowEvent::Destroyed = ev {
            let _ = app_clone.emit(
                "fatfish-douyin-bridge-state",
                serde_json::json!({ "open": false }),
            );
        }
    });

    let _ = app.emit("fatfish-douyin-bridge-state", serde_json::json!({ "open": true }));
    Ok(())
}

pub fn close_douyin_bridge_window(app: &AppHandle) {
    if let Some(existing) = app.get_webview_window(DOUYIN_BRIDGE_LABEL) {
        let _ = existing.close();
    }
    let _ = app.emit("fatfish-douyin-bridge-state", serde_json::json!({ "open": false }));
}

pub fn is_douyin_bridge_open(app: &AppHandle) -> bool {
    app.get_webview_window(DOUYIN_BRIDGE_LABEL).is_some()
}
