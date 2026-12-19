use crate::adb_bridge::AdbStatus;
use crate::audio::{apply_audio_control, list_audio_mixer, toggle_mic_mute, AudioControlReq};
use crate::clipboard::{get_clipboard_snapshot, is_valid_http_url, set_clipboard_text};
use crate::config::{
    app_root_dir, compute_session_token, load_or_create_config, save_config, DeckPage,
    MobileUiConfig,
};
use crate::telemetry::{
    execute_media_command, is_media_action, read_system_snapshot, CpuSampler, GpuSampler,
    MediaCmd, MediaInfo, MediaThumbnail, MediaWatcher, SystemTelemetry, TelemetryHistory,
};
use crate::usb_mux::{UsbBridgeManager, UsbStatus};
use crate::usb_video::{
    encode_ws_h264_au, CachedH264Config, H264Broadcaster, H264Event,
};
use crate::win_capture::{
    apply_caffeine_on_current_thread, attach_vdd_display, check_vdd_health, detach_vdd_display,
    ensure_vdd_display_60hz, get_vdd_display_state, handle_deck_action, handle_touch_input,
    list_monitors, list_open_windows, lock_workstation, normalize_open_url, perform_window_action,
    preset_for, shell_execute, sleep_pc, turn_off_monitors, GdiCapturer, HighResTimerGuard,
    MonitorDesc, VddDisplayState, VddHealth,
};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::{broadcast, Notify};

const INDEX_HTML: &str = include_str!("web/index.html");
const APP_ICON_PNG: &[u8] = include_bytes!("web/icon.png");

const MANIFEST_JSON: &str = r##"{
  "name": "StreamDesk Studio",
  "short_name": "StreamDesk",
  "description": "Màn hình phụ & Stream Deck 60 FPS không dây/USB",
  "start_url": "/",
  "display": "fullscreen",
  "orientation": "any",
  "background_color": "#101114",
  "theme_color": "#101114",
  "icons": [
    {
      "src": "/icon.png",
      "sizes": "192x192 512x512",
      "type": "image/png",
      "purpose": "any maskable"
    }
  ]
}"##;

