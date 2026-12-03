use eframe::egui;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, OnceLock};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIcon, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyMenu, DispatchMessageW, FindWindowW, GetCursorPos, GetMessageW, PostMessageW,
    PostQuitMessage, RegisterClassW, SetForegroundWindow, ShowWindow, TrackPopupMenu,
    TranslateMessage, HICON, MF_SEPARATOR, MF_STRING, MSG, SW_HIDE, SW_RESTORE, SW_SHOW,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_CLOSE, WM_COMMAND, WM_LBUTTONDBLCLK, WM_LBUTTONUP,
    WM_RBUTTONUP, WM_USER, WNDCLASSW,
};

pub const MAIN_WINDOW_TITLE: &str = "StreamDesk iOS (Rust Native)";
const WM_TRAYICON: u32 = WM_USER + 42;
const TRAY_UID: u32 = 101;
const CMD_SHOW: usize = 1001;
const CMD_QUIT: usize = 1002;

struct TrayShared {
    ctx: egui::Context,
    really_quit: Arc<AtomicBool>,
    gui_visible: Arc<AtomicBool>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
}

static TRAY_SHARED: OnceLock<TrayShared> = OnceLock::new();
static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

pub fn hide_main_window() {
    if let Some(shared) = TRAY_SHARED.get() {
        shared.gui_visible.store(false, Ordering::SeqCst);
    }
    let title = to_wide(MAIN_WINDOW_TITLE);
    unsafe {
        let hwnd = FindWindowW(ptr::null(), title.as_ptr());
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

pub fn show_main_window() {
    if let Some(shared) = TRAY_SHARED.get() {
        shared.gui_visible.store(true, Ordering::SeqCst);
        (shared.on_wake)();
    }
    let title = to_wide(MAIN_WINDOW_TITLE);
    unsafe {
        let hwnd = FindWindowW(ptr::null(), title.as_ptr());
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_SHOW);
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
    if let Some(shared) = TRAY_SHARED.get() {
        shared.ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        shared.ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        shared.ctx.request_repaint();
    }
}

fn create_streamdesk_tray_icon(hinstance: *mut core::ffi::c_void) -> HICON {
    // 16x16 BGRA custom icon: dark rounded tile with Apple Blue monitor frame + green/blue dots
    const W: usize = 16;
    const H: usize = 16;
    let mut color_bits = vec![0u8; W * H * 4];
    let and_mask = vec![0u8; (W / 8) * H]; // all opaque

    for y in 0..H {
        for x in 0..W {
            let idx = (y * W + x) * 4;
            let on_border = (x == 1 || x == 14) && (2..=11).contains(&y)
                || (y == 2 || y == 11) && (1..=14).contains(&x);
            let on_stand = ((x == 7 || x == 8) && (12..=13).contains(&y))
                || (y == 14 && (5..=10).contains(&x));
            let in_dot1 = (4..=6).contains(&x) && (5..=8).contains(&y);
            let in_dot2 = (9..=11).contains(&x) && (5..=8).contains(&y);

            let (b, g, r, a) = if on_border {
                (255, 132, 10, 255) // Apple Blue (#0A84FF)
            } else if in_dot1 {
                (153, 211, 52, 255) // Emerald (#34D399)
            } else if in_dot2 {
                (250, 165, 96, 255) // Sky Blue (#60A5FA)
            } else if on_stand {
                (184, 163, 148, 255) // Slate silver
            } else {
                (30, 18, 14, 255) // Deep dark background
            };
            color_bits[idx] = b;
            color_bits[idx + 1] = g;
            color_bits[idx + 2] = r;
            color_bits[idx + 3] = a;
        }
    }

    unsafe {
        CreateIcon(
            hinstance,
            W as i32,
            H as i32,
            1,
            32,
            and_mask.as_ptr(),
            color_bits.as_ptr(),
        )
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_TRAYICON {
        let ev = (lparam & 0xFFFF) as u32;
        if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
            show_main_window();
            return 0;
        } else if ev == WM_RBUTTONUP {
            let menu = CreatePopupMenu();
            if !menu.is_null() {
                let lbl_show = to_wide("Mở giao diện StreamDesk iOS");
                let lbl_quit = to_wide("Thoát hẳn (Ngắt iPad & tắt Màn 3 ảo)");
                AppendMenuW(menu, MF_STRING, CMD_SHOW, lbl_show.as_ptr());
                AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
                AppendMenuW(menu, MF_STRING, CMD_QUIT, lbl_quit.as_ptr());

                let mut pt = POINT { x: 0, y: 0 };
                GetCursorPos(&mut pt);
                SetForegroundWindow(hwnd);
                TrackPopupMenu(
                    menu,
                    TPM_LEFTALIGN | TPM_BOTTOMALIGN,
                    pt.x,
                    pt.y,
                    0,
                    hwnd,
                    ptr::null(),
                );
                PostMessageW(hwnd, 0, 0, 0);
                DestroyMenu(menu);
            }
            return 0;
        }
    } else if msg == WM_COMMAND {
        let cmd = wparam & 0xFFFF;
        if cmd == CMD_SHOW {
            show_main_window();
            return 0;
        } else if cmd == CMD_QUIT {
            if let Some(shared) = TRAY_SHARED.get() {
                shared.really_quit.store(true, Ordering::SeqCst);
                show_main_window();
                shared.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                shared.ctx.request_repaint();
            }
            return 0;
        }
    } else if msg == WM_CLOSE {
        PostQuitMessage(0);
        return 0;
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn spawn_tray_icon(
    ctx: egui::Context,
    really_quit: Arc<AtomicBool>,
    gui_visible: Arc<AtomicBool>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
) {
    let _ = TRAY_SHARED.set(TrayShared {
        ctx,
        really_quit,
        gui_visible,
        on_wake,
    });

    std::thread::spawn(move || unsafe {
        let hinst = GetModuleHandleW(ptr::null());
        let cls_name = to_wide("StreamDeskIOSTrayWndClass");
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(tray_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: ptr::null_mut(),
            hCursor: ptr::null_mut(),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: cls_name.as_ptr(),
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            0,
            cls_name.as_ptr(),
            cls_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            hinst,
            ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }
        TRAY_HWND.store(hwnd as isize, Ordering::SeqCst);

        let hicon = create_streamdesk_tray_icon(hinst);
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = TRAY_UID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAYICON;
        nid.hIcon = hicon;

        let tip = to_wide("StreamDesk iOS — Đang chạy ngầm (Click để mở)");
        let copy_len = tip.len().min(nid.szTip.len() - 1);
        nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);

        Shell_NotifyIconW(NIM_ADD, &nid);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        Shell_NotifyIconW(NIM_DELETE, &nid);
        if !hicon.is_null() {
            DestroyIcon(hicon);
        }
        TRAY_HWND.store(0, Ordering::SeqCst);
    });
}

pub fn remove_tray_icon() {
    let raw = TRAY_HWND.load(Ordering::SeqCst);
    if raw != 0 {
        unsafe {
            PostMessageW(raw as HWND, WM_CLOSE, 0, 0);
        }
    }
}
