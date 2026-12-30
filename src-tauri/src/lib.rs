mod ai_assistant;
mod config;
mod douyin_bridge;
mod events;
mod gamepad_hook;
mod input_hook;
mod obs_server;
mod tts_engine;

use ai_assistant::{AiAssistant, AiReplyLog, DanmakuInput};
use config::AppConfig;
use events::{AssetManifest, ReactionPayload, ServerBroadcast};
use input_hook::{parse_shortcut, ParsedShortcut};
use obs_server::{scan_assets, spawn_obs_server, ObsServerState};
use tts_engine::TtsEngine;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tokio::sync::broadcast;

struct AppState {
    config: Arc<RwLock<AppConfig>>,
    config_path: PathBuf,
    privacy_mode: Arc<AtomicBool>,
    gamepad_enabled: Arc<AtomicBool>,
    gamepad_connected: Arc<AtomicBool>,
    dynamic_ignore: Arc<AtomicBool>,
    toggle_shortcut: Arc<RwLock<ParsedShortcut>>,
    tx: broadcast::Sender<ServerBroadcast>,
    ai: AiAssistant,
    tts: TtsEngine,
    obs_clients: Arc<AtomicUsize>,
    assets_dir: PathBuf,
    port: u16,
}

fn resolve_assets_dir(app: &AppHandle) -> PathBuf {
    // 1. Tauri bundled resource dir
    if let Ok(res_dir) = app.path().resource_dir() {
        let candidate = res_dir.join("pet-assets");
        if candidate.exists() {
            return candidate;
        }
    }
    // 2. Relative to executable path (works even if launched via shortcut / directly from app/)
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            for candidate in [
                exe_dir.join("pet-assets"),
                exe_dir.join("..").join("pet-assets"),
            ] {
                if candidate.exists() {
                    return candidate.canonicalize().unwrap_or(candidate);
                }
            }
        }
    }
    // 3. Development workspace relative paths
    for candidate in [
        PathBuf::from("pet-assets"),
        PathBuf::from("../pet-assets"),
        PathBuf::from("fatfish-pet/pet-assets"),
    ] {
        if candidate.exists() {
            return candidate.canonicalize().unwrap_or(candidate);
        }
    }
    PathBuf::from("pet-assets")
}

fn resolve_dist_dir(app: &AppHandle) -> Option<PathBuf> {
    if let Ok(res_dir) = app.path().resource_dir() {
        let candidate = res_dir.join("dist");
        if candidate.join("index.html").exists() {
            return Some(candidate);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            for candidate in [exe_dir.join("dist"), exe_dir.join("..").join("dist")] {
                if candidate.join("index.html").exists() {
                    return Some(candidate.canonicalize().unwrap_or(candidate));
                }
            }
        }
    }
    for candidate in [PathBuf::from("dist"), PathBuf::from("../dist")] {
        if candidate.join("index.html").exists() {
            return Some(candidate.canonicalize().unwrap_or(candidate));
        }
    }
    None
}

fn apply_pet_window_config(app: &AppHandle, cfg: &AppConfig, dynamic_ignore: &AtomicBool) {
    if let Some(pet) = app.get_webview_window("pet") {
        let _ = pet.set_always_on_top(cfg.always_on_top);
        if cfg.click_through {
            dynamic_ignore.store(true, Ordering::Relaxed);
            let _ = pet.set_ignore_cursor_events(true);
        }
        if cfg.desktop_visible {
            let _ = pet.show();
        } else {
            let _ = pet.hide();
        }
        let base_w = 460.0_f64;
        let base_h = 380.0_f64;
        let scale = cfg.pet_scale.clamp(0.55, 1.8) as f64;
        let _ = pet.set_size(tauri::LogicalSize::new(base_w * scale, base_h * scale));
    }
}