const LOGIN_HTML: &str = r##"<!DOCTYPE html>
<html lang="vi">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0, maximum-scale=1.0, user-scalable=no, viewport-fit=cover">
  <meta name="apple-mobile-web-app-capable" content="yes">
  <meta name="mobile-web-app-capable" content="yes">
  <meta name="apple-mobile-web-app-title" content="StreamDesk">
  <meta name="apple-mobile-web-app-status-bar-style" content="black-translucent">
  <meta name="theme-color" content="#101114">
  <link rel="manifest" href="/manifest.json">
  <link rel="apple-touch-icon" href="/icon.png">
  <title>StreamDesk Studio - Đăng nhập</title>
  <style>
    * { box-sizing:border-box; margin:0; padding:0; -webkit-tap-highlight-color:transparent; }
    html, body { width:100%; height:100%; background:#101114; color:#f3f4f6; font-family:-apple-system,BlinkMacSystemFont,"SF Pro Display","Segoe UI",Helvetica,Arial,sans-serif; }
    body {
      display:-webkit-flex;
      display:flex;
      -webkit-align-items:center;
      align-items:center;
      -webkit-justify-content:center;
      justify-content:center;
      min-height:100%;
      padding:20px;
      padding-top:calc(20px + env(safe-area-inset-top));
      padding-bottom:calc(20px + env(safe-area-inset-bottom));
      padding-left:calc(20px + env(safe-area-inset-left));
      padding-right:calc(20px + env(safe-area-inset-right));
    }
    .card {
      width:100%;
      max-width:420px;
      background:#17191e;
      padding:34px 28px 30px 28px;
      border-radius:24px;
      -webkit-background-clip:padding-box;
      background-clip:padding-box;
      border:1px solid rgba(255,255,255,0.12);
      text-align:center;
      box-shadow:0 28px 68px rgba(0,0,0,0.56);
    }
    .brand {
      display:-webkit-inline-flex;
      display:inline-flex;
      -webkit-align-items:center;
      align-items:center;
      padding:6px 13px;
      border-radius:99px;
      -webkit-background-clip:padding-box;
      background-clip:padding-box;
      background:#0b0c0f;
      border:1px solid rgba(255,255,255,0.09);
      margin-bottom:18px;
      font-size:12px;
      font-weight:700;
      color:#9ca3af;
      letter-spacing:0.2px;
    }
    .brand-dot { width:8px; height:8px; border-radius:4px; background:#f97316; margin-right:8px; }
    h2 { margin:0 0 8px 0; font-size:24px; font-weight:700; letter-spacing:-0.4px; color:#f3f4f6; }
    p { color:#9ca3af; font-size:14.5px; margin:0 0 22px 0; line-height:1.5; }
    input {
      width:100%;
      height:54px;
      padding:0 16px;
      font-size:28px;
      font-weight:700;
      text-align:center;
      letter-spacing:9px;
      border-radius:14px;
      border:1.5px solid rgba(255,255,255,0.16);
      background:#0b0c0f;
      color:#ffffff;
      margin-bottom:14px;
      outline:none;
      font-variant-numeric:tabular-nums;
      -webkit-appearance:none;
    }
    input:focus {
      border-color:#f97316;
      box-shadow:0 0 0 3px rgba(249,115,22,0.22);
    }
    button {
      width:100%;
      height:50px;
      font-size:15.5px;
      font-weight:700;
      border-radius:14px;
      border:none;
      background:#f97316;
      color:#ffffff;
      cursor:pointer;
      box-shadow:0 10px 24px rgba(249,115,22,0.28);
    }
    button:active { opacity:0.9; }
    button:disabled { opacity:0.6; }
    #err {
      display:none;
      margin:0 0 14px 0;
      padding:10px 12px;
      border-radius:12px;
      background:rgba(239,68,68,0.16);
      border:1px solid rgba(239,68,68,0.5);
      color:#fca5a5;
      font-size:13px;
      line-height:1.45;
    }
    .hint { margin-top:16px; font-size:12px; color:#666d7a; }
  </style>
</head>
<body>
  <div class="card">
    <div class="brand"><span class="brand-dot"></span>StreamDesk Studio</div>
    <h2>Nhập mã PIN kết nối</h2>
    <p>Nhập 6 chữ số cố định đang hiển thị trên máy tính Windows (tự động đăng nhập khi đủ 6 số):</p>
    <div id="err"></div>
    <form id="f" method="POST" action="/api/auth">
      <input id="pin-in" type="tel" inputmode="numeric" pattern="[0-9]*" autocomplete="one-time-code" name="pin" maxlength="6" placeholder="000000" autofocus>
      <button id="sub-btn" type="submit">Kết nối ngay</button>
    </form>
    <div class="hint">Ghim ra màn hình chính để dùng chế độ Toàn màn hình</div>
  </div>
  <script>
    (function () {
      var form = document.getElementById('f');
      var inp = document.getElementById('pin-in');
      var btn = document.getElementById('sub-btn');
      var err = document.getElementById('err');
      var submitting = false;
      function showErr(msg) {
        err.textContent = msg;
        err.style.display = 'block';
      }
      if (window.location.search.indexOf('pin=') >= 0) {
        showErr('Mã PIN trong đường dẫn không đúng hoặc đã thay đổi.');
      }
      function doSubmit() {
        if (submitting) return;
        var pin = (inp.value || '').replace(/\D+/g, '');
        if (pin.length < 4) {
          showErr('Vui lòng nhập đủ mã PIN 6 số.');
          return;
        }
        submitting = true;
        err.style.display = 'none';
        btn.disabled = true;
        btn.textContent = 'Đang xác thực...';
        var xhr = new XMLHttpRequest();
        xhr.open('POST', '/api/auth', true);
        xhr.setRequestHeader('Content-Type', 'application/json');
        xhr.onreadystatechange = function () {
          if (xhr.readyState !== 4) return;
          submitting = false;
          btn.disabled = false;
          btn.textContent = 'Kết nối ngay';
          if (xhr.status === 200) {
            try { localStorage.setItem('streamdesk_pin', pin); } catch (ex) {}
            window.location.replace('/');
            return;
          }
          var msg = 'Mã PIN không đúng. Vui lòng kiểm tra trên máy tính Windows.';
          try {
            var res = JSON.parse(xhr.responseText);
            if (res && res.error) msg = res.error;
          } catch (ex) {}
          showErr(msg);
          inp.focus();
          inp.select();
        };
        xhr.onerror = function () {
          submitting = false;
          btn.disabled = false;
          btn.textContent = 'Kết nối ngay';
          showErr('Không thể kết nối tới máy chủ Windows.');
        };
        xhr.send(JSON.stringify({ pin: pin }));
      }
      form.addEventListener('submit', function (e) {
        e.preventDefault();
        doSubmit();
      }, false);
      inp.addEventListener('input', function () {
        var digits = (inp.value || '').replace(/\D+/g, '').substring(0, 6);
        if (inp.value !== digits) inp.value = digits;
        if (digits.length === 6) {
          doSubmit();
        }
      }, false);
    })();
  </script>
</body>
</html>"##;

#[derive(Debug, Clone, Serialize)]
pub struct EngineStatus {
    pub count: usize,
    pub monitor: usize,
    pub quality: String,
    pub usb_video_profile: String,
    pub capture_fps: f32,
    pub video_engine: String,
    pub last_video_error: String,
    pub clients: usize,
    pub touch_ready: bool,
    pub screens: Vec<MonitorDesc>,
    pub adb: AdbStatus,
}

struct FrameStore {
    latest_packet: Option<Bytes>,
    latest_is_full_frame: bool,
    latest_keyframe: Option<Bytes>,
    keyframe_seq: u64,
    seq: u64,
    capture_fps: f32,
}

fn packet_is_full_frame(pkt: &[u8]) -> bool {
    if pkt.len() < 18 {
        return false;
    }
    let full_w = u16::from_le_bytes([pkt[0], pkt[1]]);
    let full_h = u16::from_le_bytes([pkt[2], pkt[3]]);
    let count = u16::from_le_bytes([pkt[4], pkt[5]]);
    let tx = u16::from_le_bytes([pkt[6], pkt[7]]);
    let ty = u16::from_le_bytes([pkt[8], pkt[9]]);
    let tw = u16::from_le_bytes([pkt[10], pkt[11]]);
    let th = u16::from_le_bytes([pkt[12], pkt[13]]);
    count == 1 && tx == 0 && ty == 0 && tw == full_w && th == full_h
}

enum InputJob {
    Touch {
        mon: MonitorDesc,
        payload: serde_json::Value,
    },
    Deck {
        action: String,
    },
    SetCaffeine(bool),
}

pub struct NativeVideoGuard {
    engine: Arc<SharedEngine>,
}

impl Drop for NativeVideoGuard {
    fn drop(&mut self) {
        let prev = self
            .engine
            .native_video_active
            .fetch_sub(1, Ordering::Relaxed);
        if prev <= 1 {
            self.engine.set_video_engine("");
            self.engine.wake_idle();
        }
    }
}

pub struct SharedEngine {
    pub pin: RwLock<String>,
    auth_salt: String,
    session_token: RwLock<String>,
    pub monitor_index: AtomicUsize,
    pub preferred_monitor: AtomicUsize,
    pub quality: RwLock<String>,
    pub usb_video_profile: RwLock<String>,
    pub video_profile_gen: AtomicU64,
    pub active_clients: AtomicUsize,
    pub active_ws_video_clients: AtomicUsize,
    pub native_video_active: AtomicUsize,
    pub video_engine: RwLock<String>,
    pub last_video_error: RwLock<String>,
    pub stop_flag: AtomicBool,
    pub gui_visible: Arc<AtomicBool>,
    pub idle_wake: Arc<(Mutex<u64>, Condvar)>,
    pub keyframe_requested: AtomicBool,
    pub monitors_cache: RwLock<Vec<MonitorDesc>>,
    pub vdd_health: RwLock<VddHealth>,
    pub vdd_display_state: RwLock<Option<VddDisplayState>>,
    pub caffeine_enabled: AtomicBool,
    pub ui_config: RwLock<MobileUiConfig>,
    pub ui_config_rev: AtomicU64,
    pub telemetry: RwLock<SystemTelemetry>,
    pub media_slot: Arc<RwLock<MediaInfo>>,
    pub media_thumb: Arc<RwLock<MediaThumbnail>>,
    media_cmd_tx: RwLock<Option<std::sync::mpsc::Sender<MediaCmd>>>,
    pub usb_mgr: Arc<UsbBridgeManager>,
    pub adb_status: Arc<RwLock<AdbStatus>>,
    pub h264_broadcaster: Arc<H264Broadcaster>,
    frames: RwLock<FrameStore>,
    frame_notify: Notify,
    event_tx: broadcast::Sender<String>,
    auth_failures: Mutex<HashMap<IpAddr, (u32, Instant)>>,
    input_tx: Mutex<Option<std::sync::mpsc::Sender<InputJob>>>,
}

impl SharedEngine {
    pub fn new(
        pin: String,
        monitor_index: usize,
        quality: String,
        usb_video_profile: String,
        ui_config: MobileUiConfig,
    ) -> Arc<Self> {
        let mons = list_monitors();
        let clamped = if mons.is_empty() {
            0
        } else {
            monitor_index.min(mons.len() - 1)
        };
        let (event_tx, _) = broadcast::channel(48);
        let mut init_cpu = CpuSampler::new();
        let mut init_gpu = GpuSampler::new();
        let mut init_hist = TelemetryHistory::new();
        let mut init_tele = read_system_snapshot(&mut init_cpu, &mut init_gpu, MediaInfo::default());
        init_hist.push_and_fill(&mut init_tele);
        let init_vdd = check_vdd_health();
        let init_vdd_disp = get_vdd_display_state();
        init_tele.vdd_enabled = init_vdd_disp.map(|s| s.attached).unwrap_or(false);
        init_tele.caffeine = false;

        let (input_tx, input_rx) = std::sync::mpsc::channel::<InputJob>();
        let auth_salt = load_or_create_config(&app_root_dir()).auth_salt;
        let init_session_token = compute_session_token(&auth_salt, &pin);

        let eng = Arc::new(Self {
            pin: RwLock::new(pin),
            auth_salt,
            session_token: RwLock::new(init_session_token),
            monitor_index: AtomicUsize::new(clamped),
            preferred_monitor: AtomicUsize::new(monitor_index),
            quality: RwLock::new(quality),
            usb_video_profile: RwLock::new(usb_video_profile),
            video_profile_gen: AtomicU64::new(0),
            active_clients: AtomicUsize::new(0),
            active_ws_video_clients: AtomicUsize::new(0),
            native_video_active: AtomicUsize::new(0),
            video_engine: RwLock::new(String::new()),
            last_video_error: RwLock::new(String::new()),
            stop_flag: AtomicBool::new(false),
            gui_visible: Arc::new(AtomicBool::new(true)),
            idle_wake: Arc::new((Mutex::new(0), Condvar::new())),
            keyframe_requested: AtomicBool::new(true),
            monitors_cache: RwLock::new(mons),
            vdd_health: RwLock::new(init_vdd),
            vdd_display_state: RwLock::new(init_vdd_disp),
            caffeine_enabled: AtomicBool::new(false),
            ui_config: RwLock::new(ui_config),
            ui_config_rev: AtomicU64::new(0),
            telemetry: RwLock::new(init_tele),
            media_slot: Arc::new(RwLock::new(MediaInfo::default())),
            media_thumb: Arc::new(RwLock::new(MediaThumbnail::default())),
            media_cmd_tx: RwLock::new(None),
            usb_mgr: UsbBridgeManager::new(),
            adb_status: Arc::new(RwLock::new(AdbStatus::default())),
            h264_broadcaster: H264Broadcaster::new(),
            frames: RwLock::new(FrameStore {
                latest_packet: None,
                latest_is_full_frame: false,
                latest_keyframe: None,
                keyframe_seq: 0,
                seq: 0,
                capture_fps: 0.0,
            }),
            frame_notify: Notify::new(),
            event_tx,
            auth_failures: Mutex::new(HashMap::new()),
            input_tx: Mutex::new(Some(input_tx)),
        });

        // Dedicated single-threaded FIFO input worker: guarantees strict chronological ordering
        // (mousedown -> move -> mouseup -> click -> keys) with zero tokio thread-pool reordering!
        let weak_eng = Arc::downgrade(&eng);
        let _ = std::thread::Builder::new()
            .name("sd-input-fifo".to_string())
            .spawn(move || {
                while let Ok(job) = input_rx.recv() {
                    match job {
                        InputJob::Touch { mon, payload } => {
                            handle_touch_input(&mon, &payload);
                        }
                        InputJob::Deck { action } => {
                            if let Some(strong) = weak_eng.upgrade() {
                                if let Some(steps) = action.strip_prefix("macro:") {
                                    let steps_owned = steps.to_string();
                                    let eng_m = Arc::clone(&strong);
                                    let _ = std::thread::Builder::new()
                                        .name("sd-macro".to_string())
                                        .spawn(move || {
                                            eng_m.run_macro(&steps_owned);
                                        });
                                } else {
                                    strong.dispatch_deck_action(&action);
                                }
                            } else {
                                handle_deck_action(&action);
                            }
                        }
                        InputJob::SetCaffeine(enable) => {
                            apply_caffeine_on_current_thread(enable);
                        }
                    }
                }
            });

        eng
    }

    pub fn enqueue_touch(&self, mon: MonitorDesc, payload: serde_json::Value) {
        if let Ok(guard) = self.input_tx.lock() {
            if let Some(tx) = guard.as_ref() {
                if tx.send(InputJob::Touch { mon: mon.clone(), payload: payload.clone() }).is_ok() {
                    return;
                }
            }
        }
        handle_touch_input(&mon, &payload);
    }

    pub fn enqueue_deck(&self, action: String) {
        if let Ok(guard) = self.input_tx.lock() {
            if let Some(tx) = guard.as_ref() {
                if tx.send(InputJob::Deck { action: action.clone() }).is_ok() {
                    return;
                }
            }
        }
        self.dispatch_deck_action(&action);
    }

    pub fn broadcast_json(&self, payload: &serde_json::Value) {
        let _ = self.event_tx.send(payload.to_string());
    }

    pub fn refresh_monitors(&self) -> Vec<MonitorDesc> {
        let mons = list_monitors();
        if !mons.is_empty() {
            let cur = self.monitor_index.load(Ordering::Relaxed);
            if cur >= mons.len() {
                self.monitor_index.store(mons.len() - 1, Ordering::Relaxed);
            }
        }
        *self.monitors_cache.write().unwrap_or_else(|e| e.into_inner()) = mons.clone();
        mons
    }

    pub fn active_monitor(&self) -> Option<(MonitorDesc, usize, Vec<MonitorDesc>)> {
        let mons = self.monitors_cache.read().unwrap_or_else(|e| e.into_inner()).clone();
        if mons.is_empty() {
            return None;
        }
        let mut idx = self.monitor_index.load(Ordering::Relaxed);
        if idx >= mons.len() {
            idx = mons.len() - 1;
        }
        Some((mons[idx].clone(), idx, mons))
    }

    pub fn set_monitor(&self, idx: usize) {
        self.monitor_index.store(idx, Ordering::Relaxed);
        self.preferred_monitor.store(idx, Ordering::Relaxed);
        self.keyframe_requested.store(true, Ordering::Relaxed);
        let mut fs = self.frames.write().unwrap_or_else(|e| e.into_inner());
        fs.latest_packet = None;
        fs.latest_is_full_frame = false;
        fs.latest_keyframe = None;
        fs.keyframe_seq = 0;
        drop(fs);
        self.h264_broadcaster.notify_config_changed();
        self.broadcast_json(&serde_json::json!({"type": "status", "data": self.get_status()}));
    }

    pub fn set_quality(&self, q: String) {
        *self.quality.write().unwrap_or_else(|e| e.into_inner()) = q;
        self.keyframe_requested.store(true, Ordering::Relaxed);
        self.broadcast_json(&serde_json::json!({"type": "status", "data": self.get_status()}));
    }

    pub fn get_usb_video_profile(&self) -> String {
        self.usb_video_profile.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn set_usb_video_profile(&self, profile: String) {
        *self.usb_video_profile.write().unwrap_or_else(|e| e.into_inner()) = profile;
        self.video_profile_gen.fetch_add(1, Ordering::Relaxed);
        self.h264_broadcaster.notify_config_changed();
        self.broadcast_json(&serde_json::json!({"type": "status", "data": self.get_status()}));
    }

    pub fn get_media_thumbnail(&self) -> MediaThumbnail {
        self.media_thumb.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn current_session_token(&self) -> String {
        self.session_token.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn set_pin(&self, new_pin: String) {
        let new_token = compute_session_token(&self.auth_salt, &new_pin);
        *self.pin.write().unwrap_or_else(|e| e.into_inner()) = new_pin;
        *self.session_token.write().unwrap_or_else(|e| e.into_inner()) = new_token;
        if let Ok(mut map) = self.auth_failures.lock() {
            map.clear();
        }
        self.broadcast_json(&serde_json::json!({"type": "auth_revoked"}));
    }

    fn check_rate_limit(&self, ip: IpAddr) -> Option<u64> {
        let mut map = self.auth_failures.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((fails, since)) = map.get(&ip).copied() {
            let elapsed = since.elapsed();
            if elapsed >= Duration::from_secs(30) {
                map.remove(&ip);
                return None;
            }
            if fails >= 5 {
                let rem = 30u64.saturating_sub(elapsed.as_secs()).max(1);
                return Some(rem);
            }
        }
        None
    }

    fn record_auth_failure(&self, ip: IpAddr) -> u32 {
        const MAX_AUTH_FAILURE_ENTRIES: usize = 2048;
        const WINDOW: Duration = Duration::from_secs(30);
        let mut map = self.auth_failures.lock().unwrap_or_else(|e| e.into_inner());
        if !map.contains_key(&ip) && map.len() >= MAX_AUTH_FAILURE_ENTRIES {
            map.retain(|_, (_, since)| since.elapsed() < WINDOW);
            if map.len() >= MAX_AUTH_FAILURE_ENTRIES {
                if let Some(oldest_ip) = map
                    .iter()
                    .min_by_key(|(_, (_, since))| *since)
                    .map(|(k, _)| *k)
                {
                    map.remove(&oldest_ip);
                }
            }
        }
        let entry = map.entry(ip).or_insert((0, Instant::now()));
        if entry.1.elapsed() >= WINDOW {
            entry.0 = 0;
            entry.1 = Instant::now();
        }
        entry.0 = entry.0.saturating_add(1);
        5u32.saturating_sub(entry.0)
    }

    fn clear_auth_failure(&self, ip: IpAddr) {
        if let Ok(mut map) = self.auth_failures.lock() {
            map.remove(&ip);
        }
    }

    pub fn set_ui_config(&self, ui: MobileUiConfig) {
        *self.ui_config.write().unwrap_or_else(|e| e.into_inner()) = ui.clone();
        self.ui_config_rev.fetch_add(1, Ordering::Relaxed);
        self.broadcast_json(&serde_json::json!({"type": "ui_config", "data": ui}));
    }

    pub fn ui_config_rev(&self) -> u64 {
        self.ui_config_rev.load(Ordering::Relaxed)
    }

    pub fn get_ui_config(&self) -> MobileUiConfig {
        self.ui_config.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn get_telemetry(&self) -> SystemTelemetry {
        self.telemetry.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn get_usb_status(&self) -> UsbStatus {
        self.usb_mgr.get_status()
    }

    pub fn get_adb_status(&self) -> AdbStatus {
        self.adb_status.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn get_vdd_health(&self) -> VddHealth {
        self.vdd_health.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn refresh_vdd_health(&self) -> VddHealth {
        let h = check_vdd_health();
        *self.vdd_health.write().unwrap_or_else(|e| e.into_inner()) = h.clone();
        self.refresh_vdd_display_state();
        h
    }

    pub fn get_vdd_display_state(&self) -> Option<VddDisplayState> {
        *self.vdd_display_state.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn refresh_vdd_display_state(&self) -> Option<VddDisplayState> {
        let st = get_vdd_display_state();
        *self.vdd_display_state.write().unwrap_or_else(|e| e.into_inner()) = st;
        st
    }

    pub fn verify_lan_pin(&self, ip: IpAddr, candidate_pin: &str) -> bool {
        if self.check_rate_limit(ip).is_some() {
            return false;
        }
        let expected = self.pin.read().unwrap_or_else(|e| e.into_inner()).clone();
        if ct_eq(candidate_pin.trim(), &expected) {
            self.clear_auth_failure(ip);
            true
        } else {
            let _ = self.record_auth_failure(ip);
            false
        }
    }

    pub fn is_native_video_active(&self) -> bool {
        self.native_video_active.load(Ordering::Relaxed) > 0
    }

    pub fn acquire_native_video(self: &Arc<Self>) -> NativeVideoGuard {
        self.native_video_active.fetch_add(1, Ordering::Relaxed);
        self.wake_idle();
        NativeVideoGuard {
            engine: Arc::clone(self),
        }
    }

    pub fn is_gui_visible(&self) -> bool {
        self.gui_visible.load(Ordering::Relaxed)
    }

    pub fn is_active(&self) -> bool {
        self.gui_visible.load(Ordering::Relaxed)
            || self.active_clients.load(Ordering::Relaxed) > 0
            || self.is_native_video_active()
    }

    pub fn wake_idle(&self) {
        let (lock, cv) = &*self.idle_wake;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        *g = g.wrapping_add(1);
        cv.notify_all();
    }

    pub fn request_stop(&self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        self.wake_idle();
        self.frame_notify.notify_waiters();
        self.h264_broadcaster.wake_worker();
    }

    pub fn request_keyframe(&self) {
        self.keyframe_requested.store(true, Ordering::Relaxed);
    }

    pub fn set_external_fps(&self, fps: f32) {
        let mut was_zero = false;
        if let Ok(mut fs) = self.frames.write() {
            was_zero = fs.capture_fps == 0.0;
            fs.capture_fps = fps;
        }
        if was_zero && fps > 0.0 {
            self.wake_idle();
        }
    }

    pub fn set_video_engine(&self, label: &str) {
        if let Ok(mut ve) = self.video_engine.write() {
            ve.clear();
            ve.push_str(label);
        }
    }

    pub fn set_last_video_error(&self, err: &str) {
        if let Ok(mut le) = self.last_video_error.write() {
            le.clear();
            le.push_str(err);
        }
    }

    pub fn get_status(&self) -> EngineStatus {
        let mons = self.monitors_cache.read().unwrap_or_else(|e| e.into_inner()).clone();
        let idx = if mons.is_empty() {
            0
        } else {
            self.monitor_index.load(Ordering::Relaxed).min(mons.len() - 1)
        };
        let fps = self.frames.read().unwrap_or_else(|e| e.into_inner()).capture_fps;
        let video_engine = self.video_engine.read().unwrap_or_else(|e| e.into_inner()).clone();
        let last_video_error = self.last_video_error.read().unwrap_or_else(|e| e.into_inner()).clone();
        EngineStatus {
            count: mons.len(),
            monitor: idx,
            quality: self.quality.read().unwrap_or_else(|e| e.into_inner()).clone(),
            usb_video_profile: self.usb_video_profile.read().unwrap_or_else(|e| e.into_inner()).clone(),
            capture_fps: fps,
            video_engine,
            last_video_error,
            clients: self.active_clients.load(Ordering::Relaxed),
            touch_ready: true,
            screens: mons,
            adb: self.get_adb_status(),
        }
    }

    pub fn sync_audio_telemetry(
        &self,
        master_vol: u8,
        master_muted: bool,
        mic_muted: bool,
        mic_available: bool,
    ) {
        let updated = {
            let mut tele = self.telemetry.write().unwrap_or_else(|e| e.into_inner());
            tele.vol = master_vol;
            tele.muted = master_muted;
            tele.mic_muted = mic_muted;
            tele.mic_available = mic_available;
            tele.clone()
        };
        if self.active_clients.load(Ordering::Relaxed) > 0 {
            self.broadcast_json(&serde_json::json!({"type": "telemetry", "data": updated}));
        }
    }

    pub fn sync_system_control_telemetry(&self) {
        let caff = self.caffeine_enabled.load(Ordering::Relaxed);
        let vdd_on = self
            .vdd_display_state
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .map(|s| s.attached)
            .unwrap_or(false);
        let updated = {
            let mut tele = self.telemetry.write().unwrap_or_else(|e| e.into_inner());
            tele.caffeine = caff;
            tele.vdd_enabled = vdd_on;
            tele.clone()
        };
        if self.active_clients.load(Ordering::Relaxed) > 0 {
            self.broadcast_json(&serde_json::json!({"type": "telemetry", "data": updated}));
        }
    }

    pub fn set_caffeine(&self, enable: bool) -> bool {
        self.caffeine_enabled.store(enable, Ordering::Relaxed);
        if let Ok(guard) = self.input_tx.lock() {
            if let Some(tx) = guard.as_ref() {
                let _ = tx.send(InputJob::SetCaffeine(enable));
            }
        }
        self.sync_system_control_telemetry();
        enable
    }

    pub fn toggle_vdd_display(&self, target_on: Option<bool>) -> (bool, String) {
        let Some(cur) = self.refresh_vdd_display_state() else {
            return (false, "Chưa phát hiện driver Màn 3 ảo (VDD).".to_string());
        };
        let want_on = target_on.unwrap_or(!cur.attached);
        let root = app_root_dir();
        let mut cfg = load_or_create_config(&root);
        if !want_on {
            match detach_vdd_display() {
                Ok(prev) => {
                    if prev.width >= 1280 && prev.height >= 900 {
                        cfg.vdd_saved_x = prev.pos_x;
                        cfg.vdd_saved_y = prev.pos_y;
                        cfg.vdd_saved_w = prev.width;
                        cfg.vdd_saved_h = prev.height;
                        save_config(&root, &cfg);
                    }
                    std::thread::sleep(Duration::from_millis(120));
                    self.refresh_monitors();
                    self.refresh_vdd_display_state();
                    self.sync_system_control_telemetry();
                    self.broadcast_json(&serde_json::json!({"type": "status", "data": self.get_status()}));
                    (false, "Đã tắt Màn 3 ảo (gọn còn 2 màn hình).".to_string())
                }
                Err(e) => (cur.attached, format!("Không thể tắt Màn 3 ảo: {}", e)),
            }
        } else {
            match attach_vdd_display(
                cfg.vdd_saved_x,
                cfg.vdd_saved_y,
                cfg.vdd_saved_w,
                cfg.vdd_saved_h,
            ) {
                Ok(msg) => {
                    std::thread::sleep(Duration::from_millis(200));
                    let _ = ensure_vdd_display_60hz();
                    let mons = self.refresh_monitors();
                    if mons.len() >= 3 {
                        let m3 = mons.len() - 1;
                        self.set_monitor(m3);
                    }
                    self.refresh_vdd_display_state();
                    self.sync_system_control_telemetry();
                    self.broadcast_json(&serde_json::json!({"type": "status", "data": self.get_status()}));
                    (true, msg)
                }
                Err(e) => (cur.attached, format!("Không thể bật Màn 3 ảo: {}", e)),
            }
        }
    }

    pub fn run_macro(&self, steps_raw: &str) {
        let mut total_wait_ms: u64 = 0;
        for (idx, part) in steps_raw.split(';').enumerate() {
            if idx >= 12 {
                break;
            }
            let step = part.trim();
            if step.is_empty() || step.starts_with("macro:") {
                continue;
            }
            if let Some(ms_str) = step.strip_prefix("wait:") {
                if let Ok(ms) = ms_str.trim().parse::<u64>() {
                    let clamped = ms.min(2000).min(5000u64.saturating_sub(total_wait_ms));
                    if clamped > 0 {
                        std::thread::sleep(Duration::from_millis(clamped));
                        total_wait_ms = total_wait_ms.saturating_add(clamped);
                    }
                }
            } else {
                self.dispatch_deck_action(step);
            }
        }
    }

    pub fn dispatch_deck_action(&self, act: &str) {
        if act == "mic_mute" {
            let st = toggle_mic_mute();
            self.sync_audio_telemetry(st.master_vol, st.master_muted, st.mic_muted, st.mic_available);
            return;
        }
        if act == "vdd:toggle" {
            let _ = self.toggle_vdd_display(None);
            return;
        }
        if act == "vdd:on" {
            let _ = self.toggle_vdd_display(Some(true));
            return;
        }
        if act == "vdd:off" {
            let _ = self.toggle_vdd_display(Some(false));
            return;
        }
        if let Some(txt) = act.strip_prefix("text:") {
            if !txt.is_empty() {
                let mon = self
                    .active_monitor()
                    .map(|(m, _, _)| m)
                    .unwrap_or(MonitorDesc {
                        index: 0,
                        x: 0,
                        y: 0,
                        width: 1920,
                        height: 1080,
                        primary: true,
                    });
                handle_touch_input(&mon, &serde_json::json!({"type": "text", "text": txt}));
            }
            return;
        }
        if let Some(steps) = act.strip_prefix("macro:") {
            self.run_macro(steps);
            return;
        }
        if is_media_action(act) {
            let sent = {
                let guard = self.media_cmd_tx.read().unwrap_or_else(|e| e.into_inner());
                if let Some(tx) = guard.as_ref() {
                    let (reply_tx, reply_rx) = std::sync::mpsc::sync_channel(1);
                    if tx
                        .send(MediaCmd {
                            action: act.to_string(),
                            reply: reply_tx,
                        })
                        .is_ok()
                    {
                        self.wake_idle();
                        Some(reply_rx)
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some(reply_rx) = sent {
                if reply_rx.recv_timeout(Duration::from_millis(450)).unwrap_or(false) {
                    return;
                }
            } else if execute_media_command(act) {
                return;
            }
        }
        if act.trim().starts_with("open:") && !is_allowed_remote_open(act, &self.get_ui_config()) {
            return;
        }
        handle_deck_action(act);
    }

    pub fn spawn_telemetry_thread(self: &Arc<Self>) -> std::thread::JoinHandle<()> {
        let eng = Arc::clone(self);
        std::thread::spawn(move || {
            let mut cpu = CpuSampler::new();
            let mut gpu = GpuSampler::new();
            let mut hist = TelemetryHistory::new();
            let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<MediaCmd>();
            *eng.media_cmd_tx.write().unwrap_or_else(|e| e.into_inner()) = Some(cmd_tx);
            let eng_act = Arc::clone(&eng);
            let media_watcher = MediaWatcher::spawn(
                Arc::clone(&eng.media_slot),
                Arc::clone(&eng.media_thumb),
                Arc::clone(&eng.idle_wake),
                Arc::new(move || eng_act.is_active()),
                cmd_rx,
            );
            let mut last_broadcast = Instant::now() - Duration::from_secs(10);
            let mut tick_count: u64 = 0;

            while !eng.stop_flag.load(Ordering::Relaxed) {
                // True 0.0% CPU sleep when hidden in system tray and 0 clients connected!
                if !eng.is_active() {
                    let (lock, cv) = &*eng.idle_wake;
                    let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
                    while !eng.stop_flag.load(Ordering::Relaxed) && !eng.is_active() {
                        g = cv.wait(g).unwrap_or_else(|e| e.into_inner());
                    }
                    drop(g);
                    if eng.stop_flag.load(Ordering::Relaxed) {
                        break;
                    }
                    // Refresh baseline after waking from idle
                    let _ = cpu.sample();
                    tick_count = 0;
                }

                let media = eng.media_slot.read().unwrap_or_else(|e| e.into_inner()).clone();
                let mut snap = read_system_snapshot(&mut cpu, &mut gpu, media);
                hist.push_and_fill(&mut snap);
                snap.caffeine = eng.caffeine_enabled.load(Ordering::Relaxed);
                snap.vdd_enabled = eng
                    .vdd_display_state
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .map(|s| s.attached)
                    .unwrap_or(false);
                let prev = eng.telemetry.read().unwrap_or_else(|e| e.into_inner()).clone();
                *eng.telemetry.write().unwrap_or_else(|e| e.into_inner()) = snap.clone();

                // Every ~3s (only while active): detect display hot-plug / wake-from-sleep.
                // NEVER spawn pnputil.exe in a 3s loop — only probe VDD health on actual display list changes!
                if tick_count.is_multiple_of(3) {
                    let fresh_mons = list_monitors();
                    let old_mons = eng.monitors_cache.read().unwrap_or_else(|e| e.into_inner()).clone();
                    if fresh_mons != old_mons {
                        *eng.monitors_cache.write().unwrap_or_else(|e| e.into_inner()) = fresh_mons.clone();
                        let pref = eng.preferred_monitor.load(Ordering::Relaxed);
                        if !fresh_mons.is_empty() {
                            // Auto-restore preferred monitor (e.g. Màn 3) as soon as it comes back online!
                            let target = if pref < fresh_mons.len() {
                                pref
                            } else {
                                fresh_mons.len() - 1
                            };
                            eng.monitor_index.store(target, Ordering::Relaxed);
                            eng.request_keyframe();
                        }
                        eng.refresh_vdd_health();
                        eng.broadcast_json(&serde_json::json!({"type": "status", "data": eng.get_status()}));
                    }
                }
                tick_count = tick_count.wrapping_add(1);

                if eng.active_clients.load(Ordering::Relaxed) > 0
                    && (snap != prev || last_broadcast.elapsed() >= Duration::from_secs(3))
                {
                    eng.broadcast_json(&serde_json::json!({"type": "telemetry", "data": snap}));
                    last_broadcast = Instant::now();
                }

                let (lock, cv) = &*eng.idle_wake;
                let g = lock.lock().unwrap_or_else(|e| e.into_inner());
                if !eng.stop_flag.load(Ordering::Relaxed) && eng.is_active() {
                    let _ = cv.wait_timeout(g, Duration::from_secs(1)).unwrap_or_else(|e| e.into_inner());
                }
            }

            media_watcher.stop();
            *eng.media_cmd_tx.write().unwrap_or_else(|e| e.into_inner()) = None;
        })
    }

    pub fn spawn_capture_thread(self: &Arc<Self>) -> std::thread::JoinHandle<()> {
        let eng = Arc::clone(self);
        std::thread::spawn(move || {
            let mut timer_guard: Option<HighResTimerGuard> = None;
            let mut capturer = GdiCapturer::new();
            let mut fps_frames: u32 = 0;
            let mut fps_window = Instant::now();

            while !eng.stop_flag.load(Ordering::Relaxed) {
                // Sleep at 0.0% CPU (and release 1ms Windows system timer!) whenever no WS JPEG video client
                // is active OR native USB H.264 is streaming!
                let ws_clients = eng.active_ws_video_clients.load(Ordering::Relaxed);
                let native_on = eng.is_native_video_active();
                if ws_clients == 0 || native_on {
                    if timer_guard.is_some() {
                        timer_guard = None;
                    }
                    if !native_on {
                        eng.frames.write().unwrap_or_else(|e| e.into_inner()).capture_fps = 0.0;
                    }
                    fps_frames = 0;
                    fps_window = Instant::now();

                    let (lock, cv) = &*eng.idle_wake;
                    let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
                    if ws_clients == 0 {
                        while !eng.stop_flag.load(Ordering::Relaxed)
                            && eng.active_ws_video_clients.load(Ordering::Relaxed) == 0
                        {
                            g = cv.wait(g).unwrap_or_else(|e| e.into_inner());
                        }
                    } else if !eng.stop_flag.load(Ordering::Relaxed) {
                        let _ = cv.wait_timeout(g, Duration::from_millis(250)).unwrap_or_else(|e| e.into_inner());
                    }
                    continue;
                }

                if timer_guard.is_none() {
                    timer_guard = Some(HighResTimerGuard::new());
                }

                let t0 = Instant::now();
                let q_name = eng.quality.read().unwrap_or_else(|e| e.into_inner()).clone();
                let preset = preset_for(&q_name);
                let target_dur = Duration::from_secs_f64(1.0 / preset.target_fps.max(1) as f64);

                if eng.keyframe_requested.swap(false, Ordering::Relaxed) {
                    capturer.request_keyframe();
                }

                if let Some((mon, _, _)) = eng.active_monitor() {
                    if let Some((pkt, is_sharp_keyframe)) = capturer.capture_smart_packet(&mon, preset) {
                        let is_full = is_sharp_keyframe || packet_is_full_frame(&pkt);
                        let shared_pkt = Bytes::from(pkt);
                        {
                            let mut fs = eng.frames.write().unwrap_or_else(|e| e.into_inner());
                            fs.seq = fs.seq.wrapping_add(1);
                            fs.latest_packet = Some(shared_pkt.clone());
                            fs.latest_is_full_frame = is_full;
                            // Only store crisp 4:4:4 keyframes / static snap-ins (never blurry motion_q Q=72 frames!)
                            if is_sharp_keyframe {
                                fs.latest_keyframe = Some(shared_pkt);
                                fs.keyframe_seq = fs.seq;
                            }
                        }
                        eng.frame_notify.notify_waiters();
                        fps_frames += 1;
                    }
                } else {
                    eng.refresh_monitors();
                    std::thread::sleep(Duration::from_millis(120));
                    continue;
                }

                let win_elapsed = fps_window.elapsed().as_secs_f32();
                if win_elapsed >= 1.0 {
                    eng.frames.write().unwrap_or_else(|e| e.into_inner()).capture_fps = (fps_frames as f32 / win_elapsed).round();
                    fps_frames = 0;
                    fps_window = Instant::now();
                }

                let spent = t0.elapsed();
                if spent < target_dur {
                    let rem = target_dur - spent;
                    if rem > Duration::from_millis(2) {
                        std::thread::sleep(rem - Duration::from_millis(1));
                    }
                    while t0.elapsed() < target_dur {
                        std::hint::spin_loop();
                    }
                }
            }
        })
    }
}

fn client_ip(addr: SocketAddr, headers: &HeaderMap) -> IpAddr {
    // Only trust reverse-proxy forwarding headers when the immediate TCP peer is loopback
    // (local cloudflared/ngrok tunnel). Direct LAN clients must not spoof X-Forwarded-For
    // to bypass PIN brute-force rate limiting.
    if addr.ip().is_loopback() {
        if let Some(ip) = headers
            .get("cf-connecting-ip")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.trim().parse::<IpAddr>().ok())
        {
            return ip;
        }
        if let Some(ip) = headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(',').next())
            .and_then(|s| s.trim().parse::<IpAddr>().ok())
        {
            return ip;
        }
    }
    addr.ip()
}

/// Constant-time byte comparison to prevent timing side-channels on PIN and session token checks.
pub fn ct_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let max_len = ab.len().max(bb.len());
    let mut diff = ab.len() ^ bb.len();
    for i in 0..max_len {
        let x = if i < ab.len() { ab[i] } else { 0 };
        let y = if i < bb.len() { bb[i] } else { 0 };
        diff |= (x ^ y) as usize;
    }
    diff == 0
}

fn is_https_request(headers: &HeaderMap) -> bool {
    if let Some(proto) = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
    {
        if proto.trim().eq_ignore_ascii_case("https") {
            return true;
        }
    }
    if let Some(cf_vis) = headers.get("cf-visitor").and_then(|v| v.to_str().ok()) {
        if cf_vis.to_ascii_lowercase().contains("https") {
            return true;
        }
    }
    false
}

pub fn make_session_cookie(token: &str, is_https: bool) -> String {
    if is_https {
        format!(
            "sd_session={}; Path=/; Max-Age=2592000; HttpOnly; SameSite=Lax; Secure",
            token
        )
    } else {
        format!(
            "sd_session={}; Path=/; Max-Age=2592000; HttpOnly; SameSite=Lax",
            token
        )
    }
}

fn make_expire_legacy_pin_cookie() -> &'static str {
    "ipad_pin=; Path=/; Max-Age=0; SameSite=Lax"
}

fn append_session_cookies(resp: &mut Response, token: &str, is_https: bool) {
    let sess = make_session_cookie(token, is_https);
    if let Ok(hv) = header::HeaderValue::from_str(&sess) {
        resp.headers_mut().append(header::SET_COOKIE, hv);
    }
    if let Ok(hv) = header::HeaderValue::from_str(make_expire_legacy_pin_cookie()) {
        resp.headers_mut().append(header::SET_COOKIE, hv);
    }
}

fn split_authority_host_port(authority: &str) -> Option<(String, Option<u16>)> {
    let a = authority.trim();
    if a.is_empty() || a.contains('@') || a.chars().any(|c| c.is_whitespace()) {
        return None;
    }
    if a.starts_with('[') {
        let close = a.find(']')?;
        let host = a[1..close].to_ascii_lowercase();
        if host.is_empty() {
            return None;
        }
        let rest = &a[close + 1..];
        if rest.is_empty() {
            return Some((host, None));
        }
        let port_str = rest.strip_prefix(':')?;
        let port = port_str.parse::<u16>().ok()?;
        return Some((host, Some(port)));
    }
    if let Some((h, p)) = a.rsplit_once(':') {
        if h.is_empty() || h.contains(':') {
            return None;
        }
        let port = p.parse::<u16>().ok()?;
        Some((h.to_ascii_lowercase(), Some(port)))
    } else {
        Some((a.to_ascii_lowercase(), None))
    }
}

fn is_loopback_host(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "::1")
}

/// Prevent Cross-Site WebSocket Hijacking (CSWSH) and cross-origin CSRF on mutating endpoints.
/// - Absent `Origin` header (native iOS/Android/curl) is allowed.
/// - Present `Origin` MUST be `http://` or `https://` matching the `Host` header case-insensitively
///   (exact host:port, default scheme port match, or loopback alias `localhost`/`127.0.0.1`/`[::1]` on the same port).
pub fn check_origin_safe(headers: &HeaderMap) -> bool {
    let Some(origin_hv) = headers.get(header::ORIGIN) else {
        if let Some(sfs) = headers.get("sec-fetch-site").and_then(|v| v.to_str().ok()) {
            if sfs.trim().eq_ignore_ascii_case("cross-site") {
                return false;
            }
        }
        return true;
    };
    let Ok(origin_raw) = origin_hv.to_str() else {
        return false;
    };
    let origin = origin_raw.trim();
    if origin.is_empty() || origin.eq_ignore_ascii_case("null") {
        return false;
    }
    let origin_lower = origin.to_ascii_lowercase();
    let (rest, origin_default_port) = if origin_lower.starts_with("https://") {
        (&origin[8..], 443u16)
    } else if origin_lower.starts_with("http://") {
        (&origin[7..], 80u16)
    } else {
        return false;
    };
    let origin_auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let Some((o_host, o_port_opt)) = split_authority_host_port(origin_auth) else {
        return false;
    };

    let Some(host_raw) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let host_auth = host_raw.trim();
    if origin_auth.eq_ignore_ascii_case(host_auth) {
        return true;
    }
    let Some((h_host, h_port_opt)) = split_authority_host_port(host_auth) else {
        return false;
    };

    let o_port = o_port_opt.unwrap_or(origin_default_port);
    let ports_match = match h_port_opt {
        Some(hp) => o_port == hp,
        None => o_port == origin_default_port,
    };
    if !ports_match {
        return false;
    }
    o_host == h_host || (is_loopback_host(&o_host) && is_loopback_host(&h_host))
}

fn is_builtin_safe_open_target(target_trimmed: &str) -> bool {
    matches!(
        target_trimmed.to_ascii_lowercase().as_str(),
        "explorer.exe"
            | "wt.exe"
            | "calc.exe"
            | "notepad.exe"
            | "ms-settings:"
            | "ms-settings:display"
            | "taskmgr.exe"
    )
}

fn action_contains_exact_open(configured_action: &str, open_canonical: &str) -> bool {
    let trimmed = configured_action.trim();
    if let Some(t) = trimmed.strip_prefix("open:") {
        let cand = format!("open:{}", t.trim());
        if cand.eq_ignore_ascii_case(open_canonical) {
            return true;
        }
    } else if let Some(steps) = trimmed.strip_prefix("macro:") {
        for step in steps.split(';').take(12) {
            if let Some(t) = step.trim().strip_prefix("open:") {
                let cand = format!("open:{}", t.trim());
                if cand.eq_ignore_ascii_case(open_canonical) {
                    return true;
                }
            }
        }
    }
    false
}

/// Validate whether an `open:<target>` deck action is safe to execute/store from remote HTTP/WS clients:
/// 1. Any valid `http://` / `https://` URL (or bare web domain normalizing to `https://`).
/// 2. Safe built-in Windows utilities (`explorer.exe`, `wt.exe`, `calc.exe`, `notepad.exe`, `ms-settings:`, `ms-settings:display`, `taskmgr.exe`).
/// 3. Any exact `open:<target>` ALREADY configured locally in the host's `ui_config` (`buttons` / `deck_pages`).
///
/// Blocks arbitrary remote `open:powershell.exe`, `open:cmd.exe`, or unconfigured executable injection!
pub fn is_allowed_remote_open(action: &str, ui_cfg: &MobileUiConfig) -> bool {
    let trimmed = action.trim();
    let Some(target_raw) = trimmed.strip_prefix("open:") else {
        return true;
    };
    let target = target_raw.trim();
    if target.is_empty() {
        return false;
    }
    if normalize_open_url(target).is_some() {
        return true;
    }
    if is_builtin_safe_open_target(target) {
        return true;
    }
    let canonical = format!("open:{}", target);
    for btn in &ui_cfg.buttons {
        if action_contains_exact_open(&btn.action, &canonical) {
            return true;
        }
    }
    for page in &ui_cfg.deck_pages {
        for btn in &page.buttons {
            if action_contains_exact_open(&btn.action, &canonical) {
                return true;
            }
        }
    }
    false
}

/// Validate any remote deck action (including every step inside `macro:`) against the `open:` security policy.
pub fn is_allowed_remote_action(action: &str, ui_cfg: &MobileUiConfig) -> bool {
    let trimmed = action.trim();
    if trimmed.starts_with("open:") {
        return is_allowed_remote_open(trimmed, ui_cfg);
    }
    if let Some(steps) = trimmed.strip_prefix("macro:") {
        for step in steps.split(';').take(12) {
            let st = step.trim();
            if st.starts_with("open:") && !is_allowed_remote_open(st, ui_cfg) {
                return false;
            }
        }
    }
    true
}

fn extract_auth_cookies<'a>(headers: &'a HeaderMap) -> (Option<&'a str>, Option<&'a str>) {
    let mut sd_session: Option<&'a str> = None;
    let mut legacy_pin: Option<&'a str> = None;
    if let Some(cookie_hdr) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
        for part in cookie_hdr.split(';') {
            let kv = part.trim();
            if let Some(val) = kv.strip_prefix("sd_session=") {
                if sd_session.is_none() {
                    sd_session = Some(val.trim());
                }
            } else if let Some(val) = kv.strip_prefix("ipad_pin=") {
                if legacy_pin.is_none() {
                    legacy_pin = Some(val.trim());
                }
            }
        }
    }
    (sd_session, legacy_pin)
}

fn check_auth(
    eng: &SharedEngine,
    addr: SocketAddr,
    headers: &HeaderMap,
    query: &HashMap<String, String>,
) -> bool {
    let ip = client_ip(addr, headers);
    let expected_pin = eng.pin.read().unwrap_or_else(|e| e.into_inner()).clone();
    let expected_tok = eng.current_session_token();
    let (sd_session, legacy_pin) = extract_auth_cookies(headers);

    // 1. Check opaque HttpOnly `sd_session` cookie first (constant-time, rate-limit enforced)
    if let Some(tok) = sd_session {
        if eng.check_rate_limit(ip).is_some() {
            return false;
        }
        if ct_eq(tok, &expected_tok) {
            eng.clear_auth_failure(ip);
            return true;
        }
    }

    // 2. Check `?pin=` query param (STRICTLY rate-limited: locks out IP after 5 failures!)
    if let Some(p) = query.get("pin") {
        if eng.check_rate_limit(ip).is_some() {
            return false;
        }
        if ct_eq(p.trim(), &expected_pin) {
            eng.clear_auth_failure(ip);
            return true;
        }
        eng.record_auth_failure(ip);
        return false;
    }

    // 3. Graceful legacy migration for `ipad_pin=` cookie (constant-time, records failures!)
    if let Some(lpin) = legacy_pin {
        if !lpin.is_empty() {
            if eng.check_rate_limit(ip).is_some() {
                return false;
            }
            if ct_eq(lpin, &expected_pin) {
                eng.clear_auth_failure(ip);
                return true;
            }
            eng.record_auth_failure(ip);
            return false;
        }
    }

    // 4. Direct local USB/loopback (not reverse-proxied) allows zero-PIN access
    addr.ip().is_loopback()
        && !headers.contains_key("cf-connecting-ip")
        && !headers.contains_key("x-forwarded-for")
}

pub fn build_router(engine: Arc<SharedEngine>) -> Router {
    Router::new()
        .route("/", get(route_index))
        .route("/icon.png", get(route_icon))
        .route("/manifest.json", get(route_manifest))
        .route("/api/auth", post(route_auth))
        .route("/api/status", get(route_status))
        .route("/api/ui-config", get(route_ui_config))
        .route("/api/telemetry", get(route_telemetry))
        .route("/api/audio/sessions", get(route_audio_sessions))
        .route("/api/audio/control", post(route_audio_control))
        .route("/api/clipboard", get(route_clipboard_get).post(route_clipboard_post))
        .route("/api/media/thumbnail", get(route_media_thumbnail))
        .route("/api/usb", get(route_usb))
        .route("/api/adb", get(route_adb))
        .route("/api/vdd", get(route_vdd))
        .route("/api/config", post(route_config))
        .route("/api/deck-pages", post(route_deck_pages_post))
        .route("/api/dashboard-style", post(route_dashboard_style_post))
        .route("/api/system/quick", post(route_system_quick))
        .route("/api/windows", get(route_windows_get))
        .route("/api/windows/action", post(route_windows_action))
        .route("/api/input", post(route_input))
        .route("/api/deck", post(route_deck))
        .route("/ws", get(route_ws))
        .route("/ws-h264", get(route_ws_h264))
        .with_state(engine)
}

#[derive(Deserialize)]
struct AuthReq {
    pin: String,
}

async fn route_auth(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<AuthReq>,
) -> Response {
    if !check_origin_safe(&headers) {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({"ok": false, "error": "origin_forbidden"})),
        )
            .into_response();
    }
    let ip = client_ip(addr, &headers);
    if let Some(retry_after) = eng.check_rate_limit(ip) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({
                "ok": false,
                "error": format!("Nhập sai quá nhiều lần. Vui lòng thử lại sau {} giây.", retry_after),
                "retry_after": retry_after
            })),
        )
            .into_response();
    }
    let expected = eng.pin.read().unwrap_or_else(|e| e.into_inner()).clone();
    if ct_eq(body.pin.trim(), &expected) {
        eng.clear_auth_failure(ip);
        let mut resp = Json(serde_json::json!({"ok": true})).into_response();
        let tok = eng.current_session_token();
        append_session_cookies(&mut resp, &tok, is_https_request(&headers));
        return resp;
    }
    let remaining = eng.record_auth_failure(ip);
    let err_msg = if remaining == 0 {
        "Nhập sai 5 lần liên tiếp. Tạm khóa 30 giây.".to_string()
    } else {
        format!("Mã PIN không đúng (còn {} lần thử).", remaining)
    };
    (
        StatusCode::FORBIDDEN,
        Json(serde_json::json!({
            "ok": false,
            "error": err_msg,
            "remaining": remaining
        })),
    )
        .into_response()
}

async fn route_index(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let ip = client_ip(addr, &headers);
    let expected = eng.pin.read().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(p) = query.get("pin") {
        if eng.check_rate_limit(ip).is_none() && ct_eq(p.trim(), &expected) {
            eng.clear_auth_failure(ip);
            let mut resp = Html(INDEX_HTML).into_response();
            let tok = eng.current_session_token();
            append_session_cookies(&mut resp, &tok, is_https_request(&headers));
            return resp;
        }
        eng.record_auth_failure(ip);
        return Html(LOGIN_HTML).into_response();
    }
    if !check_auth(&eng, addr, &headers, &query) {
        return Html(LOGIN_HTML).into_response();
    }
    let mut resp = Html(INDEX_HTML).into_response();
    // Gracefully migrate legacy `ipad_pin` cookies to opaque HttpOnly `sd_session`
    let (sd_session, legacy_pin) = extract_auth_cookies(&headers);
    if sd_session.is_none() && legacy_pin.map(|v| !v.is_empty()).unwrap_or(false) {
        let tok = eng.current_session_token();
        append_session_cookies(&mut resp, &tok, is_https_request(&headers));
    }
    resp
}

async fn route_icon() -> Response {
    (
        [(header::CONTENT_TYPE, "image/png"), (header::CACHE_CONTROL, "public, max-age=86400")],
        APP_ICON_PNG,
    )
        .into_response()
}

async fn route_manifest() -> Response {
    (
        [
            (header::CONTENT_TYPE, "application/manifest+json; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        MANIFEST_JSON,
    )
        .into_response()
}

async fn route_status(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !check_auth(&eng, addr, &headers, &query) {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({"ok": false, "error": "unauthorized"})),
        )
            .into_response();
    }
    Json(eng.get_status()).into_response()
}

async fn route_ui_config(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !check_auth(&eng, addr, &headers, &query) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({"ok": false}))).into_response();
    }
    Json(eng.get_ui_config()).into_response()
}

