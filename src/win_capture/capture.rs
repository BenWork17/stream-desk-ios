use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use std::ptr;
use std::time::Instant;
use windows_sys::Win32::Foundation::{BOOL, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, EnumDisplayMonitors, GetMonitorInfoW, SelectObject, HDC, HMONITOR, MONITORINFO, SRCCOPY,
};
use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwareness, PROCESS_PER_MONITOR_DPI_AWARE};
use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

use super::{MonitorDesc, ScopedBitmap, ScopedDc, ScopedScreenDc};

// Finer 8x6 grid with automatic horizontal strip merging: smaller dirty patches + fewer Safari Image decodes!
pub const GRID_COLS: usize = 8;
pub const GRID_ROWS: usize = 6;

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
    // Field drop order matters in Win32 GDI: drop `mem_dc` (DeleteDC) BEFORE `bitmap` (DeleteObject)
    // so the bitmap is never still selected in a DC when deleted.
    mem_dc: Option<ScopedDc>,
    bitmap: Option<ScopedBitmap>,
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
            mem_dc: None,
            bitmap: None,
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
        if self.cap_w == w && self.cap_h == h && self.mem_dc.is_some() && self.bitmap.is_some() {
            return true;
        }
        self.release_gdi();
        let Some(screen_dc) = ScopedScreenDc::acquire() else {
            return false;
        };
        let Some(mem_dc) = ScopedDc::create_compatible(screen_dc.raw()) else {
            return false;
        };
        let Some((bitmap, bits)) = ScopedBitmap::create_dib_32(mem_dc.raw(), w, h) else {
            return false;
        };
        unsafe {
            SelectObject(mem_dc.raw(), bitmap.raw() as _);
        }
        self.mem_dc = Some(mem_dc);
        self.bitmap = Some(bitmap);
        self.bits_ptr = bits;
        self.cap_w = w;
        self.cap_h = h;
        true
    }

    fn release_gdi(&mut self) {
        self.mem_dc = None;
        self.bitmap = None;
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
        let mem_dc_raw = self.mem_dc.as_ref()?.raw();
        {
            let screen_dc = ScopedScreenDc::acquire()?;
            let ok = unsafe {
                BitBlt(
                    mem_dc_raw,
                    0,
                    0,
                    mon.width,
                    mon.height,
                    screen_dc.raw(),
                    mon.x,
                    mon.y,
                    SRCCOPY,
                )
            };
            if ok == 0 {
                return None;
            }
        }

        let src_w = mon.width as usize;
        let src_h = mon.height as usize;
        let bgra = unsafe { std::slice::from_raw_parts(self.bits_ptr, src_w * src_h * 4) };

        let (px, py) = get_cursor_pos();
        let cursor_in =
            px >= mon.x && px < mon.x + mon.width && py >= mon.y && py < mon.y + mon.height;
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
                let cur_u32 = unsafe {
                    std::slice::from_raw_parts(bgra.as_ptr() as *const u32, src_w * src_h)
                };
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
    pub fn encode_smart_bgra(
        &mut self,
        out_w: u32,
        out_h: u32,
        preset: QualityPreset,
    ) -> Option<(Vec<u8>, bool)> {
        let ow = out_w as usize;
        let oh = out_h as usize;

        // 1. Keyframe on startup / monitor change / resolution change (True 4:4:4 in HD!)
        if self.force_keyframe
            || self.prev_w != out_w
            || self.prev_h != out_h
            || self.prev_bgra.len() != self.work_bgra.len()
        {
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
            let pkt = pack_tiles(
                out_w as u16,
                out_h as u16,
                &[(0, 0, out_w as u16, out_h as u16, self.jpg_scratch.as_slice())],
            );
            return Some((pkt, true));
        }

        // 2. Ultra-fast u32 stride scan across 8x6 = 48 tiles + horizontal strip merging!
        let cur_u32 =
            unsafe { std::slice::from_raw_parts(self.work_bgra.as_ptr() as *const u32, ow * oh) };
        let prev_u32 =
            unsafe { std::slice::from_raw_parts(self.prev_bgra.as_ptr() as *const u32, ow * oh) };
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
        let encode_tiny_sharp =
            preset.chroma_444 && dirty_tile_count <= 2 && !self.needs_sharp_refresh;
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
                if encode_tiny_sharp {
                    preset.sharp_q
                } else {
                    preset.tile_q
                },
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_for_returns_expected_quality_profiles() {
        let fast = preset_for("fast");
        assert_eq!(fast.max_width, 1024);
        assert!(!fast.chroma_444);

        let hd = preset_for("hd");
        assert_eq!(hd.max_width, 2048);
        assert!(hd.chroma_444);

        let native = preset_for("native");
        assert_eq!(native.max_width, 2560);
        assert!(native.chroma_444);

        let balanced = preset_for("unknown");
        assert_eq!(balanced.max_width, 1440);
    }

    #[test]
    fn pack_tiles_encodes_expected_little_endian_frame_header() {
        let pkt = pack_tiles(2048, 1536, &[(16, 32, 256, 128, &[0xFF, 0xD8, 0xFF])]);
        assert_eq!(pkt.len(), 6 + 12 + 3);
        assert_eq!(u16::from_le_bytes([pkt[0], pkt[1]]), 2048);
        assert_eq!(u16::from_le_bytes([pkt[2], pkt[3]]), 1536);
        assert_eq!(u16::from_le_bytes([pkt[4], pkt[5]]), 1);
        assert_eq!(u16::from_le_bytes([pkt[6], pkt[7]]), 16);
        assert_eq!(u16::from_le_bytes([pkt[8], pkt[9]]), 32);
        assert_eq!(u16::from_le_bytes([pkt[10], pkt[11]]), 256);
        assert_eq!(u16::from_le_bytes([pkt[12], pkt[13]]), 128);
        assert_eq!(u32::from_le_bytes([pkt[14], pkt[15], pkt[16], pkt[17]]), 3);
        assert_eq!(&pkt[18..], &[0xFF, 0xD8, 0xFF]);
    }
}
