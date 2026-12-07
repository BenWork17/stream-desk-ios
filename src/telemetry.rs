use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::{w, PCWSTR};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionMediaProperties,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::SystemInformation::{
    GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows_sys::Win32::System::Threading::GetSystemTimes;

const TICKS_PER_SEC: i64 = 10_000_000;
const WINDOWS_TO_UNIX_EPOCH_100NS: i64 = 116_444_736_000_000_000;
const PDH_MORE_DATA_CODE: u32 = 0x8000_07D2;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MediaInfo {
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub album: String,
    pub app: String,
    pub status: String, // "playing" | "paused" | "stopped" | "none"
    #[serde(default)]
    pub has_thumb: bool,
    #[serde(default)]
    pub thumb_rev: u64,
    #[serde(default)]
    pub pos_secs: u64,
    #[serde(default)]
    pub dur_secs: u64,
    #[serde(default)]
    pub can_seek: bool,
    #[serde(default)]
    pub accent_hex: String,
}

impl Default for MediaInfo {
    fn default() -> Self {
        Self {
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            app: String::new(),
            status: "none".to_string(),
            has_thumb: false,
            thumb_rev: 0,
            pos_secs: 0,
            dur_secs: 0,
            can_seek: false,
            accent_hex: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct MediaThumbnail {
    pub rev: u64,
    pub content_type: String,
    pub bytes: Vec<u8>,
    pub bg_bytes: Vec<u8>,
}

pub struct MediaCmd {
    pub action: String,
    pub reply: std::sync::mpsc::SyncSender<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SystemTelemetry {
    pub hostname: String,
    pub cpu_percent: u8,
    pub ram_percent: u8,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    #[serde(default)]
    pub gpu_percent: u8,
    pub battery_percent: Option<u8>,
    pub battery_charging: bool,
    pub ac_plugged: bool,
    pub uptime_mins: u64,
    #[serde(default)]
    pub vol: u8,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub mic_muted: bool,
    #[serde(default)]
    pub mic_available: bool,
    #[serde(default)]
    pub caffeine: bool,
    #[serde(default)]
    pub vdd_enabled: bool,
    #[serde(default)]
    pub cpu_hist: Vec<u8>,
    #[serde(default)]
    pub ram_hist: Vec<u8>,
    #[serde(default)]
    pub gpu_hist: Vec<u8>,
    pub media: MediaInfo,
}

impl Default for SystemTelemetry {
    fn default() -> Self {
        Self {
            hostname: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".to_string()),
            cpu_percent: 0,
            ram_percent: 0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            gpu_percent: 0,
            battery_percent: None,
            battery_charging: false,
            ac_plugged: true,
            uptime_mins: 0,
            vol: 0,
            muted: false,
            mic_muted: false,
            mic_available: false,
            caffeine: false,
            vdd_enabled: false,
            cpu_hist: Vec::new(),
            ram_hist: Vec::new(),
            gpu_hist: Vec::new(),
            media: MediaInfo::default(),
        }
    }
}

pub struct TelemetryHistory {
    cpu: VecDeque<u8>,
    ram: VecDeque<u8>,
    gpu: VecDeque<u8>,
}

impl TelemetryHistory {
    pub fn new() -> Self {
        Self {
            cpu: VecDeque::with_capacity(32),
            ram: VecDeque::with_capacity(32),
            gpu: VecDeque::with_capacity(32),
        }
    }

    pub fn push_and_fill(&mut self, snap: &mut SystemTelemetry) {
        const CAP: usize = 30;
        if self.cpu.len() >= CAP {
            self.cpu.pop_front();
        }
        self.cpu.push_back(snap.cpu_percent);
        if self.ram.len() >= CAP {
            self.ram.pop_front();
        }
        self.ram.push_back(snap.ram_percent);
        if self.gpu.len() >= CAP {
            self.gpu.pop_front();
        }
        self.gpu.push_back(snap.gpu_percent);

        snap.cpu_hist = self.cpu.iter().copied().collect();
        snap.ram_hist = self.ram.iter().copied().collect();
        snap.gpu_hist = self.gpu.iter().copied().collect();
    }
}

fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

fn now_win_universal_100ns() -> i64 {
    let unix_100ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.as_secs() as i64) * TICKS_PER_SEC + (d.subsec_nanos() as i64) / 100)
        .unwrap_or(0);
    unix_100ns.saturating_add(WINDOWS_TO_UNIX_EPOCH_100NS)
}

fn fnv1a_64(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

pub struct CpuSampler {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    initialized: bool,
}

impl CpuSampler {
    pub fn new() -> Self {
        let mut s = Self {
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            initialized: false,
        };
        let _ = s.sample();
        s
    }

    pub fn sample(&mut self) -> u8 {
        unsafe {
            let mut idle: FILETIME = std::mem::zeroed();
            let mut kernel: FILETIME = std::mem::zeroed();
            let mut user: FILETIME = std::mem::zeroed();
            if GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0 {
                return 0;
            }
            let i = filetime_to_u64(idle);
            let k = filetime_to_u64(kernel);
            let u = filetime_to_u64(user);

            if !self.initialized {
                self.prev_idle = i;
                self.prev_kernel = k;
                self.prev_user = u;
                self.initialized = true;
                return 0;
            }

            let di = i.saturating_sub(self.prev_idle);
            let dk = k.saturating_sub(self.prev_kernel);
            let du = u.saturating_sub(self.prev_user);
            self.prev_idle = i;
            self.prev_kernel = k;
            self.prev_user = u;

            let total = dk.saturating_add(du);
            if total == 0 {
                return 0;
            }
            let busy = total.saturating_sub(di);
            ((busy as f64 / total as f64) * 100.0)
                .round()
                .clamp(0.0, 100.0) as u8
        }
    }
}

/// Lightweight in-process Windows PDH GPU Engine utilization sampler (Task Manager formula).
/// Zero subprocesses, ~0.5 ms per tick, gracefully returns 0 if PDH counters are unavailable.
pub struct GpuSampler {
    query: isize,
    counter: isize,
    ready: bool,
    buf: Vec<u8>,
}

impl GpuSampler {
    pub fn new() -> Self {
        unsafe {
            let mut query: isize = 0;
            let mut counter: isize = 0;
            let ok = PdhOpenQueryW(PCWSTR::null(), 0, &mut query) == 0
                && PdhAddEnglishCounterW(
                    query,
                    w!("\\GPU Engine(*)\\Utilization Percentage"),
                    0,
                    &mut counter,
                ) == 0;
            if ok {
                let _ = PdhCollectQueryData(query);
                Self {
                    query,
                    counter,
                    ready: true,
                    buf: Vec::new(),
                }
            } else {
                if query != 0 {
                    let _ = PdhCloseQuery(query);
                }
                Self {
                    query: 0,
                    counter: 0,
                    ready: false,
                    buf: Vec::new(),
                }
            }
        }
    }

    pub fn sample(&mut self) -> u8 {
        if !self.ready {
            return 0;
        }
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return 0;
            }
            let mut buf_size: u32 = 0;
            let mut item_count: u32 = 0;
            let st = PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut buf_size,
                &mut item_count,
                None,
            );
            if st != PDH_MORE_DATA_CODE || buf_size == 0 || item_count == 0 {
                return 0;
            }
            if self.buf.len() < buf_size as usize {
                self.buf.resize(buf_size as usize, 0);
            }
            let items_ptr = self.buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            let st2 = PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut buf_size,
                &mut item_count,
                Some(items_ptr),
            );
            if st2 != 0 {
                return 0;
            }

            let items = std::slice::from_raw_parts(items_ptr, item_count as usize);
            let mut per_engine: HashMap<String, f64> = HashMap::new();
            for item in items {
                // PDH_CSTATUS_VALID_DATA (0) or PDH_CSTATUS_NEW_DATA (1)
                if item.FmtValue.CStatus > 1 {
                    continue;
                }
                let val = item.FmtValue.Anonymous.doubleValue;
                if !val.is_finite() || val <= 0.0 {
                    continue;
                }
                let raw_name = item.szName.to_string().unwrap_or_default();
                // Group by GPU LUID + engine (strip `pid_<N>_` prefix) to match Task Manager
                let key = if let Some(idx) = raw_name.find("luid_") {
                    raw_name[idx..].to_string()
                } else {
                    raw_name
                };
                *per_engine.entry(key).or_insert(0.0) += val;
            }

            let max_util = per_engine.values().copied().fold(0.0_f64, f64::max);
            max_util.round().clamp(0.0, 100.0) as u8
        }
    }
}