async fn route_telemetry(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !check_auth(&eng, addr, &headers, &query) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({"ok": false}))).into_response();
    }
    Json(eng.get_telemetry()).into_response()
}

async fn route_audio_sessions(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !check_auth(&eng, addr, &headers, &query) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({"ok": false}))).into_response();
    }
    let snap = tokio::task::spawn_blocking(list_audio_mixer)
        .await
        .unwrap_or_default();
    eng.sync_audio_telemetry(
        snap.master_vol,
        snap.master_muted,
        snap.mic_muted,
        snap.mic_available,
    );
    Json(snap).into_response()
}

async fn route_audio_control(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<AudioControlReq>,
) -> Response {
    if !check_origin_safe(&headers) || !check_auth(&eng, addr, &headers, &query) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({"ok": false}))).into_response();
    }
    let snap = tokio::task::spawn_blocking(move || apply_audio_control(body))
        .await
        .unwrap_or_default();
    eng.sync_audio_telemetry(
        snap.master_vol,
        snap.master_muted,
        snap.mic_muted,
        snap.mic_available,
    );
    Json(snap).into_response()
}

#[derive(Deserialize)]
struct ClipboardPostReq {
    text: String,
    #[serde(default)]
    paste: bool,
    #[serde(default)]
    open_url: bool,
}

