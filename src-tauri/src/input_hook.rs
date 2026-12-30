use crate::events::{InputPayload, ServerBroadcast};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use tokio::sync::broadcast;

static INPUT_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn next_input_seq() -> u64 {
    INPUT_SEQ.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug, Clone, Copy)]
pub struct ParsedShortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub vkey: u16,
}

impl Default for ParsedShortcut {
    fn default() -> Self {
        Self {
            ctrl: true,
            alt: false,
            shift: false,
            vkey: 0x51, // 'Q'
        }
    }
}

pub fn parse_shortcut(spec: &str) -> ParsedShortcut {
    let mut ctrl = false;
    let mut alt = false;
    let mut shift = false;
    let mut vkey: Option<u16> = None;

    for raw in spec.split('+') {
        let tok = raw.trim().to_ascii_uppercase();
        if tok.is_empty() {
            continue;
        }
        match tok.as_str() {
            "CTRL" | "CONTROL" => ctrl = true,
            "ALT" => alt = true,
            "SHIFT" => shift = true,
            "SPACE" => vkey = Some(0x20),
            "TAB" => vkey = Some(0x09),
            "ENTER" => vkey = Some(0x0D),
            "ESC" | "ESCAPE" => vkey = Some(0x1B),
            "BACKSPACE" => vkey = Some(0x08),
            "UP" => vkey = Some(0x26),
            "DOWN" => vkey = Some(0x28),
            "LEFT" => vkey = Some(0x25),
            "RIGHT" => vkey = Some(0x27),
            s if s.starts_with('F') && s.len() >= 2 => {
                if let Ok(n) = s[1..].parse::<u16>() {
                    if (1..=12).contains(&n) {
                        vkey = Some(0x6F + n);
                    }
                }
            }
            s if s.len() == 1 => {
                let b = s.as_bytes()[0];
                if b.is_ascii_uppercase() || b.is_ascii_digit() {
                    vkey = Some(b as u16);
                }
            }
            _ => {}
        }
    }

    match vkey {
        Some(vk) => ParsedShortcut {
            ctrl,
            alt,
            shift,
            vkey: vk,
        },
        None => ParsedShortcut::default(),
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Maps Windows Virtual Key code to (hand, visual keyboard slot 0..38, key label, optional special tag)
/// Slot layout:
///   Row 0 (0..11):  ESC/1-0 / Q..P / BACKSPACE (10=Q..P slots 0..9, 29=ESC/left-top, 30=BACKSPACE)
///   Row 1 (10..19): A..L + ENTER (19), plus 31=TAB/CAPS (far-left row 1)
///   Row 2 (20..27): Z..M + ./, plus 32=LSHIFT (far-left row 2), 33=RSHIFT/ARROWS (far-right row 2)
///   Row 3 (28):     SPACEBAR, plus 34=LCTRL/WIN/ALT (far-left row 3), 35=RCTRL/ARROWS (far-right row 3)
fn map_vkey(vkey: u16) -> (&'static str, u8, &'static str, Option<&'static str>) {
    match vkey {
        // Top row left (slots 0..4)
        0x51 => ("left", 0, "Q", None),
        0x57 => ("left", 1, "W", None),
        0x45 => ("left", 2, "E", None),
        0x52 => ("left", 3, "R", None),
        0x54 => ("left", 4, "T", None),
        // Top row right (slots 5..9)
        0x59 => ("right", 5, "Y", None),
        0x55 => ("right", 6, "U", None),
        0x49 => ("right", 7, "I", None),
        0x4F => ("right", 8, "O", None),
        0x50 => ("right", 9, "P", None),

        // Middle row left (slots 10..14)
        0x41 => ("left", 10, "A", None),
        0x53 => ("left", 11, "S", None),
        0x44 => ("left", 12, "D", None),
        0x46 => ("left", 13, "F", None),
        0x47 => ("left", 14, "G", None),
        // Middle row right (slots 15..19)
        0x48 => ("right", 15, "H", None),
        0x4A => ("right", 16, "J", None),
        0x4B => ("right", 17, "K", None),
        0x4C => ("right", 18, "L", None),
        0xBA => ("right", 19, ";", None),
        0xDE => ("right", 19, "'", None),

        // Bottom row left (slots 20..24)
        0x5A => ("left", 20, "Z", None),
        0x58 => ("left", 21, "X", None),
        0x43 => ("left", 22, "C", None),
        0x56 => ("left", 23, "V", None),
        0x42 => ("left", 24, "B", None),
        // Bottom row right (slots 25..27)
        0x4E => ("right", 25, "N", None),
        0x4D => ("right", 26, "M", None),
        0xBC => ("right", 27, ",", None),
        0xBE => ("right", 27, ".", None),
        0xBF => ("right", 27, "/", None),

        // Spacebar (slot 28)
        0x20 => ("both", 28, "SPACE", Some("space")),

        // Digits (mapped accurately across top row)
        0xC0 => ("left", 29, "`", None),
        0x31 => ("left", 0, "1", None),
        0x32 => ("left", 1, "2", None),
        0x33 => ("left", 2, "3", None),
        0x34 => ("left", 3, "4", None),
        0x35 => ("left", 4, "5", None),
        0x36 => ("right", 5, "6", None),
        0x37 => ("right", 6, "7", None),
        0x38 => ("right", 7, "8", None),
        0x39 => ("right", 8, "9", None),
        0x30 => ("right", 9, "0", None),
        0xBD => ("right", 30, "-", None),
        0xBB => ("right", 30, "=", None),
        0xDB => ("right", 9, "[", None),
        0xDD => ("right", 30, "]", None),

        // Function keys
        0x70 => ("left", 0, "F1", None),
        0x71 => ("left", 1, "F2", None),
        0x72 => ("left", 2, "F3", None),
        0x73 => ("left", 3, "F4", None),
        0x74 => ("left", 4, "F5", None),
        0x75 => ("left", 4, "F6", None),
        0x76 => ("right", 5, "F7", None),
        0x77 => ("right", 6, "F8", None),
        0x78 => ("right", 7, "F9", None),
        0x79 => ("right", 8, "F10", None),
        0x7A => ("right", 9, "F11", None),
        0x7B => ("right", 30, "F12", None),

        // Edge modifier & control keys mapped to their TRUE physical keyboard edge slots!
        0x1B => ("left", 29, "ESC", None),
        0x09 => ("left", 31, "TAB", None),
        0x14 => ("left", 31, "CAPS", None),
        0x10 | 0xA0 => ("left", 32, "SHIFT", None),
        0xA1 => ("right", 33, "SHIFT", None),
        0x11 | 0xA2 => ("left", 34, "CTRL", None),
        0x5B => ("left", 34, "WIN", None),
        0x12 | 0xA4 => ("left", 34, "ALT", None),
        0xA3 => ("right", 35, "CTRL", None),
        0x5C => ("right", 35, "WIN", None),
        0xA5 => ("right", 35, "ALT", None),
        0x08 => ("right", 30, "⌫", None),
        0x2E => ("right", 30, "DEL", None),
        0x0D => ("right", 33, "↵", Some("enter")),
        0x25 => ("right", 35, "←", None),
        0x26 => ("right", 33, "↑", None),
        0x27 => ("right", 35, "→", None),
        0x28 => ("right", 35, "↓", None),
        _ => {
            if vkey % 2 == 0 {
                ("left", (vkey % 5) as u8, "✦", None)
            } else {
                ("right", (5 + (vkey % 5)) as u8, "✦", None)
            }
        }
    }
}

#[cfg(target_os = "windows")]
pub fn start_global_input_listener(
    app: AppHandle,
    tx: broadcast::Sender<ServerBroadcast>,
    privacy_mode: Arc<AtomicBool>,
    toggle_shortcut: Arc<RwLock<ParsedShortcut>>,
    on_toggle_mode: Arc<dyn Fn() + Send + Sync>,
) {
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::sync::OnceLock;
    use std::thread;
    use std::time::Instant;
    use windows::core::w;
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::{
        GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE,
        RAWINPUTHEADER, RIDEV_INPUTSINK, RID_INPUT, RIM_TYPEKEYBOARD, RIM_TYPEMOUSE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, GetMessageW,
        RegisterClassW, TranslateMessage, HWND_MESSAGE, MSG, RI_KEY_BREAK,
        RI_MOUSE_LEFT_BUTTON_DOWN, RI_MOUSE_LEFT_BUTTON_UP, RI_MOUSE_MIDDLE_BUTTON_DOWN,
        RI_MOUSE_MIDDLE_BUTTON_UP, RI_MOUSE_RIGHT_BUTTON_DOWN, RI_MOUSE_RIGHT_BUTTON_UP,
        RI_MOUSE_WHEEL, WINDOW_EX_STYLE, WINDOW_STYLE, WM_INPUT, WNDCLASSW,
    };

    struct HookContext {
        app: AppHandle,
        tx: broadcast::Sender<ServerBroadcast>,
        privacy_mode: Arc<AtomicBool>,
        toggle_shortcut: Arc<RwLock<ParsedShortcut>>,
        on_toggle_mode: Arc<dyn Fn() + Send + Sync>,
        pressed_keys: std::sync::Mutex<[bool; 256]>,
        last_move: std::sync::Mutex<Instant>,
        last_repeat_emit: std::sync::Mutex<Instant>,
    }

    static HOOK_CTX: OnceLock<HookContext> = OnceLock::new();
    let _ = HOOK_CTX.set(HookContext {
        app,
        tx,
        privacy_mode,
        toggle_shortcut,
        on_toggle_mode,
        pressed_keys: std::sync::Mutex::new([false; 256]),
        last_move: std::sync::Mutex::new(Instant::now()),
        last_repeat_emit: std::sync::Mutex::new(Instant::now()),
    });

    fn dispatch(ctx: &HookContext, payload: InputPayload) {
        let _ = ctx.app.emit("fatfish-input", &payload);
        let _ = ctx.tx.send(ServerBroadcast::Input(payload));
    }

    fn normalized_cursor() -> Option<(f32, f32)> {
        unsafe {
            let mut pt = POINT::default();
            if GetCursorPos(&mut pt).is_err() {
                return None;
            }
            let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                rcMonitor: RECT::default(),
                rcWork: RECT::default(),
                dwFlags: 0,
            };
            if !GetMonitorInfoW(monitor, &mut info).as_bool() {
                return Some((0.5, 0.5));
            }
            let w = (info.rcMonitor.right - info.rcMonitor.left).max(1) as f32;
            let h = (info.rcMonitor.bottom - info.rcMonitor.top).max(1) as f32;
            let nx = ((pt.x - info.rcMonitor.left) as f32 / w).clamp(0.0, 1.0);
            let ny = ((pt.y - info.rcMonitor.top) as f32 / h).clamp(0.0, 1.0);
            Some((nx, ny))
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_INPUT {
            if let Some(ctx) = HOOK_CTX.get() {
                let mut size: u32 = 0;
                let header_size = size_of::<RAWINPUTHEADER>() as u32;
                let _ = GetRawInputData(
                    HRAWINPUT(lparam.0 as *mut c_void),
                    RID_INPUT,
                    None,
                    &mut size,
                    header_size,
                );
                if size > 0 && size <= 1024 {
                    let mut buf = vec![0u8; size as usize];
                    let copied = GetRawInputData(
                        HRAWINPUT(lparam.0 as *mut c_void),
                        RID_INPUT,
                        Some(buf.as_mut_ptr() as *mut c_void),
                        &mut size,
                        header_size,
                    );
                    if copied != u32::MAX && (copied as usize) >= size_of::<RAWINPUTHEADER>() {
                        let raw = &*(buf.as_ptr() as *const RAWINPUT);
                        let dw_type = raw.header.dwType;
                        if dw_type == RIM_TYPEKEYBOARD.0 {
                            let kb = raw.data.keyboard;
                            let vkey = kb.VKey;
                            if (vkey as usize) < 256 {
                                let is_up = (kb.Flags & (RI_KEY_BREAK as u16)) != 0;
                                let mut should_emit = false;
                                let mut trigger_toggle = false;
                                let sc = ctx
                                    .toggle_shortcut
                                    .read()
                                    .map(|g| *g)
                                    .unwrap_or_default();
                                if let Ok(mut keys) = ctx.pressed_keys.lock() {
                                    if is_up {
                                        if keys[vkey as usize] {
                                            keys[vkey as usize] = false;
                                            should_emit = true;
                                        }
                                    } else {
                                        let was_down = keys[vkey as usize];
                                        keys[vkey as usize] = true;
                                        let ctrl_held = keys[0x11] || keys[0xA2] || keys[0xA3];
                                        let alt_held = keys[0x12] || keys[0xA4] || keys[0xA5];
                                        let shift_held = keys[0x10] || keys[0xA0] || keys[0xA1];
                                        if !was_down
                                            && vkey == sc.vkey
                                            && ctrl_held == sc.ctrl
                                            && alt_held == sc.alt
                                            && shift_held == sc.shift
                                        {
                                            trigger_toggle = true;
                                        }
                                        if !was_down {
                                            should_emit = true;
                                        } else if let Ok(mut last_rep) = ctx.last_repeat_emit.lock() {
                                            if last_rep.elapsed().as_millis() >= 95 {
                                                *last_rep = Instant::now();
                                                should_emit = true;
                                            }
                                        }
                                    }
                                }
                                if trigger_toggle {
                                    (ctx.on_toggle_mode)();
                                }
                                if should_emit && !trigger_toggle {
                                    let (hand, slot, label, special) = map_vkey(vkey);
                                    let hide_label = ctx.privacy_mode.load(Ordering::Relaxed);
                                    dispatch(
                                        ctx,
                                        InputPayload {
                                            kind: if is_up {
                                                "key_up".to_string()
                                            } else {
                                                "key_down".to_string()
                                            },
                                            hand: Some(hand.to_string()),
                                            slot: Some(slot),
                                            label: if hide_label {
                                                None
                                            } else {
                                                Some(label.to_string())
                                            },
                                            button: None,
                                            nx: None,
                                            ny: None,
                                            lx: None,
                                            ly: None,
                                            rx: None,
                                            ry: None,
                                            lt: None,
                                            rt: None,
                                            wheel: None,
                                            special: special.map(|s| s.to_string()),
                                            seq: next_input_seq(),
                                            ts: now_ms(),
                                        },
                                    );
                                }
                            }
                        } else if dw_type == RIM_TYPEMOUSE.0 {
                            let mouse = raw.data.mouse;
                            let flags = mouse.Anonymous.Anonymous.usButtonFlags as u32;
                            let btn_data = mouse.Anonymous.Anonymous.usButtonData as i16;

                            let button_events = [
                                (RI_MOUSE_LEFT_BUTTON_DOWN, "mouse_down", "left"),
                                (RI_MOUSE_LEFT_BUTTON_UP, "mouse_up", "left"),
                                (RI_MOUSE_RIGHT_BUTTON_DOWN, "mouse_down", "right"),
                                (RI_MOUSE_RIGHT_BUTTON_UP, "mouse_up", "right"),
                                (RI_MOUSE_MIDDLE_BUTTON_DOWN, "mouse_down", "middle"),
                                (RI_MOUSE_MIDDLE_BUTTON_UP, "mouse_up", "middle"),
                            ];
                            for (mask, kind, btn) in button_events {
                                if (flags & mask) != 0 {
                                    let pos = normalized_cursor();
                                    dispatch(
                                        ctx,
                                        InputPayload {
                                            kind: kind.to_string(),
                                            hand: Some("right".to_string()),
                                            slot: None,
                                            label: None,
                                            button: Some(btn.to_string()),
                                            nx: pos.map(|p| p.0),
                                            ny: pos.map(|p| p.1),
                                            lx: None,
                                            ly: None,
                                            rx: None,
                                            ry: None,
                                            lt: None,
                                            rt: None,
                                            wheel: None,
                                            special: None,
                                            seq: next_input_seq(),
                                            ts: now_ms(),
                                        },
                                    );
                                }
                            }

                            if (flags & RI_MOUSE_WHEEL) != 0 && btn_data != 0 {
                                dispatch(
                                    ctx,
                                    InputPayload {
                                        kind: "mouse_wheel".to_string(),
                                        hand: Some("right".to_string()),
                                        slot: None,
                                        label: None,
                                        button: None,
                                        nx: None,
                                        ny: None,
                                        lx: None,
                                        ly: None,
                                        rx: None,
                                        ry: None,
                                        lt: None,
                                        rt: None,
                                        wheel: Some(if btn_data > 0 { 1 } else { -1 }),
                                        special: None,
                                        seq: next_input_seq(),
                                        ts: now_ms(),
                                    },
                                );
                            }

                            if mouse.lLastX != 0 || mouse.lLastY != 0 {
                                let should_send = ctx
                                    .last_move
                                    .lock()
                                    .map(|mut last| {
                                        if last.elapsed().as_millis() >= 16 {
                                            *last = Instant::now();
                                            true
                                        } else {
                                            false
                                        }
                                    })
                                    .unwrap_or(false);
                                if should_send {
                                    if let Some((nx, ny)) = normalized_cursor() {
                                        dispatch(
                                            ctx,
                                            InputPayload {
                                                kind: "mouse_move".to_string(),
                                                hand: Some("right".to_string()),
                                                slot: None,
                                                label: None,
                                                button: None,
                                                nx: Some(nx),
                                                ny: Some(ny),
                                                lx: None,
                                                ly: None,
                                                rx: None,
                                                ry: None,
                                                lt: None,
                                                rt: None,
                                                wheel: None,
                                                special: None,
                                                seq: next_input_seq(),
                                                ts: now_ms(),
                                            },
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    thread::spawn(move || unsafe {
        let hmodule = match GetModuleHandleW(None) {
            Ok(m) => m,
            Err(_) => return,
        };
        let class_name = w!("FatFishPetRawInputClass");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: HINSTANCE(hmodule.0),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = match CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("FatFishRawInput"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(HINSTANCE(hmodule.0)),
            None,
        ) {
            Ok(h) => h,
            Err(_) => return,
        };

        let devices = [
            // Generic Desktop: Keyboard
            RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x06,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: hwnd,
            },
            // Generic Desktop: Mouse
            RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x02,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: hwnd,
            },
        ];

        if RegisterRawInputDevices(&devices, size_of::<RAWINPUTDEVICE>() as u32).is_err() {
            return;
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

#[cfg(not(target_os = "windows"))]
pub fn start_global_input_listener(
    _app: AppHandle,
    _tx: broadcast::Sender<ServerBroadcast>,
    _privacy_mode: Arc<AtomicBool>,
    _toggle_shortcut: Arc<RwLock<ParsedShortcut>>,
    _on_toggle_mode: Arc<dyn Fn() + Send + Sync>,
) {
    // Non-Windows fallback stub
}