fn open_settings(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("settings") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

fn set_live_capture_state(app: &AppHandle, visible: bool) {
    if let Some(win) = app.get_webview_window("live_capture") {
        if visible {
            let _ = win.show();
            let _ = win.unminimize();
            let _ = win.set_focus();
            // Auto-launch built-in zero-F12 Douyin danmaku listener on a worker thread (NEVER build WebviewWindow on Windows main UI thread!)
            if let Some(state) = app.try_state::<AppState>() {
                let cfg = state.config.read().map(|g| g.clone()).unwrap_or_default();
                let port = state.port;
                if cfg.douyin_auto_bridge
                    && cfg.ai_enabled
                    && !cfg.douyin_room_url.trim().is_empty()
                    && !douyin_bridge::is_douyin_bridge_open(app)
                {
                    let app_bg = app.clone();
                    let url_bg = cfg.douyin_room_url.clone();
                    tauri::async_runtime::spawn_blocking(move || {
                        let _ = douyin_bridge::open_douyin_bridge_window(
                            &app_bg,
                            &url_bg,
                            port,
                            false,
                        );
                    });
                }
            }
        } else {
            let _ = win.hide();
        }
        let _ = app.emit("fatfish-capture-state", serde_json::json!({ "visible": visible }));
    }
}

#[tauri::command]
fn get_config(state: State<'_, AppState>) -> AppConfig {
    state.config.read().map(|g| g.clone()).unwrap_or_default()
}

#[tauri::command]
fn save_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    state
        .privacy_mode
        .store(config.privacy_mode, Ordering::Relaxed);
    state
        .gamepad_enabled
        .store(config.gamepad_enabled, Ordering::Relaxed);
    if let Ok(mut sc_guard) = state.toggle_shortcut.write() {
        *sc_guard = parse_shortcut(&config.toggle_shortcut);
    }
    config.save(&state.config_path)?;
    if let Ok(mut guard) = state.config.write() {
        *guard = config.clone();
    }
    apply_pet_window_config(&app, &config, &state.dynamic_ignore);
    let _ = app.emit("fatfish-config", &config);
    let _ = state.tx.send(ServerBroadcast::Config(config.redacted()));
    Ok(config)
}

#[tauri::command]
fn get_assets_manifest(state: State<'_, AppState>) -> AssetManifest {
    scan_assets(&state.assets_dir, state.port)
}

#[tauri::command]
fn get_obs_clients(state: State<'_, AppState>) -> usize {
    state.obs_clients.load(Ordering::SeqCst)
}

#[tauri::command]
fn get_gamepad_connected(state: State<'_, AppState>) -> bool {
    state.gamepad_connected.load(Ordering::Relaxed)
}

#[tauri::command]
fn trigger_reaction(
    app: AppHandle,
    state: State<'_, AppState>,
    reaction: ReactionPayload,
) -> Result<(), String> {
    let _ = app.emit("fatfish-reaction", &reaction);
    let _ = state.tx.send(ServerBroadcast::Reaction(reaction));
    Ok(())
}

#[tauri::command]
fn send_danmaku(
    state: State<'_, AppState>,
    user: String,
    text: String,
    force: Option<bool>,
) -> Result<String, String> {
    state.ai.handle_danmaku(DanmakuInput {
        user,
        text,
        is_host: false,
        force: force.unwrap_or(true),
        sync: false,
    })
}

#[tauri::command]
fn get_ai_logs(state: State<'_, AppState>) -> Vec<AiReplyLog> {
    state.ai.get_logs()
}

#[tauri::command]
fn clear_ai_history(state: State<'_, AppState>) {
    state.ai.clear_history();
}

#[tauri::command]
fn test_tts(state: State<'_, AppState>, text: String) {
    state.tts.speak_async(
        text.clone(),
        Some(text),
        Some("可爱".to_string()),
        true,
    );
}

#[tauri::command]
fn open_settings_window(app: AppHandle) {
    open_settings(&app);
}

#[tauri::command]
fn set_live_capture_visible(app: AppHandle, visible: bool) {
    set_live_capture_state(&app, visible);
}

#[tauri::command]
fn get_live_capture_visible(app: AppHandle) -> bool {
    app.get_webview_window("live_capture")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false)
}