async fn route_clipboard_get(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !check_auth(&eng, addr, &headers, &query) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({"ok": false}))).into_response();
    }
    let snap = tokio::task::spawn_blocking(get_clipboard_snapshot)
        .await
        .unwrap_or_default();
    Json(snap).into_response()
}

async fn route_clipboard_post(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<ClipboardPostReq>,
) -> Response {
    if !check_origin_safe(&headers) || !check_auth(&eng, addr, &headers, &query) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({"ok": false}))).into_response();
    }
    let text_for_clip = body.text.clone();
    let res = tokio::task::spawn_blocking(move || set_clipboard_text(&text_for_clip))
        .await
        .unwrap_or_else(|_| Err("Clipboard task lỗi.".to_string()));
    let snap = match res {
        Ok(s) => s,
        Err(msg) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"ok": false, "error": msg})),
            )
                .into_response();
        }
    };

    let mut pasted = false;
    if body.paste {
        eng.enqueue_deck("paste".to_string());
        pasted = true;
    }

    let mut opened_url = false;
    if body.open_url {
        let trimmed = body.text.trim().to_string();
        if is_valid_http_url(&trimmed) {
            let _ = tokio::task::spawn_blocking(move || {
                shell_execute("open", &trimmed, "", "");
            })
            .await;
            opened_url = true;
        }
    }

    Json(serde_json::json!({
        "ok": true,
        "seq": snap.seq,
        "current": snap.current,
        "history": snap.history,
        "pasted": pasted,
        "opened_url": opened_url
    }))
    .into_response()
}

