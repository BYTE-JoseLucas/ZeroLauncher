use crate::models::{ConnectedController, ControllerConfig, ControllerLiveState, KeyboardBindings};
use crate::workspace::{backup_corrupt_file, emulators_dir, metadata_dir, write_file_atomic};
use std::fs;
use std::path::{Path, PathBuf};

const CONTROLS_FILENAME: &str = "controls.json";

pub fn controls_config_path(workspace: &Path) -> PathBuf {
    metadata_dir(workspace).join(CONTROLS_FILENAME)
}

pub fn load_controller_config(workspace: &Path) -> ControllerConfig {
    let path = controls_config_path(workspace);
    let Ok(raw) = fs::read_to_string(&path) else {
        return ControllerConfig::default();
    };
    match serde_json::from_str::<ControllerConfig>(&raw) {
        Ok(cfg) => cfg,
        Err(_) => {
            let _ = backup_corrupt_file(&path);
            ControllerConfig::default()
        }
    }
}

pub fn save_controller_config(workspace: &Path, cfg: &ControllerConfig) -> Result<(), String> {
    let meta = metadata_dir(workspace);
    fs::create_dir_all(&meta).map_err(|e| format!("Erro ao criar .metadata: {}", e))?;
    let path = controls_config_path(workspace);
    let content = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Erro ao serializar configuração de controles: {}", e))?;
    write_file_atomic(&path, content.as_bytes())
        .map_err(|e| format!("Erro ao salvar {}: {}", CONTROLS_FILENAME, e))
}

pub fn classify_controller(vid: u16, pid: u16, raw_name: &str) -> (&'static str, String) {
    match vid {
        // Sony Interactive Entertainment
        0x054C => match pid {
            0x0CE6 => ("ps5", "PlayStation 5 DualSense".to_string()),
            0x0DF2 => ("ps5", "PlayStation 5 DualSense Edge".to_string()),
            0x05C4 | 0x09CC | 0x0BA0 => ("ps4", "PlayStation 4 DualShock 4".to_string()),
            _ => ("ps4", "Controle PlayStation".to_string()),
        },
        // Nintendo Co., Ltd.
        0x057E => match pid {
            0x2009 => ("switch", "Nintendo Switch Pro Controller".to_string()),
            0x2006 => ("switch", "Nintendo Switch Joy-Con (L)".to_string()),
            0x2007 => ("switch", "Nintendo Switch Joy-Con (R)".to_string()),
            0x200E => ("switch", "Nintendo Switch Joy-Con Grip".to_string()),
            _ => ("switch", "Controle Nintendo Switch".to_string()),
        },
        // Microsoft / Xbox & licensed Xbox controllers (PDP, PowerA)
        0x045E | 0x0E6F | 0x24C6 => ("xbox", "Controle Xbox".to_string()),
        _ => {
            let lower = raw_name.to_lowercase();
            if lower.contains("dualsense") {
                ("ps5", "PlayStation 5 DualSense".to_string())
            } else if lower.contains("dualshock") || lower.contains("wireless controller") {
                ("ps4", "PlayStation 4 DualShock 4".to_string())
            } else if lower.contains("pro controller") || lower.contains("joy-con") {
                ("switch", "Nintendo Switch Controller".to_string())
            } else if lower.contains("xbox") || lower.contains("xinput") {
                ("xbox", "Controle Xbox".to_string())
            } else {
                let fallback = if raw_name.trim().is_empty()
                    || raw_name.to_lowercase().contains("microsoft pc-joystick")
                    || raw_name.to_lowercase().contains("driver joystick pc")
                {
                    format!("Controle HID (VID:{:04X} PID:{:04X})", vid, pid)
                } else {
                    raw_name.trim().to_string()
                };
                ("generic", fallback)
            }
        }
    }
}