impl Drop for GpuSampler {
    fn drop(&mut self) {
        if self.ready && self.query != 0 {
            unsafe {
                let _ = PdhCloseQuery(self.query);
            }
        }
    }
}

pub fn read_system_snapshot(
    cpu: &mut CpuSampler,
    gpu: &mut GpuSampler,
    media: MediaInfo,
) -> SystemTelemetry {
    let cpu_percent = cpu.sample();
    let gpu_percent = gpu.sample();

    let (ram_percent, ram_used_gb, ram_total_gb) = unsafe {
        let mut mem: MEMORYSTATUSEX = std::mem::zeroed();
        mem.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut mem) != 0 && mem.ullTotalPhys > 0 {
            let total_gb = mem.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0);
            let avail_gb = mem.ullAvailPhys as f64 / (1024.0 * 1024.0 * 1024.0);
            let used_gb = (total_gb - avail_gb).max(0.0);
            (
                mem.dwMemoryLoad.min(100) as u8,
                (used_gb * 10.0).round() as f32 / 10.0,
                (total_gb * 10.0).round() as f32 / 10.0,
            )
        } else {
            (0, 0.0, 0.0)
        }
    };

    let (battery_percent, battery_charging, ac_plugged) = unsafe {
        let mut pwr: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut pwr) != 0 {
            let has_bat = pwr.BatteryLifePercent <= 100 && (pwr.BatteryFlag & 128) == 0;
            let pct = if has_bat {
                Some(pwr.BatteryLifePercent)
            } else {
                None
            };
            let charging = (pwr.BatteryFlag & 8) != 0;
            let ac = pwr.ACLineStatus == 1;
            (pct, charging, ac)
        } else {
            (None, false, true)
        }
    };

    let uptime_mins = unsafe { GetTickCount64() / 60_000 };
    let audio = crate::audio::read_quick_audio();

    SystemTelemetry {
        hostname: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".to_string()),
        cpu_percent,
        ram_percent,
        ram_used_gb,
        ram_total_gb,
        gpu_percent,
        battery_percent,
        battery_charging,
        ac_plugged,
        uptime_mins,
        vol: audio.master_vol,
        muted: audio.master_muted,
        mic_muted: audio.mic_muted,
        mic_available: audio.mic_available,
        caffeine: false,
        vdd_enabled: false,
        cpu_hist: Vec::new(),
        ram_hist: Vec::new(),
        gpu_hist: Vec::new(),
        media,
    }
}

fn friendly_app_name(raw: &str) -> String {
    let lower = raw.to_lowercase();
    if lower.contains("spotify") {
        "Spotify".to_string()
    } else if lower.contains("msedge") || lower.contains("edge") {
        "Microsoft Edge".to_string()
    } else if lower.contains("chrome") {
        "Google Chrome".to_string()
    } else if lower.contains("firefox") {
        "Firefox".to_string()
    } else if lower.contains("brave") {
        "Brave".to_string()
    } else if lower.contains("applemusic") || lower.contains("itunes") {
        "Apple Music".to_string()
    } else if lower.contains("vlc") {
        "VLC Media".to_string()
    } else if lower.contains("music.ui")
        || lower.contains("zunemusic")
        || lower.contains("zunevideo")
        || lower.contains("mediaplayer")
    {
        "Media Player".to_string()
    } else if lower.contains("photos") {
        "Photos".to_string()
    } else if lower.contains("coccoc") {
        "Cốc Cốc".to_string()
    } else if lower.contains("discord") {
        "Discord".to_string()
    } else if raw.is_empty() {
        String::new()
    } else {
        raw.split(['!', '.', '\\', '/'])
            .find(|s| !s.is_empty())
            .unwrap_or("Media")
            .to_string()
    }
}

fn detect_image_mime(bytes: &[u8], hinted: &str) -> String {
    let h = hinted.trim().to_lowercase();
    if h.starts_with("image/") {
        return h;
    }
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        return "image/png".to_string();
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return "image/webp".to_string();
    }
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return "image/jpeg".to_string();
    }
    "image/jpeg".to_string()
}

fn pick_best_session(
    mgr: &GlobalSystemMediaTransportControlsSessionManager,
) -> Option<GlobalSystemMediaTransportControlsSession> {
    if let Ok(cur) = mgr.GetCurrentSession() {
        let is_playing = cur
            .GetPlaybackInfo()
            .and_then(|p| p.PlaybackStatus())
            .map(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
            .unwrap_or(false);
        if is_playing {
            return Some(cur);
        }
        // Check if another session is actively playing (e.g. YouTube/Spotify behind another tab)
        if let Ok(list) = mgr.GetSessions() {
            if let Ok(n) = list.Size() {
                for i in 0..n {
                    if let Ok(s) = list.GetAt(i) {
                        if let Ok(st) = s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()) {
                            if st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing
                            {
                                return Some(s);
                            }
                        }
                    }
                }
            }
        }
        return Some(cur);
    }
    if let Ok(list) = mgr.GetSessions() {
        if let Ok(n) = list.Size() {
            for i in 0..n {
                if let Ok(s) = list.GetAt(i) {
                    return Some(s);
                }
            }
        }
    }
    None
}

