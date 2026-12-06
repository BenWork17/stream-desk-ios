mod tab_buttons;
mod tab_connect;
mod tab_system;
mod tab_themes;

use crate::config::{
    get_hostname, get_lan_ip, load_or_create_config, save_config, AppConfig, NetMode,
};
use crate::server::{build_router, SharedEngine};
use crate::tray;
use crate::ui_theme::{apply_desktop_theme, circle_icon_btn, font_bold, font_mono_bold, font_semibold, install_studio_fonts, lerp_color, paint_bankdash_backdrop, paint_icon, paint_smooth_gradient_rect, paint_smooth_rect, palette_by_id, render_floating_toast, status_pill, text_bold, with_alpha, Icon, ThemePalette};
use crate::win_capture::{
    attach_vdd_display, detach_vdd_display, ensure_vdd_display_60hz,
    ensure_vdd_multi_device_resolutions, is_mpo_disabled, shell_execute, VddDisplayState,
};
use eframe::egui;
use qrcode::{Color as QrColor, QrCode};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const APP_VERSION_TAG: &str = concat!("v", env!("CARGO_PKG_VERSION"));
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const SPARKLINE_CAP: usize = 40;
const LOG_HISTORY_CAP: usize = 40;

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Connect,
    Themes,
    Buttons,
    System,
}

impl NavTab {
    fn index(self) -> usize {
        match self {
            NavTab::Connect => 0,
            NavTab::Themes => 1,
            NavTab::Buttons => 2,
            NavTab::System => 3,
        }
    }

    fn page_title(self) -> &'static str {
        match self {
            NavTab::Connect => "Tổng quan",
            NavTab::Themes => "Tùy biến iPad",
            NavTab::Buttons => "Bàn phím Deck",
            NavTab::System => "Hệ thống",
        }
    }
}


struct TunnelState {
    quick_url: String,
    ready: bool,
    log: String,
    history: VecDeque<String>,
}

struct ScreenshotStep {
    filename: &'static str,
    tab: NavTab,
    override_mode: Option<NetMode>,
    override_desktop_theme: Option<&'static str>,
    override_mobile_theme: Option<&'static str>,
    expand_logs: bool,
}

struct ScreenshotPlan {
    out_dir: PathBuf,
    steps: Vec<ScreenshotStep>,
    step_idx: usize,
    settle_frames: u32,
    step_started: Instant,
    waiting_event: bool,
    wait_frames: u32,
    saved_mode: NetMode,
    saved_theme: String,
    saved_desktop_theme: String,
    saved_sync: bool,
}

pub struct StreamDeskGui {
    root_dir: PathBuf,
    cfg: AppConfig,
    engine: Arc<SharedEngine>,
    rt: tokio::runtime::Runtime,
    server_shutdown: Option<tokio::sync::oneshot::Sender<()>>,
    net_video_stop: Arc<AtomicBool>,
    capture_thread: Option<std::thread::JoinHandle<()>>,
    telemetry_thread: Option<std::thread::JoinHandle<()>>,
    adb_thread: Option<std::thread::JoinHandle<()>>,
    tunnel_child: Option<Child>,
    tunnel_state: Arc<Mutex<TunnelState>>,
    is_running: bool,
    lan_ip: String,
    hostname: String,
    qr_texture: Option<egui::TextureHandle>,
    qr_cached_url: String,
    media_thumb_tex: Option<egui::TextureHandle>,
    media_thumb_cached_rev: u64,
    last_tele_sample: Instant,
    really_quit: Arc<AtomicBool>,
    active_tab: NavTab,
    last_internet_mode: NetMode,
    selected_deck_page: usize,
    selected_btn_idx: usize,
    btn_editor_mode: u8, // 0 = Web, 1 = Shortcut, 2 = App
    new_web_name: String,
    new_web_url: String,
    preview_page: usize, // 0 = Dashboard preview, 1 = Deck preview
    applied_visual_theme: String,
    synced_ui_rev: u64,
    vdd_display_state: Option<VddDisplayState>,
    mpo_disabled: bool,
    cpu_hist: VecDeque<f32>,
    ram_hist: VecDeque<f32>,
    gpu_hist: VecDeque<f32>,
    toast_msg: String,
    toast_since: Option<Instant>,
    toast_is_err: bool,
    show_logs_panel: bool,
    screenshot_plan: Option<ScreenshotPlan>,
}