#[cfg(windows)]
pub fn detect_connected_controllers() -> Vec<ConnectedController> {
    use std::mem::size_of;
    use windows_sys::Win32::Media::Multimedia::{
        joyGetDevCapsW, joyGetNumDevs, joyGetPosEx, JOYCAPSW, JOYINFOEX,
    };
    const JOY_RETURNALL: u32 = 0x0000_00FF;

    let mut list = Vec::new();
    let max_devs = unsafe { joyGetNumDevs() }.min(16);

    for idx in 0..max_devs {
        unsafe {
            let mut info: JOYINFOEX = std::mem::zeroed();
            info.dwSize = size_of::<JOYINFOEX>() as u32;
            info.dwFlags = JOY_RETURNALL;
            // Only include slots that actually have a connected joystick responding right now
            if joyGetPosEx(idx, &mut info) != 0 {
                continue;
            }

            let mut caps: JOYCAPSW = std::mem::zeroed();
            let caps_ok =
                joyGetDevCapsW(idx as usize, &mut caps, size_of::<JOYCAPSW>() as u32) == 0;

            let vid = if caps_ok { caps.wMid } else { 0 };
            let pid = if caps_ok { caps.wPid } else { 0 };
            let raw_name = if caps_ok {
                let pname = caps.szPname;
                let end = pname.iter().position(|&c| c == 0).unwrap_or(pname.len());
                String::from_utf16_lossy(&pname[..end])
            } else {
                String::new()
            };

            let (ctype, display_name) = classify_controller(vid, pid, &raw_name);
            list.push(ConnectedController {
                index: idx,
                vendor_id: vid,
                product_id: pid,
                controller_type: ctype.to_string(),
                display_name,
                num_buttons: if caps_ok { caps.wNumButtons as u32 } else { 0 },
                num_axes: if caps_ok { caps.wNumAxes as u32 } else { 0 },
            });
        }
    }

    list
}

#[cfg(not(windows))]
pub fn detect_connected_controllers() -> Vec<ConnectedController> {
    Vec::new()
}

fn normalize_axis_u16(val: u32) -> f32 {
    let centered = (val.min(65535) as f32 / 32767.5) - 1.0;
    if centered.abs() < 0.08 {
        0.0
    } else {
        centered.clamp(-1.0, 1.0)
    }
}

fn normalize_trigger_u16(val: u32) -> f32 {
    let norm = val.min(65535) as f32 / 65535.0;
    if norm < 0.05 {
        0.0
    } else {
        norm.clamp(0.0, 1.0)
    }
}

pub fn decode_winmm_buttons(controller_type: &str, buttons_mask: u32, pov: u32) -> Vec<String> {
    let mut out = Vec::new();
    let has = |bit: u32| (buttons_mask & (1u32 << bit)) != 0;

    // Decode POV hat (hundredths of a degree; >= 65500 means centered)
    if pov < 36000 {
        if pov <= 4500 || pov >= 31500 {
            out.push("dpad_up".to_string());
        }
        if (4500..=13500).contains(&pov) {
            out.push("dpad_right".to_string());
        }
        if (13500..=22500).contains(&pov) {
            out.push("dpad_down".to_string());
        }
        if (22500..=31500).contains(&pov) {
            out.push("dpad_left".to_string());
        }
    }

    match controller_type {
        "ps5" | "ps4" => {
            if has(0) {
                out.push("west".to_string());
            } // Square
            if has(1) {
                out.push("south".to_string());
            } // Cross
            if has(2) {
                out.push("east".to_string());
            } // Circle
            if has(3) {
                out.push("north".to_string());
            } // Triangle
            if has(4) {
                out.push("l1".to_string());
            }
            if has(5) {
                out.push("r1".to_string());
            }
            if has(6) {
                out.push("l2".to_string());
            }
            if has(7) {
                out.push("r2".to_string());
            }
            if has(8) {
                out.push("select".to_string());
            } // Share / Create
            if has(9) {
                out.push("start".to_string());
            } // Options
            if has(10) {
                out.push("l3".to_string());
            }
            if has(11) {
                out.push("r3".to_string());
            }
            if has(12) {
                out.push("home".to_string());
            } // PS
            if has(13) {
                out.push("touchpad".to_string());
            }
        }
        "switch" => {
            if has(0) {
                out.push("south".to_string());
            } // B
            if has(1) {
                out.push("east".to_string());
            } // A
            if has(2) {
                out.push("west".to_string());
            } // Y
            if has(3) {
                out.push("north".to_string());
            } // X
            if has(4) {
                out.push("l1".to_string());
            } // L
            if has(5) {
                out.push("r1".to_string());
            } // R
            if has(6) {
                out.push("l2".to_string());
            } // ZL
            if has(7) {
                out.push("r2".to_string());
            } // ZR
            if has(8) {
                out.push("select".to_string());
            } // Minus
            if has(9) {
                out.push("start".to_string());
            } // Plus
            if has(10) {
                out.push("l3".to_string());
            }
            if has(11) {
                out.push("r3".to_string());
            }
            if has(12) {
                out.push("home".to_string());
            }
            if has(13) {
                out.push("touchpad".to_string());
            } // Capture
        }
        _ => {
            // Xbox / XInput / generic standard layout
            if has(0) {
                out.push("south".to_string());
            } // A
            if has(1) {
                out.push("east".to_string());
            } // B
            if has(2) {
                out.push("west".to_string());
            } // X
            if has(3) {
                out.push("north".to_string());
            } // Y
            if has(4) {
                out.push("l1".to_string());
            } // LB
            if has(5) {
                out.push("r1".to_string());
            } // RB
            if has(6) {
                out.push("select".to_string());
            } // View / Back
            if has(7) {
                out.push("start".to_string());
            } // Menu / Start
            if has(8) {
                out.push("l3".to_string());
            }
            if has(9) {
                out.push("r3".to_string());
            }
            if has(10) {
                out.push("home".to_string());
            }
        }
    }

    out
}