fn read_thumbnail_bytes(
    props: &GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<(String, Vec<u8>)> {
    let thumb_ref = props.Thumbnail().ok()?;
    let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }
    let hinted_mime = stream.ContentType().map(|s| s.to_string()).unwrap_or_default();
    let input = stream.GetInputStreamAt(0).ok()?;
    let reader = DataReader::CreateDataReader(&input).ok()?;
    let loaded = reader.LoadAsync(size as u32).ok()?.get().ok()?;
    if loaded == 0 {
        return None;
    }
    let mut bytes = vec![0u8; loaded as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    let mime = detect_image_mime(&bytes, &hinted_mime);
    Some((mime, bytes))
}

fn read_timeline(
    session: &GlobalSystemMediaTransportControlsSession,
    is_playing: bool,
) -> (u64, u64, i64, i64, i64) {
    let Ok(tl) = session.GetTimelineProperties() else {
        return (0, 0, 0, 0, 0);
    };
    let start_100ns = tl.StartTime().map(|t| t.Duration).unwrap_or(0);
    let end_100ns = tl.EndTime().map(|t| t.Duration).unwrap_or(0);
    let raw_pos_100ns = tl.Position().map(|t| t.Duration).unwrap_or(0);
    let last_upd = tl.LastUpdatedTime().map(|t| t.UniversalTime).unwrap_or(0);

    let dur_100ns = (end_100ns - start_100ns).max(0);
    let mut live_pos_100ns = raw_pos_100ns;

    if is_playing && last_upd > 0 {
        let delta = now_win_universal_100ns().saturating_sub(last_upd);
        if delta > 0 && delta < 12 * 3600 * TICKS_PER_SEC {
            live_pos_100ns = live_pos_100ns.saturating_add(delta);
        }
    }

    if end_100ns > start_100ns {
        live_pos_100ns = live_pos_100ns.clamp(start_100ns, end_100ns);
    } else if live_pos_100ns < start_100ns {
        live_pos_100ns = start_100ns;
    }

    let rel_pos_100ns = (live_pos_100ns - start_100ns).max(0);
    let pos_secs = (rel_pos_100ns / TICKS_PER_SEC) as u64;
    let dur_secs = (dur_100ns / TICKS_PER_SEC) as u64;
    (pos_secs, dur_secs, start_100ns, end_100ns, live_pos_100ns)
}

fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    let d = max - min;
    if d < 1e-5 {
        return (0.0, 0.0, l);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min).max(1e-5)
    } else {
        d / (max + min).max(1e-5)
    };
    let mut h = if (max - r).abs() < 1e-5 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-5 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h /= 6.0;
    (h.rem_euclid(1.0), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0))
}

fn hue_to_rgb(p: f32, q: f32, mut t: f32) -> f32 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 0.5 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
    }
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    if s < 1e-5 {
        let v = (l * 255.0).round().clamp(0.0, 255.0) as u8;
        return (v, v, v);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let r = (hue_to_rgb(p, q, h + 1.0 / 3.0) * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = (hue_to_rgb(p, q, h) * 255.0).round().clamp(0.0, 255.0) as u8;
    let b = (hue_to_rgb(p, q, h - 1.0 / 3.0) * 255.0).round().clamp(0.0, 255.0) as u8;
    (r, g, b)
}

/// Extract a vibrant, dark-glass-safe dominant accent hex color from media artwork.
/// Uses saturation-weighted 12-bin hue bucketing so opposing tones never average into muddy gray.
fn extract_dominant_accent_hex(img: &image::DynamicImage) -> String {
    let tiny = img
        .resize_to_fill(48, 36, image::imageops::FilterType::Triangle)
        .to_rgb8();
    let mut bins = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); 12];
    for px in tiny.as_raw().as_chunks::<3>().0 {
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        if max < 0.14 || (max > 0.96 && delta < 0.10) {
            continue;
        }
        let sat = if max > 1e-4 { delta / max } else { 0.0 };
        if sat < 0.14 {
            continue;
        }
        let (h, _, _) = rgb_to_hsl(r, g, b);
        let bin = ((h * 12.0).floor() as usize).min(11);
        let w = (sat * sat * 2.6 + 0.08) * (0.35 + 0.65 * max);
        bins[bin].0 += w;
        bins[bin].1 += r * w;
        bins[bin].2 += g * w;
        bins[bin].3 += b * w;
    }

    let mut best_idx: Option<usize> = None;
    let mut best_w = 0.45f32;
    for (i, &(w, _, _, _)) in bins.iter().enumerate() {
        if w > best_w {
            best_w = w;
            best_idx = Some(i);
        }
    }

    let Some(idx) = best_idx else {
        return String::new();
    };
    let (w, sr, sg, sb) = bins[idx];
    let (h, s, l) = rgb_to_hsl(sr / w, sg / w, sb / w);
    let vivid_s = s.clamp(0.60, 0.92);
    let safe_l = l.clamp(0.54, 0.67);
    let (rr, gg, bb) = hsl_to_rgb(h, vivid_s, safe_l);
    format!("#{:02x}{:02x}{:02x}", rr, gg, bb)
}

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Auto-crop symmetric black letterbox bars from 4:3 YouTube thumbnails (e.g. hqdefault/sddefault)
/// cleanly into 16:9 before encoding or matching.
fn crop_black_letterbox(img: image::DynamicImage) -> image::DynamicImage {
    let (w, h) = (img.width(), img.height());
    if w < 160 || h < 120 || (w * 100) / h >= 160 {
        return img;
    }
    let rgb = img.to_rgb8();
    let x_start = (w / 20).max(2);
    let x_end = (w - x_start).max(x_start + 1);
    let step = ((x_end - x_start) / 48).max(1);
    let row_luma = |y: u32| -> f32 {
        let mut sum = 0.0f32;
        let mut cnt = 0u32;
        let mut x = x_start;
        while x < x_end {
            let p = rgb.get_pixel(x, y);
            sum += 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
            cnt += 1;
            x += step;
        }
        if cnt > 0 { sum / cnt as f32 } else { 255.0 }
    };

    let max_bar = ((h as f32 * 0.16).round() as u32).min(h / 4);
    let min_bar = ((h as f32 * 0.08).round() as u32).max(4);
    let mut top_bar = 0u32;
    while top_bar < max_bar && row_luma(top_bar) < 14.0 {
        top_bar += 1;
    }
    let mut bot_bar = 0u32;
    while bot_bar < max_bar && row_luma(h - 1 - bot_bar) < 14.0 {
        bot_bar += 1;
    }
    let sym = top_bar.min(bot_bar);
    if sym >= min_bar && h > sym * 2 + 40 {
        // Ensure interior isn't pitch-black so solid dark frames aren't over-cropped
        let mid_luma = (row_luma(h / 2) + row_luma(sym + 6) + row_luma(h - 1 - sym - 6)) / 3.0;
        if mid_luma > 18.0 {
            return img.crop_imm(0, sym, w, h - sym * 2);
        }
    }
    img
}

