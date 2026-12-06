use std::ptr;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT, VK_A, VK_BACK, VK_C, VK_CONTROL, VK_D,
    VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_HOME, VK_LEFT, VK_LWIN,
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_MENU, VK_NEXT, VK_PRIOR,
    VK_RETURN, VK_RIGHT, VK_S, VK_SHIFT, VK_SNAPSHOT, VK_SPACE, VK_TAB, VK_UP, VK_V,
    VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP, VK_Y, VK_Z,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{SetCursorPos, SW_HIDE, SW_SHOWNORMAL};

use super::windows_mgr::lock_workstation;
use super::{to_wide, MonitorDesc};

fn send_mouse_flags(flags: u32, wheel: i32) {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: wheel as u32,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }
}

fn send_mouse_rel(dx: i32, dy: i32) {
    if dx == 0 && dy == 0 {
        return;
    }
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: 0,
                dwFlags: MOUSEEVENTF_MOVE,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }
}

fn send_vk(vk: u16, up: bool) {
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }
}

fn press_vk(vk: u16) {
    send_vk(vk, false);
    send_vk(vk, true);
}

fn press_hotkey(vks: &[u16]) {
    for &vk in vks {
        send_vk(vk, false);
    }
    for &vk in vks.iter().rev() {
        send_vk(vk, true);
    }
}

fn type_unicode_text(text: &str) {
    let mut inputs: Vec<INPUT> = Vec::with_capacity(text.len() * 2);
    for unit in text.encode_utf16() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }
    if !inputs.is_empty() {
        unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            );
        }
    }
}

pub fn handle_touch_input(mon: &MonitorDesc, data: &serde_json::Value) {
    let ev_type = data.get("type").and_then(|v| v.as_str()).unwrap_or("");
    let has_xy = data.get("x").and_then(|v| v.as_f64()).is_some()
        && data.get("y").and_then(|v| v.as_f64()).is_some();
    let nx = data
        .get("x")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.5)
        .clamp(0.0, 1.0);
    let ny = data
        .get("y")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.5)
        .clamp(0.0, 1.0);
    let tx = mon.x + (nx * mon.width as f64) as i32;
    let ty = mon.y + (ny * mon.height as f64) as i32;

    match ev_type {
        "click" => {
            if has_xy {
                unsafe {
                    SetCursorPos(tx, ty);
                }
            }
            send_mouse_flags(MOUSEEVENTF_LEFTDOWN | MOUSEEVENTF_LEFTUP, 0);
        }
        "dblclick" => {
            if has_xy {
                unsafe {
                    SetCursorPos(tx, ty);
                }
            }
            send_mouse_flags(MOUSEEVENTF_LEFTDOWN | MOUSEEVENTF_LEFTUP, 0);
            std::thread::sleep(std::time::Duration::from_millis(40));
            send_mouse_flags(MOUSEEVENTF_LEFTDOWN | MOUSEEVENTF_LEFTUP, 0);
        }
        "rightclick" => {
            if has_xy {
                unsafe {
                    SetCursorPos(tx, ty);
                }
            }
            send_mouse_flags(MOUSEEVENTF_RIGHTDOWN | MOUSEEVENTF_RIGHTUP, 0);
        }
        "middleclick" | "midclick" => {
            if has_xy {
                unsafe {
                    SetCursorPos(tx, ty);
                }
            }
            send_mouse_flags(MOUSEEVENTF_MIDDLEDOWN | MOUSEEVENTF_MIDDLEUP, 0);
        }
        "mousedown" => {
            if has_xy {
                unsafe {
                    SetCursorPos(tx, ty);
                }
            }
            send_mouse_flags(MOUSEEVENTF_LEFTDOWN, 0);
        }
        "move" => {
            if has_xy {
                unsafe {
                    SetCursorPos(tx, ty);
                }
            }
        }
        "rel_move" => {
            let dx = data
                .get("dx")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0)
                .round()
                .clamp(-2000.0, 2000.0) as i32;
            let dy = data
                .get("dy")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0)
                .round()
                .clamp(-2000.0, 2000.0) as i32;
            send_mouse_rel(dx, dy);
        }
        "mouseup" => {
            if has_xy {
                unsafe {
                    SetCursorPos(tx, ty);
                }
            }
            send_mouse_flags(MOUSEEVENTF_LEFTUP, 0);
        }
        "scroll" => {
            let delta = data.get("delta").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            if has_xy {
                unsafe {
                    SetCursorPos(tx, ty);
                }
            }
            send_mouse_flags(MOUSEEVENTF_WHEEL, delta);
        }
        "hscroll" => {
            let delta = data.get("delta").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            if has_xy {
                unsafe {
                    SetCursorPos(tx, ty);
                }
            }
            send_mouse_flags(MOUSEEVENTF_HWHEEL, delta);
        }
        "text" => {
            if let Some(txt) = data.get("text").and_then(|v| v.as_str()) {
                type_unicode_text(txt);
            }
        }
        "key_combo" | "hotkey" => {
            if let Some(combo) = data.get("combo").and_then(|v| v.as_str()) {
                let vks: Vec<u16> = combo.split('+').filter_map(parse_vk_token).collect();
                if !vks.is_empty() {
                    press_hotkey(&vks);
                }
            }
        }
        "key" => {
            let k = data.get("key").and_then(|v| v.as_str()).unwrap_or("");
            match k {
                "enter" => press_vk(VK_RETURN),
                "backspace" => press_vk(VK_BACK),
                "esc" => press_vk(VK_ESCAPE),
                "tab" => press_vk(VK_TAB),
                "space" => press_vk(VK_SPACE),
                _ => {
                    if let Some(vk) = parse_vk_token(k) {
                        press_vk(vk);
                    }
                }
            }
        }
        _ => {}
    }
}