#[cfg(windows)]
pub fn poll_controller_live_state(preferred_index: Option<u32>) -> ControllerLiveState {
    use std::mem::size_of;
    use windows_sys::Win32::Media::Multimedia::{
        joyGetDevCapsW, joyGetNumDevs, joyGetPosEx, JOYCAPSW, JOYINFOEX,
    };
    const JOY_RETURNALL: u32 = 0x0000_00FF;

    let max_devs = unsafe { joyGetNumDevs() }.min(16);
    let candidate_indices: Vec<u32> = if let Some(idx) = preferred_index {
        let mut v = vec![idx];
        for i in 0..max_devs {
            if i != idx {
                v.push(i);
            }
        }
        v
    } else {
        (0..max_devs).collect()
    };

    for idx in candidate_indices {
        unsafe {
            let mut info: JOYINFOEX = std::mem::zeroed();
            info.dwSize = size_of::<JOYINFOEX>() as u32;
            info.dwFlags = JOY_RETURNALL;
            if joyGetPosEx(idx, &mut info) != 0 {
                continue;
            }

            let mut caps: JOYCAPSW = std::mem::zeroed();
            let caps_ok =
                joyGetDevCapsW(idx as usize, &mut caps, size_of::<JOYCAPSW>() as u32) == 0;
            let vid = if caps_ok { caps.wMid } else { 0 };
            let pid = if caps_ok { caps.wPid } else { 0 };
            let raw_name = if caps_ok {
                let pname = caps.szPname;
                let end = pname.iter().position(|&c| c == 0).unwrap_or(pname.len());
                String::from_utf16_lossy(&pname[..end])
            } else {
                String::new()
            };

            let (ctype, _) = classify_controller(vid, pid, &raw_name);
            let mut pressed = decode_winmm_buttons(ctype, info.dwButtons, info.dwPOV);

            let left_x = normalize_axis_u16(info.dwXpos);
            let left_y = normalize_axis_u16(info.dwYpos);

            let (right_x, right_y, l2_value, r2_value) = match ctype {
                "ps5" | "ps4" => {
                    let rx = normalize_axis_u16(info.dwZpos);
                    let ry = normalize_axis_u16(info.dwRpos);
                    let l2 = if pressed.iter().any(|b| b == "l2") {
                        normalize_trigger_u16(info.dwUpos).max(0.35)
                    } else {
                        normalize_trigger_u16(info.dwUpos)
                    };
                    let r2 = if pressed.iter().any(|b| b == "r2") {
                        normalize_trigger_u16(info.dwVpos).max(0.35)
                    } else {
                        normalize_trigger_u16(info.dwVpos)
                    };
                    if l2 > 0.15 && !pressed.iter().any(|b| b == "l2") {
                        pressed.push("l2".to_string());
                    }
                    if r2 > 0.15 && !pressed.iter().any(|b| b == "r2") {
                        pressed.push("r2".to_string());
                    }
                    (rx, ry, l2, r2)
                }
                "xbox" => {
                    let rx = normalize_axis_u16(info.dwUpos);
                    let ry = normalize_axis_u16(info.dwRpos);
                    // On WinMM XInput, Z axis combines LT (>32768) and RT (<32768)
                    let z_norm = normalize_axis_u16(info.dwZpos);
                    let l2 = if z_norm > 0.12 { z_norm } else { 0.0 };
                    let r2 = if z_norm < -0.12 { -z_norm } else { 0.0 };
                    if l2 > 0.15 && !pressed.iter().any(|b| b == "l2") {
                        pressed.push("l2".to_string());
                    }
                    if r2 > 0.15 && !pressed.iter().any(|b| b == "r2") {
                        pressed.push("r2".to_string());
                    }
                    (rx, ry, l2, r2)
                }
                _ => {
                    let rx = normalize_axis_u16(info.dwZpos);
                    let ry = normalize_axis_u16(info.dwRpos);
                    let l2 = if pressed.iter().any(|b| b == "l2") {
                        1.0
                    } else {
                        0.0
                    };
                    let r2 = if pressed.iter().any(|b| b == "r2") {
                        1.0
                    } else {
                        0.0
                    };
                    (rx, ry, l2, r2)
                }
            };

            return ControllerLiveState {
                connected: true,
                index: idx,
                controller_type: ctype.to_string(),
                pressed,
                left_x,
                left_y,
                right_x,
                right_y,
                l2_value,
                r2_value,
            };
        }
    }

    ControllerLiveState::default()
}