async fn route_media_thumbnail(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !check_auth(&eng, addr, &headers, &query) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let thumb = eng.get_media_thumbnail();
    let is_bg = query.get("bg").map(|s| s == "1").unwrap_or(false);
    let data = if is_bg && !thumb.bg_bytes.is_empty() {
        thumb.bg_bytes
    } else {
        thumb.bytes
    };
    if data.is_empty() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let etag = format!("\"sd-thumb-v3-{}-{}\"", thumb.rev, if is_bg { "bg" } else { "fg" });
    let cache_ctrl = if query.contains_key("rev") {
        "private, max-age=31536000, immutable"
    } else {
        "private, max-age=300"
    };
    if let Some(inm) = headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) {
        if inm.trim() == etag {
            let mut resp = StatusCode::NOT_MODIFIED.into_response();
            if let Ok(hv) = header::HeaderValue::from_str(&etag) {
                resp.headers_mut().insert(header::ETAG, hv);
            }
            resp.headers_mut().insert(
                header::CACHE_CONTROL,
                header::HeaderValue::from_static(cache_ctrl),
            );
            return resp;
        }
    }
    let ctype = if thumb.content_type.is_empty() {
        "image/jpeg".to_string()
    } else {
        thumb.content_type
    };
    let mut resp = data.into_response();
    if let Ok(hv) = header::HeaderValue::from_str(&ctype) {
        resp.headers_mut().insert(header::CONTENT_TYPE, hv);
    }
    if let Ok(hv) = header::HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, hv);
    }
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static(cache_ctrl),
    );
    resp
}

async fn route_usb(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !check_auth(&eng, addr, &headers, &query) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({"ok": false}))).into_response();
    }
    Json(eng.get_usb_status()).into_response()
}

async fn route_adb(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !check_auth(&eng, addr, &headers, &query) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({"ok": false}))).into_response();
    }
    Json(eng.get_adb_status()).into_response()
}

async fn route_vdd(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !check_auth(&eng, addr, &headers, &query) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({"ok": false}))).into_response();
    }
    Json(eng.get_vdd_health()).into_response()
}

async fn route_config(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !check_origin_safe(&headers) || !check_auth(&eng, addr, &headers, &query) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({"ok": false}))).into_response();
    }
    if let Some(m) = query.get("monitor").and_then(|s| s.parse::<usize>().ok()) {
        eng.set_monitor(m);
    }
    if let Some(q) = query.get("quality") {
        if matches!(q.as_str(), "hd" | "smart" | "fast" | "native") {
            eng.set_quality(q.clone());
        }
    }
    Json(serde_json::json!({"ok": true, "status": eng.get_status()})).into_response()
}

async fn route_input(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<serde_json::Value>,
) -> Response {
    if !check_origin_safe(&headers) || !check_auth(&eng, addr, &headers, &query) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({"ok": false}))).into_response();
    }
    let mon = eng
        .active_monitor()
        .map(|(m, _, _)| m)
        .unwrap_or(MonitorDesc {
            index: 0,
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            primary: true,
        });
    eng.enqueue_touch(mon, body);
    Json(serde_json::json!({"ok": true})).into_response()
}

#[derive(Deserialize)]
struct DeckReq {
    action: String,
}

#[derive(Deserialize)]
struct DeckPagesReq {
    pages: Vec<DeckPage>,
}

#[derive(Deserialize)]
struct DashboardStyleReq {
    #[serde(default)]
    theme: Option<String>,
    #[serde(default)]
    layout: Option<String>,
    #[serde(default)]
    clock_style: Option<String>,
    #[serde(default)]
    show_media_backdrop: Option<bool>,
    #[serde(default)]
    show_media_timeline: Option<bool>,
    #[serde(default)]
    show_quick_dock: Option<bool>,
    #[serde(default)]
    pinned_indices: Option<Vec<usize>>,
}

