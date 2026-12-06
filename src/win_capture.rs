use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use serde::Serialize;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::ptr;
use std::time::Instant;
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, POINT, POINTL, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, ChangeDisplaySettingsExW, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject,
    EnumDisplayDevicesW, EnumDisplayMonitors, EnumDisplaySettingsW, GetDC, GetMonitorInfoW,
    MonitorFromPoint, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CDS_NORESET,
    CDS_UPDATEREGISTRY, DEVMODEW, DIB_RGB_COLORS, DISPLAY_DEVICEW, DISP_CHANGE_SUCCESSFUL,
    DM_BITSPERPEL, DM_DISPLAYFREQUENCY, DM_PELSHEIGHT, DM_PELSWIDTH, DM_POSITION,
    ENUM_CURRENT_SETTINGS, ENUM_REGISTRY_SETTINGS, HBITMAP, HDC, HMONITOR, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, SRCCOPY,
};
use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Power::{
    SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwareness, PROCESS_PER_MONITOR_DPI_AWARE};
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

#[link(name = "user32")]
extern "system" {
    fn LockWorkStation() -> BOOL;
}
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, GetCursorPos, GetWindowLongW, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, IsZoomed, PostMessageW, SetCursorPos, SetForegroundWindow, SetWindowPos,
    ShowWindow, GWL_EXSTYLE, HWND_BROADCAST, SC_MONITORPOWER, SWP_NOZORDER, SWP_SHOWWINDOW,
    SW_HIDE, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL, WM_CLOSE, WM_SYSCOMMAND,
    WS_EX_TOOLWINDOW,
};

// Finer 8x6 grid with automatic horizontal strip merging: smaller dirty patches + fewer Safari Image decodes!
pub const GRID_COLS: usize = 8;
pub const GRID_ROWS: usize = 6;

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

#[derive(Debug, Clone, Copy)]
pub struct QualityPreset {
    pub max_width: u32,
    pub tile_q: u8,
    pub motion_q: u8,
    pub sharp_q: u8,
    pub target_fps: u32,
    pub chroma_444: bool,
    pub diff_mask: u32,
}

pub fn preset_for(name: &str) -> QualityPreset {
    match name {
        "fast" => QualityPreset {
            max_width: 1024,
            tile_q: 72,
            motion_q: 52,
            sharp_q: 80,
            target_fps: 120,
            chroma_444: false,
            diff_mask: 0x00F8_F8F8,
        },
        "hd" => QualityPreset {
            // Sieu net Max (Hybrid HW 4:2:0 Motion + True 4:4:4 Retina Snap-in):
            // Luc chuyen dong dung 4:2:0 giai ma phan cung Apple A7 (60 FPS muot, do tre cuc thap),
            // dung im 140ms tu dong snap-in len 4:4:4 Q=95 sac net tuyet doi 1:1 (2048px)!
            max_width: 2048,
            tile_q: 86,
            motion_q: 72,
            sharp_q: 95,
            target_fps: 60,
            chroma_444: true,
            diff_mask: 0x00FC_FCFC,
        },
        "native" => QualityPreset {
            max_width: 2560,
            tile_q: 88,
            motion_q: 74,
            sharp_q: 96,
            target_fps: 60,
            chroma_444: true,
            diff_mask: 0x00FC_FCFC,
        },
        _ => QualityPreset {
            max_width: 1440,
            tile_q: 84,
            motion_q: 64,
            sharp_q: 90,
            target_fps: 90,
            chroma_444: false,
            diff_mask: 0x00F8_F8F8,
        },
    }
}

pub fn enable_dpi_awareness() {
    unsafe {
        let _ = SetProcessDpiAwareness(PROCESS_PER_MONITOR_DPI_AWARE);
    }
}

unsafe extern "system" fn enum_monitor_cb(
    hmon: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam as *mut Vec<MonitorDesc>);
    let mut info: MONITORINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(hmon, &mut info) != 0 {
        let r = info.rcMonitor;
        let is_primary = (info.dwFlags & 1) != 0;
        list.push(MonitorDesc {
            index: 0,
            x: r.left,
            y: r.top,
            width: r.right - r.left,
            height: r.bottom - r.top,
            primary: is_primary,
        });
    }
    1
}

pub fn list_monitors() -> Vec<MonitorDesc> {
    let mut mons: Vec<MonitorDesc> = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            ptr::null_mut(),
            ptr::null(),
            Some(enum_monitor_cb),
            (&mut mons as *mut Vec<MonitorDesc>) as LPARAM,
        );
    }
    mons.sort_by_key(|m| (if m.primary { 0 } else { 1 }, m.x, m.y));
    for (i, m) in mons.iter_mut().enumerate() {
        m.index = i;
    }
    mons
}

pub fn get_cursor_pos() -> (i32, i32) {
    let mut pt = POINT { x: -1, y: -1 };
    unsafe {
        if GetCursorPos(&mut pt) != 0 {
            return (pt.x, pt.y);
        }
    }
    (-1, -1)
}

pub struct GdiCapturer {
    mem_dc: HDC,
    bitmap: HBITMAP,
    bits_ptr: *mut u8,
    cap_w: i32,
    cap_h: i32,
    work_bgra: Vec<u8>,
    prev_bgra: Vec<u8>,
    prev_w: u32,
    prev_h: u32,
    prev_cursor: (i32, i32),
    force_keyframe: bool,
    needs_sharp_refresh: bool,
    last_motion: Instant,
    tile_bgra_scratch: Vec<u8>,
    jpg_scratch: Vec<u8>,
}

unsafe impl Send for GdiCapturer {}

impl GdiCapturer {
    pub fn new() -> Self {
        Self {
            mem_dc: ptr::null_mut(),
            bitmap: ptr::null_mut(),
            bits_ptr: ptr::null_mut(),
            cap_w: 0,
            cap_h: 0,
            work_bgra: Vec::new(),
            prev_bgra: Vec::new(),
            prev_w: 0,
            prev_h: 0,
            prev_cursor: (-1, -1),
            force_keyframe: true,
            needs_sharp_refresh: false,
            last_motion: Instant::now(),
            tile_bgra_scratch: Vec::new(),
            jpg_scratch: Vec::with_capacity(192 * 1024),
        }
    }

    pub fn request_keyframe(&mut self) {
        self.force_keyframe = true;
    }

    fn ensure_surface(&mut self, w: i32, h: i32) -> bool {
        if w <= 0 || h <= 0 {
            return false;
        }
        if self.cap_w == w && self.cap_h == h && !self.mem_dc.is_null() && !self.bitmap.is_null() {
            return true;
        }
        self.release_gdi();
        unsafe {
            let screen_dc = GetDC(ptr::null_mut());
            if screen_dc.is_null() {
                return false;
            }
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.is_null() {
                ReleaseDC(ptr::null_mut(), screen_dc);
                return false;
            }
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;

            let mut bits: *mut core::ffi::c_void = ptr::null_mut();
            let bmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
            ReleaseDC(ptr::null_mut(), screen_dc);

            if bmp.is_null() || bits.is_null() {
                DeleteDC(mem_dc);
                return false;
            }
            SelectObject(mem_dc, bmp as _);
            self.mem_dc = mem_dc;
            self.bitmap = bmp;
            self.bits_ptr = bits as *mut u8;
            self.cap_w = w;
            self.cap_h = h;
            true
        }
    }