impl StreamDeskGui {
    pub fn new_with_screenshot_dir(
        cc: &eframe::CreationContext<'_>,
        root_dir: PathBuf,
        screenshot_dir: Option<PathBuf>,
    ) -> Self {
        install_studio_fonts(&cc.egui_ctx);

        let is_qa_mode = screenshot_dir.is_some();
        let cfg = load_or_create_config(&root_dir);
        let ui_cfg = cfg.mobile_ui_config();
        let engine = SharedEngine::new(
            cfg.pin.clone(),
            cfg.monitor_index,
            cfg.quality.clone(),
            cfg.usb_video_profile.clone(),
            ui_cfg,
        );
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("Tokio runtime init failed");
        let really_quit = Arc::new(AtomicBool::new(false));
        if !is_qa_mode {
            let eng_tray = Arc::clone(&engine);
            tray::spawn_tray_icon(
                cc.egui_ctx.clone(),
                Arc::clone(&really_quit),
                Arc::clone(&engine.gui_visible),
                Arc::new(move || eng_tray.wake_idle()),
            );
        }

        let desktop_theme_id = if cfg.sync_desktop_theme {
            cfg.theme.clone()
        } else {
            cfg.desktop_theme.clone()
        };
        apply_desktop_theme(&cc.egui_ctx, &palette_by_id(&desktop_theme_id));

        let init_vdd_state = engine.get_vdd_display_state();
        let init_ui_rev = engine.ui_config_rev();
        let last_internet_mode = match cfg.mode {
            NetMode::CloudflareQuick | NetMode::CloudflareToken | NetMode::NgrokStatic => {
                cfg.mode.clone()
            }
            _ => NetMode::CloudflareQuick,
        };

        let mut init_history = VecDeque::with_capacity(LOG_HISTORY_CAP);
        init_history.push_back(
            concat!("Khởi động StreamDesk Studio v", env!("CARGO_PKG_VERSION"), " — Rust 4:4:4 Engine & WinRT GSMTC.").to_string(),
        );

        let mut cpu_hist = VecDeque::with_capacity(SPARKLINE_CAP);
        let mut ram_hist = VecDeque::with_capacity(SPARKLINE_CAP);
        let mut gpu_hist = VecDeque::with_capacity(SPARKLINE_CAP);
        if is_qa_mode {
            // Vivid BankDash sample telemetry series for QA visual verification
            for i in 0..SPARKLINE_CAP {
                let x = i as f32 * 0.34;
                cpu_hist.push_back((46.0 + x.sin() * 20.0 + (x * 1.8).cos() * 8.0).clamp(14.0, 88.0));
                ram_hist.push_back((58.0 + (x * 0.3).sin() * 4.5).clamp(32.0, 84.0));
                gpu_hist.push_back((32.0 + (x * 0.72).cos() * 16.0 + (x * 1.4).sin() * 7.0).clamp(10.0, 78.0));
            }
            init_history.push_back("HTTP/WS :8585 & Native H.264 :8587 đang lắng nghe.".to_string());
            init_history.push_back("Zero-Copy iGPU Capture sẵn sàng (ưu tiên DWM -7).".to_string());
            init_history.push_back("ADB Bridge & Apple usbmuxd giám sát thiết bị USB.".to_string());
        } else {
            let init_tele = engine.get_telemetry();
            for _ in 0..SPARKLINE_CAP {
                cpu_hist.push_back(init_tele.cpu_percent as f32);
                ram_hist.push_back(init_tele.ram_percent as f32);
                gpu_hist.push_back(init_tele.gpu_percent as f32);
            }
        }

        let screenshot_plan = screenshot_dir.map(|out_dir| {
            let _ = std::fs::create_dir_all(&out_dir);
            ScreenshotPlan {
                out_dir,
                steps: vec![
                    ScreenshotStep {
                        filename: "01_connect.png",
                        tab: NavTab::Connect,
                        override_mode: Some(NetMode::UsbLightning),
                        override_desktop_theme: Some("paper"),
                        override_mobile_theme: Some("paper"),
                        expand_logs: false,
                    },
                    ScreenshotStep {
                        filename: "01b_connect_qr.png",
                        tab: NavTab::Connect,
                        override_mode: Some(NetMode::LanMdns),
                        override_desktop_theme: Some("paper"),
                        override_mobile_theme: Some("paper"),
                        expand_logs: false,
                    },
                    ScreenshotStep {
                        filename: "02_themes.png",
                        tab: NavTab::Themes,
                        override_mode: None,
                        override_desktop_theme: Some("paper"),
                        override_mobile_theme: Some("paper"),
                        expand_logs: false,
                    },
                    ScreenshotStep {
                        filename: "03_buttons.png",
                        tab: NavTab::Buttons,
                        override_mode: None,
                        override_desktop_theme: Some("paper"),
                        override_mobile_theme: Some("paper"),
                        expand_logs: false,
                    },
                    ScreenshotStep {
                        filename: "04_system.png",
                        tab: NavTab::System,
                        override_mode: None,
                        override_desktop_theme: Some("paper"),
                        override_mobile_theme: Some("paper"),
                        expand_logs: true,
                    },
                    ScreenshotStep {
                        filename: "05_dark_obsidian.png",
                        tab: NavTab::Connect,
                        override_mode: Some(NetMode::UsbLightning),
                        override_desktop_theme: Some("obsidian"),
                        override_mobile_theme: Some("obsidian"),
                        expand_logs: false,
                    },
                ],
                step_idx: 0,
                settle_frames: 0,
                step_started: Instant::now(),
                waiting_event: false,
                wait_frames: 0,
                saved_mode: cfg.mode.clone(),
                saved_theme: cfg.theme.clone(),
                saved_desktop_theme: cfg.desktop_theme.clone(),
                saved_sync: cfg.sync_desktop_theme,
            }
        });

        let mut app = Self {
            root_dir,
            cfg,
            engine,
            rt,
            server_shutdown: None,
            net_video_stop: Arc::new(AtomicBool::new(false)),
            capture_thread: None,
            telemetry_thread: None,
            adb_thread: None,
            tunnel_child: None,
            tunnel_state: Arc::new(Mutex::new(TunnelState {
                quick_url: String::new(),
                ready: is_qa_mode,
                log: "Sẵn sàng kết nối — Rust 4:4:4 Engine & bộ đọc thông số laptop.".to_string(),
                history: init_history,
            })),
            is_running: is_qa_mode,
            lan_ip: get_lan_ip(),
            hostname: get_hostname(),
            qr_texture: None,
            qr_cached_url: String::new(),
            media_thumb_tex: None,
            media_thumb_cached_rev: 0,
            last_tele_sample: Instant::now(),
            really_quit,
            active_tab: NavTab::Connect,
            last_internet_mode,
            selected_deck_page: 0,
            selected_btn_idx: 0,
            btn_editor_mode: 1,
            new_web_name: String::new(),
            new_web_url: String::new(),
            preview_page: 0,
            applied_visual_theme: desktop_theme_id,
            synced_ui_rev: init_ui_rev,
            vdd_display_state: init_vdd_state,
            mpo_disabled: is_mpo_disabled(),
            cpu_hist,
            ram_hist,
            gpu_hist,
            toast_msg: String::new(),
            toast_since: None,
            toast_is_err: false,
            show_logs_panel: false,
            screenshot_plan,
        };

        if !is_qa_mode {
            let _ = ensure_vdd_multi_device_resolutions(&app.root_dir);
            let mut startup_note: Option<String> = None;
            if app.cfg.auto_toggle_vdd_with_app
                && app.vdd_display_state.map(|s| !s.attached).unwrap_or(false)
            {
                if let Ok(msg) = attach_vdd_display(
                    app.cfg.vdd_saved_x,
                    app.cfg.vdd_saved_y,
                    app.cfg.vdd_saved_w,
                    app.cfg.vdd_saved_h,
                ) {
                    std::thread::sleep(Duration::from_millis(200));
                    app.vdd_display_state = app.engine.refresh_vdd_display_state();
                    startup_note = Some(msg);
                }
            }
            let hz_msg = if app.cfg.usb_video_profile == "pro_120" {
                None
            } else {
                ensure_vdd_display_60hz()
            };
            app.vdd_display_state = app.engine.refresh_vdd_display_state();
            if let Some(st) = app.vdd_display_state {
                if st.attached && st.width >= 1280 && st.height >= 900 {
                    app.cfg.vdd_saved_x = st.pos_x;
                    app.cfg.vdd_saved_y = st.pos_y;
                    app.cfg.vdd_saved_w = st.width;
                    app.cfg.vdd_saved_h = st.height;
                    app.save_cfg();
                }
            }
            app.start_all();
            if let Some(m) = hz_msg.or(startup_note) {
                app.set_log(m);
            }
        } else {
            app.engine.refresh_monitors();
            app.vdd_display_state = app.engine.refresh_vdd_display_state();
        }
        app
    }

