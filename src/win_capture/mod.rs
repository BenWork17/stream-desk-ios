pub mod capture;
pub mod input;
pub mod vdd;
pub mod windows_mgr;

use serde::Serialize;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr;
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
};
use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};

pub use capture::{enable_dpi_awareness, list_monitors, preset_for, GdiCapturer};
pub use input::{handle_deck_action, handle_touch_input, normalize_open_url, shell_execute};
pub use vdd::{
    attach_vdd_display, check_vdd_health, detach_vdd_display, ensure_vdd_display_60hz,
    ensure_vdd_multi_device_resolutions, find_dxgi_for_monitor, get_vdd_display_state,
    is_mpo_disabled, list_dxgi_outputs, pin_vdd_xml_to_igpu, repair_vdd_driver, set_mpo_enabled,
    set_vdd_refresh_rate, set_vdd_resolution, MULTI_DEVICE_VDD_RES,
};
pub use windows_mgr::{
    apply_caffeine_on_current_thread, list_open_windows, lock_workstation, perform_window_action,
    sleep_pc, turn_off_monitors,
};

pub struct HighResTimerGuard;

impl HighResTimerGuard {
    pub fn new() -> Self {
        unsafe {
            timeBeginPeriod(1);
        }
        Self
    }
}

impl Drop for HighResTimerGuard {
    fn drop(&mut self) {
        unsafe {
            timeEndPeriod(1);
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct MonitorDesc {
    pub index: usize,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub primary: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct VddHealth {
    pub installed: bool,
    pub healthy: bool,
    pub instance_id: String,
    pub status_label: String,
    pub integrated_gpu: Option<String>,
}

impl Default for VddHealth {
    fn default() -> Self {
        Self {
            installed: false,
            healthy: false,
            instance_id: String::new(),
            status_label: "Đang kiểm tra Màn 3 ảo...".to_string(),
            integrated_gpu: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VddDisplayState {
    pub attached: bool,
    pub width: u32,
    pub height: u32,
    pub hz: u32,
    pub pos_x: i32,
    pub pos_y: i32,
}

#[derive(Debug, Clone, Serialize)]
pub struct WindowInfo {
    pub hwnd: isize,
    pub title: String,
    pub exe: String,
    pub minimized: bool,
    pub maximized: bool,
    pub monitor_idx: usize,
}

pub(crate) fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// RAII wrapper for the desktop screen `HDC` returned by `GetDC(NULL)`.
/// Guarantees `ReleaseDC` runs on every scope exit or early return.
pub(crate) struct ScopedScreenDc(HDC);

impl ScopedScreenDc {
    pub(crate) fn acquire() -> Option<Self> {
        let dc = unsafe { GetDC(ptr::null_mut()) };
        if dc.is_null() {
            None
        } else {
            Some(Self(dc))
        }
    }

    pub(crate) fn raw(&self) -> HDC {
        self.0
    }
}

impl Drop for ScopedScreenDc {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                ReleaseDC(ptr::null_mut(), self.0);
            }
        }
    }
}

/// RAII wrapper for a memory `HDC` returned by `CreateCompatibleDC`.
/// Guarantees `DeleteDC` runs automatically on drop.
pub(crate) struct ScopedDc(HDC);

unsafe impl Send for ScopedDc {}

impl ScopedDc {
    pub(crate) fn create_compatible(screen_dc: HDC) -> Option<Self> {
        let dc = unsafe { CreateCompatibleDC(screen_dc) };
        if dc.is_null() {
            None
        } else {
            Some(Self(dc))
        }
    }

    pub(crate) fn raw(&self) -> HDC {
        self.0
    }
}

impl Drop for ScopedDc {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                DeleteDC(self.0);
            }
        }
    }
}

/// RAII wrapper for a 32-bit top-down DIB section `HBITMAP` returned by `CreateDIBSection`.
/// Guarantees `DeleteObject` runs automatically on drop.
pub(crate) struct ScopedBitmap(HBITMAP);

unsafe impl Send for ScopedBitmap {}

impl ScopedBitmap {
    pub(crate) fn create_dib_32(mem_dc: HDC, w: i32, h: i32) -> Option<(Self, *mut u8)> {
        unsafe {
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;

            let mut bits: *mut core::ffi::c_void = ptr::null_mut();
            let bmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
            if bmp.is_null() {
                return None;
            }
            if bits.is_null() {
                DeleteObject(bmp as _);
                return None;
            }
            Some((Self(bmp), bits as *mut u8))
        }
    }

    pub(crate) fn raw(&self) -> HBITMAP {
        self.0
    }
}

impl Drop for ScopedBitmap {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                DeleteObject(self.0 as _);
            }
        }
    }
}