#[cfg(not(windows))]
pub fn poll_controller_live_state(_preferred_index: Option<u32>) -> ControllerLiveState {
    ControllerLiveState::default()
}

/// Line-preserving INI updater: updates or inserts key/value pairs inside `[section]`
/// without stripping comments, indentation, or unrelated sections (crucial for snes9x.conf).
pub fn upsert_ini_entries(content: &str, section: &str, entries: &[(&str, String)]) -> String {
    let target_header = format!("[{}]", section).to_lowercase();
    let mut lines: Vec<String> = if content.is_empty() {
        Vec::new()
    } else {
        content.lines().map(|l| l.to_string()).collect()
    };

    let mut section_start: Option<usize> = None;
    let mut section_end: usize = lines.len();

    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if section_start.is_some() {
                section_end = i;
                break;
            }
            if trimmed.to_lowercase() == target_header {
                section_start = Some(i);
            }
        }
    }

    if let Some(start) = section_start {
        let mut inserted_after = section_end;
        // Find last non-empty line inside section for neat insertion
        while inserted_after > start + 1 && lines[inserted_after - 1].trim().is_empty() {
            inserted_after -= 1;
        }

        let mut remaining: Vec<(&str, &str)> =
            entries.iter().map(|(k, v)| (*k, v.as_str())).collect();

        for line in &mut lines[start + 1..section_end] {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            if let Some(eq_pos) = line.find('=') {
                let raw_key = line[..eq_pos].trim();
                if let Some(pos) = remaining
                    .iter()
                    .position(|(k, _)| k.eq_ignore_ascii_case(raw_key))
                {
                    let (_, new_val) = remaining.remove(pos);
                    // Preserve leading indentation and optional inline comment
                    let key_prefix = &line[..eq_pos];
                    let rhs = &line[eq_pos + 1..];
                    let inline_comment = rhs.find('#').map(|c_idx| &rhs[c_idx..]);
                    *line = if let Some(comment) = inline_comment {
                        format!("{}= {} {}", key_prefix, new_val, comment)
                    } else {
                        format!("{}= {}", key_prefix, new_val)
                    };
                }
            }
        }

        for (k, v) in remaining {
            lines.insert(inserted_after, format!("{} = {}", k, v));
            inserted_after += 1;
        }
    } else {
        if !lines.is_empty() && !lines.last().is_none_or(|l| l.trim().is_empty()) {
            lines.push(String::new());
        }
        lines.push(format!("[{}]", section));
        for (k, v) in entries {
            lines.push(format!("{} = {}", k, v));
        }
    }

    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    out
}