    fn is_qa_mode(&self) -> bool {
        self.screenshot_plan.is_some()
    }

    fn show_toast(&mut self, msg: impl Into<String>, is_err: bool) {
        let s = msg.into();
        self.set_log(s.clone());
        self.toast_msg = s;
        self.toast_since = Some(Instant::now());
        self.toast_is_err = is_err;
    }

    fn detach_vdd_now(&mut self) {
        match detach_vdd_display() {
            Ok(prev) => {
                if prev.width >= 1280 && prev.height >= 900 {
                    self.cfg.vdd_saved_x = prev.pos_x;
                    self.cfg.vdd_saved_y = prev.pos_y;
                    self.cfg.vdd_saved_w = prev.width;
                    self.cfg.vdd_saved_h = prev.height;
                    self.save_cfg();
                }
                std::thread::sleep(Duration::from_millis(120));
                self.engine.refresh_monitors();
                self.vdd_display_state = self.engine.refresh_vdd_display_state();
                self.show_toast("Đã tắt Màn 3 ảo khỏi laptop (gọn còn 2 màn hình).", false);
            }
            Err(e) => {
                self.show_toast(format!("Không thể tắt Màn 3 ảo: {}", e), true);
            }
        }
    }

    fn attach_vdd_now(&mut self) {
        match attach_vdd_display(
            self.cfg.vdd_saved_x,
            self.cfg.vdd_saved_y,
            self.cfg.vdd_saved_w,
            self.cfg.vdd_saved_h,
        ) {
            Ok(msg) => {
                std::thread::sleep(Duration::from_millis(200));
                let _ = ensure_vdd_display_60hz();
                let mons = self.engine.refresh_monitors();
                if mons.len() >= 3 {
                    let m3 = mons.len() - 1;
                    self.cfg.monitor_index = m3;
                    self.engine.set_monitor(m3);
                    self.save_cfg();
                }
                self.vdd_display_state = self.engine.refresh_vdd_display_state();
                self.show_toast(msg, false);
            }
            Err(e) => {
                self.show_toast(format!("Không thể bật Màn 3 ảo: {}", e), true);
            }
        }
    }

    fn open_windows_firewall(&mut self) {
        let http_p = self.cfg.port;
        let vid_p = crate::usb_mux::IPAD_VIDEO_PORT;
        let disc_p = crate::usb_video::DISCOVERY_UDP_PORT;
        let params = format!(
            "/c netsh advfirewall firewall delete rule name=\"StreamDesk iOS {0}\" >nul 2>&1 & \
             netsh advfirewall firewall add rule name=\"StreamDesk iOS {0}\" dir=in action=allow protocol=TCP localport={0} profile=any & \
             netsh advfirewall firewall delete rule name=\"StreamDesk Video {1}\" >nul 2>&1 & \
             netsh advfirewall firewall add rule name=\"StreamDesk Video {1}\" dir=in action=allow protocol=TCP localport={1} profile=any & \
             netsh advfirewall firewall delete rule name=\"StreamDesk Discovery {2}\" >nul 2>&1 & \
             netsh advfirewall firewall add rule name=\"StreamDesk Discovery {2}\" dir=in action=allow protocol=UDP localport={2} profile=any",
            http_p, vid_p, disc_p
        );
        shell_execute("runas", "cmd.exe", &params, "");
        self.show_toast(
            format!(
                "Đã mở tường lửa Windows cho TCP {} / TCP {} / UDP {}.",
                http_p, vid_p, disc_p
            ),
            false,
        );
    }

    fn active_desktop_theme_id(&self) -> String {
        if self.cfg.sync_desktop_theme {
            self.cfg.theme.clone()
        } else if self.cfg.desktop_theme.trim().is_empty() {
            "paper".to_string()
        } else {
            self.cfg.desktop_theme.clone()
        }
    }

    fn current_desktop_palette(&self) -> ThemePalette {
        palette_by_id(&self.active_desktop_theme_id())
    }

    fn toggle_desktop_light_dark(&mut self) {
        let cur_light = self.current_desktop_palette().is_light;
        let next = if cur_light { "obsidian" } else { "paper" };
        self.cfg.sync_desktop_theme = false;
        self.cfg.desktop_theme = next.to_string();
        self.save_cfg();
        self.show_toast(
            if cur_light {
                "Đã chuyển giao diện PC sang chế độ Tối (Obsidian)."
            } else {
                "Đã chuyển giao diện PC sang chế độ Sáng (BankDash Light)."
            },
            false,
        );
    }

    fn sync_ui_to_mobile(&mut self) {
        self.cfg.normalize_deck_pages();
        self.save_cfg();
        self.engine.set_ui_config(self.cfg.mobile_ui_config());
        self.synced_ui_rev = self.engine.ui_config_rev();
    }

    fn set_log(&self, msg: impl Into<String>) {
        let line = msg.into();
        let mut st = lock_tunnel(&self.tunnel_state);
        if st.log != line {
            st.history.push_back(line.clone());
            while st.history.len() > LOG_HISTORY_CAP {
                st.history.pop_front();
            }
        }
        st.log = line;
    }

    fn save_cfg(&self) {
        if self.is_qa_mode() {
            return;
        }
        save_config(&self.root_dir, &self.cfg);
    }