async fn route_deck_pages_post(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<DeckPagesReq>,
) -> Response {
    if !check_origin_safe(&headers) || !check_auth(&eng, addr, &headers, &query) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({"ok": false}))).into_response();
    }
    if body.pages.is_empty() || body.pages.len() > 8 {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"ok": false, "error": "Số trang phải từ 1 đến 8."})),
        )
            .into_response();
    }
    let pages = body.pages;
    let res = tokio::task::spawn_blocking(move || -> Result<MobileUiConfig, &'static str> {
        let root = app_root_dir();
        let mut cfg = load_or_create_config(&root);
        let existing_ui = cfg.mobile_ui_config();
        for page in &pages {
            for btn in &page.buttons {
                if !is_allowed_remote_action(&btn.action, &existing_ui) {
                    return Err("Không cho phép thêm lệnh mở ứng dụng hệ thống mới từ xa.");
                }
            }
        }
        cfg.deck_pages = pages;
        cfg.normalize_deck_pages();
        save_config(&root, &cfg);
        Ok(cfg.mobile_ui_config())
    })
    .await;

    match res {
        Ok(Ok(ui)) => {
            eng.set_ui_config(ui.clone());
            Json(serde_json::json!({"ok": true, "ui_config": ui})).into_response()
        }
        Ok(Err(msg)) => (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({"ok": false, "error": msg})),
        )
            .into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"ok": false, "error": "Không lưu được danh sách trang."})),
        )
            .into_response(),
    }
}

async fn route_dashboard_style_post(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<DashboardStyleReq>,
) -> Response {
    if !check_origin_safe(&headers) || !check_auth(&eng, addr, &headers, &query) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({"ok": false}))).into_response();
    }
    let ui_cfg = tokio::task::spawn_blocking(move || {
        let root = app_root_dir();
        let mut cfg = load_or_create_config(&root);
        if let Some(t) = body.theme.as_deref() {
            if matches!(t, "obsidian" | "midnight" | "paper" | "matcha" | "sakura" | "cyber") {
                cfg.theme = t.to_string();
            }
        }
        if let Some(l) = body.layout.as_deref() {
            if matches!(l, "studio" | "media_focus" | "command") {
                cfg.dashboard.layout = l.to_string();
            }
        }
        if let Some(c) = body.clock_style.as_deref() {
            if matches!(c, "24h_sec" | "24h" | "12h") {
                cfg.dashboard.clock_style = c.to_string();
            }
        }
        if let Some(v) = body.show_media_backdrop {
            cfg.dashboard.show_media_backdrop = v;
        }
        if let Some(v) = body.show_media_timeline {
            cfg.dashboard.show_media_timeline = v;
        }
        if let Some(v) = body.show_quick_dock {
            cfg.dashboard.show_quick_dock = v;
        }
        if let Some(pins) = body.pinned_indices {
            let clean: Vec<usize> = pins.into_iter().filter(|&i| i < 16).take(8).collect();
            if !clean.is_empty() {
                cfg.dashboard.pinned_indices = clean;
            }
        }
        cfg.normalize_deck_pages();
        save_config(&root, &cfg);
        cfg.mobile_ui_config()
    })
    .await;

    match ui_cfg {
        Ok(ui) => {
            eng.set_ui_config(ui.clone());
            Json(serde_json::json!({"ok": true, "ui_config": ui})).into_response()
        }
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"ok": false, "error": "Không lưu được giao diện."})),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
struct SystemQuickReq {
    action: String,
}

#[derive(Deserialize)]
struct WindowActionReq {
    hwnd: isize,
    action: String,
    #[serde(default)]
    display_idx: Option<usize>,
}

async fn route_system_quick(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<SystemQuickReq>,
) -> Response {
    if !check_origin_safe(&headers) || !check_auth(&eng, addr, &headers, &query) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({"ok": false}))).into_response();
    }
    let act = body.action.trim().to_string();
    let (ok, message) = match act.as_str() {
        "lock" => {
            let res = tokio::task::spawn_blocking(lock_workstation).await.unwrap_or(false);
            (res, if res { "Đã khóa màn hình Windows." } else { "Không thể khóa màn hình." }.to_string())
        }
        "screen_off" => {
            let res = tokio::task::spawn_blocking(turn_off_monitors).await.unwrap_or(false);
            (res, if res { "Đã tắt màn hình PC." } else { "Không thể tắt màn hình." }.to_string())
        }
        "sleep" => {
            let res = tokio::task::spawn_blocking(sleep_pc).await.unwrap_or(false);
            (res, if res { "Đang đưa PC vào chế độ Ngủ (Sleep)..." } else { "Không thể đưa PC vào chế độ Ngủ." }.to_string())
        }
        "vdd_toggle" => {
            let eng_c = Arc::clone(&eng);
            let (on, msg) = tokio::task::spawn_blocking(move || eng_c.toggle_vdd_display(None))
                .await
                .unwrap_or((false, "Lỗi chuyển trạng thái Màn 3 ảo.".to_string()));
            let _ = on;
            (true, msg)
        }
        "caffeine_toggle" => {
            let next = !eng.caffeine_enabled.load(Ordering::Relaxed);
            eng.set_caffeine(next);
            (
                true,
                if next {
                    "Đã bật Chống ngủ (PC luôn thức)."
                } else {
                    "Đã tắt Chống ngủ (PC ngủ theo cài đặt Windows)."
                }
                .to_string(),
            )
        }
        _ => (false, "Hành động hệ thống không hợp lệ.".to_string()),
    };

    let caff = eng.caffeine_enabled.load(Ordering::Relaxed);
    let vdd_on = eng
        .get_vdd_display_state()
        .map(|s| s.attached)
        .unwrap_or(false);
    Json(serde_json::json!({
        "ok": ok,
        "caffeine": caff,
        "vdd_enabled": vdd_on,
        "message": message
    }))
    .into_response()
}

async fn route_windows_get(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !check_auth(&eng, addr, &headers, &query) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({"ok": false}))).into_response();
    }
    let eng_c = Arc::clone(&eng);
    let (windows, monitors, active_monitor) = tokio::task::spawn_blocking(move || {
        let mons = eng_c.refresh_monitors();
        let active = if mons.is_empty() {
            0
        } else {
            eng_c.monitor_index.load(Ordering::Relaxed).min(mons.len() - 1)
        };
        let wins = list_open_windows(&mons);
        (wins, mons, active)
    })
    .await
    .unwrap_or_else(|_| (Vec::new(), Vec::new(), 0));

    Json(serde_json::json!({
        "ok": true,
        "windows": windows,
        "monitors": monitors,
        "active_monitor": active_monitor
    }))
    .into_response()
}

async fn route_windows_action(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<WindowActionReq>,
) -> Response {
    if !check_origin_safe(&headers) || !check_auth(&eng, addr, &headers, &query) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({"ok": false}))).into_response();
    }
    let mons = eng.monitors_cache.read().unwrap_or_else(|e| e.into_inner()).clone();
    let ok = tokio::task::spawn_blocking(move || {
        perform_window_action(body.hwnd, &body.action, body.display_idx, &mons)
    })
    .await
    .unwrap_or(false);
    Json(serde_json::json!({"ok": ok})).into_response()
}

async fn route_deck(
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<DeckReq>,
) -> Response {
    if !check_origin_safe(&headers) || !check_auth(&eng, addr, &headers, &query) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({"ok": false}))).into_response();
    }
    if !is_allowed_remote_action(&body.action, &eng.get_ui_config()) {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({"ok": false, "error": "Lệnh open: này không được phép thực thi từ xa."})),
        )
            .into_response();
    }
    eng.enqueue_deck(body.action);
    Json(serde_json::json!({"ok": true})).into_response()
}

async fn route_ws(
    ws: WebSocketUpgrade,
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !check_origin_safe(&headers) || !check_auth(&eng, addr, &headers, &query) {
        return StatusCode::FORBIDDEN.into_response();
    }
    // USB / local clients have <2ms RTT: tight in-flight window prevents multi-frame queue lag!
    let is_local_usb = addr.ip().is_loopback()
        && !headers.contains_key("cf-connecting-ip")
        && !headers.contains_key("x-forwarded-for");
    // Deck-only / native H.264 clients pass ?video=0 to avoid waking GdiCapturer or sending a 200KB JPEG!
    let start_paused = query.get("video").map(|v| v == "0").unwrap_or(false);
    ws.on_upgrade(move |socket| handle_ws_client(socket, eng, is_local_usb, start_paused))
}