fn snes_gamepad_entries(
    joy_idx: u32,
    controller_type: &str,
    snes_direction: &str,
) -> Vec<(&'static str, String)> {
    let prefix = format!("(J{})", joy_idx);
    let (up, down, left, right) = if snes_direction == "analog" {
        (
            format!("{}Up", prefix),
            format!("{}Down", prefix),
            format!("{}Left", prefix),
            format!("{}Right", prefix),
        )
    } else {
        (
            format!("{}POV Up", prefix),
            format!("{}POV Down", prefix),
            format!("{}POV Left", prefix),
            format!("{}POV Right", prefix),
        )
    };

    // DirectInput / WinMM 0-indexed button mappings per controller family
    let (btn_a, btn_b, btn_y, btn_x, btn_l, btn_r, btn_select, btn_start) = match controller_type {
        // PlayStation 4 DualShock 4 & PlayStation 5 DualSense (USB & Bluetooth HID)
        // 0=Square(Y), 1=Cross(B), 2=Circle(A), 3=Triangle(X), 4=L1, 5=R1, 8=Share/Create, 9=Options
        "ps5" | "ps4" => (2, 1, 0, 3, 4, 5, 8, 9),
        // Nintendo Switch Pro Controller (USB & Bluetooth HID)
        // 0=B, 1=A, 2=Y, 3=X, 4=L, 5=R, 8=Minus, 9=Plus
        "switch" => (1, 0, 2, 3, 4, 5, 8, 9),
        // Xbox 360 / One / Series (XInput/WinMM)
        // 0=A(SNES B), 1=B(SNES A), 2=X(SNES Y), 3=Y(SNES X), 4=LB, 5=RB, 6=Back, 7=Start
        _ => (1, 0, 2, 3, 4, 5, 6, 7),
    };

    vec![
        ("Joypad1:Enabled", "TRUE".to_string()),
        ("Joypad1:Up", up),
        ("Joypad1:Down", down),
        ("Joypad1:Left", left),
        ("Joypad1:Right", right),
        ("Joypad1:A", format!("{}Button {}", prefix, btn_a)),
        ("Joypad1:B", format!("{}Button {}", prefix, btn_b)),
        ("Joypad1:Y", format!("{}Button {}", prefix, btn_y)),
        ("Joypad1:X", format!("{}Button {}", prefix, btn_x)),
        ("Joypad1:L", format!("{}Button {}", prefix, btn_l)),
        ("Joypad1:R", format!("{}Button {}", prefix, btn_r)),
        ("Joypad1:Select", format!("{}Button {}", prefix, btn_select)),
        ("Joypad1:Start", format!("{}Button {}", prefix, btn_start)),
    ]
}

fn snes_keyboard_entries(kb: &KeyboardBindings) -> Vec<(&'static str, String)> {
    vec![
        ("Joypad1:Enabled", "TRUE".to_string()),
        ("Joypad1:Up", kb.up.clone()),
        ("Joypad1:Down", kb.down.clone()),
        ("Joypad1:Left", kb.left.clone()),
        ("Joypad1:Right", kb.right.clone()),
        ("Joypad1:A", kb.a.clone()),
        ("Joypad1:B", kb.b.clone()),
        ("Joypad1:Y", kb.y.clone()),
        ("Joypad1:X", kb.x.clone()),
        ("Joypad1:L", kb.l.clone()),
        ("Joypad1:R", kb.r.clone()),
        ("Joypad1:Start", kb.start.clone()),
        ("Joypad1:Select", kb.select.clone()),
    ]
}

fn resolve_active_controller(
    cfg: &ControllerConfig,
    detected: &[ConnectedController],
) -> Option<(u32, String)> {
    if cfg.input_mode == "keyboard" {
        return None;
    }

    let chosen = if let Some(wanted_idx) = cfg.joystick_index {
        detected
            .iter()
            .find(|c| c.index == wanted_idx)
            .or_else(|| detected.first())
    } else {
        detected.first()
    };

    if let Some(ctrl) = chosen {
        let ctype = if cfg.preferred_controller != "auto" {
            cfg.preferred_controller.clone()
        } else {
            ctrl.controller_type.clone()
        };
        Some((ctrl.index, ctype))
    } else if cfg.input_mode == "gamepad" {
        let idx = cfg.joystick_index.unwrap_or(0);
        let ctype = if cfg.preferred_controller != "auto" {
            cfg.preferred_controller.clone()
        } else {
            "xbox".to_string()
        };
        Some((idx, ctype))
    } else {
        None
    }
}