    fn active_base_url(&self) -> String {
        match self.cfg.mode {
            NetMode::UsbLightning => {
                if let Some(ip) = self.engine.get_usb_status().tether_ip {
                    format!("http://{}:{}", ip, self.cfg.port)
                } else {
                    String::new()
                }
            }
            NetMode::LanMdns => format!("http://{}.local:{}", self.hostname, self.cfg.port),
            NetMode::CloudflareQuick => lock_tunnel(&self.tunnel_state).quick_url.clone(),
            NetMode::CloudflareToken => {
                let d = self.cfg.cf_domain.trim().trim_end_matches('/');
                if d.is_empty() {
                    String::new()
                } else if d.starts_with("http://") || d.starts_with("https://") {
                    d.to_string()
                } else {
                    format!("https://{}", d)
                }
            }
            NetMode::NgrokStatic => {
                let d = self.cfg.ngrok_domain.trim().trim_end_matches('/');
                if d.is_empty() {
                    String::new()
                } else if d.starts_with("http://") || d.starts_with("https://") {
                    d.to_string()
                } else {
                    format!("https://{}", d)
                }
            }
        }
    }

    fn active_full_url(&self) -> String {
        let base = self.active_base_url();
        if base.is_empty() {
            String::new()
        } else {
            format!("{}/?pin={}", base, self.cfg.pin)
        }
    }

    fn start_all(&mut self) {
        if self.is_running {
            return;
        }
        self.is_running = true;
        self.engine.stop_flag.store(false, Ordering::Relaxed);
        self.net_video_stop.store(false, Ordering::Relaxed);
        self.engine.refresh_monitors();
        self.capture_thread = Some(self.engine.spawn_capture_thread());
        self.telemetry_thread = Some(self.engine.spawn_telemetry_thread());
        self.engine.usb_mgr.start(
            &self.rt,
            self.cfg.port,
            self.root_dir.clone(),
            Arc::clone(&self.engine),
        );
        crate::usb_video::spawn_tcp_video_listener(
            &self.rt,
            self.root_dir.clone(),
            Arc::clone(&self.engine),
            Arc::clone(&self.net_video_stop),
        );
        crate::usb_video::spawn_udp_discovery_responder(
            &self.rt,
            self.cfg.port,
            crate::usb_mux::IPAD_VIDEO_PORT,
            Arc::clone(&self.net_video_stop),
        );
        self.adb_thread = Some(crate::adb_bridge::start_adb_bridge_with_root(
            Some(self.root_dir.clone()),
            self.cfg.port,
            crate::usb_mux::IPAD_VIDEO_PORT,
            Arc::clone(&self.engine.adb_status),
            Arc::clone(&self.net_video_stop),
        ));

        let router = build_router(Arc::clone(&self.engine));
        let port = self.cfg.port;
        let (tx, rx) = tokio::sync::oneshot::channel::<()>();
        self.server_shutdown = Some(tx);
        let log_st = Arc::clone(&self.tunnel_state);

        self.rt.spawn(async move {
            let addr = SocketAddr::from(([0, 0, 0, 0], port));
            match tokio::net::TcpListener::bind(addr).await {
                Ok(listener) => {
                    let svc = router.into_make_service_with_connect_info::<SocketAddr>();
                    let _ = axum::serve(listener, svc)
                        .with_graceful_shutdown(async {
                            let _ = rx.await;
                        })
                        .await;
                }
                Err(e) => {
                    let mut st = lock_tunnel(&log_st);
                    let msg = format!("Không mở được cổng {}: {}", port, e);
                    st.history.push_back(msg.clone());
                    st.log = msg;
                }
            }
        });

        self.restart_tunnel_if_needed();
    }

    fn restart_tunnel_if_needed(&mut self) {
        self.stop_tunnel();
        self.engine
            .usb_mgr
            .set_usb_mode(self.is_running && self.cfg.mode == NetMode::UsbLightning);
        if !self.is_running || self.is_qa_mode() {
            return;
        }

        match self.cfg.mode {
            NetMode::UsbLightning => {
                let mut st = lock_tunnel(&self.tunnel_state);
                st.ready = true;
                let m = "Chế độ Cáp USB: cắm dây Type-C / Lightning và mở app StreamDesk.".to_string();
                st.history.push_back(m.clone());
                st.log = m;
            }
            NetMode::LanMdns => {
                self.lan_ip = get_lan_ip();
                let mut st = lock_tunnel(&self.tunnel_state);
                st.ready = true;
                let m = format!(
                    "Wi-Fi LAN cố định: http://{}.local:{} (IP: http://{}:{})",
                    self.hostname, self.cfg.port, self.lan_ip, self.cfg.port
                );
                st.history.push_back(m.clone());
                st.log = m;
            }
            NetMode::CloudflareQuick => {
                let exe = self.root_dir.join("bin").join("cloudflared.exe");
                if !exe.exists() {
                    self.set_log("Thiếu bin\\cloudflared.exe — hãy chuyển sang LAN hoặc chạy scripts\\download-deps.ps1.");
                    return;
                }
                self.set_log("Đang tạo Cloudflare HTTPS Tunnel (~8 giây)...");
                let args = vec![
                    "tunnel".to_string(),
                    "--url".to_string(),
                    format!("http://127.0.0.1:{}", self.cfg.port),
                ];
                self.spawn_tunnel_process(exe, args, true);
            }
            NetMode::CloudflareToken => {
                let token = self.cfg.cf_token.trim().to_string();
                if token.is_empty() {
                    self.set_log("Nhập Cloudflare Tunnel Token & Domain cố định rồi bấm Áp dụng.");
                    return;
                }
                let exe = self.root_dir.join("bin").join("cloudflared.exe");
                if !exe.exists() {
                    self.set_log("Thiếu bin\\cloudflared.exe.");
                    return;
                }
                self.set_log("Đang kết nối Cloudflare Named Tunnel...");
                let args = vec![
                    "tunnel".to_string(),
                    "run".to_string(),
                    "--token".to_string(),
                    token,
                ];
                self.spawn_tunnel_process(exe, args, false);
            }
            NetMode::NgrokStatic => {
                let dom = self
                    .cfg
                    .ngrok_domain
                    .trim()
                    .trim_start_matches("https://")
                    .trim_start_matches("http://")
                    .trim_end_matches('/')
                    .to_string();
                if dom.is_empty() {
                    self.set_log("Nhập tên miền tĩnh ngrok (vd: ten-ban.ngrok-free.app) rồi bấm Áp dụng.");
                    return;
                }
                let local_ngrok = self.root_dir.join("bin").join("ngrok.exe");
                let exe = if local_ngrok.exists() {
                    local_ngrok
                } else {
                    PathBuf::from("ngrok.exe")
                };
                self.set_log(format!("Đang bật ngrok tĩnh: https://{}...", dom));
                let args = vec![
                    "http".to_string(),
                    format!("--domain={}", dom),
                    self.cfg.port.to_string(),
                ];
                self.spawn_tunnel_process(exe, args, false);
            }
        }
    }

