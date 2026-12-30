use crate::events::{InputPayload, ServerBroadcast};
use crate::input_hook::next_input_seq;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use tokio::sync::broadcast;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct PadSnapshot {
    connected: bool,
    buttons: u16,
    lx: f32,
    ly: f32,
    rx: f32,
    ry: f32,
    lt: f32,
    rt: f32,
}

// Canonical button bitmask (matches XInput layout + extended LT/RT digital bits)
const BTN_DPAD_UP: u16 = 0x0001;
const BTN_DPAD_DOWN: u16 = 0x0002;
const BTN_DPAD_LEFT: u16 = 0x0004;
const BTN_DPAD_RIGHT: u16 = 0x0008;
const BTN_START: u16 = 0x0010;
const BTN_BACK: u16 = 0x0020;
const BTN_L3: u16 = 0x0040;
const BTN_R3: u16 = 0x0080;
const BTN_LB: u16 = 0x0100;
const BTN_RB: u16 = 0x0200;
const BTN_LT: u16 = 0x0400; // digitalized from analog LT with hysteresis
const BTN_RT: u16 = 0x0800; // digitalized from analog RT with hysteresis
const BTN_A: u16 = 0x1000;
const BTN_B: u16 = 0x2000;
const BTN_X: u16 = 0x4000;
const BTN_Y: u16 = 0x8000;

const ALL_BUTTONS: &[(u16, &str, &str, u8, &str)] = &[
    // (bitmask, button_id, hand, keyboard_slot_fallback, default_label)
    (BTN_DPAD_UP, "dpad_up", "left", 1, "↑"),
    (BTN_DPAD_DOWN, "dpad_down", "left", 11, "↓"),
    (BTN_DPAD_LEFT, "dpad_left", "left", 10, "←"),
    (BTN_DPAD_RIGHT, "dpad_right", "left", 12, "→"),
    (BTN_LB, "lb", "left", 0, "LB"),
    (BTN_LT, "lt", "left", 29, "LT"),
    (BTN_L3, "l3", "left", 20, "L3"),
    (BTN_BACK, "back", "left", 31, "BACK"),
    (BTN_A, "a", "right", 16, "A"),
    (BTN_B, "b", "right", 17, "B"),
    (BTN_X, "x", "right", 6, "X"),
    (BTN_Y, "y", "right", 7, "Y"),
    (BTN_RB, "rb", "right", 9, "RB"),
    (BTN_RT, "rt", "right", 30, "RT"),
    (BTN_R3, "r3", "right", 26, "R3"),
    (BTN_START, "start", "right", 33, "START"),
];

fn apply_radial_deadzone(x: f32, y: f32, deadzone: f32) -> (f32, f32) {
    let mag = (x * x + y * y).sqrt();
    if mag < deadzone {
        return (0.0, 0.0);
    }
    let norm = ((mag - deadzone) / (1.0 - deadzone)).clamp(0.0, 1.0);
    let scale = norm / mag;
    ((x * scale).clamp(-1.0, 1.0), (y * scale).clamp(-1.0, 1.0))
}