pub fn apply_controls_for_emulator(
    workspace: &Path,
    console_id: &str,
    emu_dir: &Path,
    cfg: &ControllerConfig,
    detected: &[ConnectedController],
) -> Result<(), String> {
    if !emu_dir.is_dir() {
        return Ok(());
    }
    let active_pad = resolve_active_controller(cfg, detected);

    match console_id {
        "snes" => {
            let conf_path = emu_dir.join("snes9x.conf");
            let mut content = fs::read_to_string(&conf_path).unwrap_or_default();

            // Keep Snes9x active and accepting DirectInput/DualSense input when embedded inside ZeroLauncher
            content = upsert_ini_entries(
                &content,
                "Settings\\Win",
                &[("PauseWhenInactive", "FALSE".to_string())],
            );
            content = upsert_ini_entries(
                &content,
                "Settings\\Win\\Files",
                &[("Dir:Lock", "TRUE".to_string())],
            );

            let mut ctrl_entries = if let Some((joy_idx, ctype)) = active_pad {
                snes_gamepad_entries(joy_idx, &ctype, &cfg.snes_direction)
            } else {
                snes_keyboard_entries(&cfg.keyboard)
            };
            ctrl_entries.push(("Input:Background", "ON".to_string()));
            ctrl_entries.push(("Input:BackgroundKeyHotkeys", "ON".to_string()));
            content = upsert_ini_entries(&content, "Controls\\Win", &ctrl_entries);

            // Prevent Snes9x's default F11 Load/Save dialog hotkey from conflicting with ZeroLauncher Fullscreen,
            // and disable the on-screen button overlay (`DisplayInput` / `,` hotkey)
            content = upsert_ini_entries(
                &content,
                "Display",
                &[
                    ("DisplayInput", "FALSE".to_string()),
                    ("DisplayFrameCount", "FALSE".to_string()),
                ],
            );
            content = upsert_ini_entries(
                &content,
                "Controls\\Win\\Hotkeys",
                &[
                    ("Key:DialogSave", "Unassigned".to_string()),
                    ("Key:DialogLoad", "Unassigned".to_string()),
                    ("Key:ShowPressed", "Unassigned".to_string()),
                    ("Key:FrameCount", "Unassigned".to_string()),
                ],
            );

            fs::write(&conf_path, content)
                .map_err(|e| format!("Erro ao gravar controles no snes9x.conf: {}", e))?;
        }
        "ps1" => {
            // DuckStation: SDL2 supports PS4, PS5 DualSense, Xbox & Switch Pro natively over USB & Bluetooth
            let ini_path = emu_dir.join("settings.ini");
            let mut content = fs::read_to_string(&ini_path).unwrap_or_default();
            content = upsert_ini_entries(
                &content,
                "InputSources",
                &[
                    ("SDL", "true".to_string()),
                    ("SDLControllerEnhancedMode", "true".to_string()),
                    ("XInput", "true".to_string()),
                    ("DInput", "false".to_string()),
                ],
            );
            let pad_entries = if active_pad.is_some() {
                vec![
                    ("Type", "AnalogController".to_string()),
                    ("Up", "SDL-0/DPadUp".to_string()),
                    ("Down", "SDL-0/DPadDown".to_string()),
                    ("Left", "SDL-0/DPadLeft".to_string()),
                    ("Right", "SDL-0/DPadRight".to_string()),
                    ("LUp", "SDL-0/-LeftY".to_string()),
                    ("LDown", "SDL-0/+LeftY".to_string()),
                    ("LLeft", "SDL-0/-LeftX".to_string()),
                    ("LRight", "SDL-0/+LeftX".to_string()),
                    ("RUp", "SDL-0/-RightY".to_string()),
                    ("RDown", "SDL-0/+RightY".to_string()),
                    ("RLeft", "SDL-0/-RightX".to_string()),
                    ("RRight", "SDL-0/+RightX".to_string()),
                    ("Cross", "SDL-0/A".to_string()),
                    ("Circle", "SDL-0/B".to_string()),
                    ("Square", "SDL-0/X".to_string()),
                    ("Triangle", "SDL-0/Y".to_string()),
                    ("L1", "SDL-0/LeftShoulder".to_string()),
                    ("R1", "SDL-0/RightShoulder".to_string()),
                    ("L2", "SDL-0/+LeftTrigger".to_string()),
                    ("R2", "SDL-0/+RightTrigger".to_string()),
                    ("L3", "SDL-0/LeftStick".to_string()),
                    ("R3", "SDL-0/RightStick".to_string()),
                    ("Select", "SDL-0/Back".to_string()),
                    ("Start", "SDL-0/Start".to_string()),
                ]
            } else {
                vec![
                    ("Type", "AnalogController".to_string()),
                    ("Up", format!("Keyboard/{}", cfg.keyboard.up)),
                    ("Down", format!("Keyboard/{}", cfg.keyboard.down)),
                    ("Left", format!("Keyboard/{}", cfg.keyboard.left)),
                    ("Right", format!("Keyboard/{}", cfg.keyboard.right)),
                    ("Cross", format!("Keyboard/{}", cfg.keyboard.b)),
                    ("Circle", format!("Keyboard/{}", cfg.keyboard.a)),
                    ("Square", format!("Keyboard/{}", cfg.keyboard.y)),
                    ("Triangle", format!("Keyboard/{}", cfg.keyboard.x)),
                    ("L1", format!("Keyboard/{}", cfg.keyboard.l)),
                    ("R1", format!("Keyboard/{}", cfg.keyboard.r)),
                    ("Start", format!("Keyboard/{}", cfg.keyboard.start)),
                    ("Select", format!("Keyboard/{}", cfg.keyboard.select)),
                ]
            };
            content = upsert_ini_entries(&content, "Pad1", &pad_entries);
            content = upsert_ini_entries(
                &content,
                "Hotkeys",
                &[
                    ("SaveSelectedSaveState", "Keyboard/F5".to_string()),
                    ("LoadSelectedSaveState", "Keyboard/F7".to_string()),
                ],
            );
            fs::write(&ini_path, content)
                .map_err(|e| format!("Erro ao gravar controles do DuckStation: {}", e))?;
        }
        "ps2" => {
            // PCSX2: SDL2 supports PS4, PS5 DualSense, Xbox & Switch Pro natively over USB & Bluetooth
            let ini_dir = emu_dir.join("inis");
            let _ = fs::create_dir_all(&ini_dir);
            let ini_path = ini_dir.join("PCSX2.ini");
            let mut content = fs::read_to_string(&ini_path).unwrap_or_default();
            content = upsert_ini_entries(
                &content,
                "InputSources",
                &[
                    ("SDL", "true".to_string()),
                    ("SDLControllerEnhancedMode", "true".to_string()),
                    ("XInput", "true".to_string()),
                    ("DInput", "false".to_string()),
                ],
            );
            let pad_entries = if active_pad.is_some() {
                vec![
                    ("Type", "DualShock2".to_string()),
                    ("Up", "SDL-0/DPadUp".to_string()),
                    ("Down", "SDL-0/DPadDown".to_string()),
                    ("Left", "SDL-0/DPadLeft".to_string()),
                    ("Right", "SDL-0/DPadRight".to_string()),
                    ("LUp", "SDL-0/-LeftY".to_string()),
                    ("LDown", "SDL-0/+LeftY".to_string()),
                    ("LLeft", "SDL-0/-LeftX".to_string()),
                    ("LRight", "SDL-0/+LeftX".to_string()),
                    ("RUp", "SDL-0/-RightY".to_string()),
                    ("RDown", "SDL-0/+RightY".to_string()),
                    ("RLeft", "SDL-0/-RightX".to_string()),
                    ("RRight", "SDL-0/+RightX".to_string()),
                    ("Cross", "SDL-0/A".to_string()),
                    ("Circle", "SDL-0/B".to_string()),
                    ("Square", "SDL-0/X".to_string()),
                    ("Triangle", "SDL-0/Y".to_string()),
                    ("L1", "SDL-0/LeftShoulder".to_string()),
                    ("R1", "SDL-0/RightShoulder".to_string()),
                    ("L2", "SDL-0/+LeftTrigger".to_string()),
                    ("R2", "SDL-0/+RightTrigger".to_string()),
                    ("L3", "SDL-0/LeftStick".to_string()),
                    ("R3", "SDL-0/RightStick".to_string()),
                    ("Select", "SDL-0/Back".to_string()),
                    ("Start", "SDL-0/Start".to_string()),
                ]
            } else {
                vec![
                    ("Type", "DualShock2".to_string()),
                    ("Up", format!("Keyboard/{}", cfg.keyboard.up)),
                    ("Down", format!("Keyboard/{}", cfg.keyboard.down)),
                    ("Left", format!("Keyboard/{}", cfg.keyboard.left)),
                    ("Right", format!("Keyboard/{}", cfg.keyboard.right)),
                    ("Cross", format!("Keyboard/{}", cfg.keyboard.b)),
                    ("Circle", format!("Keyboard/{}", cfg.keyboard.a)),
                    ("Square", format!("Keyboard/{}", cfg.keyboard.y)),
                    ("Triangle", format!("Keyboard/{}", cfg.keyboard.x)),
                    ("L1", format!("Keyboard/{}", cfg.keyboard.l)),
                    ("R1", format!("Keyboard/{}", cfg.keyboard.r)),
                    ("Start", format!("Keyboard/{}", cfg.keyboard.start)),
                    ("Select", format!("Keyboard/{}", cfg.keyboard.select)),
                ]
            };
            content = upsert_ini_entries(&content, "Pad1", &pad_entries);
            content = upsert_ini_entries(
                &content,
                "Hotkeys",
                &[
                    ("SaveStateToSlot", "Keyboard/F5".to_string()),
                    ("LoadStateFromSlot", "Keyboard/F7".to_string()),
                ],
            );
            fs::write(&ini_path, content)
                .map_err(|e| format!("Erro ao gravar controles do PCSX2: {}", e))?;
        }
        "gamecube" => {
            let config_dir = emu_dir.join("User").join("Config");
            let _ = fs::create_dir_all(&config_dir);
            let dolphin_ini = config_dir.join("Dolphin.ini");
            let mut d_content = fs::read_to_string(&dolphin_ini).unwrap_or_default();
            d_content = upsert_ini_entries(
                &d_content,
                "Input",
                &[("BackgroundInput", "True".to_string())],
            );
            let _ = fs::write(&dolphin_ini, d_content);

            let pad_ini = config_dir.join("GCPadNew.ini");
            let mut p_content = fs::read_to_string(&pad_ini).unwrap_or_default();
            if active_pad.is_none() {
                p_content = upsert_ini_entries(
                    &p_content,
                    "GCPad1",
                    &[
                        ("Device", "DInput/0/Keyboard Mouse".to_string()),
                        ("Buttons/A", cfg.keyboard.a.clone()),
                        ("Buttons/B", cfg.keyboard.b.clone()),
                        ("Buttons/X", cfg.keyboard.x.clone()),
                        ("Buttons/Y", cfg.keyboard.y.clone()),
                        ("Buttons/Start", cfg.keyboard.start.clone()),
                        ("Main Stick/Up", cfg.keyboard.up.clone()),
                        ("Main Stick/Down", cfg.keyboard.down.clone()),
                        ("Main Stick/Left", cfg.keyboard.left.clone()),
                        ("Main Stick/Right", cfg.keyboard.right.clone()),
                        ("Triggers/L", cfg.keyboard.l.clone()),
                        ("Triggers/R", cfg.keyboard.r.clone()),
                    ],
                );
                let _ = fs::write(&pad_ini, p_content);
            }
        }
        "switch" => {
            // Ryujinx natively detects PS4, PS5 DualSense, Xbox & Switch Pro via SDL2
            let config_path = emu_dir.join("portable").join("Config.json");
            if config_path.exists() {
                if let Ok(raw) = fs::read_to_string(&config_path) {
                    if let Ok(mut json) = serde_json::from_str::<serde_json::Value>(&raw) {
                        if let Some(obj) = json.as_object_mut() {
                            obj.insert(
                                "enable_keyboard".to_string(),
                                serde_json::Value::Bool(true),
                            );
                            obj.insert("enable_mouse".to_string(), serde_json::Value::Bool(true));
                        }
                        if let Ok(serialized) = serde_json::to_string_pretty(&json) {
                            let _ = fs::write(&config_path, serialized);
                        }
                    }
                }
            }
        }
        _ => {}
    }

    let _ = workspace;
    Ok(())
}