    fn spawn_tunnel_process(&mut self, exe: PathBuf, args: Vec<String>, parse_quick_url: bool) {
        let mut cmd = Command::new(&exe);
        cmd.args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW);

        match cmd.spawn() {
            Ok(mut child) => {
                let st_arc = Arc::clone(&self.tunnel_state);
                if let Some(stderr) = child.stderr.take() {
                    std::thread::spawn(move || {
                        let reader = BufReader::new(stderr);
                        for line in reader.lines().map_while(Result::ok) {
                            if parse_quick_url {
                                if let Some(idx) = line.find("https://") {
                                    let tail = &line[idx..];
                                    let url: String = tail
                                        .chars()
                                        .take_while(|c| !c.is_whitespace() && *c != '|')
                                        .collect();
                                    if url.contains(".trycloudflare.com") {
                                        let mut st = lock_tunnel(&st_arc);
                                        st.quick_url = url.clone();
                                        let m = format!("Đã tạo link {} (đang đăng ký kết nối...)", url);
                                        st.history.push_back(m.clone());
                                        st.log = m;
                                    }
                                }
                            }
                            if line.contains("Registered tunnel connection") {
                                let mut st = lock_tunnel(&st_arc);
                                st.ready = true;
                                let m = "Sẵn sàng kết nối — quét mã QR bằng Camera iPad để mở ngay.".to_string();
                                st.history.push_back(m.clone());
                                st.log = m;
                            }
                        }
                    });
                }
                if !parse_quick_url {
                    let st_arc2 = Arc::clone(&self.tunnel_state);
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_secs(3));
                        let mut st = lock_tunnel(&st_arc2);
                        if !st.ready {
                            st.ready = true;
                            let m = "Tunnel cố định đã hoạt động — ghim icon iPad 1 lần dùng vĩnh viễn.".to_string();
                            st.history.push_back(m.clone());
                            st.log = m;
                        }
                    });
                }
                self.tunnel_child = Some(child);
            }
            Err(e) => {
                self.set_log(format!(
                    "Không chạy được {:?}: {}",
                    exe.file_name().unwrap_or_default(),
                    e
                ));
            }
        }
    }

    fn stop_tunnel(&mut self) {
        if let Some(mut child) = self.tunnel_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let mut st = lock_tunnel(&self.tunnel_state);
        st.quick_url.clear();
        st.ready = false;
    }

    fn stop_all(&mut self) {
        self.is_running = false;
        self.stop_tunnel();
        self.net_video_stop.store(true, Ordering::Relaxed);
        self.engine.usb_mgr.set_usb_mode(false);
        self.engine.usb_mgr.stop();
        self.engine.request_stop();
        if let Some(tx) = self.server_shutdown.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.capture_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.telemetry_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.adb_thread.take() {
            let _ = handle.join();
        }
        self.set_log("Đã dừng hoàn toàn Server và Tunnel.");
    }

    fn ensure_qr_texture(&mut self, ctx: &egui::Context, url: &str) {
        if url.is_empty() {
            self.qr_texture = None;
            self.qr_cached_url.clear();
            return;
        }
        if self.qr_cached_url == url && self.qr_texture.is_some() {
            return;
        }
        if let Ok(code) = QrCode::new(url.as_bytes()) {
            let dim = code.width();
            let quiet = 3usize;
            let scale = 6usize;
            let total = (dim + quiet * 2) * scale;
            let mut pixels = vec![egui::Color32::WHITE; total * total];
            let dark_ink = egui::Color32::from_rgb(24, 30, 56);
            for y in 0..dim {
                for x in 0..dim {
                    if code[(x, y)] == QrColor::Dark {
                        let bx = (x + quiet) * scale;
                        let by = (y + quiet) * scale;
                        for dy in 0..scale {
                            for dx in 0..scale {
                                pixels[(by + dy) * total + (bx + dx)] = dark_ink;
                            }
                        }
                    }
                }
            }
            let color_img = egui::ColorImage {
                size: [total, total],
                pixels,
            };
            self.qr_texture = Some(ctx.load_texture("ipad_qr", color_img, egui::TextureOptions::NEAREST));
            self.qr_cached_url = url.to_string();
        }
    }

    fn ensure_media_thumb_texture(&mut self, ctx: &egui::Context) {
        let thumb = self.engine.get_media_thumbnail();
        if thumb.rev == 0 || thumb.bytes.is_empty() {
            if self.media_thumb_tex.is_some() || self.media_thumb_cached_rev != 0 {
                self.media_thumb_tex = None;
                self.media_thumb_cached_rev = 0;
            }
            return;
        }
        if self.media_thumb_cached_rev == thumb.rev && self.media_thumb_tex.is_some() {
            return;
        }
        if let Ok(dyn_img) = image::load_from_memory(&thumb.bytes) {
            let thumb_img = dyn_img.thumbnail(480, 360).to_rgba8();
            let size = [thumb_img.width() as usize, thumb_img.height() as usize];
            let color_img = egui::ColorImage::from_rgba_unmultiplied(size, thumb_img.as_raw());
            self.media_thumb_tex = Some(ctx.load_texture(
                "media_thumb_live",
                color_img,
                egui::TextureOptions::LINEAR,
            ));
            self.media_thumb_cached_rev = thumb.rev;
        }
    }

    fn sample_telemetry_history(&mut self, tele: &crate::telemetry::SystemTelemetry) {
        if self.is_qa_mode() {
            return;
        }
        if self.last_tele_sample.elapsed() >= Duration::from_millis(500) {
            self.last_tele_sample = Instant::now();
            self.vdd_display_state = self.engine.get_vdd_display_state();
            self.cpu_hist.push_back(tele.cpu_percent as f32);
            self.ram_hist.push_back(tele.ram_percent as f32);
            self.gpu_hist.push_back(tele.gpu_percent as f32);
            while self.cpu_hist.len() > SPARKLINE_CAP {
                self.cpu_hist.pop_front();
            }
            while self.ram_hist.len() > SPARKLINE_CAP {
                self.ram_hist.pop_front();
            }
            while self.gpu_hist.len() > SPARKLINE_CAP {
                self.gpu_hist.pop_front();
            }
        }
    }

    fn step_screenshot_plan(&mut self, ctx: &egui::Context) {
        let Some(plan) = self.screenshot_plan.as_mut() else {
            return;
        };

        if plan.waiting_event {
            let captured: Option<Arc<egui::ColorImage>> = ctx.input(|i| {
                i.events.iter().find_map(|ev| {
                    if let egui::Event::Screenshot { image, .. } = ev {
                        Some(Arc::clone(image))
                    } else {
                        None
                    }
                })
            });

            if let Some(img) = captured {
                if let Some(step) = plan.steps.get(plan.step_idx) {
                    let w = img.size[0] as u32;
                    let h = img.size[1] as u32;
                    let mut raw = Vec::with_capacity((w * h * 4) as usize);
                    for px in &img.pixels {
                        raw.extend_from_slice(&px.to_srgba_unmultiplied());
                    }
                    if let Some(rgba) = image::RgbaImage::from_raw(w, h, raw) {
                        let _ = rgba.save(plan.out_dir.join(step.filename));
                    }
                }
                plan.waiting_event = false;
                plan.wait_frames = 0;
                plan.settle_frames = 0;
                plan.step_started = Instant::now();
                plan.step_idx += 1;
            } else {
                plan.wait_frames += 1;
                if plan.wait_frames > 80 {
                    plan.waiting_event = false;
                    plan.wait_frames = 0;
                    plan.settle_frames = 0;
                    plan.step_started = Instant::now();
                    plan.step_idx += 1;
                }
            }
        }

        let Some(plan) = self.screenshot_plan.as_mut() else {
            return;
        };

        if plan.step_idx >= plan.steps.len() {
            self.cfg.mode = plan.saved_mode.clone();
            self.cfg.theme = plan.saved_theme.clone();
            self.cfg.desktop_theme = plan.saved_desktop_theme.clone();
            self.cfg.sync_desktop_theme = plan.saved_sync;
            self.really_quit.store(true, Ordering::SeqCst);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        let step_tab = plan.steps[plan.step_idx].tab;
        let step_mode = plan.steps[plan.step_idx].override_mode.clone();
        let step_dt = plan.steps[plan.step_idx].override_desktop_theme;
        let step_mt = plan.steps[plan.step_idx].override_mobile_theme;
        let step_logs = plan.steps[plan.step_idx].expand_logs;

        self.active_tab = step_tab;
        self.show_logs_panel = step_logs;
        if let Some(m) = step_mode {
            self.cfg.mode = m;
        }
        if let Some(dt) = step_dt {
            self.cfg.sync_desktop_theme = false;
            self.cfg.desktop_theme = dt.to_string();
        }
        if let Some(mt) = step_mt {
            self.cfg.theme = mt.to_string();
        }

        if !plan.waiting_event {
            plan.settle_frames += 1;
            if plan.settle_frames >= 10 && plan.step_started.elapsed() >= Duration::from_millis(320) {
                plan.waiting_event = true;
                plan.wait_frames = 0;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
        }
        ctx.request_repaint();
    }

}

impl Drop for StreamDeskGui {
    fn drop(&mut self) {
        if self.is_qa_mode() {
            return;
        }
        self.stop_all();
        tray::remove_tray_icon();
        if self.cfg.auto_toggle_vdd_with_app {
            if let Ok(prev) = detach_vdd_display() {
                if prev.width >= 1280 && prev.height >= 900 {
                    self.cfg.vdd_saved_x = prev.pos_x;
                    self.cfg.vdd_saved_y = prev.pos_y;
                    self.cfg.vdd_saved_w = prev.width;
                    self.cfg.vdd_saved_h = prev.height;
                    self.save_cfg();
                }
            }
        }
    }
}

impl eframe::App for StreamDeskGui {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.really_quit.load(Ordering::SeqCst)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            tray::hide_main_window();
            self.set_log("Đã thu gọn xuống khay hệ thống — iPad vẫn kết nối liên tục.");
            return;
        }

        // True 0.0% GPU/CPU repaint while hidden in system tray!
        if !self.is_qa_mode() && !self.engine.is_gui_visible() {
            return;
        }

        self.step_screenshot_plan(ctx);

        if !self.is_qa_mode() {
            let eng_ui_rev = self.engine.ui_config_rev();
            if eng_ui_rev != self.synced_ui_rev {
                self.synced_ui_rev = eng_ui_rev;
                let uic = self.engine.get_ui_config();
                self.cfg.theme = uic.theme;
                self.cfg.dashboard = uic.dashboard;
                if !uic.deck_pages.is_empty() {
                    self.cfg.deck_pages = uic.deck_pages;
                    self.cfg.deck_buttons = self.cfg.deck_pages[0].buttons.clone();
                } else if uic.buttons.len() == 16 {
                    self.cfg.deck_buttons = uic.buttons;
                }
                self.cfg.normalize_deck_pages();
                if self.selected_deck_page >= self.cfg.deck_pages.len() {
                    self.selected_deck_page = 0;
                }
            }
        }

        let desired_desktop_theme = self.active_desktop_theme_id();
        if self.applied_visual_theme != desired_desktop_theme {
            apply_desktop_theme(ctx, &palette_by_id(&desired_desktop_theme));
            self.applied_visual_theme = desired_desktop_theme;
        }

        let time = ctx.input(|i| i.time);
        let pal = self.current_desktop_palette();
        let status = self.engine.get_status();
        let tele = self.engine.get_telemetry();
        self.sample_telemetry_history(&tele);
        let usb_st = self.engine.get_usb_status();
        let adb_st = self.engine.get_adb_status();
        let tunnel_ready = lock_tunnel(&self.tunnel_state).ready;

        let full_url = self.active_full_url();
        self.ensure_qr_texture(ctx, &full_url);
        self.ensure_media_thumb_texture(ctx);

        // Gentle ~20fps ambient pulse ONLY while window is visible (never while minimized!)
        if !self.is_qa_mode() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }

        // =====================================================================
        // PURE WHITE BANKDASH LEFT SIDEBAR (228px, 1px #E6EFF5 Hairline)
        // =====================================================================
        egui::SidePanel::left("bankdash_sidebar")
            .exact_width(228.0)
            .resizable(false)
            .frame(egui::Frame::NONE.fill(pal.rail))
            .show(ctx, |ui| {
                let rail_rect = ui.max_rect();
                ui.painter().line_segment(
                    [egui::pos2(rail_rect.max.x - 0.5, rail_rect.min.y), egui::pos2(rail_rect.max.x - 0.5, rail_rect.max.y)],
                    egui::Stroke::new(1.0_f32, pal.border),
                );

                // Top Brand Header (66px tall, matching Top Header hairline!)
                let (brand_area, _) = ui.allocate_exact_size(egui::vec2(228.0, 66.0), egui::Sense::hover());
                let p = ui.painter();
                let logo_r = egui::Rect::from_center_size(
                    egui::pos2(brand_area.min.x + 38.0, brand_area.center().y),
                    egui::vec2(34.0, 34.0),
                );
                paint_smooth_gradient_rect(
                    p,
                    logo_r,
                    10.0,
                    egui::Color32::from_rgb(76, 73, 237),
                    pal.accent,
                    None,
                    None,
                );
                paint_icon(p, logo_r.center(), 16.5, Icon::Sparkles, egui::Color32::WHITE);
                p.text(
                    egui::pos2(logo_r.max.x + 11.0, brand_area.center().y),
                    egui::Align2::LEFT_CENTER,
                    "StreamDesk",
                    font_bold(19.5),
                    pal.ink,
                );

                // 4 Spacious Single-Line BankDash Nav Items (ZERO left vertical stripes!)
                ui.add_space(14.0);
                let nav_items = [
                    (NavTab::Connect, Icon::Home, "Tổng quan"),
                    (NavTab::Themes, Icon::Palette, "Tùy biến iPad"),
                    (NavTab::Buttons, Icon::Grid4, "Bàn phím Deck"),
                    (NavTab::System, Icon::Cpu, "Hệ thống"),
                ];

                let item_h = 46.0;
                let item_gap = 6.0;
                let stride = item_h + item_gap;
                let nav_pad_x = 16.0;
                let nav_w = 228.0 - nav_pad_x * 2.0;
                let total_h = nav_items.len() as f32 * item_h + (nav_items.len() - 1) as f32 * item_gap;

                let (nav_outer, _) = ui.allocate_exact_size(egui::vec2(228.0, total_h), egui::Sense::hover());
                let nav_min = egui::pos2(nav_outer.min.x + nav_pad_x, nav_outer.min.y);

                // Smoothly gliding soft rounded `#EEF3FF` pill
                let active_y = ctx.animate_value_with_time(
                    egui::Id::new("bd_rail_glide"),
                    self.active_tab.index() as f32 * stride,
                    0.18,
                );
                let glide_r = egui::Rect::from_min_size(
                    egui::pos2(nav_min.x, nav_min.y + active_y),
                    egui::vec2(nav_w, item_h),
                );
                let p = ui.painter();
                paint_smooth_rect(p, glide_r, 12.0, pal.nav_pill, None);

                for (i, (tab, icon, title)) in nav_items.iter().enumerate() {
                    let row_r = egui::Rect::from_min_size(
                        egui::pos2(nav_min.x, nav_min.y + i as f32 * stride),
                        egui::vec2(nav_w, item_h),
                    );
                    let resp = ui.interact(row_r, ui.make_persistent_id(("bd_nav", i)), egui::Sense::click());
                    let active = self.active_tab == *tab;
                    let h_t = ctx.animate_bool_with_time(ui.make_persistent_id(("bd_nav_h", i)), resp.hovered(), 0.12);

                    if !active && h_t > 0.02 {
                        paint_smooth_rect(p, row_r, 12.0, with_alpha(pal.surface_2, (h_t * 210.0) as u8), None);
                    }

                    let active_col = if pal.is_light { pal.accent } else { pal.accent };
                    let idle_col = if pal.is_light {
                        egui::Color32::from_rgb(139, 163, 203) // #8BA3CB
                    } else {
                        pal.ink_2
                    };
                    let fg = if active { active_col } else { lerp_color(idle_col, pal.ink, h_t) };

                    paint_icon(p, egui::pos2(row_r.min.x + 22.0, row_r.center().y), 17.0, *icon, fg);
                    p.text(
                        egui::pos2(row_r.min.x + 44.0, row_r.center().y),
                        egui::Align2::LEFT_CENTER,
                        *title,
                        if active { font_bold(13.6) } else { font_semibold(13.4) },
                        fg,
                    );

                    if resp.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        self.active_tab = *tab;
                    }
                }

                // Minimal Quiet Status Footer pinned at bottom of Sidebar
                let foot_h = 56.0;
                let push = (ui.available_height() - foot_h).max(16.0);
                ui.add_space(push);
                let (foot_r, _) = ui.allocate_exact_size(egui::vec2(228.0, foot_h), egui::Sense::hover());
                let p = ui.painter();
                p.line_segment(
                    [egui::pos2(foot_r.min.x + 20.0, foot_r.min.y), egui::pos2(foot_r.max.x - 20.0, foot_r.min.y)],
                    egui::Stroke::new(1.0_f32, pal.border),
                );
                let dot_col = if self.is_running { pal.teal } else { pal.ink_2 };
                let dot_c = egui::pos2(foot_r.min.x + 26.0, foot_r.center().y);
                if self.is_running {
                    let w = (time * 2.2).sin() as f32 * 0.5 + 0.5;
                    p.circle_filled(dot_c, 3.6 + w * 2.8, with_alpha(dot_col, ((1.0 - w) * 90.0) as u8));
                }
                p.circle_filled(dot_c, 3.5, dot_col);
                let foot_txt = if !self.is_running {
                    "Đã dừng".to_string()
                } else if status.clients > 0 {
                    format!("{:.0} FPS · {} máy", status.capture_fps, status.clients)
                } else {
                    "Đang chạy".to_string()
                };
                p.text(
                    egui::pos2(foot_r.min.x + 38.0, foot_r.center().y),
                    egui::Align2::LEFT_CENTER,
                    foot_txt,
                    font_semibold(11.6),
                    pal.ink_2,
                );
                p.text(
                    egui::pos2(foot_r.max.x - 20.0, foot_r.center().y),
                    egui::Align2::RIGHT_CENTER,
                    APP_VERSION_TAG,
                    font_mono_bold(10.8),
                    pal.ink_2,
                );
            });

        // =====================================================================
        // PURE WHITE BANKDASH TOP HEADER (66px, 1px #E6EFF5 Bottom Hairline)
        // =====================================================================
        egui::TopBottomPanel::top("bankdash_header")
            .exact_height(66.0)
            .frame(
                egui::Frame::NONE
                    .fill(pal.rail)
                    .inner_margin(egui::Margin::symmetric(24, 14)),
            )
            .show(ctx, |ui| {
                let hr = ui.max_rect();
                ui.painter().line_segment(
                    [egui::pos2(hr.min.x - 24.0, hr.max.y + 13.5), egui::pos2(hr.max.x + 24.0, hr.max.y + 13.5)],
                    egui::Stroke::new(1.0_f32, pal.border),
                );

                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;

                    // Left: Bold BankDash Page Title (`22px Bold #343C6A`)
                    ui.label(text_bold(self.active_tab.page_title(), 22.0, pal.ink));

                    // Quiet live transport pills when streaming via USB/ADB
                    if usb_st.connected || !status.video_engine.is_empty() {
                        let badge_text = if usb_st.connected {
                            if !status.video_engine.is_empty() {
                                format!("USB · {}", status.video_engine)
                            } else {
                                "USB Trực tiếp".to_string()
                            }
                        } else {
                            status.video_engine.clone()
                        };
                        status_pill(ui, &pal, pal.teal, &badge_text, true, time);
                    }
                    if let Some(ref serial) = adb_st.active_serial {
                        let model = adb_st
                            .devices
                            .iter()
                            .find(|d| &d.serial == serial)
                            .map(|d| d.model.as_str())
                            .unwrap_or("Android");
                        status_pill(ui, &pal, pal.teal, &format!("ADB · {}", model), true, time);
                    }

                    // Right: Soft capsule status + 4 Clean Circular 38x38px BankDash Utility Buttons
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;

                        // 4. Quit (soft rose icon circle — classy, zero giant red block!)
                        if circle_icon_btn(
                            ui,
                            "hdr_c_quit",
                            Icon::Power,
                            pal.danger,
                            pal.danger,
                            egui::Color32::WHITE,
                            "Thoát hẳn (Dừng Server & ngắt Màn 3 ảo nếu bật)",
                            &pal,
                        )
                        .clicked()
                        {
                            self.really_quit.store(true, Ordering::SeqCst);
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }

                        // 3. Minimize to Tray (0.0% CPU)
                        if circle_icon_btn(
                            ui,
                            "hdr_c_tray",
                            Icon::Minimize,
                            pal.ink_2,
                            pal.nav_pill,
                            pal.accent,
                            "Ẩn chạy ngầm xuống khay hệ thống (0.0% CPU giao diện)",
                            &pal,
                        )
                        .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                            tray::hide_main_window();
                            self.set_log("Đang chạy ngầm trong khay hệ thống (click icon góc phải để mở lại).");
                        }

                        // 2. Màn 3 ảo Quick Toggle
                        let vdd_attached = self.vdd_display_state.map(|s| s.attached).unwrap_or(false);
                        let (v_ic_col, v_tip) = if vdd_attached {
                            (pal.teal, "Đang bật Màn 3 ảo — bấm để tắt nhanh (gọn còn 2 màn)")
                        } else {
                            (pal.ink_2, "Bật nhanh Màn 3 ảo (2048×1536 @ 60Hz)")
                        };
                        if circle_icon_btn(
                            ui,
                            "hdr_c_vdd",
                            Icon::Monitor,
                            v_ic_col,
                            pal.nav_pill,
                            pal.accent,
                            v_tip,
                            &pal,
                        )
                        .clicked()
                        {
                            if vdd_attached {
                                self.detach_vdd_now();
                            } else {
                                self.attach_vdd_now();
                            }
                        }

                        // 1. 1-Click Light / Dark Mode Circle Toggle
                        let (ld_icon, ld_tip) = if pal.is_light {
                            (Icon::Moon, "Chuyển sang giao diện Tối (Obsidian)")
                        } else {
                            (Icon::Sun, "Chuyển sang giao diện Sáng (BankDash Light)")
                        };
                        if circle_icon_btn(
                            ui,
                            "hdr_c_theme",
                            ld_icon,
                            pal.accent,
                            pal.nav_pill,
                            pal.accent_2,
                            ld_tip,
                            &pal,
                        )
                        .clicked()
                        {
                            self.toggle_desktop_light_dark();
                        }

                        ui.add_space(4.0);
                        let (pill_txt, pill_col, pill_pulse) = if !self.is_running {
                            ("Đã dừng".to_string(), pal.ink_2, false)
                        } else if !tunnel_ready
                            && self.cfg.mode != NetMode::LanMdns
                            && self.cfg.mode != NetMode::UsbLightning
                        {
                            ("Đang nối Tunnel...".to_string(), pal.warn, true)
                        } else if status.clients > 0 {
                            (
                                format!("Trực tuyến · {:.0} FPS · {} máy", status.capture_fps, status.clients),
                                pal.teal,
                                true,
                            )
                        } else {
                            ("Sẵn sàng · Chờ thiết bị".to_string(), pal.teal, true)
                        };
                        status_pill(ui, &pal, pill_col, &pill_txt, pill_pulse, time);
                    });
                });
            });

        // =====================================================================
        // AIRY BANKDASH WORKSPACE CANVAS (`#F5F7FA`, generous 24px margin)
        // =====================================================================
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(24, 20)))
            .show(ctx, |ui| {
                let panel_rect = ui.clip_rect();
                paint_bankdash_backdrop(ui.painter(), panel_rect, &pal);

                match self.active_tab {
                    NavTab::Connect => self.render_connect_tab(ui, ctx, &pal, &status, &full_url),
                    NavTab::Themes => self.render_themes_tab(ui, &pal, time),
                    NavTab::Buttons => self.render_buttons_tab(ui, &pal),
                    NavTab::System => self.render_system_tab(ui, ctx, &pal, &tele),
                }
            });

        // Floating BankDash Toast Overlay
        if let Some(since) = self.toast_since {
            if !render_floating_toast(ctx, &pal, &self.toast_msg, since, self.toast_is_err) {
                self.toast_since = None;
            }
        }
    }
}


fn lock_tunnel(m: &Mutex<TunnelState>) -> MutexGuard<'_, TunnelState> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}