#[cfg(target_os = "windows")]
mod win_pad {
    use super::*;
    use std::ffi::c_void;
    use windows::core::{s, w};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct XInputGamepad {
        w_buttons: u16,
        b_left_trigger: u8,
        b_right_trigger: u8,
        s_thumb_lx: i16,
        s_thumb_ly: i16,
        s_thumb_rx: i16,
        s_thumb_ry: i16,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct XInputState {
        dw_packet_number: u32,
        gamepad: XInputGamepad,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct JoyInfoEx {
        dw_size: u32,
        dw_flags: u32,
        dw_xpos: u32,
        dw_ypos: u32,
        dw_zpos: u32,
        dw_rpos: u32,
        dw_upos: u32,
        dw_vpos: u32,
        dw_buttons: u32,
        dw_button_number: u32,
        dw_pov: u32,
        dw_reserved1: u32,
        dw_reserved2: u32,
    }

    type FnXInputGetState = unsafe extern "system" fn(u32, *mut XInputState) -> u32;
    type FnJoyGetPosEx = unsafe extern "system" fn(u32, *mut JoyInfoEx) -> u32;

    pub struct NativeGamepadPoller {
        xinput_get_state: Option<FnXInputGetState>,
        joy_get_pos_ex: Option<FnJoyGetPosEx>,
        lt_held: [bool; 4],
        rt_held: [bool; 4],
    }

    impl NativeGamepadPoller {
        pub fn new() -> Self {
            unsafe {
                let xinput_get_state = [w!("xinput1_4.dll"), w!("xinput1_3.dll"), w!("xinput9_1_0.dll")]
                    .into_iter()
                    .find_map(|dll| {
                        let module = LoadLibraryW(dll).ok()?;
                        let proc = GetProcAddress(module, s!("XInputGetState"))?;
                        Some(std::mem::transmute::<*const c_void, FnXInputGetState>(
                            proc as *const c_void,
                        ))
                    });

                let joy_get_pos_ex = LoadLibraryW(w!("winmm.dll")).ok().and_then(|module| {
                    let proc = GetProcAddress(module, s!("joyGetPosEx"))?;
                    Some(std::mem::transmute::<*const c_void, FnJoyGetPosEx>(
                        proc as *const c_void,
                    ))
                });

                Self {
                    xinput_get_state,
                    joy_get_pos_ex,
                    lt_held: [false; 4],
                    rt_held: [false; 4],
                }
            }
        }

        pub fn poll(&mut self) -> PadSnapshot {
            // 1. Primary: XInput (Xbox / Steam Input / DS4Windows / 8BitDo / Flydigi / Betop)
            if let Some(get_state) = self.xinput_get_state {
                let mut best: Option<PadSnapshot> = None;
                for idx in 0..4u32 {
                    let mut st = XInputState::default();
                    let code = unsafe { get_state(idx, &mut st) };
                    if code != 0 {
                        self.lt_held[idx as usize] = false;
                        self.rt_held[idx as usize] = false;
                        continue;
                    }
                    let gp = st.gamepad;
                    let lt = gp.b_left_trigger as f32 / 255.0;
                    let rt = gp.b_right_trigger as f32 / 255.0;

                    // Hysteresis prevents analog trigger chatter around threshold
                    let i = idx as usize;
                    if !self.lt_held[i] && gp.b_left_trigger >= 48 {
                        self.lt_held[i] = true;
                    } else if self.lt_held[i] && gp.b_left_trigger <= 24 {
                        self.lt_held[i] = false;
                    }
                    if !self.rt_held[i] && gp.b_right_trigger >= 48 {
                        self.rt_held[i] = true;
                    } else if self.rt_held[i] && gp.b_right_trigger <= 24 {
                        self.rt_held[i] = false;
                    }

                    // Mask out unused XInput bits 0x0400/0x0800 and populate with digital LT/RT
                    let mut buttons = gp.w_buttons & !(BTN_LT | BTN_RT);
                    if self.lt_held[i] {
                        buttons |= BTN_LT;
                    }
                    if self.rt_held[i] {
                        buttons |= BTN_RT;
                    }

                    let raw_lx = (gp.s_thumb_lx as f32 / 32767.0).clamp(-1.0, 1.0);
                    // Flip Y so negative = up (matches screen coordinates)
                    let raw_ly = -(gp.s_thumb_ly as f32 / 32767.0).clamp(-1.0, 1.0);
                    let raw_rx = (gp.s_thumb_rx as f32 / 32767.0).clamp(-1.0, 1.0);
                    let raw_ry = -(gp.s_thumb_ry as f32 / 32767.0).clamp(-1.0, 1.0);

                    let (lx, ly) = apply_radial_deadzone(raw_lx, raw_ly, 0.22);
                    let (rx, ry) = apply_radial_deadzone(raw_rx, raw_ry, 0.22);

                    let snap = PadSnapshot {
                        connected: true,
                        buttons,
                        lx,
                        ly,
                        rx,
                        ry,
                        lt: if lt >= 0.08 { lt } else { 0.0 },
                        rt: if rt >= 0.08 { rt } else { 0.0 },
                    };

                    // Prefer whichever connected slot currently has active input
                    let has_activity = snap.buttons != 0
                        || snap.lx != 0.0
                        || snap.ly != 0.0
                        || snap.rx != 0.0
                        || snap.ry != 0.0;
                    if has_activity {
                        return snap;
                    }
                    if best.is_none() {
                        best = Some(snap);
                    }
                }
                if let Some(snap) = best {
                    return snap;
                }
            }

            // 2. Fallback: WinMM DirectInput joystick (raw PS4/PS5 DualSense / Switch Pro / generic USB)
            if let Some(joy_get) = self.joy_get_pos_ex {
                const JOY_RETURNALL: u32 = 0x00FF;
                for idx in 0..4u32 {
                    let mut ji = JoyInfoEx {
                        dw_size: std::mem::size_of::<JoyInfoEx>() as u32,
                        dw_flags: JOY_RETURNALL,
                        ..Default::default()
                    };
                    let code = unsafe { joy_get(idx, &mut ji) };
                    if code != 0 {
                        continue;
                    }
                    let mut buttons: u16 = 0;
                    // Common HID/DirectInput button mapping (DualShock/DualSense/Generic)
                    let b = ji.dw_buttons;
                    if (b & (1 << 0)) != 0 { buttons |= BTN_X; }
                    if (b & (1 << 1)) != 0 { buttons |= BTN_A; }
                    if (b & (1 << 2)) != 0 { buttons |= BTN_B; }
                    if (b & (1 << 3)) != 0 { buttons |= BTN_Y; }
                    if (b & (1 << 4)) != 0 { buttons |= BTN_LB; }
                    if (b & (1 << 5)) != 0 { buttons |= BTN_RB; }
                    if (b & (1 << 6)) != 0 { buttons |= BTN_LT; }
                    if (b & (1 << 7)) != 0 { buttons |= BTN_RT; }
                    if (b & (1 << 8)) != 0 { buttons |= BTN_BACK; }
                    if (b & (1 << 9)) != 0 { buttons |= BTN_START; }
                    if (b & (1 << 10)) != 0 { buttons |= BTN_L3; }
                    if (b & (1 << 11)) != 0 { buttons |= BTN_R3; }

                    // POV Hat (0..35900 hundredths of a degree, 65535 = centered)
                    if ji.dw_pov <= 35900 {
                        let deg = ji.dw_pov / 100;
                        if deg <= 45 || deg >= 315 { buttons |= BTN_DPAD_UP; }
                        if (45..=135).contains(&deg) { buttons |= BTN_DPAD_RIGHT; }
                        if (135..=225).contains(&deg) { buttons |= BTN_DPAD_DOWN; }
                        if (225..=315).contains(&deg) { buttons |= BTN_DPAD_LEFT; }
                    }

                    let raw_lx = ((ji.dw_xpos as f32 / 32767.5) - 1.0).clamp(-1.0, 1.0);
                    let raw_ly = ((ji.dw_ypos as f32 / 32767.5) - 1.0).clamp(-1.0, 1.0);
                    let raw_rx = ((ji.dw_zpos as f32 / 32767.5) - 1.0).clamp(-1.0, 1.0);
                    let raw_ry = ((ji.dw_rpos as f32 / 32767.5) - 1.0).clamp(-1.0, 1.0);
                    let (lx, ly) = apply_radial_deadzone(raw_lx, raw_ly, 0.24);
                    let (rx, ry) = apply_radial_deadzone(raw_rx, raw_ry, 0.24);

                    return PadSnapshot {
                        connected: true,
                        buttons,
                        lx,
                        ly,
                        rx,
                        ry,
                        lt: if (buttons & BTN_LT) != 0 { 1.0 } else { 0.0 },
                        rt: if (buttons & BTN_RT) != 0 { 1.0 } else { 0.0 },
                    };
                }
            }

            PadSnapshot::default()
        }
    }
}

#[cfg(target_os = "windows")]
pub fn start_global_gamepad_listener(
    app: AppHandle,
    tx: broadcast::Sender<ServerBroadcast>,
    gamepad_enabled: Arc<AtomicBool>,
    privacy_mode: Arc<AtomicBool>,
    connected_flag: Arc<AtomicBool>,
) {
    use std::thread;
    use std::time::{Duration, Instant};

    thread::spawn(move || {
        let mut poller = win_pad::NativeGamepadPoller::new();
        let mut prev = PadSnapshot::default();
        let mut last_axis_emit = Instant::now();

        let dispatch = |payload: InputPayload| {
            let _ = app.emit("fatfish-input", &payload);
            let _ = tx.send(ServerBroadcast::Input(payload));
        };

        loop {
            // Sleep longer when no controller is plugged in to keep CPU practically 0%
            let interval_ms = if prev.connected { 16 } else { 350 };
            thread::sleep(Duration::from_millis(interval_ms));

            if !gamepad_enabled.load(Ordering::Relaxed) {
                if prev.connected {
                    connected_flag.store(false, Ordering::Relaxed);
                    prev = PadSnapshot::default();
                }
                continue;
            }

            let cur = poller.poll();
            if cur.connected != prev.connected {
                connected_flag.store(cur.connected, Ordering::Relaxed);
                let _ = app.emit(
                    "fatfish-gamepad-state",
                    serde_json::json!({ "connected": cur.connected }),
                );
            }

            if !cur.connected {
                prev = cur;
                continue;
            }

            let hide_label = privacy_mode.load(Ordering::Relaxed);
            let diff = cur.buttons ^ prev.buttons;
            if diff != 0 {
                for &(mask, btn_id, hand, slot, label) in ALL_BUTTONS {
                    if (diff & mask) != 0 {
                        let down = (cur.buttons & mask) != 0;
                        dispatch(InputPayload {
                            kind: if down {
                                "pad_down".to_string()
                            } else {
                                "pad_up".to_string()
                            },
                            hand: Some(hand.to_string()),
                            slot: Some(slot),
                            label: if hide_label {
                                None
                            } else {
                                Some(label.to_string())
                            },
                            button: Some(btn_id.to_string()),
                            nx: None,
                            ny: None,
                            lx: Some(cur.lx),
                            ly: Some(cur.ly),
                            rx: Some(cur.rx),
                            ry: Some(cur.ry),
                            lt: Some(cur.lt),
                            rt: Some(cur.rt),
                            wheel: None,
                            special: Some("gamepad".to_string()),
                            seq: next_input_seq(),
                            ts: now_ms(),
                        });
                    }
                }
            }

            // Emit smooth analog stick / trigger axis updates when changed significantly
            let axis_delta = (cur.lx - prev.lx).abs()
                + (cur.ly - prev.ly).abs()
                + (cur.rx - prev.rx).abs()
                + (cur.ry - prev.ry).abs()
                + (cur.lt - prev.lt).abs()
                + (cur.rt - prev.rt).abs();
            let sticks_active = cur.lx != 0.0 || cur.ly != 0.0 || cur.rx != 0.0 || cur.ry != 0.0;
            let returned_to_zero = !sticks_active
                && (prev.lx != 0.0 || prev.ly != 0.0 || prev.rx != 0.0 || prev.ry != 0.0);

            if (axis_delta >= 0.045 || returned_to_zero || (sticks_active && last_axis_emit.elapsed().as_millis() >= 90))
                && last_axis_emit.elapsed().as_millis() >= 16
            {
                last_axis_emit = Instant::now();
                let left_active = cur.lx != 0.0 || cur.ly != 0.0 || cur.lt >= 0.15;
                let right_active = cur.rx != 0.0 || cur.ry != 0.0 || cur.rt >= 0.15;
                let hand = match (left_active, right_active) {
                    (true, true) => "both",
                    (true, false) => "left",
                    (false, true) => "right",
                    (false, false) => "none",
                };
                dispatch(InputPayload {
                    kind: "pad_axis".to_string(),
                    hand: if hand == "none" {
                        None
                    } else {
                        Some(hand.to_string())
                    },
                    slot: None,
                    label: None,
                    button: None,
                    nx: None,
                    ny: None,
                    lx: Some(cur.lx),
                    ly: Some(cur.ly),
                    rx: Some(cur.rx),
                    ry: Some(cur.ry),
                    lt: Some(cur.lt),
                    rt: Some(cur.rt),
                    wheel: None,
                    special: Some("gamepad".to_string()),
                    seq: next_input_seq(),
                    ts: now_ms(),
                });
            }

            prev = cur;
        }
    });
}

#[cfg(not(target_os = "windows"))]
pub fn start_global_gamepad_listener(
    _app: AppHandle,
    _tx: broadcast::Sender<ServerBroadcast>,
    _gamepad_enabled: Arc<AtomicBool>,
    _privacy_mode: Arc<AtomicBool>,
    _connected_flag: Arc<AtomicBool>,
) {
}