type TranscodedThumbResult = (String, Vec<u8>, Vec<u8>, String, u32, u32);

fn transcode_media_thumbnails(raw_bytes: &[u8], raw_mime: &str) -> Option<TranscodedThumbResult> {
    if let Ok(dyn_img) = image::load_from_memory(raw_bytes) {
        let orig_w = dyn_img.width();
        let orig_h = dyn_img.height();
        let clean_img = crop_black_letterbox(dyn_img);
        let accent_hex = extract_dominant_accent_hex(&clean_img);

        // 1. Primary sharp Baseline JPEG <= 1280x720 Q=92 (preserves original HD 1280x720
        //    without downscaling; 100% iOS 12.5.8 WebKit safe & fixes WebP!).
        let fg_img = if clean_img.width() > 1280 || clean_img.height() > 720 {
            clean_img.thumbnail(1280, 720)
        } else {
            clean_img.clone()
        };
        let fg_rgb = fg_img.to_rgb8();
        let mut fg_jpg = Vec::with_capacity(96 * 1024);
        let fg_ok = jpeg_encoder::Encoder::new(&mut fg_jpg, 92)
            .encode(
                fg_rgb.as_raw(),
                fg_rgb.width() as u16,
                fg_rgb.height() as u16,
                jpeg_encoder::ColorType::Rgb,
            )
            .is_ok();

        // 2. Rich atmospheric 320x240 subtle-blur JPEG backdrop (brightness 0.78, saturation 1.28)
        //    for seamless ambient edge fill behind uncropped 16:9 artwork (0 CSS blur GPU stall!).
        let small = clean_img
            .resize_to_fill(320, 240, image::imageops::FilterType::Triangle)
            .to_rgb8();
        let mut blurred = image::imageops::blur(&small, 4.5);
        for px in blurred.as_chunks_mut::<3>().0 {
            let r = px[0] as f32;
            let g = px[1] as f32;
            let b = px[2] as f32;
            let luma = 0.299 * r + 0.587 * g + 0.114 * b;
            px[0] = ((luma + (r - luma) * 1.28) * 0.78).clamp(0.0, 255.0) as u8;
            px[1] = ((luma + (g - luma) * 1.28) * 0.78).clamp(0.0, 255.0) as u8;
            px[2] = ((luma + (b - luma) * 1.28) * 0.78).clamp(0.0, 255.0) as u8;
        }
        let mut bg_jpg = Vec::with_capacity(24 * 1024);
        let bg_ok = jpeg_encoder::Encoder::new(&mut bg_jpg, 80)
            .encode(
                blurred.as_raw(),
                blurred.width() as u16,
                blurred.height() as u16,
                jpeg_encoder::ColorType::Rgb,
            )
            .is_ok();

        if fg_ok && !fg_jpg.is_empty() {
            let bg_final = if bg_ok && !bg_jpg.is_empty() {
                bg_jpg
            } else {
                fg_jpg.clone()
            };
            return Some((
                "image/jpeg".to_string(),
                fg_jpg,
                bg_final,
                accent_hex,
                orig_w,
                orig_h,
            ));
        }
    }

    // Never emit WebP raw bytes to iOS 12 Safari; allow safe JPEG/PNG fallback only
    if raw_mime == "image/jpeg" || raw_mime == "image/png" {
        return Some((
            raw_mime.to_string(),
            raw_bytes.to_vec(),
            raw_bytes.to_vec(),
            String::new(),
            0,
            0,
        ));
    }
    None
}

fn percent_encode_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else if b == b' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn extract_youtube_video_ids(html: &str, max_ids: usize) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    let needle = "\"videoId\":\"";
    let mut rest = html;
    while let Some(pos) = rest.find(needle) {
        let after = &rest[pos + needle.len()..];
        if after.len() >= 12 {
            let cand = &after[..11];
            let next_byte = after.as_bytes()[11];
            let valid = next_byte == b'"'
                && cand
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
            if valid && !ids.iter().any(|existing| existing == cand) {
                ids.push(cand.to_string());
                if ids.len() >= max_ids {
                    break;
                }
            }
        }
        rest = &rest[pos + needle.len()..];
    }
    ids
}

const HD_ART_MAX_BYTES: usize = 2 * 1024 * 1024;
const HD_ART_NEG_TTL: Duration = Duration::from_secs(60);

fn is_allowed_hd_art_url(url: &str) -> bool {
    let host_ok = url.starts_with("https://www.youtube.com/")
        || url.starts_with("https://i.ytimg.com/");
    host_ok && !url.bytes().any(|b| b <= 0x20 || b == 0x7f)
}

fn curl_get_bytes(url: &str, max_secs: &str) -> Option<Vec<u8>> {
    if !is_allowed_hd_art_url(url) {
        return None;
    }
    let output = Command::new(r"C:\Windows\System32\curl.exe")
        .args([
            "-fsSL",
            "--connect-timeout",
            "3",
            "--max-time",
            max_secs,
            "--max-filesize",
            "2097152",
            "-A",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
            url,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if output.status.success()
        && !output.stdout.is_empty()
        && output.stdout.len() <= HD_ART_MAX_BYTES
    {
        Some(output.stdout)
    } else {
        None
    }
}

fn perceptual_mae_16x9(a: &image::DynamicImage, b: &image::DynamicImage) -> f32 {
    let ra = a
        .resize_exact(16, 9, image::imageops::FilterType::Triangle)
        .to_rgb8();
    let rb = b
        .resize_exact(16, 9, image::imageops::FilterType::Triangle)
        .to_rgb8();
    let sa = ra.as_raw();
    let sb = rb.as_raw();
    if sa.len() != sb.len() || sa.is_empty() {
        return 255.0;
    }
    let mut sum = 0u64;
    for (&x, &y) in sa.iter().zip(sb.iter()) {
        sum += x.abs_diff(y) as u64;
    }
    sum as f32 / sa.len() as f32
}

type TranscodedArt = (String, Vec<u8>, Vec<u8>, String);

struct HdArtCache {
    entries: VecDeque<(String, Option<TranscodedArt>, Instant)>,
}

impl HdArtCache {
    fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(34),
        }
    }

    fn get(&self, key: &str) -> Option<&Option<TranscodedArt>> {
        self.get_at(key, Instant::now())
    }

    fn get_at(&self, key: &str, now: Instant) -> Option<&Option<TranscodedArt>> {
        self.entries
            .iter()
            .find(|(k, _, _)| k == key)
            .and_then(|(_, v, ts)| {
                if v.is_none() && now.saturating_duration_since(*ts) >= HD_ART_NEG_TTL {
                    None
                } else {
                    Some(v)
                }
            })
    }

    fn insert(&mut self, key: String, val: Option<TranscodedArt>) {
        self.insert_at(key, val, Instant::now());
    }

    fn insert_at(&mut self, key: String, val: Option<TranscodedArt>, now: Instant) {
        if let Some(pos) = self.entries.iter().position(|(k, _, _)| k == &key) {
            self.entries.remove(pos);
        }
        if self.entries.len() >= 32 {
            self.entries.pop_front();
        }
        self.entries.push_back((key, val, now));
    }
}