pub(crate) fn parse_vk_token(tok: &str) -> Option<u16> {
    let t = tok.trim().to_uppercase();
    match t.as_str() {
        "CTRL" | "CONTROL" => Some(VK_CONTROL),
        "SHIFT" => Some(VK_SHIFT),
        "ALT" => Some(VK_MENU),
        "WIN" | "META" | "CMD" => Some(VK_LWIN),
        "ENTER" | "RETURN" => Some(VK_RETURN),
        "ESC" | "ESCAPE" => Some(VK_ESCAPE),
        "SPACE" => Some(VK_SPACE),
        "TAB" => Some(VK_TAB),
        "BACK" | "BACKSPACE" => Some(VK_BACK),
        "DEL" | "DELETE" => Some(VK_DELETE),
        "UP" => Some(VK_UP),
        "DOWN" => Some(VK_DOWN),
        "LEFT" => Some(VK_LEFT),
        "RIGHT" => Some(VK_RIGHT),
        "HOME" => Some(VK_HOME),
        "END" => Some(VK_END),
        "PGUP" => Some(VK_PRIOR),
        "PGDN" => Some(VK_NEXT),
        "PRTSC" | "PRINTSCREEN" => Some(VK_SNAPSHOT),
        "MUTE" => Some(VK_VOLUME_MUTE),
        "VOLUP" => Some(VK_VOLUME_UP),
        "VOLDOWN" => Some(VK_VOLUME_DOWN),
        "PLAY" | "PLAYPAUSE" => Some(VK_MEDIA_PLAY_PAUSE),
        "NEXT" => Some(VK_MEDIA_NEXT_TRACK),
        "PREV" => Some(VK_MEDIA_PREV_TRACK),
        _ => {
            if t.len() == 1 {
                let b = t.as_bytes()[0];
                if b.is_ascii_uppercase() || b.is_ascii_digit() {
                    return Some(b as u16);
                }
            }
            if let Some(num) = t.strip_prefix('F').and_then(|s| s.parse::<u16>().ok()) {
                if (1..=12).contains(&num) {
                    return Some(VK_F1 + (num - 1));
                }
            }
            None
        }
    }
}