    fn release_gdi(&mut self) {
        unsafe {
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap as _);
                self.bitmap = ptr::null_mut();
            }
            if !self.mem_dc.is_null() {
                DeleteDC(self.mem_dc);
                self.mem_dc = ptr::null_mut();
            }
        }
        self.bits_ptr = ptr::null_mut();
        self.cap_w = 0;
        self.cap_h = 0;
    }

    pub fn capture_smart_packet(
        &mut self,
        mon: &MonitorDesc,
        preset: QualityPreset,
    ) -> Option<(Vec<u8>, bool)> {
        if !self.ensure_surface(mon.width, mon.height) {
            return None;
        }
        unsafe {
            let screen_dc = GetDC(ptr::null_mut());
            if screen_dc.is_null() {
                return None;
            }
            let ok = BitBlt(
                self.mem_dc,
                0,
                0,
                mon.width,
                mon.height,
                screen_dc,
                mon.x,
                mon.y,
                SRCCOPY,
            );
            ReleaseDC(ptr::null_mut(), screen_dc);
            if ok == 0 {
                return None;
            }
        }

        let src_w = mon.width as usize;
        let src_h = mon.height as usize;
        let bgra = unsafe { std::slice::from_raw_parts(self.bits_ptr, src_w * src_h * 4) };

        let (px, py) = get_cursor_pos();
        let cursor_in = px >= mon.x && px < mon.x + mon.width && py >= mon.y && py < mon.y + mon.height;
        let mut cx = if cursor_in { px - mon.x } else { -1 };
        let mut cy = if cursor_in { py - mon.y } else { -1 };

        // Direct BGRA fast path (zero BGRA->RGB conversion!)
        let (out_w, out_h) = if (src_w as u32) > preset.max_width {
            let dw = preset.max_width as usize;
            let dh = ((src_h as u64 * dw as u64) / src_w as u64).max(1) as usize;
            if cx >= 0 {
                cx = (cx as usize * dw / src_w) as i32;
                cy = (cy as usize * dh / src_h) as i32;
            }
            self.work_bgra.resize(dw * dh * 4, 0);
            // Crisp 2x2 fixed-point bilinear downscale (much sharper small text than nearest-neighbor!)
            let max_sx = src_w.saturating_sub(1);
            let max_sy = src_h.saturating_sub(1);
            let mut x_map: Vec<(usize, usize, u32)> = Vec::with_capacity(dw);
            for x in 0..dw {
                let fp = ((x as u64 * (src_w as u64) * 256) / (dw as u64)) as usize;
                let sx0 = (fp >> 8).min(max_sx);
                let sx1 = (sx0 + 1).min(max_sx);
                let wx = (fp & 0xFF) as u32;
                x_map.push((sx0 * 4, sx1 * 4, wx));
            }
            for y in 0..dh {
                let fy_fp = ((y as u64 * (src_h as u64) * 256) / (dh as u64)) as usize;
                let sy0 = (fy_fp >> 8).min(max_sy);
                let sy1 = (sy0 + 1).min(max_sy);
                let wy = (fy_fp & 0xFF) as u32;
                let iwy = 256 - wy;
                let row0 = sy0 * src_w * 4;
                let row1 = sy1 * src_w * 4;
                let drow = y * dw * 4;
                for (x, &(ox0, ox1, wx)) in x_map.iter().enumerate() {
                    let iwx = 256 - wx;
                    let w00 = iwx * iwy;
                    let w10 = wx * iwy;
                    let w01 = iwx * wy;
                    let w11 = wx * wy;
                    let p00 = row0 + ox0;
                    let p10 = row0 + ox1;
                    let p01 = row1 + ox0;
                    let p11 = row1 + ox1;
                    let dst = drow + x * 4;
                    self.work_bgra[dst] = ((bgra[p00] as u32 * w00
                        + bgra[p10] as u32 * w10
                        + bgra[p01] as u32 * w01
                        + bgra[p11] as u32 * w11)
                        >> 16) as u8;
                    self.work_bgra[dst + 1] = ((bgra[p00 + 1] as u32 * w00
                        + bgra[p10 + 1] as u32 * w10
                        + bgra[p01 + 1] as u32 * w01
                        + bgra[p11 + 1] as u32 * w11)
                        >> 16) as u8;
                    self.work_bgra[dst + 2] = ((bgra[p00 + 2] as u32 * w00
                        + bgra[p10 + 2] as u32 * w10
                        + bgra[p01 + 2] as u32 * w01
                        + bgra[p11 + 2] as u32 * w11)
                        >> 16) as u8;
                    self.work_bgra[dst + 3] = 255;
                }
            }
            (dw as u32, dh as u32)
        } else {
            // Fast zero-copy static check: skip copying 12.6MB BGRA buffer when screen & cursor are unchanged!
            if !self.force_keyframe
                && !self.needs_sharp_refresh
                && self.prev_w == src_w as u32
                && self.prev_h == src_h as u32
                && self.prev_bgra.len() == bgra.len()
                && self.prev_cursor == (cx, cy)
            {
                let cur_u32 =
                    unsafe { std::slice::from_raw_parts(bgra.as_ptr() as *const u32, src_w * src_h) };
                let prev_u32 = unsafe {
                    std::slice::from_raw_parts(self.prev_bgra.as_ptr() as *const u32, src_w * src_h)
                };
                let mask = preset.diff_mask;
                let mut any_dirty = false;
                let mut y = 0usize;
                'static_scan: while y < src_h {
                    let in_cur_y = cx >= 0 && (y as i32) >= cy && (y as i32) < cy + 16;
                    let row_off = y * src_w;
                    let mut x = 0usize;
                    while x < src_w {
                        if !(in_cur_y && (x as i32) >= cx && (x as i32) < cx + 12)
                            && (cur_u32[row_off + x] & mask) != (prev_u32[row_off + x] & mask)
                        {
                            any_dirty = true;
                            break 'static_scan;
                        }
                        x += 4;
                    }
                    y += 4;
                }
                if !any_dirty {
                    return None;
                }
            }
            self.work_bgra.resize(bgra.len(), 0);
            self.work_bgra.copy_from_slice(bgra);
            (src_w as u32, src_h as u32)
        };

        self.prev_cursor = (cx, cy);
        if cx >= 0 && cy >= 0 {
            draw_cursor_arrow_bgra(&mut self.work_bgra, out_w as usize, out_h as usize, cx, cy);
        }

        self.encode_smart_bgra(out_w, out_h, preset)
    }

    /// Pure-Rust benchmarkable Smart Delta Tile encoder operating directly on BGRA buffers.
    pub fn encode_smart_bgra(&mut self, out_w: u32, out_h: u32, preset: QualityPreset) -> Option<(Vec<u8>, bool)> {
        let ow = out_w as usize;
        let oh = out_h as usize;

        // 1. Keyframe on startup / monitor change / resolution change (True 4:4:4 in HD!)
        if self.force_keyframe || self.prev_w != out_w || self.prev_h != out_h || self.prev_bgra.len() != self.work_bgra.len() {
            self.jpg_scratch.clear();
            let mut enc = Encoder::new(&mut self.jpg_scratch, preset.sharp_q);
            if preset.chroma_444 {
                enc.set_sampling_factor(SamplingFactor::F_1_1);
            }
            enc.encode(&self.work_bgra, out_w as u16, out_h as u16, ColorType::Bgra)
                .ok()?;
            self.prev_bgra.resize(self.work_bgra.len(), 0);
            self.prev_bgra.copy_from_slice(&self.work_bgra);
            self.prev_w = out_w;
            self.prev_h = out_h;
            self.force_keyframe = false;
            self.needs_sharp_refresh = false;
            let pkt = pack_tiles(out_w as u16, out_h as u16, &[(0, 0, out_w as u16, out_h as u16, self.jpg_scratch.as_slice())]);
            return Some((pkt, true));
        }

        // 2. Ultra-fast u32 stride scan across 8x6 = 48 tiles + horizontal strip merging!
        let cur_u32 = unsafe { std::slice::from_raw_parts(self.work_bgra.as_ptr() as *const u32, ow * oh) };
        let prev_u32 = unsafe { std::slice::from_raw_parts(self.prev_bgra.as_ptr() as *const u32, ow * oh) };
        let mask = preset.diff_mask;

        let mut dirty_tile_count = 0usize;
        let mut merged_strips: Vec<(usize, usize, usize, usize)> = Vec::with_capacity(16);

        for r in 0..GRID_ROWS {
            let y0 = (r * oh) / GRID_ROWS;
            let y1 = ((r + 1) * oh) / GRID_ROWS;
            let mut strip_start_x: Option<usize> = None;
            let mut strip_end_x: usize = 0;

            for c in 0..GRID_COLS {
                let x0 = (c * ow) / GRID_COLS;
                let x1 = ((c + 1) * ow) / GRID_COLS;
                let mut changed = false;
                let mut y = y0;
                'tile_scan: while y < y1 {
                    let row_off = y * ow;
                    let mut x = x0;
                    while x < x1 {
                        let a = cur_u32[row_off + x];
                        let b = prev_u32[row_off + x];
                        if (a & mask) != (b & mask) {
                            changed = true;
                            break 'tile_scan;
                        }
                        x += 4;
                    }
                    y += 4;
                }

                if changed {
                    dirty_tile_count += 1;
                    if strip_start_x.is_none() {
                        strip_start_x = Some(x0);
                    }
                    strip_end_x = x1;
                } else if let Some(sx) = strip_start_x.take() {
                    merged_strips.push((sx, y0, strip_end_x - sx, y1 - y0));
                }
            }
            if let Some(sx) = strip_start_x {
                merged_strips.push((sx, y0, strip_end_x - sx, y1 - y0));
            }
        }

        // 3. Static / near-static screen (<= 2 dirty tiles, e.g. blinking cursor):
        //    snap to razor-sharp 4:4:4 Q=95 once 140ms after real motion (> 2 tiles) stops!
        if dirty_tile_count <= 2
            && self.needs_sharp_refresh
            && self.last_motion.elapsed().as_millis() >= 140
        {
            if dirty_tile_count > 0 {
                self.prev_bgra.copy_from_slice(&self.work_bgra);
            }
            self.jpg_scratch.clear();
            let mut enc = Encoder::new(&mut self.jpg_scratch, preset.sharp_q);
            if preset.chroma_444 {
                enc.set_sampling_factor(SamplingFactor::F_1_1);
            }
            enc.encode(&self.work_bgra, out_w as u16, out_h as u16, ColorType::Bgra)
                .ok()?;
            self.needs_sharp_refresh = false;
            let pkt = pack_tiles(
                out_w as u16,
                out_h as u16,
                &[(0, 0, out_w as u16, out_h as u16, self.jpg_scratch.as_slice())],
            );
            return Some((pkt, true));
        }

        if dirty_tile_count == 0 {
            return None;
        }

        self.prev_bgra.copy_from_slice(&self.work_bgra);
        // Only real motion (> 2 dirty tiles) resets the 140ms static snap-in timer so
        // tiny 1-2 tile cursor blinks never starve surrounding text sharpness!
        if dirty_tile_count > 2 {
            self.last_motion = Instant::now();
        }

        // 4. Heavy motion (>= 45% screen changed): encode fast 4:2:0 motion_q frame,
        //    returning `is_sharp_keyframe = false` so server.rs NEVER overwrites `latest_keyframe` with Q=72!
        if dirty_tile_count * 100 >= (GRID_COLS * GRID_ROWS) * 45 {
            self.jpg_scratch.clear();
            Encoder::new(&mut self.jpg_scratch, preset.motion_q)
                .encode(&self.work_bgra, out_w as u16, out_h as u16, ColorType::Bgra)
                .ok()?;
            self.needs_sharp_refresh = true;
            let pkt = pack_tiles(
                out_w as u16,
                out_h as u16,
                &[(0, 0, out_w as u16, out_h as u16, self.jpg_scratch.as_slice())],
            );
            return Some((pkt, false));
        }

        // 5. Smart Bounding-Box Strip Merge: collapse multi-row dirty strips into 1 JPEG decode on iPad
        // whenever bounding rect area <= 1.45x sum of strip areas (eliminates Blob/Image GC overhead!)
        if merged_strips.len() > 2 {
            let mut min_x = usize::MAX;
            let mut min_y = usize::MAX;
            let mut max_x = 0usize;
            let mut max_y = 0usize;
            let mut strip_area = 0usize;
            for &(x0, y0, tw, th) in &merged_strips {
                min_x = min_x.min(x0);
                min_y = min_y.min(y0);
                max_x = max_x.max(x0 + tw);
                max_y = max_y.max(y0 + th);
                strip_area += tw * th;
            }
            let bbox_w = max_x.saturating_sub(min_x);
            let bbox_h = max_y.saturating_sub(min_y);
            if bbox_w * bbox_h * 100 <= strip_area * 145 {
                merged_strips.clear();
                merged_strips.push((min_x, min_y, bbox_w, bbox_h));
            }
        }

        // 6. Encode dirty strips:
        //    - Tiny 1-2 tile updates on an already-crisp screen encode directly at 4:4:4 sharp_q
        //      (zero full-screen re-encode spam on cursor blinks!).
        //    - Larger motion (> 2 tiles) uses fast 4:2:0 tile_q and schedules 140ms 4:4:4 snap-in.
        let encode_tiny_sharp = preset.chroma_444 && dirty_tile_count <= 2 && !self.needs_sharp_refresh;
        if preset.chroma_444 && dirty_tile_count > 2 {
            self.needs_sharp_refresh = true;
        }
        let mut out_pkt = Vec::with_capacity(6 + merged_strips.len() * 12288);
        out_pkt.extend_from_slice(&(out_w as u16).to_le_bytes());
        out_pkt.extend_from_slice(&(out_h as u16).to_le_bytes());
        out_pkt.extend_from_slice(&(merged_strips.len() as u16).to_le_bytes());

        let mut encoded_count: u16 = 0;
        for (x0, y0, tw, th) in merged_strips {
            let row_bytes = tw * 4;
            self.tile_bgra_scratch.resize(row_bytes * th, 0);
            for row in 0..th {
                let src_start = ((y0 + row) * ow + x0) * 4;
                let dst_start = row * row_bytes;
                self.tile_bgra_scratch[dst_start..dst_start + row_bytes]
                    .copy_from_slice(&self.work_bgra[src_start..src_start + row_bytes]);
            }
            self.jpg_scratch.clear();
            let mut enc = Encoder::new(
                &mut self.jpg_scratch,
                if encode_tiny_sharp { preset.sharp_q } else { preset.tile_q },
            );
            if encode_tiny_sharp {
                enc.set_sampling_factor(SamplingFactor::F_1_1);
            }
            if enc
                .encode(&self.tile_bgra_scratch, tw as u16, th as u16, ColorType::Bgra)
                .is_ok()
            {
                out_pkt.extend_from_slice(&(x0 as u16).to_le_bytes());
                out_pkt.extend_from_slice(&(y0 as u16).to_le_bytes());
                out_pkt.extend_from_slice(&(tw as u16).to_le_bytes());
                out_pkt.extend_from_slice(&(th as u16).to_le_bytes());
                out_pkt.extend_from_slice(&(self.jpg_scratch.len() as u32).to_le_bytes());
                out_pkt.extend_from_slice(&self.jpg_scratch);
                encoded_count += 1;
            }
        }

        if encoded_count == 0 {
            return None;
        }
        out_pkt[4..6].copy_from_slice(&encoded_count.to_le_bytes());
        Some((out_pkt, false))
    }

    pub fn load_synthetic_bgra(&mut self, data: &[u8]) {
        self.work_bgra.resize(data.len(), 0);
        self.work_bgra.copy_from_slice(data);
    }
}