pub fn apply_controls_to_all_emulators(
    workspace: &Path,
    cfg: &ControllerConfig,
) -> Result<Vec<String>, String> {
    let detected = detect_connected_controllers();
    let mut updated = Vec::new();
    for console_id in ["snes", "ps1", "ps2", "gamecube", "switch"] {
        let emu_dir = emulators_dir(workspace).join(console_id);
        if emu_dir.is_dir() {
            apply_controls_for_emulator(workspace, console_id, &emu_dir, cfg, &detected)?;
            updated.push(console_id.to_string());
        }
    }
    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_controllers() {
        assert_eq!(classify_controller(0x054C, 0x0CE6, "").0, "ps5");
        assert_eq!(classify_controller(0x054C, 0x09CC, "").0, "ps4");
        assert_eq!(classify_controller(0x057E, 0x2009, "").0, "switch");
        assert_eq!(classify_controller(0x045E, 0x0B12, "").0, "xbox");
    }

    #[test]
    fn test_upsert_ini_preserves_comments_and_sections() {
        let sample = "[Settings\\Win]\r\nPauseWhenInactive = TRUE # keep\r\n\r\n[Controls\\Win]\r\n     Joypad1:A = X\r\n     Input:Background = OFF # bg\r\n";
        let updated = upsert_ini_entries(
            sample,
            "Controls\\Win",
            &[
                ("Joypad1:A", "(J0)Button 2".to_string()),
                ("Input:Background", "ON".to_string()),
            ],
        );
        assert!(updated.contains("PauseWhenInactive = TRUE # keep"));
        assert!(updated.contains("Joypad1:A = (J0)Button 2"));
        assert!(updated.contains("Input:Background = ON # bg"));
    }
}