/// Validate and normalize an HTTP/HTTPS URL (or bare web domain such as `youtube.com`)
/// for `open:` deck actions. Returns `None` for executables, file paths, or non-HTTP schemes.
pub fn normalize_open_url(target: &str) -> Option<String> {
    let t = target.trim();
    if t.is_empty() || t.len() > 2048 {
        return None;
    }
    if t.bytes()
        .any(|b| b < 0x20 || b == 0x7F || b == b'\\' || b == b'"' || b == b'\'')
        || t.chars().any(|c| c.is_whitespace())
    {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let rest = if lower.starts_with("https://") {
            &t[8..]
        } else {
            &t[7..]
        };
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        if authority.is_empty() || authority.starts_with('.') || authority.contains('@') {
            return None;
        }
        return Some(t.to_string());
    }
    // Reject any other scheme or drive letter (file://, javascript:, ms-msdt:, C:/...)
    if t.contains("://") || t.contains(':') {
        return None;
    }
    let host = t.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty()
        || !host.contains('.')
        || host.starts_with('.')
        || host.ends_with('.')
        || host.starts_with('-')
        || host.ends_with('-')
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return None;
    }
    let tld = host.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if tld.len() < 2 || !tld.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    // Block Windows executable/script file extensions from being treated as bare web domains
    const BLOCKED_EXTS: &[&str] = &[
        "exe", "bat", "cmd", "ps1", "psm1", "vbs", "vbe", "js", "jse", "msi", "msp", "scr", "pif",
        "lnk", "hta", "msc", "cpl", "reg", "dll", "jar", "wsf", "wsh", "inf", "sys", "drv", "ocx",
        "py", "sh",
    ];
    if BLOCKED_EXTS.contains(&tld.as_str()) {
        return None;
    }
    Some(format!("https://{}", t))
}

pub fn handle_deck_action(action: &str) {
    let trimmed = action.trim();
    if let Some(combo) = trimmed.strip_prefix("hotkey:") {
        let vks: Vec<u16> = combo.split('+').filter_map(parse_vk_token).collect();
        if !vks.is_empty() {
            press_hotkey(&vks);
        }
        return;
    }
    if let Some(target) = trimmed.strip_prefix("open:") {
        let t = target.trim();
        if !t.is_empty() {
            let normalized = normalize_open_url(t).unwrap_or_else(|| t.to_string());
            shell_execute("open", &normalized, "", "");
        }
        return;
    }
    match trimmed {
        "vol_mute" => press_vk(VK_VOLUME_MUTE),
        "vol_down" => press_vk(VK_VOLUME_DOWN),
        "vol_up" => press_vk(VK_VOLUME_UP),
        "play_pause" => press_vk(VK_MEDIA_PLAY_PAUSE),
        "prev_track" => press_vk(VK_MEDIA_PREV_TRACK),
        "next_track" => press_vk(VK_MEDIA_NEXT_TRACK),
        "screenshot" => press_hotkey(&[VK_LWIN, VK_SHIFT, VK_S]),
        "task_view" => press_hotkey(&[VK_LWIN, VK_TAB]),
        "show_desktop" => press_hotkey(&[VK_LWIN, VK_D]),
        "alt_tab" => press_hotkey(&[VK_MENU, VK_TAB]),
        "desk_left" => press_hotkey(&[VK_CONTROL, VK_LWIN, VK_LEFT]),
        "desk_right" => press_hotkey(&[VK_CONTROL, VK_LWIN, VK_RIGHT]),
        "copy" => press_hotkey(&[VK_CONTROL, VK_C]),
        "paste" => press_hotkey(&[VK_CONTROL, VK_V]),
        "undo" => press_hotkey(&[VK_CONTROL, VK_Z]),
        "redo" => press_hotkey(&[VK_CONTROL, VK_Y]),
        "save" => press_hotkey(&[VK_CONTROL, VK_S]),
        "select_all" => press_hotkey(&[VK_CONTROL, VK_A]),
        "lock_pc" => {
            let _ = lock_workstation();
        }
        "open_taskmgr" => press_hotkey(&[VK_CONTROL, VK_SHIFT, VK_ESCAPE]),
        "open_explorer" => press_hotkey(&[VK_LWIN, b'E' as u16]),
        "open_calc" => shell_execute("open", "calc.exe", "", ""),
        "open_notepad" => shell_execute("open", "notepad.exe", "", ""),
        "open_browser" => shell_execute("open", "https://www.google.com", "", ""),
        _ => {}
    }
}