impl Drop for GdiCapturer {
    fn drop(&mut self) {
        self.release_gdi();
    }
}

pub fn pack_tiles(full_w: u16, full_h: u16, tiles: &[(u16, u16, u16, u16, &[u8])]) -> Vec<u8> {
    let total: usize = 6 + tiles.iter().map(|t| 12 + t.4.len()).sum::<usize>();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&full_w.to_le_bytes());
    out.extend_from_slice(&full_h.to_le_bytes());
    out.extend_from_slice(&(tiles.len() as u16).to_le_bytes());
    for &(x, y, w, h, jpg) in tiles {
        out.extend_from_slice(&x.to_le_bytes());
        out.extend_from_slice(&y.to_le_bytes());
        out.extend_from_slice(&w.to_le_bytes());
        out.extend_from_slice(&h.to_le_bytes());
        out.extend_from_slice(&(jpg.len() as u32).to_le_bytes());
        out.extend_from_slice(jpg);
    }
    out
}

fn draw_cursor_arrow_bgra(bgra: &mut [u8], w: usize, h: usize, cx: i32, cy: i32) {
    const SHAPE: [&str; 16] = [
        "B...........",
        "BB..........",
        "BWB.........",
        "BWWB........",
        "BWWWB.......",
        "BWWWWB......",
        "BWWWWWB.....",
        "BWWWWWWB....",
        "BWWWWWWWB...",
        "BWWWWWWWWB..",
        "BWWWWWWBBBB.",
        "BWWBBWWB....",
        "BWB.BWWB....",
        "BB...BWWB...",
        ".....BWWB...",
        "......BB....",
    ];
    for (dy, line) in SHAPE.iter().enumerate() {
        let py = cy + dy as i32;
        if py < 0 || py >= h as i32 {
            continue;
        }
        for (dx, ch) in line.bytes().enumerate() {
            if ch == b'.' {
                continue;
            }
            let px = cx + dx as i32;
            if px < 0 || px >= w as i32 {
                continue;
            }
            let idx = (py as usize * w + px as usize) * 4;
            let val = if ch == b'W' { 255u8 } else { 0u8 };
            bgra[idx] = val;
            bgra[idx + 1] = val;
            bgra[idx + 2] = val;
            bgra[idx + 3] = 255;
        }
    }
}

