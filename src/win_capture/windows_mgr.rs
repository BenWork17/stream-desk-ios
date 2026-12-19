use std::os::windows::process::CommandExt;
use std::ptr;
use windows_sys::Win32::Foundation::{CloseHandle, FreeLibrary, BOOL, HANDLE, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Power::{
    SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, GetWindowLongW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, IsZoomed,
    PostMessageW, SetForegroundWindow, SetWindowPos, ShowWindow, GWL_EXSTYLE, HWND_BROADCAST,
    SC_MONITORPOWER, SWP_NOZORDER, SWP_SHOWWINDOW, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, WM_CLOSE,
    WM_SYSCOMMAND, WS_EX_TOOLWINDOW,
};

use super::{to_wide, MonitorDesc, WindowInfo};

#[link(name = "user32")]
extern "system" {
    fn LockWorkStation() -> BOOL;
}

struct ScopedHandle(HANDLE);

impl Drop for ScopedHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

pub fn lock_workstation() -> bool {
    unsafe { LockWorkStation() != 0 }
}

pub fn turn_off_monitors() -> bool {
    unsafe { PostMessageW(HWND_BROADCAST, WM_SYSCOMMAND, SC_MONITORPOWER as usize, 2) != 0 }
}

pub fn sleep_pc() -> bool {
    type SetSuspendStateFn = unsafe extern "system" fn(u8, u8, u8) -> u8;
    let lib_w = to_wide("powrprof.dll");
    unsafe {
        let hmod = LoadLibraryW(lib_w.as_ptr());
        if !hmod.is_null() {
            let proc = GetProcAddress(hmod, c"SetSuspendState".as_ptr().cast());
            let res = if let Some(f) = proc {
                let func: SetSuspendStateFn = std::mem::transmute(f);
                Some(func(0, 0, 0) != 0)
            } else {
                None
            };
            FreeLibrary(hmod);
            if let Some(ok) = res {
                return ok;
            }
        }
    }
    std::process::Command::new("rundll32.exe")
        .args(["powrprof.dll,SetSuspendState", "0,1,0"])
        .creation_flags(0x0800_0000)
        .spawn()
        .is_ok()
}

pub fn apply_caffeine_on_current_thread(enable: bool) -> bool {
    let flags = if enable {
        ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED
    } else {
        ES_CONTINUOUS
    };
    unsafe { SetThreadExecutionState(flags) != 0 }
}

fn process_exe_name(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return String::new();
        }
        let guard = ScopedHandle(h);
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(guard.0, 0, buf.as_mut_ptr(), &mut len) != 0;
        if !ok || len == 0 {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit(['\\', '/'])
            .next()
            .unwrap_or("")
            .to_string()
    }
}

fn monitor_index_for_rect(rect: &RECT, monitors: &[MonitorDesc]) -> usize {
    if monitors.is_empty() {
        return 0;
    }
    let cx = (rect.left + rect.right) / 2;
    let cy = (rect.top + rect.bottom) / 2;
    for (i, m) in monitors.iter().enumerate() {
        if cx >= m.x && cx < m.x + m.width && cy >= m.y && cy < m.y + m.height {
            return i;
        }
    }
    let mut best_i = 0usize;
    let mut best_dist = i64::MAX;
    for (i, m) in monitors.iter().enumerate() {
        let mx = m.x + m.width / 2;
        let my = m.y + m.height / 2;
        let dx = (cx - mx) as i64;
        let dy = (cy - my) as i64;
        let d = dx * dx + dy * dy;
        if d < best_dist {
            best_dist = d;
            best_i = i;
        }
    }
    best_i
}

struct EnumWindowsCtx<'a> {
    monitors: &'a [MonitorDesc],
    out: Vec<WindowInfo>,
}

unsafe extern "system" fn enum_windows_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam as *mut EnumWindowsCtx<'_>);
    if ctx.out.len() >= 40 {
        return 0;
    }
    if IsWindowVisible(hwnd) == 0 {
        return 1;
    }
    let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if (ex_style & WS_EX_TOOLWINDOW) != 0 {
        return 1;
    }
    let title_len = GetWindowTextLengthW(hwnd);
    if title_len <= 0 {
        return 1;
    }
    let mut title_buf = vec![0u16; (title_len as usize).min(256) + 1];
    let got = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
    if got <= 0 {
        return 1;
    }
    let title = String::from_utf16_lossy(&title_buf[..got as usize])
        .trim()
        .to_string();
    if title.is_empty()
        || title == "Program Manager"
        || title == "Windows Input Experience"
        || title == "Microsoft Text Input Application"
        || title == "Default IME"
        || title == "MSCTFIME UI"
    {
        return 1;
    }

    let minimized = IsIconic(hwnd) != 0;
    let maximized = IsZoomed(hwnd) != 0;
    let mut rect: RECT = std::mem::zeroed();
    let has_rect = GetWindowRect(hwnd, &mut rect) != 0;
    if !minimized && has_rect {
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        if w < 80 || h < 40 {
            return 1;
        }
    }

    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    let exe = process_exe_name(pid);
    if exe.eq_ignore_ascii_case("TextInputHost.exe")
        || exe.eq_ignore_ascii_case("ApplicationFrameHost.exe") && title == "Settings" && !has_rect
    {
        return 1;
    }

    let monitor_idx = if has_rect && !minimized {
        monitor_index_for_rect(&rect, ctx.monitors)
    } else {
        0
    };

    ctx.out.push(WindowInfo {
        hwnd: hwnd as isize,
        title,
        exe,
        minimized,
        maximized,
        monitor_idx,
    });
    1
}