#[tauri::command]
async fn open_douyin_bridge(
    app: AppHandle,
    state: State<'_, AppState>,
    room_url: Option<String>,
) -> Result<(), String> {
    let cfg = state.config.read().map(|g| g.clone()).unwrap_or_default();
    let port = state.port;
    let target = room_url
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(cfg.douyin_room_url);
    // Run on blocking worker thread so WebView2 COM creation never deadlocks the Windows main UI loop!
    tauri::async_runtime::spawn_blocking(move || {
        douyin_bridge::open_douyin_bridge_window(&app, &target, port, true)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn close_douyin_bridge(app: AppHandle) {
    douyin_bridge::close_douyin_bridge_window(&app);
}

#[tauri::command]
fn get_douyin_bridge_open(app: AppHandle) -> bool {
    douyin_bridge::is_douyin_bridge_open(&app)
}

#[tauri::command]
fn set_click_through(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> Result<(), String> {
    let mut cfg = state.config.read().map(|g| g.clone()).unwrap_or_default();
    cfg.click_through = enabled;
    save_config(app, state, cfg).map(|_| ())
}

#[tauri::command]
fn set_dynamic_pass_through(app: AppHandle, state: State<'_, AppState>, ignore: bool) {
    let forced = state
        .config
        .read()
        .map(|g| g.click_through)
        .unwrap_or(false);
    let effective = forced || ignore;
    let prev = state.dynamic_ignore.swap(effective, Ordering::Relaxed);
    if prev != effective {
        if let Some(pet) = app.get_webview_window("pet") {
            let _ = pet.set_ignore_cursor_events(effective);
        }
    }
}

#[cfg(target_os = "windows")]
fn start_pixel_hit_probe(
    app: AppHandle,
    config: Arc<RwLock<AppConfig>>,
    dynamic_ignore: Arc<AtomicBool>,
) {
    use std::thread;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

    thread::spawn(move || {
        let mut last_pt = (i32::MIN, i32::MIN);
        let mut was_inside = false;
        let mut last_emit = Instant::now();

        loop {
            thread::sleep(Duration::from_millis(20));

            let (visible, forced_through) = config
                .read()
                .map(|g| (g.desktop_visible, g.click_through))
                .unwrap_or((true, false));

            if !visible || forced_through {
                continue;
            }

            let Some(pet) = app.get_webview_window("pet") else {
                continue;
            };
            let (Ok(pos), Ok(size)) = (pet.inner_position(), pet.inner_size()) else {
                continue;
            };
            if size.width == 0 || size.height == 0 {
                continue;
            }

            let mut pt = POINT::default();
            if unsafe { GetCursorPos(&mut pt) }.is_err() {
                continue;
            }

            let x0 = pos.x;
            let y0 = pos.y;
            let x1 = x0 + size.width as i32;
            let y1 = y0 + size.height as i32;
            let inside = pt.x >= x0 && pt.x < x1 && pt.y >= y0 && pt.y < y1;

            if !inside {
                if was_inside {
                    was_inside = false;
                    let _ = pet.emit("pet-cursor-leave", ());
                }
                if !dynamic_ignore.swap(true, Ordering::Relaxed) {
                    let _ = pet.set_ignore_cursor_events(true);
                }
                continue;
            }

            let moved = last_pt != (pt.x, pt.y);
            if moved || !was_inside || last_emit.elapsed().as_millis() >= 220 {
                last_pt = (pt.x, pt.y);
                was_inside = true;
                last_emit = Instant::now();
                let rx = ((pt.x - x0) as f32 / size.width as f32).clamp(0.0, 1.0);
                let ry = ((pt.y - y0) as f32 / size.height as f32).clamp(0.0, 1.0);
                let _ = pet.emit("pet-cursor-probe", serde_json::json!({ "rx": rx, "ry": ry }));
            }
        }
    });
}

#[cfg(not(target_os = "windows"))]
fn start_pixel_hit_probe(
    _app: AppHandle,
    _config: Arc<RwLock<AppConfig>>,
    _dynamic_ignore: Arc<AtomicBool>,
) {
}

#[tauri::command]
fn start_feiyu_voice_service(state: State<AppState>) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        use std::fs::OpenOptions;
        use std::net::TcpStream;
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        use std::time::Duration;

        if TcpStream::connect_timeout(
            &"127.0.0.1:9880".parse().unwrap(),
            Duration::from_millis(250),
        )
        .is_ok()
        {
            return Ok("本地 FeiyuVoice 语音服务已在运行 (127.0.0.1:9880)，可以直接试听！".to_string());
        }

        let style = state
            .config
            .read()
            .map(|g| {
                if g.tts_feiyu_style.trim() == "gentle" {
                    "gentle".to_string()
                } else {
                    "cute".to_string()
                }
            })
            .unwrap_or_else(|_| "cute".to_string());

        let mut base_dirs: Vec<PathBuf> = Vec::new();
        if let Some(env_dir) = std::env::var_os("FEIYU_VOICE_DIR") {
            base_dirs.push(PathBuf::from(env_dir));
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(p1) = exe.parent() {
                base_dirs.push(p1.join("feiyu-voice"));
                if let Some(p2) = p1.parent() {
                    base_dirs.push(p2.join("feiyu-voice"));
                    if let Some(p3) = p2.parent() {
                        base_dirs.push(p3.join("feiyu-voice"));
                    }
                }
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            base_dirs.push(cwd.join("feiyu-voice"));
            if let Some(parent) = cwd.parent() {
                base_dirs.push(parent.join("feiyu-voice"));
            }
        }
        let feiyu_root = base_dirs
            .into_iter()
            .find(|p| !p.as_os_str().is_empty() && p.join("server").join("feiyu_live_tts_server.py").is_file())
            .ok_or_else(|| "未找到本地 feiyu-voice 目录（请参考 README 部署本地语音，或先切换为「内置二次元少女调音」）".to_string())?;

        let python_exe = feiyu_root.join("runtime_tts").join("venv").join("Scripts").join("python.exe");
        let server_dir = feiyu_root.join("server");
        let server_py = server_dir.join("feiyu_live_tts_server.py");
        if !python_exe.is_file() {
            return Err(format!("未找到语音推理 Python 环境: {}", python_exe.display()));
        }

        let log_path = std::env::temp_dir().join("feiyu_voice_server.log");
        let log_out = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&log_path)
            .ok();
        let log_err = log_out.as_ref().and_then(|f| f.try_clone().ok());

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = Command::new(&python_exe);
        cmd.current_dir(&server_dir)
            .args([
                server_py.to_string_lossy().as_ref(),
                "--host",
                "127.0.0.1",
                "--port",
                "9880",
                "--style",
                &style,
            ])
            .creation_flags(CREATE_NO_WINDOW);
        if let Some(f) = log_out {
            cmd.stdout(Stdio::from(f));
        }
        if let Some(f) = log_err {
            cmd.stderr(Stdio::from(f));
        }
        cmd.spawn()
            .map_err(|e| format!("直接启动 FeiyuVoice 进程失败: {e}"))?;

        return Ok("已在后台无窗启动 FeiyuVoice 语音服务（约 10 秒加载完成，控制台会自动变绿提示）".to_string());
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = state;
        Err("仅支持 Windows 平台一键启动".to_string())
    }
}

#[tauri::command]
fn check_feiyu_voice_health() -> bool {
    use std::net::TcpStream;
    use std::time::Duration;
    TcpStream::connect_timeout(
        &"127.0.0.1:9880".parse().unwrap(),
        Duration::from_millis(200),
    )
    .is_ok()
}

#[tauri::command]
fn move_pet_by(app: AppHandle, dx: i32, dy: i32) {
    if let Some(pet) = app.get_webview_window("pet") {
        if let Ok(pos) = pet.outer_position() {
            let _ = pet.set_position(tauri::PhysicalPosition::new(pos.x + dx, pos.y + dy));
        }
    }
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle().clone();
            let config_path = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join("fatfish-config.json");
            let initial_cfg = AppConfig::load(&config_path);
            let port = initial_cfg.obs_port;
            let assets_dir = resolve_assets_dir(&handle);
            let dist_dir = resolve_dist_dir(&handle);

            let config_arc = Arc::new(RwLock::new(initial_cfg.clone()));
            let privacy_arc = Arc::new(AtomicBool::new(initial_cfg.privacy_mode));
            let gamepad_enabled_arc = Arc::new(AtomicBool::new(initial_cfg.gamepad_enabled));
            let gamepad_connected_arc = Arc::new(AtomicBool::new(false));
            // Start click-through by default until the pixel hit-test probe verifies cursor is over opaque pixels
            let dynamic_ignore_arc = Arc::new(AtomicBool::new(true));
            if let Some(pet) = handle.get_webview_window("pet") {
                let _ = pet.set_ignore_cursor_events(true);
            }
            let toggle_shortcut_arc = Arc::new(RwLock::new(parse_shortcut(&initial_cfg.toggle_shortcut)));
            let (tx, _) = broadcast::channel::<ServerBroadcast>(256);
            let obs_clients = Arc::new(AtomicUsize::new(0));
            let tts_engine = TtsEngine::new(handle.clone(), config_arc.clone());
            let ai_assistant = AiAssistant::new(
                handle.clone(),
                config_arc.clone(),
                tx.clone(),
                tts_engine.clone(),
            );

            // Spawn OBS & Danmaku local HTTP/WebSocket server
            spawn_obs_server(ObsServerState {
                app: handle.clone(),
                config: config_arc.clone(),
                tx: tx.clone(),
                ai: ai_assistant.clone(),
                obs_clients: obs_clients.clone(),
                assets_dir: assets_dir.clone(),
                dist_dir,
                port,
            });

            // Start global Win32 Raw Input hook (including Ctrl+Q visual mode toggle)
            let toggle_app = handle.clone();
            let toggle_cfg = config_arc.clone();
            let toggle_cfg_path = config_path.clone();
            let toggle_tx = tx.clone();
            let on_toggle_mode: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
                let mut cfg = toggle_cfg.read().map(|g| g.clone()).unwrap_or_default();
                cfg.keymap_mode = if cfg.keymap_mode == "layered" {
                    "video_speed".to_string()
                } else {
                    "layered".to_string()
                };
                let _ = cfg.save(&toggle_cfg_path);
                if let Ok(mut g) = toggle_cfg.write() {
                    *g = cfg.clone();
                }
                let _ = toggle_app.emit("fatfish-config", &cfg);
                let _ = toggle_tx.send(ServerBroadcast::Config(cfg));
            });

            input_hook::start_global_input_listener(
                handle.clone(),
                tx.clone(),
                privacy_arc.clone(),
                toggle_shortcut_arc.clone(),
                on_toggle_mode,
            );

            // Start global Windows Gamepad listener (XInput + WinMM DirectInput fallback)
            gamepad_hook::start_global_gamepad_listener(
                handle.clone(),
                tx.clone(),
                gamepad_enabled_arc.clone(),
                privacy_arc.clone(),
                gamepad_connected_arc.clone(),
            );

            // Start pixel-accurate transparent hit-testing probe
            start_pixel_hit_probe(
                handle.clone(),
                config_arc.clone(),
                dynamic_ignore_arc.clone(),
            );

            apply_pet_window_config(&handle, &initial_cfg, &dynamic_ignore_arc);

            app.manage(AppState {
                config: config_arc.clone(),
                config_path: config_path.clone(),
                privacy_mode: privacy_arc.clone(),
                gamepad_enabled: gamepad_enabled_arc,
                gamepad_connected: gamepad_connected_arc,
                dynamic_ignore: dynamic_ignore_arc,
                toggle_shortcut: toggle_shortcut_arc,
                tx: tx.clone(),
                ai: ai_assistant,
                tts: tts_engine,
                obs_clients,
                assets_dir,
                port,
            });

            // Position pet near bottom-right of primary monitor on startup
            if let Some(pet) = app.get_webview_window("pet") {
                if let Ok(Some(monitor)) = pet.primary_monitor() {
                    let size = monitor.size();
                    let scale = monitor.scale_factor();
                    let w = (460.0 * initial_cfg.pet_scale.clamp(0.55, 1.8) as f64 * scale) as i32;
                    let h = (380.0 * initial_cfg.pet_scale.clamp(0.55, 1.8) as f64 * scale) as i32;
                    let x = (size.width as i32 - w - 36).max(20);
                    let y = (size.height as i32 - h - 72).max(20);
                    let _ = pet.set_position(tauri::PhysicalPosition::new(x, y));
                }
            }

            // Hide settings window instead of closing the whole app
            if let Some(settings_win) = app.get_webview_window("settings") {
                let win_clone = settings_win.clone();
                settings_win.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = win_clone.hide();
                    }
                });
            }

            // Hide Douyin live capture window on close so it can be reopened anytime
            if let Some(capture_win) = app.get_webview_window("live_capture") {
                let win_clone = capture_win.clone();
                let app_clone = handle.clone();
                capture_win.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = win_clone.hide();
                        let _ = app_clone.emit("fatfish-capture-state", serde_json::json!({ "visible": false }));
                    }
                });
            }

            // System Tray menu
            let item_settings = MenuItem::with_id(app, "open_settings", "打开控制台 / 直播间设置", true, None::<&str>)?;
            let item_capture = MenuItem::with_id(app, "toggle_live_capture", "打开/关闭抖音直播绿幕捕获窗口", true, None::<&str>)?;
            let item_mode = MenuItem::with_id(app, "toggle_mode", "切换键鼠视觉模式（贴图 ↔ 视频变速）", true, None::<&str>)?;
            let item_pass = MenuItem::with_id(app, "toggle_click_through", "切换鼠标穿透（游戏防误触）", true, None::<&str>)?;
            let item_vis = MenuItem::with_id(app, "toggle_desktop_visible", "隐藏/显示桌面大肥鱼（直播保留）", true, None::<&str>)?;
            let item_meme = MenuItem::with_id(app, "random_meme", "随机弹一张大肥鱼表情包", true, None::<&str>)?;
            let item_sleep = MenuItem::with_id(app, "toggle_sleep", "哄大肥鱼睡觉 / 叫醒", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let item_quit = MenuItem::with_id(app, "quit", "退出大肥鱼桌宠", true, None::<&str>)?;

            let tray_menu = Menu::with_items(
                app,
                &[
                    &item_settings,
                    &item_capture,
                    &item_mode,
                    &item_pass,
                    &item_vis,
                    &item_meme,
                    &item_sleep,
                    &sep,
                    &item_quit,
                ],
            )?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&tray_menu)
                .tooltip("大肥鱼键鼠桌宠 · 点击打开控制台")
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        open_settings(tray.app_handle());
                    }
                })
                .on_menu_event(|app, event| {
                    let state = app.state::<AppState>();
                    match event.id.as_ref() {
                        "open_settings" => open_settings(app),
                        "toggle_live_capture" => {
                            let cur = app
                                .get_webview_window("live_capture")
                                .and_then(|w| w.is_visible().ok())
                                .unwrap_or(false);
                            set_live_capture_state(app, !cur);
                        }
                        "toggle_mode" => {
                            let mut cfg = state.config.read().map(|g| g.clone()).unwrap_or_default();
                            cfg.keymap_mode = if cfg.keymap_mode == "layered" {
                                "video_speed".to_string()
                            } else {
                                "layered".to_string()
                            };
                            let _ = cfg.save(&state.config_path);
                            if let Ok(mut g) = state.config.write() {
                                *g = cfg.clone();
                            }
                            let _ = app.emit("fatfish-config", &cfg);
                            let _ = state.tx.send(ServerBroadcast::Config(cfg));
                        }
                        "toggle_click_through" => {
                            let mut cfg = state.config.read().map(|g| g.clone()).unwrap_or_default();
                            cfg.click_through = !cfg.click_through;
                            let _ = cfg.save(&state.config_path);
                            if let Ok(mut g) = state.config.write() {
                                *g = cfg.clone();
                            }
                            apply_pet_window_config(app, &cfg, &state.dynamic_ignore);
                            let _ = app.emit("fatfish-config", &cfg);
                            let _ = state.tx.send(ServerBroadcast::Config(cfg));
                        }
                        "toggle_desktop_visible" => {
                            let mut cfg = state.config.read().map(|g| g.clone()).unwrap_or_default();
                            cfg.desktop_visible = !cfg.desktop_visible;
                            let _ = cfg.save(&state.config_path);
                            if let Ok(mut g) = state.config.write() {
                                *g = cfg.clone();
                            }
                            apply_pet_window_config(app, &cfg, &state.dynamic_ignore);
                            let _ = app.emit("fatfish-config", &cfg);
                            let _ = state.tx.send(ServerBroadcast::Config(cfg));
                        }
                        "random_meme" => {
                            let reaction = ReactionPayload {
                                kind: "meme".to_string(),
                                animation: None,
                                meme: None,
                                text: None,
                                duration_ms: Some(4500),
                            };
                            let _ = app.emit("fatfish-reaction", &reaction);
                            let _ = state.tx.send(ServerBroadcast::Reaction(reaction));
                        }
                        "toggle_sleep" => {
                            let reaction = ReactionPayload {
                                kind: "sleep".to_string(),
                                animation: None,
                                meme: None,
                                text: None,
                                duration_ms: None,
                            };
                            let _ = app.emit("fatfish-reaction", &reaction);
                            let _ = state.tx.send(ServerBroadcast::Reaction(reaction));
                        }
                        "quit" => {
                            douyin_bridge::close_douyin_bridge_window(app);
                            app.exit(0);
                        }
                        _ => {}
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            get_assets_manifest,
            get_obs_clients,
            get_gamepad_connected,
            trigger_reaction,
            send_danmaku,
            get_ai_logs,
            clear_ai_history,
            test_tts,
            start_feiyu_voice_service,
            check_feiyu_voice_health,
            open_settings_window,
            set_live_capture_visible,
            get_live_capture_visible,
            open_douyin_bridge,
            close_douyin_bridge,
            get_douyin_bridge_open,
            set_click_through,
            set_dynamic_pass_through,
            move_pet_by
        ])
        .run(tauri::generate_context!())
        .expect("error while running FatFish Pet");
}