// --- Native Win32 Input & Stream Deck Actions ---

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
    let nx = data.get("x").and_then(|v| v.as_f64()).unwrap_or(0.5).clamp(0.0, 1.0);
    let ny = data.get("y").and_then(|v| v.as_f64()).unwrap_or(0.5).clamp(0.0, 1.0);
    let tx = mon.x + (nx * mon.width as f64) as i32;
    let ty = mon.y + (ny * mon.height as f64) as i32;

    match ev_type {
        "click" => {
            if has_xy {
                unsafe { SetCursorPos(tx, ty); }
            }
            send_mouse_flags(MOUSEEVENTF_LEFTDOWN | MOUSEEVENTF_LEFTUP, 0);
        }
        "dblclick" => {
            if has_xy {
                unsafe { SetCursorPos(tx, ty); }
            }
            send_mouse_flags(MOUSEEVENTF_LEFTDOWN | MOUSEEVENTF_LEFTUP, 0);
            std::thread::sleep(std::time::Duration::from_millis(40));
            send_mouse_flags(MOUSEEVENTF_LEFTDOWN | MOUSEEVENTF_LEFTUP, 0);
        }
        "rightclick" => {
            if has_xy {
                unsafe { SetCursorPos(tx, ty); }
            }
            send_mouse_flags(MOUSEEVENTF_RIGHTDOWN | MOUSEEVENTF_RIGHTUP, 0);
        }
        "middleclick" | "midclick" => {
            if has_xy {
                unsafe { SetCursorPos(tx, ty); }
            }
            send_mouse_flags(MOUSEEVENTF_MIDDLEDOWN | MOUSEEVENTF_MIDDLEUP, 0);
        }
        "mousedown" => {
            if has_xy {
                unsafe { SetCursorPos(tx, ty); }
            }
            send_mouse_flags(MOUSEEVENTF_LEFTDOWN, 0);
        }
        "move" => {
            if has_xy {
                unsafe { SetCursorPos(tx, ty); }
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
                unsafe { SetCursorPos(tx, ty); }
            }
            send_mouse_flags(MOUSEEVENTF_LEFTUP, 0);
        }
        "scroll" => {
            let delta = data.get("delta").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            if has_xy {
                unsafe { SetCursorPos(tx, ty); }
            }
            send_mouse_flags(MOUSEEVENTF_WHEEL, delta);
        }
        "hscroll" => {
            let delta = data.get("delta").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            if has_xy {
                unsafe { SetCursorPos(tx, ty); }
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

fn parse_vk_token(tok: &str) -> Option<u16> {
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
    if t.bytes().any(|b| b < 0x20 || b == 0x7F || b == b'\\' || b == b'"' || b == b'\'')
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
        "lock_pc" => unsafe {
            let _ = LockWorkStation();
        },
        "open_taskmgr" => press_hotkey(&[VK_CONTROL, VK_SHIFT, VK_ESCAPE]),
        "open_explorer" => press_hotkey(&[VK_LWIN, b'E' as u16]),
        "open_calc" => shell_execute("open", "calc.exe", "", ""),
        "open_notepad" => shell_execute("open", "notepad.exe", "", ""),
        "open_browser" => shell_execute("open", "https://www.google.com", "", ""),
        _ => {}
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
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
            if params.is_empty() { ptr::null() } else { p.as_ptr() },
            if dir.is_empty() { ptr::null() } else { d.as_ptr() },
            show_cmd,
        );
    }
}

// --- Virtual Display Driver (Màn 3 ảo) Auto-Health & 1-Click Self-Healing ---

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

/// Inspect Windows Display adapters via built-in `pnputil.exe` (no admin required, ~20ms).
pub fn check_vdd_health() -> VddHealth {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let Ok(out) = Command::new("pnputil.exe")
        .args(["/enum-devices", "/class", "Display"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return VddHealth::default();
    };

    let text = String::from_utf8_lossy(&out.stdout);
    let mut integrated_gpu: Option<String> = None;
    let mut vdd_found = false;
    let mut vdd_id = String::new();
    let mut vdd_status = String::new();
    let mut vdd_problem = String::new();

    // Parse blocks separated by blank lines
    let mut cur_id = String::new();
    let mut cur_desc = String::new();
    let mut cur_mfg = String::new();
    let mut cur_status = String::new();
    let mut cur_prob = String::new();

    let flush_block = |id: &str,
                       desc: &str,
                       mfg: &str,
                       status: &str,
                       prob: &str,
                       igpu: &mut Option<String>,
                       found: &mut bool,
                       vid: &mut String,
                       vst: &mut String,
                       vpr: &mut String| {
        if id.is_empty() {
            return;
        }
        let d_low = desc.to_lowercase();
        let m_low = mfg.to_lowercase();
        if (d_low.contains("amd radeon") || d_low.contains("intel(r)"))
            && !d_low.contains("virtual")
            && igpu.is_none()
        {
            *igpu = Some(desc.to_string());
        }
        if d_low.contains("virtual display driver") || m_low.contains("mikethetech") {
            *found = true;
            *vid = id.to_string();
            *vst = status.to_string();
            *vpr = prob.to_string();
        }
    };

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            flush_block(
                &cur_id,
                &cur_desc,
                &cur_mfg,
                &cur_status,
                &cur_prob,
                &mut integrated_gpu,
                &mut vdd_found,
                &mut vdd_id,
                &mut vdd_status,
                &mut vdd_problem,
            );
            cur_id.clear();
            cur_desc.clear();
            cur_mfg.clear();
            cur_status.clear();
            cur_prob.clear();
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_lowercase();
            let val = v.trim().to_string();
            match key.as_str() {
                "instance id" => cur_id = val,
                "device description" => cur_desc = val,
                "manufacturer name" => cur_mfg = val,
                "status" => cur_status = val,
                "problem code" => cur_prob = val,
                _ => {}
            }
        }
    }
    flush_block(
        &cur_id,
        &cur_desc,
        &cur_mfg,
        &cur_status,
        &cur_prob,
        &mut integrated_gpu,
        &mut vdd_found,
        &mut vdd_id,
        &mut vdd_status,
        &mut vdd_problem,
    );

    if !vdd_found {
        return VddHealth {
            installed: false,
            healthy: false,
            instance_id: String::new(),
            status_label: "Chưa cài Virtual Display Driver (Màn 3 ảo)".to_string(),
            integrated_gpu,
        };
    }

    let healthy = vdd_status.eq_ignore_ascii_case("Started");
    let status_label = if healthy {
        "Hoạt động ổn định ✓".to_string()
    } else if !vdd_problem.is_empty() {
        format!("Đang lỗi ({}) — cần khởi động lại", vdd_problem)
    } else if vdd_status.eq_ignore_ascii_case("Disabled") {
        "Đang bị tắt (Disabled)".to_string()
    } else {
        format!("Đang dừng ({})", vdd_status)
    };

    VddHealth {
        installed: true,
        healthy,
        instance_id: vdd_id,
        status_label,
        integrated_gpu,
    }
}