pub fn list_open_windows(monitors: &[MonitorDesc]) -> Vec<WindowInfo> {
    let mut ctx = EnumWindowsCtx {
        monitors,
        out: Vec::new(),
    };
    unsafe {
        EnumWindows(
            Some(enum_windows_cb),
            &mut ctx as *mut EnumWindowsCtx<'_> as LPARAM,
        );
    }
    ctx.out
}

fn monitor_work_rect(mon: &MonitorDesc) -> RECT {
    let pt = POINT {
        x: mon.x + mon.width / 2,
        y: mon.y + mon.height / 2,
    };
    unsafe {
        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        if !hmon.is_null() {
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(hmon, &mut mi) != 0 {
                let rw = mi.rcWork.right - mi.rcWork.left;
                let rh = mi.rcWork.bottom - mi.rcWork.top;
                if rw >= 320 && rh >= 240 {
                    return mi.rcWork;
                }
            }
        }
    }
    RECT {
        left: mon.x,
        top: mon.y,
        right: mon.x + mon.width,
        bottom: mon.y + mon.height,
    }
}

pub fn perform_window_action(
    hwnd_val: isize,
    action: &str,
    display_idx: Option<usize>,
    monitors: &[MonitorDesc],
) -> bool {
    if hwnd_val == 0 {
        return false;
    }
    let hwnd = hwnd_val as HWND;
    unsafe {
        if IsWindow(hwnd) == 0 {
            return false;
        }
        match action {
            "focus" => {
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                BringWindowToTop(hwnd);
                SetForegroundWindow(hwnd);
                true
            }
            "maximize" => {
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                ShowWindow(hwnd, SW_MAXIMIZE);
                SetForegroundWindow(hwnd);
                true
            }
            "minimize" => {
                ShowWindow(hwnd, SW_MINIMIZE);
                true
            }
            "close" => PostMessageW(hwnd, WM_CLOSE, 0, 0) != 0,
            "snap_left" | "snap_right" => {
                let mut cur_rect: RECT = std::mem::zeroed();
                let mon_i = if GetWindowRect(hwnd, &mut cur_rect) != 0 && IsIconic(hwnd) == 0 {
                    monitor_index_for_rect(&cur_rect, monitors)
                } else {
                    0
                };
                let target_mon = monitors.get(mon_i).or_else(|| monitors.first());
                let Some(mon) = target_mon else {
                    return false;
                };
                let rc = monitor_work_rect(mon);
                let total_w = (rc.right - rc.left).max(400);
                let total_h = (rc.bottom - rc.top).max(300);
                let half_w = total_w / 2;
                let (nx, nw) = if action == "snap_left" {
                    (rc.left, half_w)
                } else {
                    (rc.left + half_w, total_w - half_w)
                };
                if IsIconic(hwnd) != 0 || IsZoomed(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                SetWindowPos(
                    hwnd,
                    ptr::null_mut(),
                    nx,
                    rc.top,
                    nw,
                    total_h,
                    SWP_NOZORDER | SWP_SHOWWINDOW,
                );
                SetForegroundWindow(hwnd);
                true
            }
            "move_to_display" => {
                if monitors.is_empty() {
                    return false;
                }
                let target_mon = if let Some(idx) = display_idx {
                    monitors.get(idx).unwrap_or(&monitors[monitors.len() - 1])
                } else {
                    monitors
                        .iter()
                        .rev()
                        .find(|m| !m.primary)
                        .unwrap_or(&monitors[monitors.len() - 1])
                };
                let rc = monitor_work_rect(target_mon);
                let tw = (rc.right - rc.left).max(400);
                let th = (rc.bottom - rc.top).max(300);
                let was_max = IsZoomed(hwnd) != 0;
                if IsIconic(hwnd) != 0 || was_max {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                let mut cur_rect: RECT = std::mem::zeroed();
                let (cur_w, cur_h) = if GetWindowRect(hwnd, &mut cur_rect) != 0 {
                    (
                        cur_rect.right - cur_rect.left,
                        cur_rect.bottom - cur_rect.top,
                    )
                } else {
                    ((tw * 88) / 100, (th * 88) / 100)
                };
                let min_w = 640.min(tw);
                let min_h = 420.min(th);
                let new_w = cur_w.clamp(min_w, tw);
                let new_h = cur_h.clamp(min_h, th);
                let new_x = rc.left + (tw - new_w) / 2;
                let new_y = rc.top + (th - new_h) / 2;
                SetWindowPos(
                    hwnd,
                    ptr::null_mut(),
                    new_x,
                    new_y,
                    new_w,
                    new_h,
                    SWP_NOZORDER | SWP_SHOWWINDOW,
                );
                if was_max {
                    ShowWindow(hwnd, SW_MAXIMIZE);
                }
                BringWindowToTop(hwnd);
                SetForegroundWindow(hwnd);
                true
            }
            _ => false,
        }
    }
}