struct ThumbMeta {
    rev: u64,
    has_thumb: bool,
    accent_hex: String,
}

fn resolve_hd_youtube_artwork(
    title: &str,
    artist: &str,
    ref_bytes: Option<&[u8]>,
    track_gen: &AtomicU64,
    my_gen: u64,
) -> Option<TranscodedArt> {
    let query_raw = if artist.trim().is_empty() {
        title.trim().to_string()
    } else {
        format!("{} {}", title.trim(), artist.trim())
    };
    if query_raw.is_empty() {
        return None;
    }
    let query_trimmed: String = query_raw.chars().take(120).collect();
    let search_url = format!(
        "https://www.youtube.com/results?search_query={}",
        percent_encode_query(&query_trimmed)
    );
    let html_bytes = curl_get_bytes(&search_url, "5")?;
    if track_gen.load(Ordering::Relaxed) != my_gen {
        return None;
    }
    let html = String::from_utf8_lossy(&html_bytes);
    let candidates = extract_youtube_video_ids(&html, 5);
    if candidates.is_empty() {
        return None;
    }

    let ref_img = ref_bytes
        .and_then(|b| image::load_from_memory(b).ok())
        .map(crop_black_letterbox);

    for vid in candidates {
        if track_gen.load(Ordering::Relaxed) != my_gen {
            return None;
        }
        let urls = [
            format!("https://i.ytimg.com/vi/{}/maxresdefault.jpg", vid),
            format!("https://i.ytimg.com/vi/{}/hq720.jpg", vid),
            format!("https://i.ytimg.com/vi/{}/sddefault.jpg", vid),
        ];
        let mut chosen_bytes: Option<(Vec<u8>, image::DynamicImage)> = None;
        for u in &urls {
            if track_gen.load(Ordering::Relaxed) != my_gen {
                return None;
            }
            if let Some(bytes) = curl_get_bytes(u, "4") {
                if let Ok(img) = image::load_from_memory(&bytes) {
                    if img.width() >= 640 && img.height() >= 360 {
                        chosen_bytes = Some((bytes, img));
                        break;
                    }
                }
            }
        }
        let Some((cand_bytes, cand_img)) = chosen_bytes else {
            continue;
        };
        let cand_clean = crop_black_letterbox(cand_img);
        if let Some(ref r_img) = ref_img {
            let mae = perceptual_mae_16x9(r_img, &cand_clean);
            if mae > 44.0 {
                continue;
            }
        }
        if let Some((out_mime, fg, bg, accent, _, _)) =
            transcode_media_thumbnails(&cand_bytes, "image/jpeg")
        {
            return Some((out_mime, fg, bg, accent));
        }
    }
    None
}

pub fn is_media_action(action: &str) -> bool {
    action == "play_pause"
        || action == "next_track"
        || action == "prev_track"
        || action.starts_with("media_seek_rel:")
        || action.starts_with("media_seek_abs:")
}

fn execute_media_command_with_mgr(
    mgr: &GlobalSystemMediaTransportControlsSessionManager,
    action: &str,
) -> bool {
    let Some(session) = pick_best_session(mgr) else {
        return false;
    };

    match action {
        "play_pause" => session
            .TryTogglePlayPauseAsync()
            .and_then(|o| o.get())
            .unwrap_or(false),
        "next_track" => session
            .TrySkipNextAsync()
            .and_then(|o| o.get())
            .unwrap_or(false),
        "prev_track" => session
            .TrySkipPreviousAsync()
            .and_then(|o| o.get())
            .unwrap_or(false),
        _ if action.starts_with("media_seek_rel:") => {
            let delta_secs: i64 = action
                .trim_start_matches("media_seek_rel:")
                .trim()
                .parse()
                .unwrap_or(0);
            if delta_secs == 0 {
                return true;
            }
            let is_playing = session
                .GetPlaybackInfo()
                .and_then(|p| p.PlaybackStatus())
                .map(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                .unwrap_or(false);
            let (_, _, start_100ns, end_100ns, live_pos_100ns) =
                read_timeline(&session, is_playing);
            let mut target = live_pos_100ns.saturating_add(delta_secs.saturating_mul(TICKS_PER_SEC));
            if end_100ns > start_100ns {
                target = target.clamp(start_100ns, end_100ns);
            } else {
                target = target.max(start_100ns);
            }
            session
                .TryChangePlaybackPositionAsync(target)
                .and_then(|o| o.get())
                .unwrap_or(false)
        }
        _ if action.starts_with("media_seek_abs:") => {
            let target_secs: i64 = action
                .trim_start_matches("media_seek_abs:")
                .trim()
                .parse()
                .unwrap_or(0)
                .max(0);
            let (_, _, start_100ns, end_100ns, _) = read_timeline(&session, false);
            let mut target = start_100ns.saturating_add(target_secs.saturating_mul(TICKS_PER_SEC));
            if end_100ns > start_100ns {
                target = target.clamp(start_100ns, end_100ns);
            }
            session
                .TryChangePlaybackPositionAsync(target)
                .and_then(|o| o.get())
                .unwrap_or(false)
        }
        _ => false,
    }
}

/// Execute native Windows GSMTC transport & seek commands (`play_pause`, `prev_track`,
/// `next_track`, `media_seek_rel:<delta_secs>`, `media_seek_abs:<target_secs>`).
/// Returns `true` if handled via GSMTC, or `false` so caller can fall back to `SendInput`.
pub fn execute_media_command(action: &str) -> bool {
    if !is_media_action(action) {
        return false;
    }

    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }

    let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return false;
    };
    let Ok(mgr) = op.get() else {
        return false;
    };
    execute_media_command_with_mgr(&mgr, action)
}

/// Probe native WinRT GSMTC availability (used by `--self-test`).
pub fn probe_native_gsmtc() -> bool {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .and_then(|op| op.get())
        .is_ok()
}

/// 100% Native in-process WinRT GSMTC Watcher (zero PowerShell subprocesses!).
/// Reads title, artist, album, app, playback status, live timeline, and real cover/video artwork.
/// Sleeps at 0.0% CPU on `idle_wake` whenever desktop GUI is hidden in tray and 0 clients are connected.
pub struct MediaWatcher {
    stop_flag: Arc<AtomicBool>,
    idle_wake: Arc<(Mutex<u64>, Condvar)>,
}