pub fn shell_execute(verb: &str, file: &str, params: &str, dir: &str) {
    shell_execute_show(verb, file, params, dir, SW_SHOWNORMAL);
}

pub fn shell_execute_hidden(verb: &str, file: &str, params: &str, dir: &str) {
    shell_execute_show(verb, file, params, dir, SW_HIDE);
}

fn shell_execute_show(verb: &str, file: &str, params: &str, dir: &str, show_cmd: i32) {
    let v = to_wide(verb);
    let f = to_wide(file);
    let p = to_wide(params);
    let d = to_wide(dir);
    unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            v.as_ptr(),
            f.as_ptr(),
            if params.is_empty() {
                ptr::null()
            } else {
                p.as_ptr()
            },
            if dir.is_empty() {
                ptr::null()
            } else {
                d.as_ptr()
            },
            show_cmd,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_open_url_accepts_safe_http_and_bare_domains() {
        assert_eq!(
            normalize_open_url("https://youtube.com/watch?v=abc"),
            Some("https://youtube.com/watch?v=abc".to_string())
        );
        assert_eq!(
            normalize_open_url("http://127.0.0.1:8585/status"),
            Some("http://127.0.0.1:8585/status".to_string())
        );
        assert_eq!(
            normalize_open_url("  open.spotify.com/track/123  "),
            Some("https://open.spotify.com/track/123".to_string())
        );
        assert_eq!(
            normalize_open_url("youtube.com"),
            Some("https://youtube.com".to_string())
        );
    }

    #[test]
    fn normalize_open_url_blocks_executables_and_dangerous_schemes() {
        for bad in [
            "",
            "   ",
            "cmd.exe",
            "calc.exe",
            "powershell.ps1",
            "evil.bat",
            "dropper.vbs",
            "installer.msi",
            "file:///C:/Windows/System32/cmd.exe",
            "javascript:alert(1)",
            "ms-msdt:/id/PCWDiagnostic",
            "C:\\Windows\\System32\\cmd.exe",
            "\\\\server\\share\\payload.exe",
            "https://user:pass@evil.example/",
            "https://example.com/a b",
            "https://example.com/\"quote\"",
            "localhost",
            ".leading.com",
            "trailing.com.",
            "-dash.com",
        ] {
            assert_eq!(normalize_open_url(bad), None, "should reject `{}`", bad);
        }
        let oversized = format!("https://example.com/{}", "a".repeat(2050));
        assert_eq!(normalize_open_url(&oversized), None);
    }

    #[test]
    fn parse_vk_token_handles_modifiers_alnum_fn_and_media_keys() {
        assert_eq!(parse_vk_token("ctrl"), Some(VK_CONTROL));
        assert_eq!(parse_vk_token(" Shift "), Some(VK_SHIFT));
        assert_eq!(parse_vk_token("ALT"), Some(VK_MENU));
        assert_eq!(parse_vk_token("win"), Some(VK_LWIN));
        assert_eq!(parse_vk_token("a"), Some(b'A' as u16));
        assert_eq!(parse_vk_token("9"), Some(b'9' as u16));
        assert_eq!(parse_vk_token("F1"), Some(VK_F1));
        assert_eq!(parse_vk_token("f12"), Some(VK_F1 + 11));
        assert_eq!(parse_vk_token("playpause"), Some(VK_MEDIA_PLAY_PAUSE));
        assert_eq!(parse_vk_token("pgup"), Some(VK_PRIOR));
        assert_eq!(parse_vk_token("F0"), None);
        assert_eq!(parse_vk_token("F13"), None);
        assert_eq!(parse_vk_token("invalid_key"), None);
    }
}