/// Standard multi-device Virtual Display Driver presets covering iPad Air/Mini/Pro,
/// modern Android 16:10 tablets, 20:9 phones, and 16:9 / 4:3 displays.
pub const MULTI_DEVICE_VDD_RES: &[(u32, u32, &str)] = &[
    (2048, 1536, "iPad Air / Mini (4:3)"),
    (2388, 1668, "iPad Pro 11\" / Air 11\""),
    (2732, 2048, "iPad Pro 12.9\" / 13\""),
    (2560, 1600, "Android Tablet 16:10 (2.5K)"),
    (1920, 1200, "Android Tablet 16:10 (FHD+)"),
    (2400, 1080, "Phone 20:9 (FHD+)"),
    (1920, 1080, "Standard 16:9 (1080p)"),
    (1280, 960, "Compact 4:3 (960p)"),
];

/// Ensure `vdd_settings.xml` includes all multi-device resolutions (idempotent, preserves existing GPU & Hz).
pub fn ensure_vdd_multi_device_resolutions(root_dir: &std::path::Path) -> bool {
    let paths = [
        std::path::PathBuf::from(r"C:\VirtualDisplayDriver\vdd_settings.xml"),
        root_dir
            .join("bin")
            .join("VDD-Control")
            .join("Dependencies")
            .join("vdd_settings.xml"),
    ];
    let mut updated = false;
    for p in paths {
        let Ok(txt) = std::fs::read_to_string(&p) else {
            continue;
        };
        let Some(end_idx) = txt.find("</resolutions>") else {
            continue;
        };
        let mut additions = String::new();
        for &(w, h, _) in MULTI_DEVICE_VDD_RES {
            let needle_w = format!("<width>{}</width>", w);
            let needle_h = format!("<height>{}</height>", h);
            // Check whether this exact (w, h) pair already exists inside a <resolution> block
            let mut exists = false;
            for block in txt.split("<resolution>").skip(1) {
                let seg = block.split("</resolution>").next().unwrap_or("");
                if seg.contains(&needle_w) && seg.contains(&needle_h) {
                    exists = true;
                    break;
                }
            }
            if !exists {
                additions.push_str(&format!(
                    "        <resolution>\r\n            <width>{}</width>\r\n            <height>{}</height>\r\n            <refresh_rate>60</refresh_rate>\r\n        </resolution>\r\n",
                    w, h
                ));
            }
        }
        if !additions.is_empty() {
            let mut new_txt = String::with_capacity(txt.len() + additions.len());
            new_txt.push_str(&txt[..end_idx]);
            new_txt.push_str(&additions);
            new_txt.push_str(&txt[end_idx..]);
            if std::fs::write(&p, new_txt).is_ok() {
                updated = true;
            }
        }
    }
    updated
}

/// Pin `vdd_settings.xml` from `default` to the always-on integrated GPU to stop dual-GPU Sleep Code 43 crashes.
pub fn pin_vdd_xml_to_igpu(root_dir: &std::path::Path, igpu: &str) -> bool {
    if igpu.trim().is_empty() {
        return false;
    }
    let paths = [
        std::path::PathBuf::from(r"C:\VirtualDisplayDriver\vdd_settings.xml"),
        root_dir
            .join("bin")
            .join("VDD-Control")
            .join("Dependencies")
            .join("vdd_settings.xml"),
    ];
    let mut updated = false;
    let replacement = format!("<friendlyname>{}</friendlyname>", igpu.trim());
    for p in paths {
        if let Ok(txt) = std::fs::read_to_string(&p) {
            if txt.contains("<friendlyname>default</friendlyname>") {
                let new_txt = txt.replace("<friendlyname>default</friendlyname>", &replacement);
                if std::fs::write(&p, new_txt).is_ok() {
                    updated = true;
                }
            }
        }
    }
    updated
}

/// 1-click self-healing for Virtual Display Driver Code 43 / Disabled:
/// Pins to iGPU, disables + re-enables the PnP display adapter via `pnputil`, then ensures Windows Extend mode.
pub fn repair_vdd_driver(root_dir: &std::path::Path, instance_id: &str, igpu: Option<&str>) {
    if let Some(gpu) = igpu {
        let _ = pin_vdd_xml_to_igpu(root_dir, gpu);
    }

    let safe_id: String = instance_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '\\' | '_' | '-' | '&'))
        .collect();

    let params = if !safe_id.is_empty() {
        format!(
            "/c pnputil /disable-device \"{0}\" >nul 2>&1 & timeout /t 2 /nobreak >nul & pnputil /enable-device \"{0}\" >nul 2>&1 & timeout /t 2 /nobreak >nul & DisplaySwitch.exe /extend",
            safe_id
        )
    } else {
        "/c powershell -NoProfile -WindowStyle Hidden -Command \"Get-PnpDevice -FriendlyName 'Virtual Display Driver' -ErrorAction SilentlyContinue | ForEach-Object { Disable-PnpDevice -InstanceId $_.InstanceId -Confirm:$false; Start-Sleep 2; Enable-PnpDevice -InstanceId $_.InstanceId -Confirm:$false }\" & timeout /t 2 /nobreak >nul & DisplaySwitch.exe /extend".to_string()
    };

    shell_execute_hidden("runas", "cmd.exe", &params, "");
}

// --- Native DXGI Adapter/Output Enumeration (Exact mapping for FFmpeg `ddagrab` 60 FPS capture) ---

#[derive(Debug, Clone)]
pub struct DxgiOutputMatch {
    pub adapter_idx: u32,
    pub output_idx: u32,
    pub rect: (i32, i32, i32, i32), // (x, y, width, height)
}

/// Enumerate all active Windows DXGI outputs via `CreateDXGIFactory1` COM ABI (zero extra crates).
pub fn list_dxgi_outputs() -> Vec<DxgiOutputMatch> {
    use core::ffi::c_void;

    #[repr(C)]
    struct RawGuid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct RawDxgiOutputDesc {
        device_name: [u16; 32],
        desktop_coordinates: RECT,
        attached_to_desktop: i32,
        rotation: i32,
        monitor: *mut c_void,
    }

    #[link(name = "dxgi")]
    extern "system" {
        fn CreateDXGIFactory1(riid: *const RawGuid, pp_factory: *mut *mut c_void) -> i32;
    }

    const IID_IDXGIFACTORY1: RawGuid = RawGuid {
        data1: 0x770aae78,
        data2: 0xf26f,
        data3: 0x4dba,
        data4: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87],
    };

    let mut results = Vec::new();
    unsafe {
        let mut factory: *mut c_void = ptr::null_mut();
        if CreateDXGIFactory1(&IID_IDXGIFACTORY1, &mut factory) < 0 || factory.is_null() {
            return results;
        }

        let factory_vtbl = *(factory as *const *const *const c_void);
        let enum_adapters1: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
            std::mem::transmute(*factory_vtbl.add(12));
        let release_fn = |obj: *mut c_void| {
            let vt = *(obj as *const *const *const c_void);
            let rel: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*vt.add(2));
            rel(obj);
        };

        for a_idx in 0..8u32 {
            let mut adapter: *mut c_void = ptr::null_mut();
            if enum_adapters1(factory, a_idx, &mut adapter) < 0 || adapter.is_null() {
                break;
            }
            let adapter_vtbl = *(adapter as *const *const *const c_void);
            let enum_outputs: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
                std::mem::transmute(*adapter_vtbl.add(7));

            for o_idx in 0..16u32 {
                let mut output: *mut c_void = ptr::null_mut();
                if enum_outputs(adapter, o_idx, &mut output) < 0 || output.is_null() {
                    break;
                }
                let output_vtbl = *(output as *const *const *const c_void);
                let get_desc: unsafe extern "system" fn(*mut c_void, *mut RawDxgiOutputDesc) -> i32 =
                    std::mem::transmute(*output_vtbl.add(7));

                let mut desc: RawDxgiOutputDesc = std::mem::zeroed();
                if get_desc(output, &mut desc) >= 0 && desc.attached_to_desktop != 0 {
                    let r = desc.desktop_coordinates;
                    results.push(DxgiOutputMatch {
                        adapter_idx: a_idx,
                        output_idx: o_idx,
                        rect: (r.left, r.top, r.right - r.left, r.bottom - r.top),
                    });
                }
                release_fn(output);
            }
            release_fn(adapter);
        }
        release_fn(factory);
    }
    results
}