impl MediaWatcher {
    pub fn spawn(
        media_slot: Arc<RwLock<MediaInfo>>,
        thumb_slot: Arc<RwLock<MediaThumbnail>>,
        idle_wake: Arc<(Mutex<u64>, Condvar)>,
        is_active: Arc<dyn Fn() -> bool + Send + Sync>,
        cmd_rx: std::sync::mpsc::Receiver<MediaCmd>,
    ) -> Self {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_c = Arc::clone(&stop_flag);
        let idle_c = Arc::clone(&idle_wake);

        std::thread::spawn(move || {
            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
            }

            let mut mgr_opt: Option<GlobalSystemMediaTransportControlsSessionManager> = None;
            let mut last_track_key = String::new();
            let mut last_thumb_hash: u64 = 0;
            let thumb_meta = Arc::new(Mutex::new(ThumbMeta {
                rev: 0,
                has_thumb: false,
                accent_hex: String::new(),
            }));
            let track_gen = Arc::new(AtomicU64::new(0));
            let hd_cache = Arc::new(Mutex::new(HdArtCache::new()));
            let mut hd_upgrade_spawned = false;
            let mut thumb_retries: u8 = 0;
            let mut last_thumb_probe = Instant::now() - Duration::from_secs(10);

            while !stop_c.load(Ordering::Relaxed) {
                let mut pending_cmds: Vec<MediaCmd> = Vec::new();
                while let Ok(cmd) = cmd_rx.try_recv() {
                    pending_cmds.push(cmd);
                }

                if !is_active() && pending_cmds.is_empty() {
                    let (lock, cv) = &*idle_c;
                    let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
                    while !stop_c.load(Ordering::Relaxed) && !is_active() {
                        match cmd_rx.try_recv() {
                            Ok(cmd) => {
                                pending_cmds.push(cmd);
                                break;
                            }
                            Err(_) => {
                                g = cv.wait(g).unwrap_or_else(|e| e.into_inner());
                            }
                        }
                    }
                    drop(g);
                    while let Ok(cmd) = cmd_rx.try_recv() {
                        pending_cmds.push(cmd);
                    }
                    if stop_c.load(Ordering::Relaxed) {
                        for cmd in pending_cmds {
                            let _ = cmd.reply.send(false);
                        }
                        break;
                    }
                }

                if mgr_opt.is_none() {
                    if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                    {
                        if let Ok(m) = op.get() {
                            mgr_opt = Some(m);
                        }
                    }
                    if mgr_opt.is_none() {
                        for cmd in pending_cmds {
                            let _ = cmd.reply.send(false);
                        }
                        let (lock, cv) = &*idle_c;
                        let g = lock.lock().unwrap_or_else(|e| e.into_inner());
                        if !stop_c.load(Ordering::Relaxed) {
                            let _ = cv.wait_timeout(g, Duration::from_secs(2)).unwrap_or_else(|e| e.into_inner());
                        }
                        continue;
                    }
                }

                let Some(mgr) = mgr_opt.as_ref() else {
                    continue;
                };
                let mut ran_cmd = false;
                for cmd in pending_cmds {
                    let ok = execute_media_command_with_mgr(mgr, &cmd.action);
                    let _ = cmd.reply.send(ok);
                    if ok {
                        ran_cmd = true;
                    }
                }
                if ran_cmd {
                    // Brief pause so Chrome/Spotify updates GSMTC state before we push fresh MediaInfo
                    std::thread::sleep(Duration::from_millis(35));
                }
                if let Some(session) = pick_best_session(mgr) {
                    let app_raw = session
                        .SourceAppUserModelId()
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    let pb = session.GetPlaybackInfo().ok();
                    let status_enum = pb.as_ref().and_then(|p| p.PlaybackStatus().ok());
                    let is_playing = status_enum
                        == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
                    let can_seek = pb
                        .as_ref()
                        .and_then(|p| p.Controls().ok())
                        .and_then(|c| c.IsPlaybackPositionEnabled().ok())
                        .unwrap_or(false);

                    let props_opt = session
                        .TryGetMediaPropertiesAsync()
                        .ok()
                        .and_then(|op| op.get().ok());
                    let title = props_opt
                        .as_ref()
                        .and_then(|p| p.Title().ok())
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    let artist = props_opt
                        .as_ref()
                        .and_then(|p| p.Artist().ok())
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    let album = props_opt
                        .as_ref()
                        .and_then(|p| p.AlbumTitle().ok())
                        .map(|s| s.to_string())
                        .unwrap_or_default();

                    let status_str = match status_enum {
                        Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing) => {
                            "playing"
                        }
                        Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused) => {
                            "paused"
                        }
                        Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Stopped) => {
                            "stopped"
                        }
                        _ => {
                            if title.is_empty() {
                                "none"
                            } else {
                                "paused"
                            }
                        }
                    };

                    let (pos_secs, dur_secs, _, _, _) = read_timeline(&session, is_playing);
                    let track_key = format!("{}|{}|{}|{}", title, artist, album, app_raw);
                    let track_changed = track_key != last_track_key;
                    if track_changed {
                        thumb_retries = 0;
                        hd_upgrade_spawned = false;
                        track_gen.fetch_add(1, Ordering::Relaxed);
                    }

                    let cur_has_thumb = thumb_meta.lock().map(|m| m.has_thumb).unwrap_or(false);
                    // Fetch cover art on track change, or retry up to 4 times if browser/YouTube
                    // populates thumbnail 1-2s after title. Once cached for this track, NEVER re-read!
                    let should_probe_thumb = track_changed
                        || (!cur_has_thumb
                            && !title.is_empty()
                            && thumb_retries < 4
                            && last_thumb_probe.elapsed() >= Duration::from_secs(2));

                    if should_probe_thumb {
                        last_track_key = track_key;
                        last_thumb_probe = Instant::now();
                        if !track_changed {
                            thumb_retries = thumb_retries.saturating_add(1);
                        }
                        let mut low_res_raw: Option<Vec<u8>> = None;
                        let mut needs_hd_upgrade = false;
                        if let Some(ref props) = props_opt {
                            if let Some((mime, raw_bytes)) = read_thumbnail_bytes(props) {
                                let h = fnv1a_64(&raw_bytes);
                                if h != last_thumb_hash || !cur_has_thumb {
                                    if let Some((out_mime, fg_bytes, bg_bytes, accent_hex, orig_w, orig_h)) =
                                        transcode_media_thumbnails(&raw_bytes, &mime)
                                    {
                                        last_thumb_hash = h;
                                        let next_rev = {
                                            let mut m = thumb_meta.lock().unwrap_or_else(|e| e.into_inner());
                                            m.rev = m.rev.wrapping_add(1).max(1);
                                            m.has_thumb = true;
                                            m.accent_hex = accent_hex;
                                            m.rev
                                        };
                                        if let Ok(mut ts) = thumb_slot.write() {
                                            *ts = MediaThumbnail {
                                                rev: next_rev,
                                                content_type: out_mime,
                                                bytes: fg_bytes,
                                                bg_bytes,
                                            };
                                        }
                                        if (orig_w < 720 || orig_h < 400) && !title.trim().is_empty() {
                                            needs_hd_upgrade = true;
                                            low_res_raw = Some(raw_bytes);
                                        }
                                    }
                                }
                            } else if track_changed {
                                last_thumb_hash = 0;
                                if let Ok(mut m) = thumb_meta.lock() {
                                    m.has_thumb = false;
                                    m.accent_hex.clear();
                                }
                                if let Ok(mut ts) = thumb_slot.write() {
                                    ts.bytes.clear();
                                    ts.bg_bytes.clear();
                                    ts.content_type.clear();
                                }
                            } else if !cur_has_thumb
                                && thumb_retries >= 2
                                && !title.trim().is_empty()
                            {
                                needs_hd_upgrade = true;
                            }
                        }

                        if needs_hd_upgrade && !hd_upgrade_spawned && !title.trim().is_empty() {
                            hd_upgrade_spawned = true;
                            let cache_key = format!("{}|{}", title.trim(), artist.trim());
                            let cached_opt = hd_cache
                                .lock()
                                .ok()
                                .and_then(|c| c.get(&cache_key).cloned());
                            if let Some(cached_art) = cached_opt {
                                if let Some((out_mime, fg_bytes, bg_bytes, accent_hex)) = cached_art {
                                    let next_rev = {
                                        let mut m = thumb_meta.lock().unwrap_or_else(|e| e.into_inner());
                                        m.rev = m.rev.wrapping_add(1).max(1);
                                        m.has_thumb = true;
                                        m.accent_hex = accent_hex;
                                        m.rev
                                    };
                                    if let Ok(mut ts) = thumb_slot.write() {
                                        *ts = MediaThumbnail {
                                            rev: next_rev,
                                            content_type: out_mime,
                                            bytes: fg_bytes,
                                            bg_bytes,
                                        };
                                    }
                                }
                            } else {
                                let my_gen = track_gen.load(Ordering::Relaxed);
                                let gen_c = Arc::clone(&track_gen);
                                let cache_c = Arc::clone(&hd_cache);
                                let thumb_slot_c = Arc::clone(&thumb_slot);
                                let thumb_meta_c = Arc::clone(&thumb_meta);
                                let media_slot_c = Arc::clone(&media_slot);
                                let idle_hd = Arc::clone(&idle_c);
                                let title_c = title.clone();
                                let artist_c = artist.clone();
                                let _ = std::thread::Builder::new()
                                    .name("sd-hd-art".to_string())
                                    .spawn(move || {
                                        let res = resolve_hd_youtube_artwork(
                                            &title_c,
                                            &artist_c,
                                            low_res_raw.as_deref(),
                                            &gen_c,
                                            my_gen,
                                        );
                                        if let Ok(mut c) = cache_c.lock() {
                                            c.insert(cache_key, res.clone());
                                        }
                                        if gen_c.load(Ordering::Relaxed) != my_gen {
                                            return;
                                        }
                                        if let Some((out_mime, fg_bytes, bg_bytes, accent_hex)) = res {
                                            let next_rev = {
                                                let mut m = thumb_meta_c.lock().unwrap_or_else(|e| e.into_inner());
                                                m.rev = m.rev.wrapping_add(1).max(1);
                                                m.has_thumb = true;
                                                m.accent_hex = accent_hex.clone();
                                                m.rev
                                            };
                                            if let Ok(mut ts) = thumb_slot_c.write() {
                                                *ts = MediaThumbnail {
                                                    rev: next_rev,
                                                    content_type: out_mime,
                                                    bytes: fg_bytes,
                                                    bg_bytes,
                                                };
                                            }
                                            if let Ok(mut ms) = media_slot_c.write() {
                                                ms.has_thumb = true;
                                                ms.thumb_rev = next_rev;
                                                ms.accent_hex = accent_hex;
                                            }
                                            let (lock, cv) = &*idle_hd;
                                            if let Ok(mut g) = lock.lock() {
                                                *g = g.wrapping_add(1);
                                                cv.notify_all();
                                            }
                                        }
                                    });
                            }
                        }
                    }

                    let (snap_has_thumb, snap_rev, snap_accent) = {
                        let m = thumb_meta.lock().unwrap_or_else(|e| e.into_inner());
                        (
                            m.has_thumb,
                            if m.has_thumb { m.rev } else { 0 },
                            if m.has_thumb {
                                m.accent_hex.clone()
                            } else {
                                String::new()
                            },
                        )
                    };

                    let info = MediaInfo {
                        title,
                        artist,
                        album,
                        app: friendly_app_name(&app_raw),
                        status: status_str.to_string(),
                        has_thumb: snap_has_thumb,
                        thumb_rev: snap_rev,
                        pos_secs,
                        dur_secs,
                        can_seek: can_seek || dur_secs > 0,
                        accent_hex: snap_accent,
                    };
                    if let Ok(mut slot) = media_slot.write() {
                        *slot = info;
                    }
                    if ran_cmd {
                        let (lock, cv) = &*idle_c;
                        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
                        *g = g.wrapping_add(1);
                        cv.notify_all();
                    }
                } else {
                    let was_thumb = thumb_meta.lock().map(|m| m.has_thumb).unwrap_or(false);
                    if !last_track_key.is_empty() || was_thumb {
                        last_track_key.clear();
                        last_thumb_hash = 0;
                        hd_upgrade_spawned = false;
                        track_gen.fetch_add(1, Ordering::Relaxed);
                        if let Ok(mut m) = thumb_meta.lock() {
                            m.has_thumb = false;
                            m.accent_hex.clear();
                        }
                        thumb_retries = 0;
                        if let Ok(mut ts) = thumb_slot.write() {
                            ts.bytes.clear();
                            ts.bg_bytes.clear();
                            ts.content_type.clear();
                        }
                    }
                    if let Ok(mut slot) = media_slot.write() {
                        if slot.status != "none" || !slot.title.is_empty() {
                            *slot = MediaInfo::default();
                        }
                    }
                }