async fn handle_ws_client(
    socket: WebSocket,
    eng: Arc<SharedEngine>,
    is_local_usb: bool,
    start_paused: bool,
) {
    let prev_clients = eng.active_clients.fetch_add(1, Ordering::Relaxed);
    let prev_vid = if !start_paused {
        eng.active_ws_video_clients.fetch_add(1, Ordering::Relaxed)
    } else {
        1
    };
    if prev_clients == 0 || (!start_paused && prev_vid == 0) {
        eng.wake_idle();
    }
    if !start_paused {
        eng.request_keyframe();
    }

    let (mut ws_tx, mut ws_rx) = socket.split();
    let in_flight = Arc::new(AtomicUsize::new(0));
    let paused = Arc::new(AtomicBool::new(start_paused));
    let ack_notify = Arc::new(Notify::new());
    let resume_notify = Arc::new(Notify::new());
    let (direct_tx, mut direct_rx) = tokio::sync::mpsc::unbounded_channel::<(String, bool)>();
    let mut bcast_rx = eng.event_tx.subscribe();

    let _ = direct_tx.send((
        serde_json::json!({"type": "status", "data": eng.get_status()}).to_string(),
        !start_paused,
    ));
    let _ = direct_tx.send((
        serde_json::json!({"type": "ui_config", "data": eng.get_ui_config()}).to_string(),
        false,
    ));
    let _ = direct_tx.send((
        serde_json::json!({"type": "telemetry", "data": eng.get_telemetry()}).to_string(),
        false,
    ));

    let eng_recv = Arc::clone(&eng);
    let in_flight_recv = Arc::clone(&in_flight);
    let paused_recv = Arc::clone(&paused);
    let ack_recv = Arc::clone(&ack_notify);
    let resume_recv = Arc::clone(&resume_notify);

    let mut recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = ws_rx.next().await {
            if let Message::Text(txt) = msg {
                let s = txt.as_str();
                if s == "a" {
                    let prev = in_flight_recv.load(Ordering::Relaxed);
                    if prev > 0 {
                        in_flight_recv.fetch_sub(1, Ordering::Relaxed);
                    }
                    ack_recv.notify_one();
                    continue;
                }
                if s == "ping" || s.starts_with("ping:") {
                    let ts = s.strip_prefix("ping:").map(|v| v.to_string()).unwrap_or_else(|| {
                        SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .map(|d| d.as_millis().to_string())
                            .unwrap_or_else(|_| "0".to_string())
                    });
                    let _ = direct_tx.send((format!("pong:{}", ts), false));
                    continue;
                }
                if s == "p" {
                    if !paused_recv.swap(true, Ordering::Relaxed) {
                        let prev = eng_recv.active_ws_video_clients.load(Ordering::Relaxed);
                        if prev > 0 {
                            eng_recv.active_ws_video_clients.fetch_sub(1, Ordering::Relaxed);
                        }
                    }
                    continue;
                }
                if s == "r" {
                    if paused_recv.swap(false, Ordering::Relaxed)
                        && eng_recv.active_ws_video_clients.fetch_add(1, Ordering::Relaxed) == 0
                    {
                        eng_recv.wake_idle();
                    }
                    eng_recv.request_keyframe();
                    eng_recv.frame_notify.notify_waiters();
                    resume_recv.notify_one();
                    continue;
                }
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(s) {
                    match val.get("cmd").and_then(|v| v.as_str()).unwrap_or("") {
                        "input" => {
                            let mon = eng_recv
                                .active_monitor()
                                .map(|(m, _, _)| m)
                                .unwrap_or(MonitorDesc {
                                    index: 0,
                                    x: 0,
                                    y: 0,
                                    width: 1920,
                                    height: 1080,
                                    primary: true,
                                });
                            eng_recv.enqueue_touch(mon, val);
                        }
                        "deck" => {
                            if let Some(act) = val.get("action").and_then(|v| v.as_str()) {
                                if is_allowed_remote_action(act, &eng_recv.get_ui_config()) {
                                    eng_recv.enqueue_deck(act.to_string());
                                }
                            }
                        }
                        "config" => {
                            if let Some(m) = val.get("monitor").and_then(|v| v.as_u64()) {
                                eng_recv.set_monitor(m as usize);
                            }
                            if let Some(q) = val.get("quality").and_then(|v| v.as_str()) {
                                eng_recv.set_quality(q.to_string());
                            }
                            eng_recv.refresh_monitors();
                            eng_recv.request_keyframe();
                            let st = serde_json::json!({"type": "status", "data": eng_recv.get_status()}).to_string();
                            let _ = direct_tx.send((st, true));
                        }
                        "keyframe" => {
                            eng_recv.request_keyframe();
                            eng_recv.frame_notify.notify_waiters();
                        }
                        "status" => {
                            eng_recv.refresh_monitors();
                            let _ = direct_tx.send((
                                serde_json::json!({"type": "status", "data": eng_recv.get_status()}).to_string(),
                                false,
                            ));
                            let _ = direct_tx.send((
                                serde_json::json!({"type": "ui_config", "data": eng_recv.get_ui_config()}).to_string(),
                                false,
                            ));
                            let _ = direct_tx.send((
                                serde_json::json!({"type": "telemetry", "data": eng_recv.get_telemetry()}).to_string(),
                                false,
                            ));
                        }
                        _ => {}
                    }
                }
            } else if matches!(msg, Message::Close(_)) {
                break;
            }
        }
    });

    let eng_send = Arc::clone(&eng);
    let in_flight_send = Arc::clone(&in_flight);
    let paused_send = Arc::clone(&paused);
    let ack_send = Arc::clone(&ack_notify);
    let resume_send = Arc::clone(&resume_notify);

    let mut send_task = tokio::spawn(async move {
        // 2 frames in-flight on <2ms USB (zero queue bloat!); 4 frames on Wi-Fi/Cloudflare
        let max_in_flight: usize = if is_local_usb { 2 } else { 4 };
        let mut last_seq: u64 = 0;
        let mut sent_first = false;

        loop {
            while let Ok((txt, reset_key)) = direct_rx.try_recv() {
                if ws_tx.send(Message::Text(txt.into())).await.is_err() {
                    return;
                }
                if reset_key {
                    sent_first = false;
                }
            }

            loop {
                match bcast_rx.try_recv() {
                    Ok(txt) => {
                        let is_revoked = txt.contains("\"type\":\"auth_revoked\"");
                        let is_status = txt.contains("\"type\":\"status\"");
                        if is_revoked && !is_local_usb {
                            let _ = ws_tx.send(Message::Text(txt.into())).await;
                            let _ = ws_tx.send(Message::Close(None)).await;
                            return;
                        }
                        if ws_tx.send(Message::Text(txt.into())).await.is_err() {
                            return;
                        }
                        if is_status && !paused_send.load(Ordering::Relaxed) {
                            // Only force a keyframe resend if the cached crisp keyframe is actually newer
                            // (or cleared on monitor switch), preventing status broadcasts from flashing older frames!
                            let fs = eng_send.frames.read().unwrap_or_else(|e| e.into_inner());
                            if fs.latest_keyframe.is_none() || fs.keyframe_seq > last_seq {
                                sent_first = false;
                            }
                        }
                    }
                    Err(broadcast::error::TryRecvError::Lagged(_)) => continue,
                    Err(_) => break,
                }
            }

            if paused_send.load(Ordering::Relaxed) {
                tokio::select! {
                    maybe_direct = direct_rx.recv() => {
                        if let Some((txt, reset_key)) = maybe_direct {
                            if ws_tx.send(Message::Text(txt.into())).await.is_err() {
                                return;
                            }
                            if reset_key { sent_first = false; }
                        } else {
                            return;
                        }
                    }
                    bcast_res = bcast_rx.recv() => {
                        if let Ok(txt) = bcast_res {
                            if txt.contains("\"type\":\"auth_revoked\"") && !is_local_usb {
                                let _ = ws_tx.send(Message::Text(txt.into())).await;
                                let _ = ws_tx.send(Message::Close(None)).await;
                                return;
                            }
                            if ws_tx.send(Message::Text(txt.into())).await.is_err() {
                                return;
                            }
                        }
                    }
                    _ = resume_send.notified() => {
                        sent_first = false;
                    }
                }
                continue;
            }

            if in_flight_send.load(Ordering::Relaxed) >= max_in_flight {
                let _ = tokio::time::timeout(Duration::from_millis(300), ack_send.notified()).await;
                if in_flight_send.load(Ordering::Relaxed) >= max_in_flight {
                    in_flight_send.store(0, Ordering::Relaxed);
                }
            }

            let maybe_pkt: Option<(Bytes, u64)> = {
                let fs = eng_send.frames.read().unwrap_or_else(|e| e.into_inner());
                if !sent_first {
                    fs.latest_keyframe.clone().map(|p| (p, fs.keyframe_seq))
                } else if fs.seq != last_seq {
                    let skipped_delta = last_seq > 0
                        && fs.seq > last_seq.wrapping_add(1)
                        && !fs.latest_is_full_frame;
                    if skipped_delta {
                        if fs.keyframe_seq > last_seq {
                            fs.latest_keyframe.clone().map(|p| (p, fs.keyframe_seq))
                        } else {
                            // Request fresh crisp 4:4:4 keyframe on next tick so pixels never stay stale
                            eng_send.request_keyframe();
                            fs.latest_packet.clone().map(|p| (p, fs.seq))
                        }
                    } else {
                        fs.latest_packet.clone().map(|p| (p, fs.seq))
                    }
                } else {
                    None
                }
            };

            if let Some((pkt, seq)) = maybe_pkt {
                sent_first = true;
                last_seq = seq;
                in_flight_send.fetch_add(1, Ordering::Relaxed);
                if ws_tx.send(Message::Binary(pkt)).await.is_err() {
                    return;
                }
            } else {
                let _ = tokio::time::timeout(
                    Duration::from_millis(60),
                    eng_send.frame_notify.notified(),
                )
                .await;
            }
        }
    });

    tokio::select! {
        _ = &mut recv_task => { send_task.abort(); }
        _ = &mut send_task => { recv_task.abort(); }
    }

    eng.active_clients.fetch_sub(1, Ordering::Relaxed);
    if !paused.load(Ordering::Relaxed) {
        let prev = eng.active_ws_video_clients.load(Ordering::Relaxed);
        if prev > 0 {
            eng.active_ws_video_clients.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

async fn route_ws_h264(
    ws: WebSocketUpgrade,
    State(eng): State<Arc<SharedEngine>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if !check_origin_safe(&headers) || !check_auth(&eng, addr, &headers, &query) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if eng.h264_broadcaster.resolve_ffmpeg().is_none() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    let is_local_usb = addr.ip().is_loopback()
        && !headers.contains_key("cf-connecting-ip")
        && !headers.contains_key("x-forwarded-for");
    let is_wifi = !is_local_usb;
    let start_paused = query.get("paused").map(|v| v == "1").unwrap_or(false);
    ws.on_upgrade(move |socket| handle_ws_h264_client(socket, eng, is_local_usb, is_wifi, start_paused))
}

async fn handle_ws_h264_client(
    socket: WebSocket,
    eng: Arc<SharedEngine>,
    is_local_usb: bool,
    is_wifi: bool,
    start_paused: bool,
) {
    // Subscribes to the shared GPU H264Broadcaster (acquires NativeVideoGuard while active
    // so GdiCapturer sleeps at 0% CPU, and shares 1 hardware encoder with USB/Wi-Fi TCP clients!)
    let (sub_handle, mut bcast_rx, initial_cfg) =
        eng.h264_broadcaster
            .subscribe(&eng, is_wifi, true, 60, start_paused);
    let sub_handle = Arc::new(sub_handle);

    let (mut ws_tx, mut ws_rx) = socket.split();
    let paused = Arc::new(AtomicBool::new(start_paused));
    let awaiting_idr = Arc::new(AtomicBool::new(true));
    let resume_notify = Arc::new(Notify::new());
    let (ctrl_tx, mut ctrl_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let mut auth_rx = eng.event_tx.subscribe();

    let eng_recv = Arc::clone(&eng);
    let sub_recv = Arc::clone(&sub_handle);
    let paused_recv = Arc::clone(&paused);
    let await_idr_recv = Arc::clone(&awaiting_idr);
    let resume_recv = Arc::clone(&resume_notify);

    let mut recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = ws_rx.next().await {
            match msg {
                Message::Text(txt) => {
                    let s = txt.as_str().trim();
                    if s == "req_idr" {
                        await_idr_recv.store(true, Ordering::Relaxed);
                        eng_recv.h264_broadcaster.request_idr();
                        resume_recv.notify_one();
                    } else if s == "pause" {
                        paused_recv.store(true, Ordering::Relaxed);
                        sub_recv.set_paused(true);
                    } else if s == "resume" {
                        paused_recv.store(false, Ordering::Relaxed);
                        await_idr_recv.store(true, Ordering::Relaxed);
                        sub_recv.set_paused(false);
                        resume_recv.notify_one();
                    } else if let Some(mon_s) = s.strip_prefix("mon:") {
                        if let Ok(idx) = mon_s.trim().parse::<usize>() {
                            eng_recv.set_monitor(idx);
                        }
                    } else if let Some(prof_s) = s.strip_prefix("profile:") {
                        let p = prof_s.trim();
                        if matches!(p, "ultra_60" | "balanced_60" | "eco_30" | "pro_120") {
                            eng_recv.set_usb_video_profile(p.to_string());
                        }
                    } else if s == "ping" || s.starts_with("ping:") {
                        let ts = s
                            .strip_prefix("ping:")
                            .map(|v| v.to_string())
                            .unwrap_or_else(|| {
                                SystemTime::now()
                                    .duration_since(UNIX_EPOCH)
                                    .map(|d| d.as_millis().to_string())
                                    .unwrap_or_else(|_| "0".to_string())
                            });
                        let _ = ctrl_tx.send(format!("pong:{}", ts));
                    }
                }
                Message::Close(_) => break,
                _ => {}
            }
        }
    });

    let eng_send = Arc::clone(&eng);
    let paused_send = Arc::clone(&paused);
    let await_idr_send = Arc::clone(&awaiting_idr);
    let resume_send = Arc::clone(&resume_notify);

    let mut send_task = tokio::spawn(async move {
        let mut need_idr = true;

        // Immediately send cached PKT_CONFIG to newly-joined browser WebCodecs decoder
        if !start_paused {
            if let Some(cfg) = initial_cfg {
                if tokio::time::timeout(
                    Duration::from_secs(5),
                    ws_tx.send(Message::Binary(cfg.config_pkt)),
                )
                .await
                .is_err()
                {
                    return;
                }
            }
        }

        loop {
            if eng_send.stop_flag.load(Ordering::Relaxed) {
                break;
            }
            if await_idr_send.swap(false, Ordering::Relaxed) {
                need_idr = true;
            }

            tokio::select! {
                biased;

                maybe_txt = ctrl_rx.recv() => {
                    match maybe_txt {
                        Some(txt) => {
                            if tokio::time::timeout(
                                Duration::from_secs(5),
                                ws_tx.send(Message::Text(txt.into())),
                            )
                            .await
                            .is_err()
                            {
                                return;
                            }
                        }
                        None => return,
                    }
                }

                auth_ev = auth_rx.recv() => {
                    if let Ok(txt) = auth_ev {
                        if txt.contains("\"type\":\"auth_revoked\"") && !is_local_usb {
                            let _ = ws_tx.send(Message::Close(None)).await;
                            return;
                        }
                    }
                }

                _ = resume_send.notified() => {
                    // Drain stale pre-resume backlog, re-send cached config, and wait for IDR
                    loop {
                        match bcast_rx.try_recv() {
                            Ok(_) => {}
                            Err(broadcast::error::TryRecvError::Lagged(_)) => {}
                            Err(_) => break,
                        }
                    }
                    need_idr = true;
                    await_idr_send.store(false, Ordering::Relaxed);
                    if !paused_send.load(Ordering::Relaxed) {
                        if let Some(cfg) = eng_send.h264_broadcaster.latest_config() {
                            if tokio::time::timeout(
                                Duration::from_secs(5),
                                ws_tx.send(Message::Binary(cfg.config_pkt)),
                            )
                            .await
                            .is_err()
                            {
                                return;
                            }
                        }
                    }
                }

                ev_res = bcast_rx.recv() => {
                    match ev_res {
                        Ok(ev) => {
                            if paused_send.load(Ordering::Relaxed) {
                                continue;
                            }
                            // Drop stale frames safely when a slow browser lags behind (>10 frames)
                            // without stalling the shared broadcaster or native USB/Wi-Fi clients!
                            if bcast_rx.len() >= 10 {
                                let mut latest_cfg: Option<CachedH264Config> = None;
                                let mut latest_idr: Option<Bytes> = None;
                                if let H264Event::Config(c) = &*ev {
                                    latest_cfg = Some(c.clone());
                                } else if let H264Event::Au { is_keyframe: true, avcc } = &*ev {
                                    latest_idr = Some(avcc.clone());
                                }
                                loop {
                                    match bcast_rx.try_recv() {
                                        Ok(newer) => match &*newer {
                                            H264Event::Config(c) => latest_cfg = Some(c.clone()),
                                            H264Event::Au { is_keyframe: true, avcc } => {
                                                latest_idr = Some(avcc.clone());
                                            }
                                            _ => {}
                                        },
                                        Err(broadcast::error::TryRecvError::Lagged(_)) => continue,
                                        Err(_) => break,
                                    }
                                }
                                if let Some(c) = latest_cfg {
                                    if tokio::time::timeout(
                                        Duration::from_secs(5),
                                        ws_tx.send(Message::Binary(c.config_pkt)),
                                    )
                                    .await
                                    .is_err()
                                    {
                                        return;
                                    }
                                }
                                if let Some(idr_avcc) = latest_idr {
                                    need_idr = false;
                                    let pkt = encode_ws_h264_au(true, &idr_avcc);
                                    if tokio::time::timeout(
                                        Duration::from_secs(5),
                                        ws_tx.send(Message::Binary(pkt)),
                                    )
                                    .await
                                    .is_err()
                                    {
                                        return;
                                    }
                                } else {
                                    need_idr = true;
                                    eng_send.h264_broadcaster.request_idr();
                                }
                                continue;
                            }

                            if await_idr_send.swap(false, Ordering::Relaxed) {
                                need_idr = true;
                            }
                            match &*ev {
                                H264Event::Config(cfg) => {
                                    if tokio::time::timeout(
                                        Duration::from_secs(5),
                                        ws_tx.send(Message::Binary(cfg.config_pkt.clone())),
                                    )
                                    .await
                                    .is_err()
                                    {
                                        return;
                                    }
                                }
                                H264Event::Au { is_keyframe, avcc } => {
                                    if need_idr {
                                        if !*is_keyframe {
                                            continue;
                                        }
                                        need_idr = false;
                                    }
                                    let pkt = encode_ws_h264_au(*is_keyframe, avcc);
                                    if tokio::time::timeout(
                                        Duration::from_secs(5),
                                        ws_tx.send(Message::Binary(pkt)),
                                    )
                                    .await
                                    .is_err()
                                    {
                                        return;
                                    }
                                }
                                H264Event::MonInfo(_) => {}
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => {
                            if !paused_send.load(Ordering::Relaxed) {
                                need_idr = true;
                                eng_send.h264_broadcaster.request_idr();
                            }
                        }
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
            }
        }
    });

    tokio::select! {
        _ = &mut recv_task => { send_task.abort(); }
        _ = &mut send_task => { recv_task.abort(); }
    }
    drop(sub_handle);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DashboardConfig, DeckButton};

    fn headers_with(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.insert(
                header::HeaderName::from_bytes(k.as_bytes()).unwrap(),
                header::HeaderValue::from_str(v).unwrap(),
            );
        }
        h
    }

    fn dummy_ui_config() -> MobileUiConfig {
        MobileUiConfig {
            theme: "obsidian".to_string(),
            buttons: vec![DeckButton {
                label: "Custom App".into(),
                sub: "Local".into(),
                icon: "sparkle".into(),
                accent: "sys".into(),
                action: "open:D:\\Tools\\MyTrustedApp.exe".into(),
            }],
            deck_pages: vec![DeckPage {
                name: "Trang 1".into(),
                buttons: vec![DeckButton {
                    label: "Page App".into(),
                    sub: "Local".into(),
                    icon: "code".into(),
                    accent: "sys".into(),
                    action: "open:C:\\Program Files\\Editor\\editor.exe".into(),
                }],
            }],
            dashboard: DashboardConfig::default(),
        }
    }

    #[test]
    fn test_check_origin_safe() {
        // Missing Origin (native iOS/Android/curl) is allowed
        assert!(check_origin_safe(&headers_with(&[("host", "127.0.0.1:8585")])));
        // Exact match is allowed
        assert!(check_origin_safe(&headers_with(&[
            ("host", "127.0.0.1:8585"),
            ("origin", "http://127.0.0.1:8585"),
        ])));
        assert!(check_origin_safe(&headers_with(&[
            ("host", "stream.example.com"),
            ("origin", "https://stream.example.com"),
        ])));
        // Loopback alias on identical port is allowed
        assert!(check_origin_safe(&headers_with(&[
            ("host", "127.0.0.1:8585"),
            ("origin", "http://localhost:8585"),
        ])));
        // External CSWSH origins are rejected
        assert!(!check_origin_safe(&headers_with(&[
            ("host", "127.0.0.1:8585"),
            ("origin", "https://evil.com"),
        ])));
        assert!(!check_origin_safe(&headers_with(&[
            ("host", "127.0.0.1:8585"),
            ("origin", "http://localhost:3000"),
        ])));
        assert!(!check_origin_safe(&headers_with(&[
            ("host", "127.0.0.1:8585"),
            ("origin", "null"),
        ])));
        assert!(!check_origin_safe(&headers_with(&[
            ("host", "127.0.0.1:8585"),
            ("origin", "http://127.0.0.1@evil.com:8585"),
        ])));
        assert!(!check_origin_safe(&headers_with(&[
            ("host", "127.0.0.1:8585"),
            ("origin", "http://127.0.0.1.evil.com:8585"),
        ])));
        // Absent Origin with Sec-Fetch-Site: cross-site is rejected; same-origin/none allowed
        assert!(!check_origin_safe(&headers_with(&[
            ("host", "127.0.0.1:8585"),
            ("sec-fetch-site", "cross-site"),
        ])));
        assert!(check_origin_safe(&headers_with(&[
            ("host", "127.0.0.1:8585"),
            ("sec-fetch-site", "same-origin"),
        ])));
    }

    #[test]
    fn test_ct_eq_and_session_cookie_flags() {
        assert!(ct_eq("654321", "654321"));
        assert!(!ct_eq("654321", "654322"));
        assert!(!ct_eq("654321", "65432"));
        assert!(!ct_eq("", "1"));

        let c_http = make_session_cookie("abcdef0123456789", false);
        assert!(c_http.starts_with("sd_session=abcdef0123456789;"));
        assert!(c_http.contains("HttpOnly"));
        assert!(c_http.contains("SameSite=Lax"));
        assert!(!c_http.contains("; Secure"));

        let c_https = make_session_cookie("abcdef0123456789", true);
        assert!(c_https.contains("HttpOnly"));
        assert!(c_https.contains("SameSite=Lax"));
        assert!(c_https.contains("; Secure"));
    }

    #[test]
    fn test_check_auth_rate_limits_query_pin_and_verifies_session() {
        let eng = SharedEngine::new(
            "654321".to_string(),
            0,
            "hd".to_string(),
            "ultra_60".to_string(),
            dummy_ui_config(),
        );
        let lan_peer: SocketAddr = "192.168.1.77:51234".parse().unwrap();
        let empty_hdrs = HeaderMap::new();
        let mut bad_q = HashMap::new();
        bad_q.insert("pin".to_string(), "000000".to_string());
        let mut good_q = HashMap::new();
        good_q.insert("pin".to_string(), "654321".to_string());

        // 5 wrong ?pin= attempts trigger 30s lockout
        for _ in 0..5 {
            assert!(!check_auth(&eng, lan_peer, &empty_hdrs, &bad_q));
        }
        // 6th attempt even with the REAL PIN must now be denied by rate limiter!
        assert!(!check_auth(&eng, lan_peer, &empty_hdrs, &good_q));

        // Fresh LAN peer can authenticate via HttpOnly `sd_session` cookie
        let peer2: SocketAddr = "192.168.1.88:51234".parse().unwrap();
        let tok1 = eng.current_session_token();
        let cookie_hdr = headers_with(&[("cookie", &format!("sd_session={}", tok1))]);
        assert!(check_auth(&eng, peer2, &cookie_hdr, &HashMap::new()));

        // Rotating PIN immediately revokes the old session token and accepts the new token
        eng.set_pin("987654".to_string());
        let tok2 = eng.current_session_token();
        assert_ne!(tok1, tok2);
        assert!(!check_auth(&eng, peer2, &cookie_hdr, &HashMap::new()));
        let cookie_hdr2 = headers_with(&[("cookie", &format!("sd_session={}", tok2))]);
        assert!(check_auth(&eng, peer2, &cookie_hdr2, &HashMap::new()));

        // Direct loopback without ?pin= still works for USB/ADB zero-PIN flow
        let loopback_peer: SocketAddr = "127.0.0.1:40000".parse().unwrap();
        assert!(check_auth(&eng, loopback_peer, &empty_hdrs, &HashMap::new()));

        eng.request_stop();
    }

    #[test]
    fn test_client_ip_blocks_lan_xff_spoof_and_bounds_auth_failures() {
        let eng = SharedEngine::new(
            "654321".to_string(),
            0,
            "hd".to_string(),
            "ultra_60".to_string(),
            dummy_ui_config(),
        );
        let lan_peer: SocketAddr = "192.168.1.99:54321".parse().unwrap();
        let loopback_proxy: SocketAddr = "127.0.0.1:54321".parse().unwrap();

        // Direct LAN peer spoofing X-Forwarded-For / CF-Connecting-IP must still resolve to lan_peer
        let spoof_hdr = headers_with(&[
            ("x-forwarded-for", "10.0.0.1"),
            ("cf-connecting-ip", "203.0.113.5"),
        ]);
        assert_eq!(client_ip(lan_peer, &spoof_hdr), lan_peer.ip());

        // Rotating spoofed headers across 5 failed attempts still locks out the real LAN peer
        let mut bad_q = HashMap::new();
        bad_q.insert("pin".to_string(), "000000".to_string());
        let mut good_q = HashMap::new();
        good_q.insert("pin".to_string(), "654321".to_string());
        for i in 1..=5 {
            let fake_ip = format!("10.99.0.{}", i);
            let h = headers_with(&[("x-forwarded-for", &fake_ip)]);
            assert!(!check_auth(&eng, lan_peer, &h, &bad_q));
        }
        assert!(!check_auth(&eng, lan_peer, &HeaderMap::new(), &good_q));

        // Local loopback reverse proxy (cloudflared) still isolates rate-limits by real visitor IP
        let cf_visitor_a = headers_with(&[("cf-connecting-ip", "203.0.113.9")]);
        let cf_visitor_b = headers_with(&[("cf-connecting-ip", "203.0.113.10")]);
        assert_eq!(
            client_ip(loopback_proxy, &cf_visitor_a),
            "203.0.113.9".parse::<IpAddr>().unwrap()
        );
        for _ in 0..5 {
            assert!(!check_auth(&eng, loopback_proxy, &cf_visitor_a, &bad_q));
        }
        assert!(!check_auth(&eng, loopback_proxy, &cf_visitor_a, &good_q));
        assert!(check_auth(&eng, loopback_proxy, &cf_visitor_b, &good_q));

        // Recording failures from >2048 distinct IPs keeps auth_failures bounded at <= 2048
        for i in 0u32..2200u32 {
            let ip = IpAddr::V4(std::net::Ipv4Addr::new(
                10,
                ((i >> 16) & 0xff) as u8,
                ((i >> 8) & 0xff) as u8,
                (i & 0xff) as u8,
            ));
            eng.record_auth_failure(ip);
        }
        let len = eng.auth_failures.lock().unwrap().len();
        assert!(len <= 2048, "auth_failures exceeded cap: {}", len);

        eng.request_stop();
    }

    #[test]
    fn test_is_allowed_remote_open() {
        let ui = dummy_ui_config();

        // Blocks arbitrary executables, shells, scripts, and macro-wrapped open: injection
        assert!(!is_allowed_remote_open("open:powershell.exe", &ui));
        assert!(!is_allowed_remote_open("open:cmd.exe", &ui));
        assert!(!is_allowed_remote_open("open:C:\\Windows\\System32\\cmd.exe", &ui));
        assert!(!is_allowed_remote_open("open:evil.bat", &ui));
        assert!(!is_allowed_remote_open("open:script.ps1", &ui));
        assert!(!is_allowed_remote_open("open:file:///C:/Windows/System32/calc.exe", &ui));
        assert!(!is_allowed_remote_action("macro:copy;open:powershell.exe", &ui));

        // Allows valid HTTP/HTTPS URLs and bare web domains
        assert!(is_allowed_remote_open("open:https://youtube.com", &ui));
        assert!(is_allowed_remote_open("open:http://192.168.1.1:8080/dash", &ui));
        assert!(is_allowed_remote_open("open:github.com", &ui));

        // Allows safe built-in utilities
        assert!(is_allowed_remote_open("open:explorer.exe", &ui));
        assert!(is_allowed_remote_open("open:wt.exe", &ui));
        assert!(is_allowed_remote_open("open:calc.exe", &ui));
        assert!(is_allowed_remote_open("open:notepad.exe", &ui));
        assert!(is_allowed_remote_open("open:ms-settings:display", &ui));
        assert!(is_allowed_remote_open("open:taskmgr.exe", &ui));

        // Allows locally configured custom deck buttons, rejects unconfigured ones
        assert!(is_allowed_remote_open("open:D:\\Tools\\MyTrustedApp.exe", &ui));
        assert!(is_allowed_remote_open("open:C:\\Program Files\\Editor\\editor.exe", &ui));
        assert!(!is_allowed_remote_open("open:D:\\Tools\\OtherApp.exe", &ui));
        assert!(is_allowed_remote_action("macro:copy;wait:100;open:https://youtube.com", &ui));
    }
}