pub fn find_dxgi_for_monitor(mon: &MonitorDesc) -> Option<(u32, u32)> {
    let outputs = list_dxgi_outputs();
    for o in &outputs {
        if o.rect == (mon.x, mon.y, mon.width, mon.height) {
            return Some((o.adapter_idx, o.output_idx));
        }
    }
    // Fallback by origin match (in case DPI scaling slightly differs)
    for o in &outputs {
        if o.rect.0 == mon.x && o.rect.1 == mon.y {
            return Some((o.adapter_idx, o.output_idx));
        }
    }
    None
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

/// Strictly match ONLY MikeTheTech's Virtual Display Driver (`Root\MttVDD` / `"Virtual Display Driver"`),
/// ignoring physical GPUs and third-party adapters (MuMuPlayer, SudoMaker, etc.).
fn is_mtt_vdd_device(dd: &DISPLAY_DEVICEW) -> bool {
    let id_end = dd
        .DeviceID
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(dd.DeviceID.len());
    let id = String::from_utf16_lossy(&dd.DeviceID[..id_end]).to_lowercase();
    if id.contains("mttvdd") {
        return true;
    }
    let desc_end = dd
        .DeviceString
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(dd.DeviceString.len());
    let desc = String::from_utf16_lossy(&dd.DeviceString[..desc_end])
        .trim()
        .to_lowercase();
    desc == "virtual display driver"
}

fn find_mtt_vdd_device() -> Option<DISPLAY_DEVICEW> {
    let mut dev_idx = 0u32;
    loop {
        let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
        if unsafe { EnumDisplayDevicesW(ptr::null(), dev_idx, &mut dd, 0) } == 0 {
            break;
        }
        dev_idx += 1;
        if is_mtt_vdd_device(&dd) {
            return Some(dd);
        }
    }
    None
}

/// Inspect current Windows desktop attachment status, resolution, Hz and position of Virtual Display Driver (Màn 3).
pub fn get_vdd_display_state() -> Option<VddDisplayState> {
    let dd = find_mtt_vdd_device()?;
    let attached = (dd.StateFlags & 1) != 0;
    if !attached {
        return Some(VddDisplayState {
            attached: false,
            width: 0,
            height: 0,
            hz: 0,
            pos_x: 0,
            pos_y: 0,
        });
    }
    let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
    dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    if unsafe { EnumDisplaySettingsW(dd.DeviceName.as_ptr(), ENUM_CURRENT_SETTINGS, &mut dm) } != 0
    {
        let pos = unsafe { dm.Anonymous1.Anonymous2.dmPosition };
        Some(VddDisplayState {
            attached: true,
            width: dm.dmPelsWidth,
            height: dm.dmPelsHeight,
            hz: dm.dmDisplayFrequency,
            pos_x: pos.x,
            pos_y: pos.y,
        })
    } else {
        Some(VddDisplayState {
            attached: true,
            width: 2048,
            height: 1536,
            hz: 60,
            pos_x: 0,
            pos_y: 1080,
        })
    }
}

/// Disconnect ONLY the Virtual Display Driver (Màn 3) from Windows desktop without UAC/Admin prompt!
/// Returns its previous `(pos, res, hz)` so it can be restored at the exact same spot later.
pub fn detach_vdd_display() -> Result<VddDisplayState, String> {
    if list_monitors().len() < 2 {
        return Err("Chỉ còn 1 màn hình đang hoạt động — không thể tắt thêm.".to_string());
    }
    let Some(dd) = find_mtt_vdd_device() else {
        return Err("Không tìm thấy Virtual Display Driver trên Windows.".to_string());
    };
    let prev = get_vdd_display_state().unwrap_or(VddDisplayState {
        attached: false,
        width: 2048,
        height: 1536,
        hz: 60,
        pos_x: 0,
        pos_y: 1080,
    });
    if !prev.attached {
        return Ok(prev);
    }

    let mut dm_off: DEVMODEW = unsafe { std::mem::zeroed() };
    dm_off.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    dm_off.dmFields = DM_POSITION | DM_PELSWIDTH | DM_PELSHEIGHT;
    dm_off.dmPelsWidth = 0;
    dm_off.dmPelsHeight = 0;
    dm_off.Anonymous1.Anonymous2.dmPosition = POINTL { x: 0, y: 0 };

    let rc1 = unsafe {
        ChangeDisplaySettingsExW(
            dd.DeviceName.as_ptr(),
            &dm_off,
            ptr::null_mut(),
            CDS_UPDATEREGISTRY | CDS_NORESET,
            ptr::null(),
        )
    };
    let rc2 = unsafe {
        ChangeDisplaySettingsExW(ptr::null(), ptr::null(), ptr::null_mut(), 0, ptr::null())
    };
    if rc1 == DISP_CHANGE_SUCCESSFUL && rc2 == DISP_CHANGE_SUCCESSFUL {
        Ok(prev)
    } else {
        Err(format!("Windows từ chối ngắt Màn 3 (mã {}, {}).", rc1, rc2))
    }
}

/// Re-attach Virtual Display Driver (Màn 3) to Windows desktop without UAC/Admin prompt,
/// restoring its saved `(x, y)` position and `2048×1536 @ 60Hz` resolution!
pub fn attach_vdd_display(saved_x: i32, saved_y: i32, saved_w: u32, saved_h: u32) -> Result<String, String> {
    let Some(dd) = find_mtt_vdd_device() else {
        return Err("Chưa cài hoặc driver Virtual Display Driver đang tắt.".to_string());
    };
    if (dd.StateFlags & 1) != 0 {
        let msg = ensure_vdd_display_60hz();
        return Ok(msg.unwrap_or_else(|| "Màn 3 ảo đang bật sẵn.".to_string()));
    }

    // Never re-attach at Windows's tiny 800x600 fallback — default to Retina 2048x1536!
    let target_w = if saved_w >= 1280 && saved_h >= 900 { saved_w } else { 2048 };
    let target_h = if saved_w >= 1280 && saved_h >= 900 { saved_h } else { 1536 };

    // Prefer exact target resolution @ 60Hz (32bpp), then any Hz at target res
    let mut chosen: Option<DEVMODEW> = None;
    let mut fallback_res: Option<DEVMODEW> = None;
    let mut mode_idx = 0u32;
    loop {
        let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
        dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if unsafe { EnumDisplaySettingsW(dd.DeviceName.as_ptr(), mode_idx, &mut dm) } == 0 {
            break;
        }
        mode_idx += 1;
        if dm.dmPelsWidth == target_w && dm.dmPelsHeight == target_h && dm.dmBitsPerPel == 32 {
            if dm.dmDisplayFrequency == 60 {
                chosen = Some(dm);
                break;
            }
            if fallback_res.is_none() {
                fallback_res = Some(dm);
            }
        }
    }

    let mut dm = if let Some(m) = chosen.or(fallback_res) {
        m
    } else {
        let mut reg_dm: DEVMODEW = unsafe { std::mem::zeroed() };
        reg_dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if unsafe { EnumDisplaySettingsW(dd.DeviceName.as_ptr(), ENUM_REGISTRY_SETTINGS, &mut reg_dm) }
            != 0
            && reg_dm.dmPelsWidth >= 1280
            && reg_dm.dmPelsHeight >= 900
        {
            reg_dm
        } else {
            let mut d: DEVMODEW = unsafe { std::mem::zeroed() };
            d.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
            d.dmPelsWidth = target_w;
            d.dmPelsHeight = target_h;
            d.dmBitsPerPel = 32;
            d.dmDisplayFrequency = 60;
            d
        }
    };

    let primary_h = list_monitors()
        .into_iter()
        .find(|m| m.primary)
        .map(|m| m.height)
        .unwrap_or(1080);

    let candidates: [(i32, i32); 2] = if saved_w >= 1280 && saved_h >= 900 {
        [(saved_x, saved_y), (0, primary_h)]
    } else {
        [(0, primary_h), (0, primary_h)]
    };

    let mut last_rc1 = -1;
    let mut last_rc2 = -1;
    for (pos_x, pos_y) in candidates {
        dm.dmBitsPerPel = 32;
        dm.Anonymous1.Anonymous2.dmPosition = POINTL { x: pos_x, y: pos_y };
        dm.dmFields =
            DM_POSITION | DM_PELSWIDTH | DM_PELSHEIGHT | DM_BITSPERPEL | DM_DISPLAYFREQUENCY;

        let rc1 = unsafe {
            ChangeDisplaySettingsExW(
                dd.DeviceName.as_ptr(),
                &dm,
                ptr::null_mut(),
                CDS_UPDATEREGISTRY | CDS_NORESET,
                ptr::null(),
            )
        };
        let rc2 = unsafe {
            ChangeDisplaySettingsExW(ptr::null(), ptr::null(), ptr::null_mut(), 0, ptr::null())
        };
        last_rc1 = rc1;
        last_rc2 = rc2;
        if rc1 == DISP_CHANGE_SUCCESSFUL && rc2 == DISP_CHANGE_SUCCESSFUL {
            return Ok(format!(
                "Đã bật lại Màn 3 ảo ({}×{} @ {}Hz).",
                dm.dmPelsWidth, dm.dmPelsHeight, dm.dmDisplayFrequency
            ));
        }
    }

    // Fallback: ask Windows DisplaySwitch to extend desktop cleanly, then IMMEDIATELY upgrade off 800x600!
    let _ = std::process::Command::new("DisplaySwitch.exe")
        .arg("/extend")
        .creation_flags(0x0800_0000)
        .status();
    std::thread::sleep(std::time::Duration::from_millis(650));
    let _ = set_vdd_resolution(target_w, target_h, 60);
    if get_vdd_display_state().map(|s| s.attached).unwrap_or(false) {
        Ok(format!(
            "Đã bật lại Màn 3 ảo ({}×{} @ 60Hz).",
            target_w, target_h
        ))
    } else {
        Err(format!(
            "Không bật lại được Màn 3 ảo (mã {}, {}).",
            last_rc1, last_rc2
        ))
    }
}

/// Switch Virtual Display Driver (Root\MttVDD) to an exact Retina resolution & refresh rate (zero UAC!),
/// automatically adjusting `dmPosition` so growing from 800×600 -> 2048×1536 NEVER overlaps Primary!
pub fn set_vdd_resolution(target_w: u32, target_h: u32, target_hz: u32) -> Result<String, String> {
    let Some(dd) = find_mtt_vdd_device() else {
        return Err("Không tìm thấy Virtual Display Driver.".to_string());
    };
    if (dd.StateFlags & 1) == 0 {
        return Err("Màn 3 ảo đang tắt — hãy bật lại trước.".to_string());
    }

    let mut cur_dm: DEVMODEW = unsafe { std::mem::zeroed() };
    cur_dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    let has_cur =
        unsafe { EnumDisplaySettingsW(dd.DeviceName.as_ptr(), ENUM_CURRENT_SETTINGS, &mut cur_dm) }
            != 0;

    let mut chosen: Option<DEVMODEW> = None;
    let mut fallback: Option<DEVMODEW> = None;
    let mut mode_idx = 0u32;
    loop {
        let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
        dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if unsafe { EnumDisplaySettingsW(dd.DeviceName.as_ptr(), mode_idx, &mut dm) } == 0 {
            break;
        }
        mode_idx += 1;
        if dm.dmPelsWidth == target_w && dm.dmPelsHeight == target_h && dm.dmBitsPerPel == 32 {
            if dm.dmDisplayFrequency == target_hz {
                chosen = Some(dm);
                break;
            }
            if fallback.is_none() {
                fallback = Some(dm);
            }
        }
    }

    let Some(mut dm_new) = chosen.or(fallback) else {
        return Err(format!(
            "Màn 3 ảo không có chế độ {}×{} trong vdd_settings.xml.",
            target_w, target_h
        ));
    };

    // Compute non-overlapping position candidates (e.g. if currently on LEFT at x=-800 with w=800,
    // growing to w=2048 MUST shift x to -2048 so right edge stays flush at x=0 instead of overlapping Primary!).
    let mons = list_monitors();
    let (prim_w, prim_h) = mons
        .iter()
        .find(|m| m.primary)
        .map(|m| (m.width, m.height))
        .unwrap_or((1920, 1080));

    let mut pos_candidates: Vec<(i32, i32)> = Vec::new();
    if has_cur {
        let cur_pos = unsafe { cur_dm.Anonymous1.Anonymous2.dmPosition };
        let cw = cur_dm.dmPelsWidth as i32;
        let ch = cur_dm.dmPelsHeight as i32;
        if cur_pos.x < 0 {
            // Keep right edge flush (e.g. -800 + 800 - 2048 = -2048)
            pos_candidates.push((cur_pos.x + cw - target_w as i32, 0));
        } else if cur_pos.y < 0 {
            // Keep bottom edge flush
            pos_candidates.push((cur_pos.x, cur_pos.y + ch - target_h as i32));
        } else {
            pos_candidates.push((cur_pos.x, cur_pos.y));
        }
    }
    pos_candidates.push((0, prim_h));
    pos_candidates.push((prim_w, 0));
    pos_candidates.push((-(target_w as i32), 0));

    let mut last_rc = -1;
    for (px, py) in pos_candidates {
        dm_new.Anonymous1.Anonymous2.dmPosition = POINTL { x: px, y: py };
        dm_new.dmFields =
            DM_POSITION | DM_PELSWIDTH | DM_PELSHEIGHT | DM_BITSPERPEL | DM_DISPLAYFREQUENCY;
        let rc1 = unsafe {
            ChangeDisplaySettingsExW(
                dd.DeviceName.as_ptr(),
                &dm_new,
                ptr::null_mut(),
                CDS_UPDATEREGISTRY | CDS_NORESET,
                ptr::null(),
            )
        };
        let rc2 = unsafe {
            ChangeDisplaySettingsExW(ptr::null(), ptr::null(), ptr::null_mut(), 0, ptr::null())
        };
        if rc1 == DISP_CHANGE_SUCCESSFUL && rc2 == DISP_CHANGE_SUCCESSFUL {
            return Ok(format!(
                "Đã đặt Màn 3 ảo về chuẩn Retina {}×{} @ {}Hz!",
                dm_new.dmPelsWidth, dm_new.dmPelsHeight, dm_new.dmDisplayFrequency
            ));
        }
        last_rc = if rc1 != DISP_CHANGE_SUCCESSFUL { rc1 } else { rc2 };
    }

    Err(format!(
        "Windows từ chối đặt Màn 3 về {}×{} (mã {}).",
        target_w, target_h, last_rc
    ))
}

/// Set Virtual Display Driver (Root\MttVDD) refresh rate cleanly (e.g. 60 Hz or 120 Hz) without UAC!
pub fn set_vdd_refresh_rate(target_hz: u32) -> Result<String, String> {
    let Some(dd) = find_mtt_vdd_device() else {
        return Err("Không tìm thấy Virtual Display Driver.".to_string());
    };
    if (dd.StateFlags & 1) == 0 {
        return Err("Màn 3 ảo đang tắt — hãy bật lại trước khi đổi tần số quét.".to_string());
    }
    let mut cur_dm: DEVMODEW = unsafe { std::mem::zeroed() };
    cur_dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    if unsafe { EnumDisplaySettingsW(dd.DeviceName.as_ptr(), ENUM_CURRENT_SETTINGS, &mut cur_dm) }
        == 0
    {
        return Err("Không đọc được chế độ hiển thị hiện tại của Màn 3.".to_string());
    }
    if cur_dm.dmDisplayFrequency == target_hz {
        return Ok(format!("Màn 3 ảo đang chạy sẵn ở {} Hz.", target_hz));
    }

    let mut mode_idx = 0u32;
    let mut found: Option<DEVMODEW> = None;
    loop {
        let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
        dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if unsafe { EnumDisplaySettingsW(dd.DeviceName.as_ptr(), mode_idx, &mut dm) } == 0 {
            break;
        }
        mode_idx += 1;
        if dm.dmPelsWidth == cur_dm.dmPelsWidth
            && dm.dmPelsHeight == cur_dm.dmPelsHeight
            && dm.dmDisplayFrequency == target_hz
            && dm.dmBitsPerPel == cur_dm.dmBitsPerPel
        {
            found = Some(dm);
            break;
        }
    }

    let Some(mut dm_new) = found else {
        return Err(format!(
            "Màn 3 ({}×{}) không có sẵn chế độ {} Hz.",
            cur_dm.dmPelsWidth, cur_dm.dmPelsHeight, target_hz
        ));
    };
    dm_new.dmFields = DM_DISPLAYFREQUENCY;
    let rc = unsafe {
        ChangeDisplaySettingsExW(
            dd.DeviceName.as_ptr(),
            &dm_new,
            ptr::null_mut(),
            CDS_UPDATEREGISTRY,
            ptr::null(),
        )
    };
    if rc == DISP_CHANGE_SUCCESSFUL {
        Ok(format!(
            "Đã chuyển Màn 3 ảo ({}×{}) sang {} Hz!",
            dm_new.dmPelsWidth, dm_new.dmPelsHeight, target_hz
        ))
    } else {
        Err(format!("Windows từ chối đổi Màn 3 sang {} Hz (mã {}).", target_hz, rc))
    }
}

/// Check whether Windows Multi-Plane Overlay (MPO) is disabled (`OverlayTestMode == 5`).
pub fn is_mpo_disabled() -> bool {
    let out = std::process::Command::new("reg.exe")
        .args([
            "query",
            r"HKLM\SOFTWARE\Microsoft\Windows\Dwm",
            "/v",
            "OverlayTestMode",
        ])
        .creation_flags(0x0800_0000)
        .output();
    if let Ok(o) = out {
        let s = String::from_utf8_lossy(&o.stdout).to_lowercase();
        return s.contains("0x5") || s.contains(" 5");
    }
    false
}

/// Explicitly toggle Windows MPO (prompts UAC only when user clicks the button in System tab).
pub fn set_mpo_enabled(enable: bool) {
    let params = if enable {
        r#"/c reg delete "HKLM\SOFTWARE\Microsoft\Windows\Dwm" /v OverlayTestMode /f"#
    } else {
        r#"/c reg add "HKLM\SOFTWARE\Microsoft\Windows\Dwm" /v OverlayTestMode /t REG_DWORD /d 5 /f"#
    };
    shell_execute_hidden("runas", "cmd.exe", params, "");
}

/// Automatically rescue Virtual Display Driver from Windows's tiny 800×600 fallback -> 2048×1536 @ 60Hz,
/// and lock high refresh rates (90–244 Hz) to 60 Hz to match iPad's native 60 Hz panel 1:1.
/// Strictly ignores all physical monitors (NVIDIA 240Hz, laptop 144Hz, etc.).
pub fn ensure_vdd_display_60hz() -> Option<String> {
    let dd = find_mtt_vdd_device()?;
    if (dd.StateFlags & 1) == 0 {
        return None;
    }

    let mut cur_dm: DEVMODEW = unsafe { std::mem::zeroed() };
    cur_dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    if unsafe { EnumDisplaySettingsW(dd.DeviceName.as_ptr(), ENUM_CURRENT_SETTINGS, &mut cur_dm) }
        == 0
    {
        return None;
    }

    // Rescue tiny fallback resolution (e.g. 800x600) straight back to crisp Retina 2048x1536 @ 60Hz!
    if cur_dm.dmPelsWidth < 1280 || cur_dm.dmPelsHeight < 900 {
        let old_w = cur_dm.dmPelsWidth;
        let old_h = cur_dm.dmPelsHeight;
        if set_vdd_resolution(2048, 1536, 60).is_ok() {
            return Some(format!(
                "Đã tự khôi phục Màn ảo từ {}×{} lên chuẩn Retina 2048×1536 @ 60Hz!",
                old_w, old_h
            ));
        }
    }

    if cur_dm.dmDisplayFrequency <= 60 {
        return None;
    }
    let orig_hz = cur_dm.dmDisplayFrequency;
    let target_w = cur_dm.dmPelsWidth;
    let target_h = cur_dm.dmPelsHeight;

    // Verify a 60 Hz mode exists at the exact same resolution before switching
    let mut mode_idx = 0u32;
    let mut found_60: Option<DEVMODEW> = None;
    loop {
        let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
        dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if unsafe { EnumDisplaySettingsW(dd.DeviceName.as_ptr(), mode_idx, &mut dm) } == 0 {
            break;
        }
        mode_idx += 1;
        if dm.dmPelsWidth == target_w
            && dm.dmPelsHeight == target_h
            && dm.dmDisplayFrequency == 60
            && dm.dmBitsPerPel == cur_dm.dmBitsPerPel
        {
            found_60 = Some(dm);
            break;
        }
    }

    if let Some(mut dm60) = found_60 {
        dm60.dmFields = DM_DISPLAYFREQUENCY;
        let rc = unsafe {
            ChangeDisplaySettingsExW(
                dd.DeviceName.as_ptr(),
                &dm60,
                ptr::null_mut(),
                CDS_UPDATEREGISTRY,
                ptr::null(),
            )
        };
        if rc == DISP_CHANGE_SUCCESSFUL {
            return Some(format!(
                "Đã tối ưu Màn ảo ({}×{}): {}Hz → 60Hz (khớp 1:1 iPad, giảm tải GPU)",
                target_w, target_h, orig_hz
            ));
        }
    }
    None
}

// ================= Windows Quick Controls & Live Window Switcher =================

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
            let proc = GetProcAddress(hmod, b"SetSuspendState\0".as_ptr());
            if let Some(f) = proc {
                let func: SetSuspendStateFn = std::mem::transmute(f);
                return func(0, 0, 0) != 0;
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

#[derive(Debug, Clone, Serialize)]
pub struct WindowInfo {
    pub hwnd: isize,
    pub title: String,
    pub exe: String,
    pub minimized: bool,
    pub maximized: bool,
    pub monitor_idx: usize,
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
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) != 0;
        CloseHandle(h);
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
        EnumWindows(Some(enum_windows_cb), &mut ctx as *mut EnumWindowsCtx<'_> as LPARAM);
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
                    (cur_rect.right - cur_rect.left, cur_rect.bottom - cur_rect.top)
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