                // 600ms poll when active (wakes immediately on stop or idle transition)
                let (lock, cv) = &*idle_c;
                let g = lock.lock().unwrap_or_else(|e| e.into_inner());
                if !stop_c.load(Ordering::Relaxed) && is_active() {
                    let _ = cv.wait_timeout(g, Duration::from_millis(600)).unwrap_or_else(|e| e.into_inner());
                }
            }
        });

        Self {
            stop_flag,
            idle_wake,
        }
    }

    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        let (lock, cv) = &*self.idle_wake;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        *g = g.wrapping_add(1);
        cv.notify_all();
    }
}

impl Drop for MediaWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid_rgb(w: u32, h: u32, r: u8, g: u8, b: u8) -> image::DynamicImage {
        let mut buf = image::RgbImage::new(w, h);
        for p in buf.pixels_mut() {
            *p = image::Rgb([r, g, b]);
        }
        image::DynamicImage::ImageRgb8(buf)
    }

    #[test]
    fn extract_youtube_video_ids_parses_dedupes_and_filters() {
        let html = concat!(
            r#"{"videoId":"dQw4w9WgXcQ","x":1},"#,
            r#"{"videoId":"dQw4w9WgXcQ","dup":true},"#,
            r#"{"videoId":"short123"},"#,
            r#"{"videoId":"bad!char123"},"#,
            r#"{"videoId":"too_long_12345"},"#,
            r#"{"videoId":"AbC-123_XyZ"},"#,
            r#"{"videoId":"99999999999"}"#,
        );
        let ids = extract_youtube_video_ids(html, 5);
        assert_eq!(ids, vec!["dQw4w9WgXcQ", "AbC-123_XyZ", "99999999999"]);
        let capped = extract_youtube_video_ids(html, 2);
        assert_eq!(capped, vec!["dQw4w9WgXcQ", "AbC-123_XyZ"]);
    }

    #[test]
    fn crop_black_letterbox_crops_4x3_bars_and_preserves_16x9_or_dark() {
        // 480x360 (4:3) with 45px black top/bottom bars -> 480x270 (16:9)
        let mut buf = image::RgbImage::new(480, 360);
        for (x, y, p) in buf.enumerate_pixels_mut() {
            let _ = x;
            if !(45..315).contains(&y) {
                *p = image::Rgb([2, 2, 2]);
            } else {
                *p = image::Rgb([220, 120, 40]);
            }
        }
        let cropped = crop_black_letterbox(image::DynamicImage::ImageRgb8(buf));
        assert_eq!((cropped.width(), cropped.height()), (480, 270));

        // Native 16:9 (640x360) stays untouched
        let wide = solid_rgb(640, 360, 180, 90, 40);
        let wide_out = crop_black_letterbox(wide);
        assert_eq!((wide_out.width(), wide_out.height()), (640, 360));

        // Solid dark 4:3 frame must NOT be over-cropped
        let dark = solid_rgb(480, 360, 4, 4, 4);
        let dark_out = crop_black_letterbox(dark);
        assert_eq!((dark_out.width(), dark_out.height()), (480, 360));
    }

    #[test]
    fn perceptual_mae_16x9_distinguishes_matching_vs_different_frames() {
        let warm_a = solid_rgb(320, 180, 220, 100, 40);
        let warm_b = solid_rgb(1280, 720, 215, 104, 44);
        let cool = solid_rgb(1280, 720, 20, 40, 230);

        assert!(perceptual_mae_16x9(&warm_a, &warm_a) < 0.01);
        assert!(perceptual_mae_16x9(&warm_a, &warm_b) < 10.0);
        assert!(perceptual_mae_16x9(&warm_a, &cool) > 100.0);
    }

    #[test]
    fn telemetry_history_caps_at_30_samples_fifo() {
        let mut hist = TelemetryHistory::new();
        let mut snap = SystemTelemetry::default();
        for i in 1u8..=40u8 {
            snap.cpu_percent = i;
            snap.ram_percent = i + 20;
            snap.gpu_percent = i * 2;
            hist.push_and_fill(&mut snap);
        }
        assert_eq!(snap.cpu_hist.len(), 30);
        assert_eq!(snap.ram_hist.len(), 30);
        assert_eq!(snap.gpu_hist.len(), 30);
        assert_eq!(snap.cpu_hist.first(), Some(&11));
        assert_eq!(snap.cpu_hist.last(), Some(&40));
        assert_eq!(snap.ram_hist.first(), Some(&31));
        assert_eq!(snap.ram_hist.last(), Some(&60));
        assert_eq!(snap.gpu_hist.first(), Some(&22));
        assert_eq!(snap.gpu_hist.last(), Some(&80));
    }

    #[test]
    fn hd_art_cache_evicts_oldest_beyond_32_entries() {
        let mut cache = HdArtCache::new();
        for i in 0..36 {
            cache.insert(format!("track-{}", i), None);
        }
        assert!(cache.get("track-0").is_none());
        assert!(cache.get("track-3").is_none());
        assert!(cache.get("track-4").is_some());
        assert!(cache.get("track-35").is_some());
    }

    #[test]
    fn percent_encode_query_encodes_spaces_and_unicode() {
        let encoded = percent_encode_query("Quá Đủ Rồi & CoolKid");
        assert!(encoded.contains('+'));
        assert!(encoded.contains("%26"));
        assert!(!encoded.contains(' '));
        assert!(encoded.is_ascii());
    }

    #[test]
    fn is_allowed_hd_art_url_enforces_https_youtube_allowlist() {
        assert!(is_allowed_hd_art_url(
            "https://www.youtube.com/results?search_query=coolkid"
        ));
        assert!(is_allowed_hd_art_url(
            "https://i.ytimg.com/vi/dQw4w9WgXcQ/maxresdefault.jpg"
        ));
        assert!(!is_allowed_hd_art_url(
            "http://i.ytimg.com/vi/dQw4w9WgXcQ/maxresdefault.jpg"
        ));
        assert!(!is_allowed_hd_art_url(
            "https://www.youtube.com@evil.com/results"
        ));
        assert!(!is_allowed_hd_art_url("file:///C:/Windows/win.ini"));
        assert!(!is_allowed_hd_art_url(
            "https://i.ytimg.com/vi/abc/maxresdefault.jpg --output foo"
        ));
    }

    #[test]
    fn hd_art_cache_expires_negative_entries_after_ttl_and_keeps_positive() {
        let mut cache = HdArtCache::new();
        let t0 = Instant::now();
        cache.insert_at("offline-track".to_string(), None, t0);
        cache.insert_at(
            "hd-track".to_string(),
            Some((
                "image/jpeg".to_string(),
                vec![1, 2, 3],
                vec![4, 5],
                "#ff7a29".to_string(),
            )),
            t0,
        );

        // Negative cache holds within 60s window, then expires to allow retry
        assert!(cache
            .get_at("offline-track", t0 + Duration::from_secs(30))
            .is_some());
        assert!(cache
            .get_at("offline-track", t0 + Duration::from_secs(61))
            .is_none());

        // Positive cache stays valid beyond the negative TTL
        assert!(cache
            .get_at("hd-track", t0 + Duration::from_secs(3600))
            .and_then(|v| v.as_ref())
            .is_some());
    }
}
