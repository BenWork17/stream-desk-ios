use crate::config::{
    default_deck_buttons, default_macro_page_buttons, generate_pin, get_hostname, get_lan_ip,
    load_or_create_config, save_config, AppConfig, DeckPage, NetMode, SavedWebsite,
};
use crate::server::{build_router, SharedEngine};
use crate::tray;
use crate::ui_theme::{
    accent_color, animated_segmented_bar, animated_toggle, apply_desktop_theme, card_header,
    darken, font_bold, font_mono_bold, font_semibold, install_studio_fonts, lerp_color, lighten,
    paint_icon, paint_radial_bloom, paint_smooth_gradient_rect, paint_smooth_rect,
    paint_smooth_shadow, paint_studio_backdrop, palette_by_id, render_floating_toast,
    sparkline_card, status_pill, studio_btn, studio_card, studio_well, text_bold, text_semibold,
    with_alpha, BtnKind, Icon, ThemePalette, THEMES,
};
use crate::win_capture::{
    attach_vdd_display, detach_vdd_display, ensure_vdd_display_60hz,
    ensure_vdd_multi_device_resolutions, is_mpo_disabled, pin_vdd_xml_to_igpu, repair_vdd_driver,
    set_mpo_enabled, set_vdd_refresh_rate, set_vdd_resolution, shell_execute, VddDisplayState,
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
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConnGroup {
    Usb,
    Lan,
    Internet,
}

const QUALITY_ITEMS: [(&str, &str); 4] = [
    ("hd", "Siêu nét Max 4:4:4 (2K · 120Hz)"),
    ("smart", "Cân bằng 1440p · 90Hz"),
    ("fast", "Siêu nhẹ 1024p · 120Hz"),
    ("native", "Gốc 2560p 4:4:4 · 90Hz"),
];

const USB_PROFILE_CARDS: [(&str, &str, &str, &str); 4] = [
    ("ultra_60", "Siêu nét 60 FPS", "2048×1536", "Retina gốc"),
    ("balanced_60", "Cân bằng 60 FPS", "1600×1200", "-40% GPU"),
    ("eco_30", "Tiết kiệm 30 FPS", "Chơi game", "-70% GPU"),
    ("pro_120", "ProMotion 120 FPS", "120Hz mượt", "iPad/Android Pro"),
];

const DASH_LAYOUTS: [(&str, &str, &str); 3] = [
    ("studio", "Studio 4:3", "Bento + Dock đáy"),
    ("media_focus", "Tập trung Video", "Cinema tràn viền"),
    ("command", "Trạm 8 phím", "Media + 8 phím"),
];

const CLOCK_STYLES: [(&str, &str); 3] = [
    ("24h_sec", "24h + giây"),
    ("24h", "24h gọn"),
    ("12h", "12h AM/PM"),
];

const ACTION_PRESETS: [(&str, &str); 23] = [
    ("vol_mute", "Tắt / Mở tiếng (Mute)"),
    ("mic_mute", "Tắt / Mở Micro"),
    ("vol_down", "Giảm âm lượng"),
    ("vol_up", "Tăng âm lượng"),
    ("play_pause", "Phát / Tạm dừng nhạc"),
    ("prev_track", "Quay lại bài trước"),
    ("next_track", "Chuyển bài tiếp theo"),
    ("screenshot", "Chụp vùng màn hình (Win+Shift+S)"),
    ("task_view", "Xem đa nhiệm (Win+Tab)"),
    ("show_desktop", "Hiện Desktop (Win+D)"),
    ("alt_tab", "Đổi cửa sổ (Alt+Tab)"),
    ("desk_left", "Desktop ảo bên trái"),
    ("desk_right", "Desktop ảo bên phải"),
    ("copy", "Sao chép (Ctrl+C)"),
    ("paste", "Dán (Ctrl+V)"),
    ("undo", "Hoàn tác (Ctrl+Z)"),
    ("redo", "Làm lại (Ctrl+Y)"),
    ("save", "Lưu nhanh (Ctrl+S)"),
    ("select_all", "Chọn tất cả (Ctrl+A)"),
    ("vdd:toggle", "Bật / Tắt Màn 3 ảo (VDD)"),
    ("lock_pc", "Khóa máy tính (Win+L)"),
    ("open_taskmgr", "Mở Task Manager"),
    ("switch_monitor_tab", "Chuyển iPad về Màn hình phụ"),
];

const ICON_OPTIONS: [(&str, &str); 30] = [
    ("browser", "Web / Trình duyệt"),
    ("youtube", "YouTube / Video"),
    ("sparkle", "AI / ChatGPT / Gemini"),
    ("code", "Code / GitHub"),
    ("mail", "Email / Gmail"),
    ("chat", "Nhắn tin / Zalo"),
    ("music", "Âm nhạc / Spotify"),
    ("book", "Ghi chú / Notion"),
    ("mute", "Tắt loa"),
    ("mic_mute", "Tắt Micro"),
    ("vol_down", "Loa nhỏ"),
    ("vol_up", "Loa lớn"),
    ("play", "Phát nhạc"),
    ("prev", "Bài trước"),
    ("next", "Bài tiếp"),
    ("camera", "Máy ảnh"),
    ("grid", "Lưới ứng dụng"),
    ("monitor", "Màn hình"),
    ("switch", "Đổi cửa sổ"),
    ("arrow_left", "Mũi tên trái"),
    ("arrow_right", "Mũi tên phải"),
    ("copy", "Sao chép"),
    ("paste", "Dán"),
    ("undo", "Hoàn tác"),
    ("redo", "Làm lại"),
    ("save", "Lưu tệp"),
    ("folder", "Thư mục / Drive"),
    ("terminal", "Dòng lệnh"),
    ("lock", "Khóa máy"),
    ("star", "Ngôi sao"),
];

const APP_PRESETS: [(&str, &str, &str, &str); 9] = [
    ("Chrome", "chrome.exe", "browser", "media"),
    ("Edge", "msedge.exe", "browser", "media"),
    ("VS Code", "code", "code", "sys"),
    ("Spotify", "spotify:", "music", "audio"),
    ("Explorer", "explorer.exe", "folder", "edit"),
    ("Notepad", "notepad.exe", "book", "neutral"),
    ("Calculator", "calc.exe", "grid", "neutral"),
    ("Terminal", "wt.exe", "terminal", "neutral"),
    ("Cài đặt", "ms-settings:", "star", "sys"),
];

const ACCENT_OPTIONS: [(&str, &str); 6] = [
    ("audio", "Xanh lá"),
    ("media", "Xanh dương"),
    ("sys", "Tím"),
    ("edit", "Vàng cam"),
    ("rose", "Đỏ hồng"),
    ("neutral", "Theo Theme"),
];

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
    override_theme: Option<&'static str>,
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
    // v6.1 Studio telemetry history, toast & logs UI state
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
            "obsidian".to_string()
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
            "Khởi động StreamDesk Studio v6.1 — Rust 4:4:4 Engine & WinRT GSMTC.".to_string(),
        );

        let mut cpu_hist = VecDeque::with_capacity(SPARKLINE_CAP);
        let mut ram_hist = VecDeque::with_capacity(SPARKLINE_CAP);
        let mut gpu_hist = VecDeque::with_capacity(SPARKLINE_CAP);
        if is_qa_mode {
            // Seed rich realistic curves for visual audit screenshots
            for i in 0..SPARKLINE_CAP {
                let x = i as f32 * 0.28;
                cpu_hist.push_back((24.0 + x.sin() * 9.0 + (x * 1.9).cos() * 4.0).clamp(6.0, 92.0));
                ram_hist.push_back((58.0 + (x * 0.35).sin() * 3.5).clamp(20.0, 95.0));
                gpu_hist.push_back((16.0 + (x * 0.8).cos() * 7.5 + (x * 1.4).sin() * 3.0).clamp(4.0, 88.0));
            }
            init_history.push_back("Đang lắng nghe HTTP/WS :8585 & Native H.264 :8587.".to_string());
            init_history.push_back("AMD iGPU Zero-Copy Capture sẵn sàng (ưu tiên DWM -7).".to_string());
            init_history.push_back("ADB Bridge & Apple usbmuxd giám sát thiết bị USB trực tiếp.".to_string());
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
                        override_theme: Some("obsidian"),
                        expand_logs: false,
                    },
                    ScreenshotStep {
                        filename: "01b_connect_qr.png",
                        tab: NavTab::Connect,
                        override_mode: Some(NetMode::LanMdns),
                        override_theme: Some("obsidian"),
                        expand_logs: false,
                    },
                    ScreenshotStep {
                        filename: "02_themes.png",
                        tab: NavTab::Themes,
                        override_mode: None,
                        override_theme: Some("obsidian"),
                        expand_logs: false,
                    },
                    ScreenshotStep {
                        filename: "03_buttons.png",
                        tab: NavTab::Buttons,
                        override_mode: None,
                        override_theme: Some("obsidian"),
                        expand_logs: false,
                    },
                    ScreenshotStep {
                        filename: "04_system.png",
                        tab: NavTab::System,
                        override_mode: None,
                        override_theme: Some("obsidian"),
                        expand_logs: true,
                    },
                    ScreenshotStep {
                        filename: "05_paper_light.png",
                        tab: NavTab::Themes,
                        override_mode: None,
                        override_theme: Some("paper"),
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

    fn current_desktop_palette(&self) -> ThemePalette {
        if self.cfg.sync_desktop_theme {
            palette_by_id(&self.cfg.theme)
        } else {
            palette_by_id("obsidian")
        }
    }

    fn sync_ui_to_mobile(&mut self) {
        self.cfg.normalize_deck_pages();
        self.save_cfg();
        self.engine.set_ui_config(self.cfg.mobile_ui_config());
        self.synced_ui_rev = self.engine.ui_config_rev();
    }

    fn set_log(&self, msg: impl Into<String>) {
        let line = msg.into();
        if let Ok(mut st) = self.tunnel_state.lock() {
            if st.log != line {
                st.history.push_back(line.clone());
                while st.history.len() > LOG_HISTORY_CAP {
                    st.history.pop_front();
                }
            }
            st.log = line;
        }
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
            NetMode::CloudflareQuick => self
                .tunnel_state
                .lock()
                .map(|s| s.quick_url.clone())
                .unwrap_or_default(),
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
                    if let Ok(mut st) = log_st.lock() {
                        let msg = format!("Không mở được cổng {}: {}", port, e);
                        st.history.push_back(msg.clone());
                        st.log = msg;
                    }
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
                if let Ok(mut st) = self.tunnel_state.lock() {
                    st.ready = true;
                    let m = "Chế độ Cáp USB: cắm dây Type-C / Lightning và mở app StreamDesk.".to_string();
                    st.history.push_back(m.clone());
                    st.log = m;
                }
            }
            NetMode::LanMdns => {
                self.lan_ip = get_lan_ip();
                if let Ok(mut st) = self.tunnel_state.lock() {
                    st.ready = true;
                    let m = format!(
                        "Wi-Fi LAN cố định: http://{}.local:{} (IP: http://{}:{})",
                        self.hostname, self.cfg.port, self.lan_ip, self.cfg.port
                    );
                    st.history.push_back(m.clone());
                    st.log = m;
                }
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
                                        if let Ok(mut st) = st_arc.lock() {
                                            st.quick_url = url.clone();
                                            let m = format!("Đã tạo link {} (đang đăng ký kết nối...)", url);
                                            st.history.push_back(m.clone());
                                            st.log = m;
                                        }
                                    }
                                }
                            }
                            if line.contains("Registered tunnel connection") {
                                if let Ok(mut st) = st_arc.lock() {
                                    st.ready = true;
                                    let m = "Sẵn sàng kết nối — quét mã QR bằng Camera iPad để mở ngay.".to_string();
                                    st.history.push_back(m.clone());
                                    st.log = m;
                                }
                            }
                        }
                    });
                }
                if !parse_quick_url {
                    let st_arc2 = Arc::clone(&self.tunnel_state);
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_secs(3));
                        if let Ok(mut st) = st_arc2.lock() {
                            if !st.ready {
                                st.ready = true;
                                let m = "Tunnel cố định đã hoạt động — ghim icon iPad 1 lần dùng vĩnh viễn.".to_string();
                                st.history.push_back(m.clone());
                                st.log = m;
                            }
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
        if let Ok(mut st) = self.tunnel_state.lock() {
            st.quick_url.clear();
            st.ready = false;
        }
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
            for y in 0..dim {
                for x in 0..dim {
                    if code[(x, y)] == QrColor::Dark {
                        let bx = (x + quiet) * scale;
                        let by = (y + quiet) * scale;
                        for dy in 0..scale {
                            for dx in 0..scale {
                                pixels[(by + dy) * total + (bx + dx)] = egui::Color32::BLACK;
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

        // Check for arrived screenshot event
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
            // Restore in-memory state and close cleanly
            self.cfg.mode = plan.saved_mode.clone();
            self.cfg.theme = plan.saved_theme.clone();
            self.cfg.sync_desktop_theme = plan.saved_sync;
            self.really_quit.store(true, Ordering::SeqCst);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        // Apply active step settings
        let step_tab = plan.steps[plan.step_idx].tab;
        let step_mode = plan.steps[plan.step_idx].override_mode.clone();
        let step_theme = plan.steps[plan.step_idx].override_theme;
        let step_logs = plan.steps[plan.step_idx].expand_logs;

        self.active_tab = step_tab;
        self.show_logs_panel = step_logs;
        if let Some(m) = step_mode {
            self.cfg.mode = m;
        }
        if let Some(th) = step_theme {
            self.cfg.theme = th.to_string();
            self.cfg.sync_desktop_theme = true;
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

    // =========================================================================
    // TAB 1: CONNECT & DISPLAY STUDIO
    // =========================================================================

    fn render_connect_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        pal: &ThemePalette,
        status: &crate::server::EngineStatus,
        full_url: &str,
        time: f64,
    ) {
        let gap = 16.0;
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();
        let left_w = ((avail_w - gap) * 0.535).max(330.0);
        let right_w = (avail_w - gap - left_w).max(300.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // ---------------- LEFT COLUMN: Connection Control + Display + Video Profile ----------------
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, avail_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(left_w);
                    ui.set_max_width(left_w);

                    studio_card(
                        ui,
                        "connect_left_card",
                        pal,
                        Some(pal.accent),
                        avail_h,
                        egui::Margin::same(18),
                        |ui| {
                            ui.set_width(ui.available_width());
                            let scroll_h = (avail_h - 36.0).max(260.0);
                            egui::ScrollArea::vertical()
                                .id_salt("connect_left_scroll")
                                .max_height(scroll_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    card_header(
                                        ui,
                                        pal,
                                        Icon::Signal,
                                        pal.accent,
                                        "Kết nối & Màn hình phát",
                                        "Khởi chạy Engine, chọn chế độ truyền và cấu hình hiệu năng GPU.",
                                    );
                                    ui.add_space(14.0);

                                    // Hero Start / Stop CTA
                                    let (cta_icon, cta_lbl, cta_kind) = if self.is_running {
                                        (Icon::Stop, "Dừng phát tới thiết bị", BtnKind::Danger)
                                    } else {
                                        (Icon::Play, "Bắt đầu phát StreamDesk", BtnKind::Primary)
                                    };
                                    if studio_btn(
                                        ui,
                                        "hero_start_stop_btn",
                                        Some(cta_icon),
                                        cta_lbl,
                                        cta_kind,
                                        egui::vec2(ui.available_width(), 42.0),
                                        pal,
                                    )
                                    .clicked()
                                    {
                                        if self.is_running {
                                            self.stop_all();
                                            self.show_toast("Đã dừng toàn bộ Server và đường hầm.", false);
                                        } else {
                                            self.start_all();
                                            self.show_toast("Đã khởi động StreamDesk Engine.", false);
                                        }
                                    }

                                    ui.add_space(16.0);
                                    // Connection Mode Segmented Bar (USB | Wi-Fi nội bộ | Qua Internet)
                                    ui.label(text_semibold("Chế độ kết nối", 12.2, pal.ink));
                                    ui.add_space(6.0);

                                    let mut group = match self.cfg.mode {
                                        NetMode::UsbLightning => ConnGroup::Usb,
                                        NetMode::LanMdns => ConnGroup::Lan,
                                        _ => ConnGroup::Internet,
                                    };
                                    let old_mode = self.cfg.mode.clone();
                                    let seg_items = [
                                        (ConnGroup::Usb, "Cáp USB", Some(Icon::Usb)),
                                        (ConnGroup::Lan, "Wi-Fi nội bộ", Some(Icon::Wifi)),
                                        (ConnGroup::Internet, "Qua Internet", Some(Icon::Globe)),
                                    ];
                                    if animated_segmented_bar(
                                        ui,
                                        "conn_mode_seg",
                                        &seg_items,
                                        &mut group,
                                        38.0,
                                        pal,
                                    ) {
                                        self.cfg.mode = match group {
                                            ConnGroup::Usb => NetMode::UsbLightning,
                                            ConnGroup::Lan => NetMode::LanMdns,
                                            ConnGroup::Internet => self.last_internet_mode.clone(),
                                        };
                                    }

                                    // Sub-pills when Qua Internet is active
                                    if group == ConnGroup::Internet {
                                        ui.add_space(8.0);
                                        let sub_modes = [
                                            (NetMode::CloudflareQuick, "Cloudflare nhanh"),
                                            (NetMode::CloudflareToken, "CF Domain cố định"),
                                            (NetMode::NgrokStatic, "ngrok Tĩnh"),
                                        ];
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                            for (m, lbl) in sub_modes {
                                                let active = self.cfg.mode == m;
                                                if studio_btn(
                                                    ui,
                                                    &format!("net_sub_{}", lbl),
                                                    None,
                                                    lbl,
                                                    if active { BtnKind::Primary } else { BtnKind::Secondary },
                                                    egui::vec2(0.0, 28.0),
                                                    pal,
                                                )
                                                .clicked()
                                                {
                                                    self.cfg.mode = m.clone();
                                                    self.last_internet_mode = m;
                                                }
                                            }
                                        });
                                    }

                                    if self.cfg.mode != old_mode {
                                        if matches!(
                                            self.cfg.mode,
                                            NetMode::CloudflareQuick
                                                | NetMode::CloudflareToken
                                                | NetMode::NgrokStatic
                                        ) {
                                            self.last_internet_mode = self.cfg.mode.clone();
                                        }
                                        self.save_cfg();
                                        self.restart_tunnel_if_needed();
                                    }

                                    // Mode-specific details inside a refined recessed well
                                    ui.add_space(9.0);
                                    match self.cfg.mode {
                                        NetMode::UsbLightning => {
                                            let usb = self.engine.get_usb_status();
                                            let accent_c = if usb.connected { pal.ok } else { pal.accent };
                                            studio_well(ui, pal, Some(accent_c), egui::Margin::symmetric(13, 9), |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal(|ui| {
                                                    ui.label(text_semibold(&usb.status_text, 11.9, accent_c));
                                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                        ui.label(
                                                            egui::RichText::new("< 2 ms")
                                                                .font(font_mono_bold(10.8))
                                                                .color(pal.ok),
                                                        );
                                                    });
                                                });
                                                ui.add_space(2.0);
                                                ui.label(
                                                    egui::RichText::new("Truyền hình H.264 & Stream Deck thẳng qua dây Type-C / Lightning — không cần Wi-Fi.")
                                                        .size(11.1)
                                                        .color(pal.ink_2),
                                                );
                                            });
                                        }
                                        NetMode::LanMdns => {
                                            studio_well(ui, pal, Some(pal.ok), egui::Margin::symmetric(13, 9), |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    ui.label(egui::RichText::new("IP LAN dự phòng:").size(11.4).color(pal.ink_2));
                                                    ui.label(
                                                        egui::RichText::new(format!("http://{}:{}", self.lan_ip, self.cfg.port))
                                                            .font(font_mono_bold(11.6))
                                                            .color(pal.accent),
                                                    );
                                                });
                                                ui.add_space(2.0);
                                                ui.label(
                                                    egui::RichText::new("Tối ưu cho cùng mạng Wi-Fi nội bộ — quét QR bên phải để kết nối ngay.")
                                                        .size(11.0)
                                                        .color(pal.ink_2),
                                                );
                                            });
                                        }
                                        NetMode::CloudflareQuick => {
                                            studio_well(ui, pal, Some(pal.accent_glow), egui::Margin::symmetric(13, 9), |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.label(
                                                    egui::RichText::new("Tạo đường hầm HTTPS Cloudflare tự động — hoạt động qua mọi Wi-Fi / 4G mà không cần mở cổng router.")
                                                        .size(11.3)
                                                        .color(pal.ink_2),
                                                );
                                            });
                                        }
                                        NetMode::CloudflareToken => {
                                            studio_well(ui, pal, Some(pal.accent), egui::Margin::same(11), |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal(|ui| {
                                                    ui.label(egui::RichText::new("Domain:").size(11.6).color(pal.ink_2));
                                                    ui.add(
                                                        egui::TextEdit::singleline(&mut self.cfg.cf_domain)
                                                            .hint_text("https://ipad.tenmien.com")
                                                            .desired_width(ui.available_width().max(80.0)),
                                                    );
                                                });
                                                ui.add_space(6.0);
                                                ui.horizontal(|ui| {
                                                    ui.label(egui::RichText::new("Token:  ").size(11.6).color(pal.ink_2));
                                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                        if studio_btn(
                                                            ui,
                                                            "cf_apply_btn",
                                                            Some(Icon::Check),
                                                            "Áp dụng",
                                                            BtnKind::Primary,
                                                            egui::vec2(78.0, 28.0),
                                                            pal,
                                                        )
                                                        .clicked()
                                                        {
                                                            self.save_cfg();
                                                            self.restart_tunnel_if_needed();
                                                            self.show_toast("Đã áp dụng cấu hình Cloudflare Named Tunnel.", false);
                                                        }
                                                        ui.add(
                                                            egui::TextEdit::singleline(&mut self.cfg.cf_token)
                                                                .password(true)
                                                                .hint_text("eyJhIjo...")
                                                                .desired_width(ui.available_width().max(80.0)),
                                                        );
                                                    });
                                                });
                                            });
                                        }
                                        NetMode::NgrokStatic => {
                                            studio_well(ui, pal, Some(pal.accent), egui::Margin::same(11), |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal(|ui| {
                                                    ui.label(egui::RichText::new("Domain:").size(11.6).color(pal.ink_2));
                                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                        if studio_btn(
                                                            ui,
                                                            "ngrok_apply_btn",
                                                            Some(Icon::Check),
                                                            "Áp dụng",
                                                            BtnKind::Primary,
                                                            egui::vec2(78.0, 28.0),
                                                            pal,
                                                        )
                                                        .clicked()
                                                        {
                                                            self.save_cfg();
                                                            self.restart_tunnel_if_needed();
                                                            self.show_toast("Đã áp dụng tên miền ngrok tĩnh.", false);
                                                        }
                                                        ui.add(
                                                            egui::TextEdit::singleline(&mut self.cfg.ngrok_domain)
                                                                .hint_text("ten-ban.ngrok-free.app")
                                                                .desired_width(ui.available_width().max(80.0)),
                                                        );
                                                    });
                                                });
                                            });
                                        }
                                    }

                                    ui.add_space(16.0);
                                    // Live VDD Code 43 Auto-Heal Alert Banner
                                    let vdd = self.engine.get_vdd_health();
                                    if vdd.installed && !vdd.healthy {
                                        studio_well(ui, pal, Some(pal.warn), egui::Margin::symmetric(13, 10), |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal(|ui| {
                                                ui.vertical(|ui| {
                                                    ui.label(text_semibold("Màn 3 ảo đang gặp lỗi / bị tắt", 12.2, pal.warn));
                                                    ui.label(egui::RichText::new(&vdd.status_label).size(11.0).color(pal.ink_2));
                                                });
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    if studio_btn(
                                                        ui,
                                                        "vdd_heal_banner_btn",
                                                        Some(Icon::Bolt),
                                                        "Khôi phục Màn 3",
                                                        BtnKind::Amber,
                                                        egui::vec2(0.0, 30.0),
                                                        pal,
                                                    )
                                                    .clicked()
                                                    {
                                                        repair_vdd_driver(
                                                            &self.root_dir,
                                                            &vdd.instance_id,
                                                            vdd.integrated_gpu.as_deref(),
                                                        );
                                                        self.show_toast("Đang tự động khởi động lại Màn 3 ảo (~4 giây)...", false);
                                                    }
                                                });
                                            });
                                        });
                                        ui.add_space(12.0);
                                    }

                                    // Display Picker Section
                                    ui.horizontal(|ui| {
                                        ui.label(text_semibold("Màn hình gửi sang iPad / Android", 12.4, pal.ink));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            if studio_btn(
                                                ui,
                                                "rescan_mon_btn",
                                                Some(Icon::Refresh),
                                                "Quét lại",
                                                BtnKind::Secondary,
                                                egui::vec2(0.0, 26.0),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                self.engine.refresh_monitors();
                                                self.engine.refresh_vdd_health();
                                                self.vdd_display_state = self.engine.refresh_vdd_display_state();
                                                self.show_toast("Đã quét lại danh sách màn hình & driver Màn 3.", false);
                                            }
                                            if vdd.installed
                                                && studio_btn(
                                                    ui,
                                                    "fix_vdd_mini_btn",
                                                    Some(Icon::Bolt),
                                                    "Fix Màn 3",
                                                    BtnKind::Ghost,
                                                    egui::vec2(0.0, 26.0),
                                                    pal,
                                                )
                                                .on_hover_text("Disable ➔ Enable Virtual Display Driver & bật Extend")
                                                .clicked()
                                            {
                                                repair_vdd_driver(
                                                    &self.root_dir,
                                                    &vdd.instance_id,
                                                    vdd.integrated_gpu.as_deref(),
                                                );
                                                self.show_toast("Đang khởi động lại Màn 3 ảo...", false);
                                            }
                                        });
                                    });
                                    ui.add_space(6.0);

                                    let selected_mon_label = status
                                        .screens
                                        .get(status.monitor)
                                        .map(|m| {
                                            format!(
                                                "Màn {}  ·  {}×{}  ({})",
                                                m.index + 1,
                                                m.width,
                                                m.height,
                                                if m.primary { "Chính" } else { "Phụ" }
                                            )
                                        })
                                        .unwrap_or_else(|| "Màn 1 (Chính)".to_string());

                                    egui::ComboBox::from_id_salt("mon_combo_v6")
                                        .selected_text(selected_mon_label)
                                        .width(ui.available_width())
                                        .show_ui(ui, |ui| {
                                            for m in &status.screens {
                                                let lbl = format!(
                                                    "Màn {}  ·  {}×{}  ({})",
                                                    m.index + 1,
                                                    m.width,
                                                    m.height,
                                                    if m.primary { "Chính" } else { "Phụ" }
                                                );
                                                if ui.selectable_label(m.index == status.monitor, lbl).clicked() {
                                                    self.cfg.monitor_index = m.index;
                                                    self.engine.set_monitor(m.index);
                                                    self.save_cfg();
                                                    self.show_toast(format!("Đã chuyển sang phát Màn {}.", m.index + 1), false);
                                                }
                                            }
                                        });

                                    // Compact Virtual Monitor 3 quick control well
                                    if let Some(vstate) = self.vdd_display_state {
                                        ui.add_space(10.0);
                                        let low_res = vstate.attached && (vstate.width < 1600 || vstate.height < 1200);
                                        let v_col = if !vstate.attached {
                                            pal.ink_2
                                        } else if low_res {
                                            pal.warn
                                        } else {
                                            pal.ok
                                        };
                                        studio_well(ui, pal, if vstate.attached { Some(v_col) } else { None }, egui::Margin::symmetric(12, 9), |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal(|ui| {
                                                let st_txt = if vstate.attached {
                                                    format!("Màn 3 ảo: {}×{} · {}Hz", vstate.width, vstate.height, vstate.hz)
                                                } else {
                                                    "Màn 3 ảo: Đang tắt (gọn 2 màn)".to_string()
                                                };
                                                ui.label(text_semibold(st_txt, 11.7, v_col));
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    if vstate.attached {
                                                        if studio_btn(
                                                            ui,
                                                            "conn_vdd_off",
                                                            None,
                                                            "Tắt Màn 3",
                                                            BtnKind::Danger,
                                                            egui::vec2(0.0, 26.0),
                                                            pal,
                                                        )
                                                        .clicked()
                                                        {
                                                            self.detach_vdd_now();
                                                        }
                                                        if low_res
                                                            && studio_btn(
                                                                ui,
                                                                "conn_vdd_retina",
                                                                None,
                                                                "2048×1536",
                                                                BtnKind::Amber,
                                                                egui::vec2(0.0, 26.0),
                                                                pal,
                                                            )
                                                            .clicked()
                                                        {
                                                            match set_vdd_resolution(2048, 1536, 60) {
                                                                Ok(msg) => {
                                                                    std::thread::sleep(Duration::from_millis(160));
                                                                    self.engine.refresh_monitors();
                                                                    self.vdd_display_state = self.engine.refresh_vdd_display_state();
                                                                    if let Some(s) = self.vdd_display_state {
                                                                        self.cfg.vdd_saved_w = s.width;
                                                                        self.cfg.vdd_saved_h = s.height;
                                                                        self.save_cfg();
                                                                    }
                                                                    self.show_toast(msg, false);
                                                                }
                                                                Err(e) => self.show_toast(e, true),
                                                            }
                                                        }
                                                    } else if studio_btn(
                                                        ui,
                                                        "conn_vdd_on",
                                                        Some(Icon::Monitor),
                                                        "Bật Màn 3 ảo",
                                                        BtnKind::Primary,
                                                        egui::vec2(0.0, 26.0),
                                                        pal,
                                                    )
                                                    .clicked()
                                                    {
                                                        self.attach_vdd_now();
                                                    }
                                                });
                                            });
                                            ui.add_space(4.0);
                                            if animated_toggle(
                                                ui,
                                                "conn_auto_vdd_toggle",
                                                &mut self.cfg.auto_toggle_vdd_with_app,
                                                "Tự bật Màn 3 khi mở app & tự tắt khi Thoát hẳn",
                                                None,
                                                pal,
                                            ) {
                                                self.save_cfg();
                                            }
                                        });
                                    }

                                    ui.add_space(16.0);
                                    // 2x2 Interactive USB Video Profile Cards
                                    ui.label(text_semibold("Cấu hình H.264 Native (Chống tụt FPS màn chính)", 12.4, pal.ink));
                                    ui.add_space(7.0);
                                    let prof_gap = 8.0;
                                    let prof_w = ((ui.available_width() - prof_gap) * 0.5).max(120.0);
                                    for row in 0..2 {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = prof_gap;
                                            for col in 0..2 {
                                                let (key, title, spec, badge) = USB_PROFILE_CARDS[row * 2 + col];
                                                let active = self.cfg.usb_video_profile == key;
                                                let (rect, resp) = ui.allocate_exact_size(
                                                    egui::vec2(prof_w, 54.0),
                                                    egui::Sense::click(),
                                                );
                                                let id = ui.make_persistent_id(("prof_card", key));
                                                let h_t = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), 0.13);
                                                let a_t = ui.ctx().animate_bool_with_time(id.with("a"), active, 0.16);
                                                let p = ui.painter();

                                                if a_t > 0.05 {
                                                    paint_smooth_shadow(
                                                        p,
                                                        rect,
                                                        10.0,
                                                        5.0,
                                                        with_alpha(pal.accent, (a_t * 38.0) as u8),
                                                    );
                                                }
                                                let top_c = lerp_color(
                                                    lerp_color(pal.well, pal.surface_2, h_t * 0.65),
                                                    lerp_color(pal.surface_top, pal.accent, if pal.is_light { 0.10 } else { 0.16 }),
                                                    a_t,
                                                );
                                                let bot_c = lerp_color(pal.well, pal.surface, a_t.max(h_t * 0.5));
                                                let stroke_c = lerp_color(
                                                    lerp_color(pal.border, lighten(pal.border, 0.25), h_t),
                                                    pal.accent,
                                                    a_t,
                                                );
                                                paint_smooth_gradient_rect(
                                                    p,
                                                    rect,
                                                    10.0,
                                                    top_c,
                                                    bot_c,
                                                    None,
                                                    Some((1.0 + a_t * 0.6, stroke_c)),
                                                );

                                                p.text(
                                                    egui::pos2(rect.min.x + 11.0, rect.min.y + 17.0),
                                                    egui::Align2::LEFT_CENTER,
                                                    title,
                                                    font_semibold(11.8),
                                                    if active { pal.ink } else { lerp_color(pal.ink_2, pal.ink, h_t) },
                                                );
                                                p.text(
                                                    egui::pos2(rect.min.x + 11.0, rect.min.y + 37.0),
                                                    egui::Align2::LEFT_CENTER,
                                                    spec,
                                                    egui::FontId::monospace(10.3),
                                                    pal.ink_2,
                                                );

                                                // Small right badge pill
                                                let b_col = if active { pal.accent } else { pal.ink_2 };
                                                let bg = ui.fonts(|f| f.layout_no_wrap(badge.to_string(), font_semibold(9.6), b_col));
                                                let br = egui::Rect::from_min_size(
                                                    egui::pos2(rect.max.x - bg.size().x - 18.0, rect.min.y + 28.0),
                                                    egui::vec2(bg.size().x + 10.0, 17.0),
                                                );
                                                paint_smooth_rect(
                                                    p,
                                                    br,
                                                    5.0,
                                                    with_alpha(b_col, if active { 32 } else { 20 }),
                                                    None,
                                                );
                                                p.galley(
                                                    egui::pos2(br.min.x + 5.0, br.center().y - bg.size().y * 0.5),
                                                    bg,
                                                    b_col,
                                                );

                                                if active {
                                                    p.circle_filled(egui::pos2(rect.max.x - 12.0, rect.min.y + 13.0), 4.0, pal.accent);
                                                }
                                                if resp.hovered() {
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                if resp.clicked() && !active {
                                                    self.cfg.usb_video_profile = key.to_string();
                                                    self.engine.set_usb_video_profile(key.to_string());
                                                    self.save_cfg();
                                                    self.show_toast(format!("Đã chọn cấu hình video: {} ({})", title, spec), false);
                                                }
                                            }
                                        });
                                        ui.add_space(7.0);
                                    }

                                    ui.add_space(6.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        ui.label(egui::RichText::new("Chất lượng Web / Wi-Fi:").size(11.6).color(pal.ink_2));
                                        let cur_q_label = QUALITY_ITEMS
                                            .iter()
                                            .find(|(k, _)| *k == self.cfg.quality)
                                            .map(|(_, v)| *v)
                                            .unwrap_or(QUALITY_ITEMS[0].1);
                                        egui::ComboBox::from_id_salt("qual_combo_v6")
                                            .selected_text(cur_q_label)
                                            .width(ui.available_width().max(140.0))
                                            .show_ui(ui, |ui| {
                                                for &(k, lbl) in &QUALITY_ITEMS {
                                                    if ui.selectable_label(self.cfg.quality == k, lbl).clicked() {
                                                        self.cfg.quality = k.to_string();
                                                        self.engine.set_quality(k.to_string());
                                                        self.save_cfg();
                                                        self.show_toast(format!("Chất lượng Web: {}", lbl), false);
                                                    }
                                                }
                                            });
                                    });
                                });
                        },
                    );
                },
            );

            ui.add_space(gap);

            // ---------------- RIGHT COLUMN: Elevated QR Pairing Card OR USB/ADB Studio Card ----------------
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, avail_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(right_w);
                    ui.set_max_width(right_w);

                    let right_accent = if self.cfg.mode == NetMode::UsbLightning {
                        pal.accent_glow
                    } else {
                        pal.accent
                    };
                    studio_card(
                        ui,
                        "connect_right_card",
                        pal,
                        Some(right_accent),
                        avail_h,
                        egui::Margin::same(18),
                        |ui| {
                            ui.set_width(ui.available_width());
                            let scroll_h = (avail_h - 36.0).max(260.0);
                            egui::ScrollArea::vertical()
                                .id_salt("connect_right_scroll")
                                .max_height(scroll_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    if self.cfg.mode == NetMode::UsbLightning {
                                        self.render_connect_usb_panel(ui, ctx, pal, time);
                                    } else {
                                        self.render_connect_qr_panel(ui, ctx, pal, full_url, avail_h);
                                    }
                                });
                        },
                    );
                },
            );
        });
    }

    fn render_connect_usb_panel(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        pal: &ThemePalette,
        time: f64,
    ) {
        let usb = self.engine.get_usb_status();
        let adb = self.engine.get_adb_status();

        card_header(
            ui,
            pal,
            Icon::Usb,
            pal.accent_glow,
            "USB Trực tiếp (iOS & Android)",
            "H.264 60–120 FPS & Stream Deck thẳng qua dây USB — độ trễ siêu thấp.",
        );
        ui.add_space(14.0);

        // Live iOS USB Diagnostic Well
        studio_well(
            ui,
            pal,
            Some(if usb.connected { pal.ok } else { pal.accent_glow }),
            egui::Margin::same(13),
            |ui| {
                ui.set_width(ui.available_width());
                let rows = [
                    (
                        "Apple Mobile Device Service",
                        if usb.service_available { "Đang chạy" } else { "Chưa chạy" },
                        if usb.service_available { pal.ok } else { pal.danger },
                        usb.service_available,
                    ),
                    (
                        "Thiết bị cáp USB (iOS)",
                        if usb.devices.is_empty() {
                            "Chưa phát hiện cáp"
                        } else {
                            "Đã nhận iPad / iPhone"
                        },
                        if usb.devices.is_empty() { pal.ink_2 } else { pal.ok },
                        !usb.devices.is_empty(),
                    ),
                    (
                        "Đường hầm StreamDesk USB",
                        if usb.connected {
                            "Đang truyền (< 2 ms)"
                        } else {
                            "Chờ mở app StreamDesk"
                        },
                        if usb.connected { pal.ok } else { pal.accent },
                        usb.connected,
                    ),
                ];
                for (i, (lbl, val, col, pulse)) in rows.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(*lbl).size(12.0).color(pal.ink_2));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            status_pill(ui, pal, *col, val, *pulse, time);
                        });
                    });
                    if i < 2 {
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(6.0);
                    }
                }
            },
        );

        ui.add_space(12.0);
        // iPad Air 1 / iOS Guide Box
        studio_well(ui, pal, None, egui::Margin::same(12), |ui| {
            ui.set_width(ui.available_width());
            ui.label(text_semibold("Hướng dẫn nhanh cho iPad / iPhone (iOS 12+)", 12.2, pal.ink));
            ui.add_space(5.0);
            for (num, text) in [
                ("1", "Cài StreamDesk-iOS12.ipa qua Sideloadly (chỉ cần làm 1 lần)."),
                ("2", "Cắm cáp Type-C to Lightning vào PC và bấm 'Tin cậy' trên iPad."),
                ("3", "Mở app StreamDesk — màn hình 4:4:4 & Deck tự nối ngay không cần PIN!"),
            ] {
                ui.horizontal(|ui| {
                    let (nr, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                    ui.painter().circle_filled(nr.center(), 8.5, with_alpha(pal.accent, 34));
                    ui.painter().text(
                        nr.center(),
                        egui::Align2::CENTER_CENTER,
                        num,
                        font_bold(10.0),
                        pal.accent,
                    );
                    ui.label(egui::RichText::new(text).size(11.3).color(pal.ink_2));
                });
                ui.add_space(3.0);
            }
        });

        ui.add_space(10.0);
        let local_ipa = self.root_dir.join("StreamDesk-iOS12.ipa");
        let ipa_lbl = if local_ipa.exists() {
            "Mở thư mục chứa StreamDesk-iOS12.ipa"
        } else {
            "Tải StreamDesk-iOS12.ipa (GitHub Releases)"
        };
        if studio_btn(
            ui,
            "open_ipa_btn",
            Some(Icon::External),
            ipa_lbl,
            BtnKind::Primary,
            egui::vec2(ui.available_width(), 36.0),
            pal,
        )
        .clicked()
        {
            if local_ipa.exists() {
                if let Some(dir) = self.root_dir.to_str() {
                    shell_execute("open", dir, "", "");
                }
            } else {
                shell_execute(
                    "open",
                    "https://github.com/BenWork17/stream-desk-ios/releases",
                    "",
                    "",
                );
            }
        }

        ui.add_space(12.0);
        // Android USB (ADB Reverse) Studio Card
        let adb_ready = adb.active_serial.is_some();
        let adb_unauth = adb.devices.iter().any(|d| d.state == "unauthorized");
        let adb_col = if adb_ready {
            pal.ok
        } else if adb_unauth {
            pal.warn
        } else {
            pal.ink_2
        };
        studio_well(
            ui,
            pal,
            if adb_ready || adb_unauth { Some(adb_col) } else { None },
            egui::Margin::same(12),
            |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (ir, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                    paint_icon(ui.painter(), ir.center(), 15.0, Icon::Android, adb_col);
                    ui.label(text_semibold("Android USB (ADB Reverse)", 12.5, pal.ink));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let pill_txt = if adb_ready {
                            "Sẵn sàng :8585 & :8587"
                        } else if adb_unauth {
                            "Cần Cho phép USB"
                        } else if adb.adb_available {
                            "ADB sẵn sàng"
                        } else {
                            "Chưa thấy ADB"
                        };
                        status_pill(ui, pal, adb_col, pill_txt, adb_ready, time);
                    });
                });
                ui.add_space(5.0);
                ui.label(
                    egui::RichText::new(&adb.status_text)
                        .size(11.3)
                        .color(if adb_ready { pal.ok } else { pal.ink_2 }),
                );
                if !adb.devices.is_empty() {
                    ui.add_space(5.0);
                    for dev in &adb.devices {
                        let rev_tag = if dev.reversed { " · :8585/:8587 ✓" } else { "" };
                        ui.label(
                            egui::RichText::new(format!(
                                "• {} ({}) [{}]{}",
                                dev.model, dev.serial, dev.state, rev_tag
                            ))
                            .size(11.0)
                            .monospace()
                            .color(if dev.reversed { pal.ink } else { pal.ink_2 }),
                        );
                    }
                }
                ui.add_space(8.0);
                if studio_btn(
                    ui,
                    "open_apk_btn",
                    Some(Icon::External),
                    "Tải StreamDesk-Android.apk (GitHub Releases)",
                    BtnKind::Secondary,
                    egui::vec2(ui.available_width(), 32.0),
                    pal,
                )
                .clicked()
                {
                    shell_execute(
                        "open",
                        "https://github.com/BenWork17/stream-desk-ios/releases/tag/android-latest",
                        "",
                        "",
                    );
                }
            },
        );

        if let Some(tether_ip) = usb.tether_ip {
            let tether_url = format!("http://{}:{}/?pin={}", tether_ip, self.cfg.port, self.cfg.pin);
            ui.add_space(10.0);
            studio_well(ui, pal, Some(pal.ok), egui::Margin::same(11), |ui| {
                ui.set_width(ui.available_width());
                ui.label(text_semibold("Phát hiện USB Tethering (Safari)", 11.8, pal.ok));
                ui.label(egui::RichText::new(&tether_url).size(11.2).monospace().color(pal.ink));
                ui.add_space(4.0);
                if studio_btn(
                    ui,
                    "copy_tether_btn",
                    Some(Icon::Copy),
                    "Sao chép link USB Safari",
                    BtnKind::Secondary,
                    egui::vec2(0.0, 28.0),
                    pal,
                )
                .clicked()
                {
                    ctx.copy_text(tether_url);
                    self.show_toast("Đã sao chép link USB Tethering Safari!", false);
                }
            });
        }

        // Quick Actions Strip at Bottom
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let half = ((ui.available_width() - 8.0) * 0.5).max(110.0);
            if studio_btn(
                ui,
                "usb_open_web_btn",
                Some(Icon::External),
                "Mở Web Studio",
                BtnKind::Secondary,
                egui::vec2(half, 32.0),
                pal,
            )
            .clicked()
            {
                let local_url = format!("http://127.0.0.1:{}/?pin={}", self.cfg.port, self.cfg.pin);
                shell_execute("open", &local_url, "", "");
            }
            ui.add_space(8.0);
            if studio_btn(
                ui,
                "usb_fw_btn",
                Some(Icon::Shield),
                "Mở Tường lửa",
                BtnKind::Secondary,
                egui::vec2(half, 32.0),
                pal,
            )
            .clicked()
            {
                self.open_windows_firewall();
            }
        });
    }

    fn render_connect_qr_panel(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        pal: &ThemePalette,
        full_url: &str,
        avail_h: f32,
    ) {
        card_header(
            ui,
            pal,
            Icon::QrCode,
            pal.accent,
            "Quét QR bằng Camera iPad / Điện thoại",
            "Tự động đăng nhập bằng mã PIN cố định — hỗ trợ Safari, Chrome & App.",
        );
        ui.add_space(16.0);

        // Glowing Scanner-Bracket QR Hero Frame
        let qr_sz = (ui.available_width() * 0.52)
            .min((avail_h * 0.36).max(176.0))
            .clamp(176.0, 240.0);
        let frame_sz = qr_sz + 32.0;

        ui.vertical_centered(|ui| {
            let (outer, _) = ui.allocate_exact_size(egui::vec2(frame_sz, frame_sz), egui::Sense::hover());
            let p = ui.painter();

            // Soft glowing backdrop halo
            paint_radial_bloom(
                p,
                outer.expand(24.0),
                outer.center(),
                frame_sz * 0.68,
                pal.accent,
                if pal.is_light { 24 } else { 36 },
            );

            // Dark beveled surround
            paint_smooth_gradient_rect(
                p,
                outer,
                22.0,
                pal.surface_top,
                pal.well,
                None,
                Some((1.0, with_alpha(pal.accent, 110))),
            );

            // 4 sleek scanner corner brackets
            let brk = 18.0;
            let ins = 7.0;
            let bst = egui::Stroke::new(2.4_f32, pal.accent);
            let corners = [
                (outer.min + egui::vec2(ins, ins), 1.0_f32, 1.0_f32),
                (egui::pos2(outer.max.x - ins, outer.min.y + ins), -1.0, 1.0),
                (egui::pos2(outer.min.x + ins, outer.max.y - ins), 1.0, -1.0),
                (outer.max - egui::vec2(ins, ins), -1.0, -1.0),
            ];
            for (pt, dx, dy) in corners {
                p.line_segment([pt, egui::pos2(pt.x + dx * brk, pt.y)], bst);
                p.line_segment([pt, egui::pos2(pt.x, pt.y + dy * brk)], bst);
            }

            // Crisp pure white QR tile
            let tile = egui::Rect::from_center_size(outer.center(), egui::vec2(qr_sz + 12.0, qr_sz + 12.0));
            paint_smooth_rect(p, tile, 14.0, egui::Color32::WHITE, None);
            let img_r = egui::Rect::from_center_size(outer.center(), egui::vec2(qr_sz, qr_sz));
            if let Some(tex) = &self.qr_texture {
                p.image(
                    tex.id(),
                    img_r,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            } else {
                p.text(
                    img_r.center(),
                    egui::Align2::CENTER_CENTER,
                    "Đang tạo mã QR...",
                    font_semibold(12.2),
                    egui::Color32::from_rgb(76, 82, 96),
                );
            }
        });

        ui.add_space(16.0);
        // Fixed PIN Pill Well
        studio_well(ui, pal, Some(pal.ok), egui::Margin::symmetric(14, 11), |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let (kr, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                        paint_icon(ui.painter(), kr.center(), 11.5, Icon::Key, pal.ok);
                        ui.label(egui::RichText::new("MÃ PIN CỐ ĐỊNH").size(10.0).color(pal.ink_2));
                    });
                    let spaced_pin: String = self
                        .cfg
                        .pin
                        .chars()
                        .map(|c| c.to_string())
                        .collect::<Vec<_>>()
                        .join(" ");
                    ui.label(
                        egui::RichText::new(spaced_pin)
                            .font(font_mono_bold(22.0))
                            .color(pal.ok),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if studio_btn(
                        ui,
                        "regen_pin_btn",
                        Some(Icon::Refresh),
                        "Đổi PIN",
                        BtnKind::Secondary,
                        egui::vec2(0.0, 30.0),
                        pal,
                    )
                    .clicked()
                    {
                        let new_pin = generate_pin();
                        self.cfg.pin = new_pin.clone();
                        self.engine.set_pin(new_pin);
                        self.save_cfg();
                        self.show_toast(format!("Đã tạo mã PIN mới: {}", self.cfg.pin), false);
                    }
                    if studio_btn(
                        ui,
                        "copy_pin_btn",
                        Some(Icon::Copy),
                        "Copy",
                        BtnKind::Ghost,
                        egui::vec2(0.0, 30.0),
                        pal,
                    )
                    .clicked()
                    {
                        ctx.copy_text(self.cfg.pin.clone());
                        self.show_toast("Đã sao chép mã PIN vào Clipboard.", false);
                    }
                });
            });
        });

        ui.add_space(12.0);
        ui.label(text_semibold("Địa chỉ truy cập kèm PIN", 11.8, pal.ink_2));
        ui.add_space(5.0);
        let mut url_display = if full_url.is_empty() {
            "Đang khởi tạo đường dẫn kết nối...".to_string()
        } else {
            full_url.to_string()
        };
        ui.add(
            egui::TextEdit::singleline(&mut url_display)
                .desired_width(ui.available_width())
                .font(egui::TextStyle::Monospace),
        );

        ui.add_space(10.0);
        if studio_btn(
            ui,
            "copy_full_url_btn",
            Some(Icon::Copy),
            "Sao chép link kèm mã PIN",
            BtnKind::Primary,
            egui::vec2(ui.available_width(), 38.0),
            pal,
        )
        .clicked()
            && !full_url.is_empty()
        {
            ctx.copy_text(full_url.to_string());
            self.show_toast("Đã sao chép link kèm mã PIN vào Clipboard.", false);
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let half = ((ui.available_width() - 8.0) * 0.5).max(110.0);
            if studio_btn(
                ui,
                "qr_open_web_btn",
                Some(Icon::External),
                "Mở Web Studio",
                BtnKind::Secondary,
                egui::vec2(half, 32.0),
                pal,
            )
            .clicked()
            {
                let target = if !full_url.is_empty() {
                    full_url.to_string()
                } else {
                    format!("http://127.0.0.1:{}/?pin={}", self.cfg.port, self.cfg.pin)
                };
                shell_execute("open", &target, "", "");
            }
            ui.add_space(8.0);
            if studio_btn(
                ui,
                "qr_fw_btn",
                Some(Icon::Shield),
                "Mở Tường lửa",
                BtnKind::Secondary,
                egui::vec2(half, 32.0),
                pal,
            )
            .clicked()
            {
                self.open_windows_firewall();
            }
        });
    }

    // =========================================================================
    // TAB 2: IPAD THEMES & EXACT 4:3 CINEMA LIVE PREVIEW
    // =========================================================================

    fn render_themes_tab(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, time: f64) {
        let mobile_pal = palette_by_id(&self.cfg.theme);
        let mut ui_changed = false;

        if self.cfg.dashboard.pinned_indices.len() < 4 {
            let defaults = [6usize, 7, 8, 9];
            while self.cfg.dashboard.pinned_indices.len() < 4 {
                self.cfg
                    .dashboard
                    .pinned_indices
                    .push(defaults[self.cfg.dashboard.pinned_indices.len()]);
            }
        }

        let gap = 16.0;
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();
        let left_w = ((avail_w - gap) * 0.49).max(320.0);
        let right_w = (avail_w - gap - left_w).max(320.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // ---------------- LEFT COLUMN: Theme Swatches, Layouts, Toggles & Pinned Keys ----------------
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, avail_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(left_w);
                    ui.set_max_width(left_w);

                    studio_card(
                        ui,
                        "themes_left_card",
                        pal,
                        Some(mobile_pal.accent),
                        avail_h,
                        egui::Margin::same(18),
                        |ui| {
                            ui.set_width(ui.available_width());
                            let scroll_h = (avail_h - 36.0).max(260.0);
                            egui::ScrollArea::vertical()
                                .id_salt("ipad_customizer_scroll_v6")
                                .max_height(scroll_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    card_header(
                                        ui,
                                        pal,
                                        Icon::Palette,
                                        mobile_pal.accent,
                                        "Tùy biến Dashboard iPad 4:3",
                                        "Chỉnh bảng màu, bố cục màn ngang, trình phát video & phím ghim — đồng bộ tức thì.",
                                    );
                                    ui.add_space(10.0);

                                    // 1. 2x3 Interactive Rich Theme Swatch Cards
                                    ui.label(text_semibold("1. Bảng màu chủ đề (6 Studio Themes)", 12.2, pal.ink));
                                    ui.add_space(5.0);
                                    let sw_gap = 7.0;
                                    let sw_w = ((ui.available_width() - sw_gap) * 0.5).max(125.0);
                                    for row in 0..3 {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = sw_gap;
                                            for col in 0..2 {
                                                let theme = THEMES[row * 2 + col];
                                                let is_sel = self.cfg.theme == theme.id;
                                                let (rect, resp) = ui.allocate_exact_size(
                                                    egui::vec2(sw_w, 45.0),
                                                    egui::Sense::click(),
                                                );
                                                let id = ui.make_persistent_id(("theme_swatch", theme.id));
                                                let h_t = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), 0.14);
                                                let s_t = ui.ctx().animate_bool_with_time(id.with("s"), is_sel, 0.16);
                                                let p = ui.painter();

                                                if s_t > 0.05 {
                                                    paint_smooth_shadow(
                                                        p,
                                                        rect,
                                                        10.0,
                                                        5.0,
                                                        with_alpha(theme.accent, (s_t * 40.0) as u8),
                                                    );
                                                }
                                                let bg_top = lerp_color(
                                                    lerp_color(pal.well, pal.surface_2, h_t * 0.7),
                                                    lerp_color(pal.surface_top, theme.accent, if pal.is_light { 0.08 } else { 0.14 }),
                                                    s_t,
                                                );
                                                let bg_bot = lerp_color(pal.well, pal.surface, s_t.max(h_t * 0.5));
                                                paint_smooth_gradient_rect(
                                                    p,
                                                    rect,
                                                    10.0,
                                                    bg_top,
                                                    bg_bot,
                                                    None,
                                                    Some((
                                                        1.0 + s_t * 0.7,
                                                        lerp_color(pal.border, theme.accent, s_t.max(h_t * 0.45)),
                                                    )),
                                                );

                                                // Mini Live UI Swatch Chip
                                                let chip = egui::Rect::from_min_size(
                                                    egui::pos2(rect.min.x + 7.0, rect.min.y + 6.5),
                                                    egui::vec2(38.0, 32.0),
                                                );
                                                paint_smooth_rect(p, chip, 6.0, theme.bg, Some((0.8, theme.border)));
                                                paint_smooth_rect(
                                                    p,
                                                    egui::Rect::from_min_size(chip.min + egui::vec2(3.0, 3.5), egui::vec2(8.0, 25.0)),
                                                    2.0,
                                                    theme.surface,
                                                    None,
                                                );
                                                paint_smooth_rect(
                                                    p,
                                                    egui::Rect::from_min_size(chip.min + egui::vec2(13.0, 3.5), egui::vec2(22.0, 14.0)),
                                                    2.5,
                                                    theme.accent,
                                                    None,
                                                );
                                                paint_smooth_rect(
                                                    p,
                                                    egui::Rect::from_min_size(chip.min + egui::vec2(13.0, 19.5), egui::vec2(10.0, 9.0)),
                                                    2.0,
                                                    theme.surface_2,
                                                    None,
                                                );
                                                paint_smooth_rect(
                                                    p,
                                                    egui::Rect::from_min_size(chip.min + egui::vec2(25.0, 19.5), egui::vec2(10.0, 9.0)),
                                                    2.0,
                                                    theme.ok,
                                                    None,
                                                );

                                                let tx = chip.max.x + 8.0;
                                                p.text(
                                                    egui::pos2(tx, rect.min.y + 16.0),
                                                    egui::Align2::LEFT_CENTER,
                                                    theme.name,
                                                    font_semibold(11.4),
                                                    if is_sel { pal.ink } else { lerp_color(pal.ink_2, pal.ink, h_t) },
                                                );
                                                let mode_tag = if theme.is_light { "Sáng · Studio" } else { "Tối · Studio" };
                                                p.text(
                                                    egui::pos2(tx, rect.min.y + 30.5),
                                                    egui::Align2::LEFT_CENTER,
                                                    mode_tag,
                                                    egui::FontId::proportional(9.6),
                                                    pal.ink_2,
                                                );

                                                if is_sel {
                                                    let ck = egui::pos2(rect.max.x - 12.0, rect.min.y + 13.0);
                                                    p.circle_filled(ck, 7.0, theme.accent);
                                                    paint_icon(p, ck, 8.0, Icon::Check, theme.accent_ink);
                                                }
                                                if resp.hovered() {
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                if resp.on_hover_text(theme.subtitle).clicked() && self.cfg.theme != theme.id {
                                                    self.cfg.theme = theme.id.to_string();
                                                    ui_changed = true;
                                                    self.show_toast(format!("Đã chuyển chủ đề sang '{}'.", theme.name), false);
                                                }
                                            }
                                        });
                                        ui.add_space(5.0);
                                    }

                                    if animated_toggle(
                                        ui,
                                        "sync_pc_theme_toggle",
                                        &mut self.cfg.sync_desktop_theme,
                                        "Đồng bộ màu chủ đề cho ứng dụng Windows PC",
                                        None,
                                        pal,
                                    ) {
                                        self.save_cfg();
                                    }

                                    ui.add_space(8.0);
                                    // 2. 3 Visual iPad 4:3 Layout Wireframe Cards
                                    ui.label(text_semibold("2. Bố cục màn hình ngang iPad", 12.2, pal.ink));
                                    ui.add_space(5.0);
                                    let avail_lw = ui.available_width();
                                    let l_gap = 7.0;
                                    let l_w = ((avail_lw - l_gap * 2.0) / 3.0).max(94.0);
                                    let wf_block = if pal.is_light { darken(pal.well, 0.09) } else { pal.surface_2 };
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = l_gap;
                                        for (lid, lname, lsub) in DASH_LAYOUTS {
                                            let sel = self.cfg.dashboard.layout == lid;
                                            let (rect, resp) = ui.allocate_exact_size(
                                                egui::vec2(l_w, 80.0),
                                                egui::Sense::click(),
                                            );
                                            let id = ui.make_persistent_id(("layout_card", lid));
                                            let h_t = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), 0.14);
                                            let s_t = ui.ctx().animate_bool_with_time(id.with("s"), sel, 0.16);
                                            let p = ui.painter();

                                            if s_t > 0.05 {
                                                paint_smooth_shadow(
                                                    p,
                                                    rect,
                                                    10.0,
                                                    5.0,
                                                    with_alpha(pal.accent, (s_t * 36.0) as u8),
                                                );
                                            }
                                            let top_c = lerp_color(pal.well, pal.surface_top, s_t.max(h_t * 0.6));
                                            paint_smooth_gradient_rect(
                                                p,
                                                rect,
                                                10.0,
                                                top_c,
                                                pal.well,
                                                None,
                                                Some((
                                                    1.0 + s_t * 0.7,
                                                    lerp_color(pal.border, pal.accent, s_t.max(h_t * 0.45)),
                                                )),
                                            );

                                            // Mini 4:3 Wireframe Diagram
                                            let wf = egui::Rect::from_min_size(
                                                egui::pos2(rect.min.x + 7.0, rect.min.y + 6.0),
                                                egui::vec2(rect.width() - 14.0, 38.0),
                                            );
                                            paint_smooth_rect(p, wf, 4.5, pal.bg, Some((0.7, pal.border)));
                                            let ac_top = if sel { lighten(pal.accent, 0.12) } else { wf_block };
                                            let ac_bot = if sel { darken(pal.accent, 0.15) } else { darken(wf_block, 0.06) };

                                            match lid {
                                                "media_focus" => {
                                                    let hero = egui::Rect::from_min_size(
                                                        wf.min + egui::vec2(3.0, 3.0),
                                                        egui::vec2(wf.width() - 6.0, 22.0),
                                                    );
                                                    paint_smooth_gradient_rect(p, hero, 3.0, ac_top, ac_bot, None, None);
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(
                                                            egui::pos2(wf.min.x + 3.0, wf.min.y + 27.0),
                                                            egui::vec2(wf.width() - 6.0, 8.0),
                                                        ),
                                                        2.0,
                                                        wf_block,
                                                        None,
                                                    );
                                                }
                                                "command" => {
                                                    let lw = (wf.width() - 8.0) * 0.36;
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(wf.min + egui::vec2(3.0, 3.0), egui::vec2(lw, 15.0)),
                                                        2.0,
                                                        wf_block,
                                                        None,
                                                    );
                                                    let hero = egui::Rect::from_min_size(
                                                        egui::pos2(wf.min.x + lw + 5.0, wf.min.y + 3.0),
                                                        egui::vec2(wf.width() - lw - 8.0, 15.0),
                                                    );
                                                    paint_smooth_gradient_rect(p, hero, 2.5, ac_top, ac_bot, None, None);
                                                    let kw = (wf.width() - 12.0) / 4.0;
                                                    for r in 0..2 {
                                                        for c in 0..4 {
                                                            paint_smooth_rect(
                                                                p,
                                                                egui::Rect::from_min_size(
                                                                    egui::pos2(
                                                                        wf.min.x + 3.0 + c as f32 * (kw + 2.0),
                                                                        wf.min.y + 20.5 + r as f32 * 8.0,
                                                                    ),
                                                                    egui::vec2(kw, 6.2),
                                                                ),
                                                                1.8,
                                                                wf_block,
                                                                None,
                                                            );
                                                        }
                                                    }
                                                }
                                                _ => {
                                                    let lw = (wf.width() - 8.0) * 0.40;
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(wf.min + egui::vec2(3.0, 3.0), egui::vec2(lw, 10.0)),
                                                        2.0,
                                                        wf_block,
                                                        None,
                                                    );
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(egui::pos2(wf.min.x + 3.0, wf.min.y + 15.0), egui::vec2(lw, 12.0)),
                                                        2.0,
                                                        wf_block,
                                                        None,
                                                    );
                                                    let hero = egui::Rect::from_min_size(
                                                        egui::pos2(wf.min.x + lw + 5.0, wf.min.y + 3.0),
                                                        egui::vec2(wf.width() - lw - 8.0, 24.0),
                                                    );
                                                    paint_smooth_gradient_rect(p, hero, 2.5, ac_top, ac_bot, None, None);
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(egui::pos2(wf.min.x + 3.0, wf.min.y + 29.0), egui::vec2(wf.width() - 6.0, 6.2)),
                                                        2.0,
                                                        wf_block,
                                                        None,
                                                    );
                                                }
                                            }

                                            p.text(
                                                egui::pos2(rect.center().x, rect.min.y + 55.0),
                                                egui::Align2::CENTER_CENTER,
                                                lname,
                                                font_semibold(11.1),
                                                if sel { pal.ink } else { pal.ink_2 },
                                            );
                                            p.text(
                                                egui::pos2(rect.center().x, rect.min.y + 68.5),
                                                egui::Align2::CENTER_CENTER,
                                                lsub,
                                                egui::FontId::proportional(9.2),
                                                pal.ink_2,
                                            );
                                            if resp.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if resp.clicked() && self.cfg.dashboard.layout != lid {
                                                self.cfg.dashboard.layout = lid.to_string();
                                                ui_changed = true;
                                                self.show_toast(format!("Đã đổi bố cục iPad sang '{}'.", lname), false);
                                            }
                                        }
                                    });

                                    ui.add_space(9.0);
                                    // 3. Media Cinema & Clock Controls (Animated Toggle Switches + Sliding Clock Bar)
                                    ui.label(text_semibold("3. Trình phát Cinema & Đồng hồ", 12.2, pal.ink));
                                    ui.add_space(4.0);
                                    studio_well(ui, pal, None, egui::Margin::symmetric(10, 6), |ui| {
                                        ui.set_width(ui.available_width());
                                        if animated_toggle(
                                            ui,
                                            "tgl_media_bg",
                                            &mut self.cfg.dashboard.show_media_backdrop,
                                            "Ảnh nền video tràn viền (Cinema Hero)",
                                            None,
                                            pal,
                                        ) {
                                            ui_changed = true;
                                        }
                                        if animated_toggle(
                                            ui,
                                            "tgl_media_tl",
                                            &mut self.cfg.dashboard.show_media_timeline,
                                            "Hiện thanh tiến trình tua chạm & nút ±10s",
                                            None,
                                            pal,
                                        ) {
                                            ui_changed = true;
                                        }
                                        if self.cfg.dashboard.layout != "command"
                                            && animated_toggle(
                                                ui,
                                                "tgl_quick_dock",
                                                &mut self.cfg.dashboard.show_quick_dock,
                                                "Hiện thanh Dock âm lượng & 4 phím ghim đáy",
                                                None,
                                                pal,
                                            )
                                        {
                                            ui_changed = true;
                                        }
                                    });

                                    ui.add_space(8.0);
                                    let mut cur_clk: &str = match self.cfg.dashboard.clock_style.as_str() {
                                        "24h" => "24h",
                                        "12h" => "12h",
                                        _ => "24h_sec",
                                    };
                                    let clk_items = [
                                        (CLOCK_STYLES[0].0, CLOCK_STYLES[0].1, None),
                                        (CLOCK_STYLES[1].0, CLOCK_STYLES[1].1, None),
                                        (CLOCK_STYLES[2].0, CLOCK_STYLES[2].1, None),
                                    ];
                                    if animated_segmented_bar(
                                        ui,
                                        "clock_style_seg",
                                        &clk_items,
                                        &mut cur_clk,
                                        32.0,
                                        pal,
                                    ) {
                                        self.cfg.dashboard.clock_style = cur_clk.to_string();
                                        ui_changed = true;
                                    }

                                    ui.add_space(9.0);
                                    // 4. 4 Pinned Quick Shortcuts Selector
                                    ui.label(text_semibold("4. 4 phím ghim nhanh trên Dashboard", 12.2, pal.ink));
                                    ui.add_space(5.0);
                                    let combo_w = ((ui.available_width() - 8.0) * 0.5).max(110.0);
                                    for row in 0..2 {
                                        ui.horizontal_top(|ui| {
                                            ui.spacing_mut().item_spacing.x = 8.0;
                                            for col in 0..2 {
                                                let slot = row * 2 + col;
                                                let cur_idx = self.cfg.dashboard.pinned_indices[slot]
                                                    .min(self.cfg.deck_buttons.len().saturating_sub(1));
                                                let cur_lbl = format!(
                                                    "Ô {}: {}",
                                                    slot + 1,
                                                    truncate_chars(&self.cfg.deck_buttons[cur_idx].label, 12)
                                                );
                                                egui::ComboBox::from_id_salt(format!("pin_slot_v6_{}", slot))
                                                    .selected_text(cur_lbl)
                                                    .width(combo_w)
                                                    .show_ui(ui, |ui| {
                                                        for (bi, btn) in self.cfg.deck_buttons.iter().enumerate() {
                                                            let txt = format!("#{} {}", bi + 1, btn.label);
                                                            if ui.selectable_label(cur_idx == bi, txt).clicked() {
                                                                self.cfg.dashboard.pinned_indices[slot] = bi;
                                                                ui_changed = true;
                                                            }
                                                        }
                                                    });
                                            }
                                        });
                                        ui.add_space(5.0);
                                    }
                                });
                        },
                    );
                },
            );

            ui.add_space(gap);

            // ---------------- RIGHT COLUMN: Realistic Sleek iPad Pro 4:3 Hardware Live Preview ----------------
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, avail_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(right_w);
                    ui.set_max_width(right_w);

                    studio_card(
                        ui,
                        "themes_right_card",
                        pal,
                        Some(mobile_pal.accent),
                        avail_h,
                        egui::Margin::same(18),
                        |ui| {
                            ui.set_width(ui.available_width());
                            let layout_name = DASH_LAYOUTS
                                .iter()
                                .find(|(id, _, _)| *id == self.cfg.dashboard.layout)
                                .map(|(_, n, _)| *n)
                                .unwrap_or("Studio 4:3");

                            ui.horizontal(|ui| {
                                card_header(
                                    ui,
                                    pal,
                                    Icon::Monitor,
                                    mobile_pal.accent,
                                    "Xem trước iPad 4:3 (Thời gian thực)",
                                    &format!("{}  ·  {}", layout_name, mobile_pal.name),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.allocate_ui(egui::vec2(168.0, 32.0), |ui| {
                                        let pg_items = [
                                            (0usize, "Dashboard", None),
                                            (1usize, "16 Phím", None),
                                        ];
                                        animated_segmented_bar(
                                            ui,
                                            "preview_page_seg",
                                            &pg_items,
                                            &mut self.preview_page,
                                            30.0,
                                            pal,
                                        );
                                    });
                                });
                            });

                            ui.add_space(16.0);
                            let tele = self.engine.get_telemetry();
                            let avail_pw = ui.available_width();
                            let max_ph = (avail_h - 196.0).max(230.0);
                            let preview_w = avail_pw.min(max_ph * 4.0 / 3.0).max(270.0).min(avail_pw);
                            let preview_h = preview_w * 0.75;

                            let outer_rect = ui
                                .horizontal(|ui| {
                                    let pad_x = ((avail_pw - preview_w) * 0.5).max(0.0);
                                    if pad_x > 0.5 {
                                        ui.add_space(pad_x);
                                    }
                                    let (r, _) = ui.allocate_exact_size(
                                        egui::vec2(preview_w, preview_h),
                                        egui::Sense::hover(),
                                    );
                                    r
                                })
                                .inner;

                            self.paint_ipad_pro_preview(ui, outer_rect, &mobile_pal, &tele, time);

                            ui.add_space(16.0);
                            let has_art = self.media_thumb_tex.is_some();
                            studio_well(
                                ui,
                                pal,
                                Some(if has_art { pal.ok } else { mobile_pal.accent }),
                                egui::Margin::symmetric(13, 10),
                                |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(text_semibold(
                                            "Đồng bộ ảnh nền Cinema & Tua chạm (GSMTC)",
                                            11.9,
                                            if has_art { pal.ok } else { pal.ink },
                                        ));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            status_pill(
                                                ui,
                                                pal,
                                                if has_art { pal.ok } else { pal.ink_2 },
                                                if has_art { "Live Artwork" } else { "Sẵn sàng" },
                                                has_art,
                                                time,
                                            );
                                        });
                                    });
                                    ui.add_space(4.0);
                                    let art_status = if has_art {
                                        format!(
                                            "Đang lấy ảnh nền tràn viền từ {} — đồng bộ mượt tới iPad!",
                                            if tele.media.app.is_empty() { "Windows Media" } else { &tele.media.app }
                                        )
                                    } else {
                                        "Mở YouTube, Spotify hoặc video trên PC để ảnh nền tràn viền tự đồng bộ.".to_string()
                                    };
                                    ui.label(egui::RichText::new(art_status).size(11.1).color(pal.ink_2));
                                },
                            );
                        },
                    );
                },
            );
        });

        if ui_changed {
            self.sync_ui_to_mobile();
        }
    }

    fn paint_ipad_pro_preview(
        &self,
        ui: &egui::Ui,
        outer_rect: egui::Rect,
        mobile_pal: &ThemePalette,
        tele: &crate::telemetry::SystemTelemetry,
        time: f64,
    ) {
        let p = ui.painter();

        // Ambient glow behind iPad chassis
        paint_radial_bloom(
            p,
            outer_rect.expand(26.0),
            outer_rect.center(),
            outer_rect.width() * 0.56,
            mobile_pal.accent,
            34,
        );

        // Deep chassis drop shadow
        paint_smooth_shadow(
            p,
            outer_rect.translate(egui::vec2(0.0, 7.0)),
            20.0,
            13.0,
            egui::Color32::from_black_alpha(125),
        );

        // Anodized machined aluminum outer frame + jet-black glass bezel
        paint_smooth_gradient_rect(
            p,
            outer_rect,
            20.0,
            egui::Color32::from_rgb(44, 48, 56),
            egui::Color32::from_rgb(18, 20, 24),
            None,
            Some((1.1, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 42))),
        );
        let bezel = outer_rect.shrink(2.5);
        paint_smooth_rect(p, bezel, 18.0, egui::Color32::from_rgb(8, 9, 12), None);

        // Front camera lens dot centered on top bezel
        let cam = egui::pos2(bezel.center().x, bezel.min.y + 4.5);
        p.circle_filled(cam, 2.3, egui::Color32::from_rgb(24, 30, 44));
        p.circle_filled(egui::pos2(cam.x - 0.5, cam.y - 0.5), 0.8, egui::Color32::from_rgb(76, 130, 210));

        // Inner 4:3 iPad Screen
        let scr = outer_rect.shrink(11.0);
        paint_smooth_gradient_rect(
            p,
            scr,
            11.0,
            mobile_pal.bg,
            mobile_pal.bg_deep,
            Some((
                egui::pos2(scr.min.x + scr.width() * 0.72, scr.min.y + scr.height() * 0.2),
                scr.width() * 0.65,
                mobile_pal.accent,
                if mobile_pal.is_light { 0.08 } else { 0.16 },
            )),
            None,
        );

        // Top Studio Header inside iPad mockup
        let dot_pulse = ((time * 2.2).sin() as f32 * 0.5 + 0.5) * 2.0;
        let dot_c = egui::pos2(scr.min.x + 13.0, scr.min.y + 12.0);
        p.circle_filled(dot_c, 3.2 + dot_pulse, with_alpha(mobile_pal.accent, 65));
        p.circle_filled(dot_c, 3.0, mobile_pal.accent);
        p.text(
            egui::pos2(scr.min.x + 21.0, scr.min.y + 12.0),
            egui::Align2::LEFT_CENTER,
            "StreamDesk Studio",
            font_semibold(9.8),
            mobile_pal.ink,
        );
        p.text(
            egui::pos2(scr.max.x - 10.0, scr.min.y + 12.0),
            egui::Align2::RIGHT_CENTER,
            &tele.hostname,
            egui::FontId::monospace(8.5),
            mobile_pal.ink_2,
        );

        let content = egui::Rect::from_min_max(
            egui::pos2(scr.min.x + 8.0, scr.min.y + 24.0),
            egui::pos2(scr.max.x - 8.0, scr.max.y - 14.0),
        );

        // Full-bleed Sunken Cinema Video Hero Painter (mirrors Track A!)
        let paint_media_hero = |p: &egui::Painter, rect: egui::Rect, compact: bool, wide: bool| {
            let r = 10.0;
            let has_tex = self.cfg.dashboard.show_media_backdrop && self.media_thumb_tex.is_some();

            // 1. Edge-to-edge cinema backdrop (real artwork with aspect-fill UV crop, or rich synthetic cinema studio backdrop)
            if let Some(tex) = &self.media_thumb_tex {
                if self.cfg.dashboard.show_media_backdrop {
                    let ts = tex.size_vec2();
                    let tex_ar = (ts.x / ts.y.max(1.0)).max(0.1);
                    let box_ar = (rect.width() / rect.height().max(1.0)).max(0.1);
                    let uv = if tex_ar > box_ar {
                        let keep = box_ar / tex_ar;
                        let m = (1.0 - keep) * 0.5;
                        egui::Rect::from_min_max(egui::pos2(m, 0.0), egui::pos2(1.0 - m, 1.0))
                    } else {
                        let keep = tex_ar / box_ar;
                        let m = (1.0 - keep) * 0.5;
                        egui::Rect::from_min_max(egui::pos2(0.0, m), egui::pos2(1.0, 1.0 - m))
                    };
                    p.image(tex.id(), rect, uv, egui::Color32::WHITE);
                } else {
                    paint_smooth_gradient_rect(
                        p,
                        rect,
                        r,
                        mobile_pal.surface_top,
                        mobile_pal.surface,
                        None,
                        None,
                    );
                }
            } else if self.cfg.dashboard.show_media_backdrop {
                // Lush ambient full-bleed cinema gradient so preview looks flagship even when idle
                paint_smooth_gradient_rect(
                    p,
                    rect,
                    r,
                    lerp_color(egui::Color32::from_rgb(18, 22, 34), mobile_pal.accent, 0.36),
                    egui::Color32::from_rgb(8, 10, 15),
                    Some((
                        egui::pos2(rect.min.x + rect.width() * 0.65, rect.min.y + rect.height() * 0.28),
                        rect.width() * 0.72,
                        mobile_pal.accent_glow,
                        0.45,
                    )),
                    None,
                );
                // Subtle ambient cinema circles inside the full-bleed stage
                let cp = p.with_clip_rect(rect.shrink(1.0));
                let ring_c = egui::pos2(rect.max.x - rect.width() * 0.22, rect.min.y + rect.height() * 0.34);
                cp.circle_stroke(ring_c, rect.height() * 0.28, egui::Stroke::new(1.0_f32, with_alpha(egui::Color32::WHITE, 26)));
                cp.circle_stroke(ring_c, rect.height() * 0.44, egui::Stroke::new(1.0_f32, with_alpha(mobile_pal.accent, 42)));
                cp.circle_filled(ring_c, rect.height() * 0.14, with_alpha(mobile_pal.accent, 52));
            } else {
                paint_smooth_gradient_rect(
                    p,
                    rect,
                    r,
                    mobile_pal.surface_top,
                    mobile_pal.surface,
                    None,
                    None,
                );
            }

            let cinema_mode = self.cfg.dashboard.show_media_backdrop;
            if cinema_mode {
                // Deep sunken cinema vertical dark scrim (rounded cleanly inside hero bounds)
                let top_scrim = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), rect.height() * 0.36));
                paint_smooth_gradient_rect(
                    p,
                    top_scrim,
                    r,
                    egui::Color32::from_rgba_unmultiplied(6, 8, 12, 138),
                    egui::Color32::from_rgba_unmultiplied(6, 8, 12, 0),
                    None,
                    None,
                );
                let bot_scrim = egui::Rect::from_min_max(
                    egui::pos2(rect.min.x, rect.min.y + rect.height() * 0.34),
                    rect.max,
                );
                paint_smooth_gradient_rect(
                    p,
                    bot_scrim,
                    r,
                    egui::Color32::from_rgba_unmultiplied(6, 8, 12, 18),
                    egui::Color32::from_rgba_unmultiplied(5, 7, 11, 240),
                    None,
                    None,
                );
            }

            // Crisp outer glass bezel stroke (smooth feathered border)
            paint_smooth_rect(
                p,
                rect,
                r,
                egui::Color32::TRANSPARENT,
                Some((
                    1.2,
                    if cinema_mode {
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 58)
                    } else {
                        mobile_pal.border
                    },
                )),
            );

            let fg_ink = if cinema_mode { egui::Color32::WHITE } else { mobile_pal.ink };
            let fg_sub = if cinema_mode {
                egui::Color32::from_rgba_unmultiplied(226, 232, 244, 210)
            } else {
                mobile_pal.ink_2
            };
            let pad = 9.0;

            // Floating frosted source pill top-left
            let src_txt = if tele.media.app.is_empty() {
                if has_tex { "YouTube" } else { "Now Playing · Cinema" }
            } else {
                &tele.media.app
            };
            let src_g = ui.fonts(|f| f.layout_no_wrap(src_txt.to_string(), font_semibold(7.8), fg_ink));
            let pill_r = egui::Rect::from_min_size(
                egui::pos2(rect.min.x + pad, rect.min.y + 7.0),
                egui::vec2(src_g.size().x + 16.0, 15.0),
            );
            paint_smooth_rect(
                p,
                pill_r,
                7.5,
                if cinema_mode {
                    egui::Color32::from_rgba_unmultiplied(10, 12, 18, 155)
                } else {
                    mobile_pal.well
                },
                None,
            );
            p.circle_filled(egui::pos2(pill_r.min.x + 7.0, pill_r.center().y), 2.2, mobile_pal.accent);
            p.galley(
                egui::pos2(pill_r.min.x + 12.0, pill_r.center().y - src_g.size().y * 0.5),
                src_g,
                fg_ink,
            );

            // Anchored bottom stack: Controls + Optional Timeline + Title/Artist
            let ctrl_h = if compact { 18.0 } else { 22.0 };
            let ctrl_y = rect.max.y - ctrl_h - 7.0;
            let tl_top = if self.cfg.dashboard.show_media_timeline {
                let tl_y = ctrl_y - 8.5;
                let tl_rect = egui::Rect::from_min_size(
                    egui::pos2(rect.min.x + pad, tl_y),
                    egui::vec2(rect.width() - pad * 2.0, 3.2),
                );
                p.rect_filled(
                    tl_rect,
                    2.0,
                    if cinema_mode {
                        egui::Color32::from_white_alpha(58)
                    } else {
                        mobile_pal.well
                    },
                );
                let frac = if tele.media.dur_secs > 0 {
                    (tele.media.pos_secs as f32 / tele.media.dur_secs as f32).clamp(0.08, 1.0)
                } else {
                    0.42
                };
                p.rect_filled(
                    egui::Rect::from_min_size(tl_rect.min, egui::vec2(tl_rect.width() * frac, 3.2)),
                    2.0,
                    mobile_pal.accent,
                );
                tl_y
            } else {
                ctrl_y
            };

            let max_chars = if wide { 44 } else { 32 };
            let track_title = if tele.media.title.is_empty() {
                "Ảnh nền video tràn viền 4K"
            } else {
                &tele.media.title
            };
            let artist_txt = if tele.media.artist.is_empty() {
                "YouTube · Spotify · Đồng bộ trực tiếp"
            } else {
                &tele.media.artist
            };
            p.text(
                egui::pos2(rect.min.x + pad, tl_top - (if compact { 16.0 } else { 21.0 })),
                egui::Align2::LEFT_CENTER,
                truncate_chars(track_title, max_chars),
                font_bold(if wide { 12.2 } else if compact { 9.5 } else { 10.6 }),
                fg_ink,
            );
            p.text(
                egui::pos2(rect.min.x + pad, tl_top - (if compact { 6.0 } else { 8.5 })),
                egui::Align2::LEFT_CENTER,
                truncate_chars(artist_txt, max_chars + 6),
                egui::FontId::proportional(if wide { 8.6 } else { 7.8 }),
                fg_sub,
            );

            // 5 Frosted Glass Transport Buttons
            let bw = (rect.width() - pad * 2.0 - 16.0) / 5.0;
            let btns = [
                "|◀",
                "-10",
                if tele.media.status == "playing" { "❚❚" } else { "▶" },
                "+10",
                "▶|",
            ];
            for (bi, bl) in btns.iter().enumerate() {
                let br = egui::Rect::from_min_size(
                    egui::pos2(rect.min.x + pad + bi as f32 * (bw + 4.0), ctrl_y),
                    egui::vec2(bw, ctrl_h),
                );
                let is_mid = bi == 2;
                let fill = if is_mid {
                    mobile_pal.accent
                } else if cinema_mode {
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 30)
                } else {
                    mobile_pal.surface_2
                };
                paint_smooth_rect(p, br, 6.0, fill, None);
                p.text(
                    br.center(),
                    egui::Align2::CENTER_CENTER,
                    *bl,
                    font_semibold(8.2),
                    if is_mid { mobile_pal.accent_ink } else { fg_ink },
                );
            }
        };

        if self.preview_page == 0 {
            let gap = 6.0;
            let layout = self.cfg.dashboard.layout.as_str();
            let metrics = [
                ("CPU", format!("{}%", tele.cpu_percent.max(24)), (tele.cpu_percent.max(24)) as f32 / 100.0, mobile_pal.accent),
                ("RAM", format!("{}%", tele.ram_percent.max(58)), (tele.ram_percent.max(58)) as f32 / 100.0, mobile_pal.accent_glow),
                ("GPU", format!("{}%", tele.gpu_percent.max(18)), (tele.gpu_percent.max(18)) as f32 / 100.0, mobile_pal.ok),
                (
                    "PIN",
                    tele.battery_percent.map(|b| format!("{}%", b)).unwrap_or_else(|| "AC".to_string()),
                    tele.battery_percent.unwrap_or(100) as f32 / 100.0,
                    mobile_pal.ok,
                ),
            ];

            if layout == "media_focus" {
                let dock_h = if self.cfg.dashboard.show_quick_dock { 26.0 } else { 0.0 };
                let tele_h = 44.0;
                let media_h = content.height() - tele_h - dock_h - gap * (if dock_h > 0.0 { 2.0 } else { 1.0 });
                let media_rect = egui::Rect::from_min_size(content.min, egui::vec2(content.width(), media_h.max(96.0)));
                paint_media_hero(p, media_rect, false, true);

                let tele_rect = egui::Rect::from_min_size(
                    egui::pos2(content.min.x, media_rect.max.y + gap),
                    egui::vec2(content.width(), tele_h),
                );
                paint_smooth_rect(p, tele_rect, 8.0, mobile_pal.surface, Some((0.8, mobile_pal.border)));
                let tw = (tele_rect.width() - 10.0 - 15.0) / 4.0;
                for (mi, (ml, mv, mf, mc)) in metrics.iter().enumerate() {
                    let tr = egui::Rect::from_min_size(
                        egui::pos2(tele_rect.min.x + 5.0 + mi as f32 * (tw + 5.0), tele_rect.min.y + 5.0),
                        egui::vec2(tw, tele_h - 10.0),
                    );
                    paint_smooth_rect(p, tr, 5.0, mobile_pal.well, None);
                    p.text(egui::pos2(tr.min.x + 5.0, tr.min.y + 4.0), egui::Align2::LEFT_TOP, *ml, egui::FontId::proportional(7.4), mobile_pal.ink_2);
                    p.text(egui::pos2(tr.min.x + 5.0, tr.min.y + 13.0), egui::Align2::LEFT_TOP, mv, font_bold(10.0), mobile_pal.ink);
                    p.rect_filled(
                        egui::Rect::from_min_size(egui::pos2(tr.min.x + 5.0, tr.max.y - 5.5), egui::vec2((tr.width() - 10.0) * mf.clamp(0.12, 1.0), 2.8)),
                        1.5,
                        *mc,
                    );
                }

                if dock_h > 0.0 {
                    self.paint_ipad_dock(p, egui::Rect::from_min_max(egui::pos2(content.min.x, tele_rect.max.y + gap), content.max), mobile_pal);
                }
            } else if layout == "command" {
                let top_h = (content.height() - gap) * 0.50;
                let left_w = (content.width() - gap) * 0.37;
                let clock_rect = egui::Rect::from_min_size(content.min, egui::vec2(left_w, top_h));
                let media_rect = egui::Rect::from_min_size(
                    egui::pos2(content.min.x + left_w + gap, content.min.y),
                    egui::vec2(content.width() - left_w - gap, top_h),
                );
                self.paint_ipad_clock_card(p, clock_rect, mobile_pal);
                paint_media_hero(p, media_rect, true, false);

                let grid_rect = egui::Rect::from_min_max(egui::pos2(content.min.x, content.min.y + top_h + gap), content.max);
                paint_smooth_rect(p, grid_rect, 9.0, mobile_pal.surface, Some((0.8, mobile_pal.border)));
                let inner = grid_rect.shrink(5.0);
                let kw = (inner.width() - 12.0) / 4.0;
                let kh = (inner.height() - 4.0) / 2.0;
                for r in 0..2 {
                    for c in 0..4 {
                        let idx = r * 4 + c;
                        let btn = &self.cfg.deck_buttons[idx.min(self.cfg.deck_buttons.len().saturating_sub(1))];
                        let kr = egui::Rect::from_min_size(
                            egui::pos2(inner.min.x + c as f32 * (kw + 4.0), inner.min.y + r as f32 * (kh + 4.0)),
                            egui::vec2(kw, kh),
                        );
                        paint_smooth_rect(p, kr, 6.0, mobile_pal.surface_2, None);
                        let ac = accent_color(&btn.accent, mobile_pal);
                        p.rect_filled(
                            egui::Rect::from_center_size(egui::pos2(kr.center().x, kr.max.y - 3.0), egui::vec2(kr.width() * 0.45, 2.2)),
                            1.0,
                            ac,
                        );
                        p.text(kr.center(), egui::Align2::CENTER_CENTER, truncate_chars(&btn.label, 8), font_semibold(8.0), mobile_pal.ink);
                    }
                }
            } else {
                // Studio 4:3 Bento Layout
                let dock_h = if self.cfg.dashboard.show_quick_dock { 26.0 } else { 0.0 };
                let main_h = content.height() - dock_h - if dock_h > 0.0 { gap } else { 0.0 };
                let left_w = (content.width() - gap) * 0.40;
                let clock_h = main_h * 0.43;

                let clock_rect = egui::Rect::from_min_size(content.min, egui::vec2(left_w, clock_h));
                let tele_rect = egui::Rect::from_min_size(
                    egui::pos2(content.min.x, content.min.y + clock_h + gap),
                    egui::vec2(left_w, main_h - clock_h - gap),
                );
                let media_rect = egui::Rect::from_min_size(
                    egui::pos2(content.min.x + left_w + gap, content.min.y),
                    egui::vec2(content.width() - left_w - gap, main_h),
                );

                self.paint_ipad_clock_card(p, clock_rect, mobile_pal);

                paint_smooth_rect(p, tele_rect, 9.0, mobile_pal.surface, Some((0.8, mobile_pal.border)));
                let ti = tele_rect.shrink(5.0);
                let tw = (ti.width() - 4.0) * 0.5;
                let th = (ti.height() - 4.0) * 0.5;
                for (mi, (ml, mv, mf, mc)) in metrics.iter().enumerate() {
                    let r = mi / 2;
                    let c = mi % 2;
                    let cell = egui::Rect::from_min_size(
                        egui::pos2(ti.min.x + c as f32 * (tw + 4.0), ti.min.y + r as f32 * (th + 4.0)),
                        egui::vec2(tw, th),
                    );
                    paint_smooth_rect(p, cell, 5.5, mobile_pal.well, None);
                    p.text(egui::pos2(cell.min.x + 5.0, cell.min.y + 4.0), egui::Align2::LEFT_TOP, *ml, egui::FontId::proportional(7.3), mobile_pal.ink_2);
                    p.text(egui::pos2(cell.min.x + 5.0, cell.min.y + 14.0), egui::Align2::LEFT_TOP, mv, font_bold(10.4), mobile_pal.ink);
                    p.rect_filled(
                        egui::Rect::from_min_size(egui::pos2(cell.min.x + 5.0, cell.max.y - 5.5), egui::vec2((cell.width() - 10.0) * mf.clamp(0.12, 1.0), 2.8)),
                        1.5,
                        *mc,
                    );
                }

                paint_media_hero(p, media_rect, false, false);

                if dock_h > 0.0 {
                    self.paint_ipad_dock(
                        p,
                        egui::Rect::from_min_max(egui::pos2(content.min.x, content.min.y + main_h + gap), content.max),
                        mobile_pal,
                    );
                }
            }
        } else {
            // Page 2: 4x4 Tactile Stream Deck Preview
            paint_smooth_rect(p, content, 10.0, mobile_pal.surface, Some((0.8, mobile_pal.border)));
            let inner = content.shrink(6.0);
            let cell_w = (inner.width() - 15.0) / 4.0;
            let cell_h = (inner.height() - 15.0) / 4.0;
            for r in 0..4 {
                for c in 0..4 {
                    let idx = r * 4 + c;
                    let btn = &self.cfg.deck_buttons[idx.min(self.cfg.deck_buttons.len().saturating_sub(1))];
                    let cr = egui::Rect::from_min_size(
                        egui::pos2(inner.min.x + c as f32 * (cell_w + 5.0), inner.min.y + r as f32 * (cell_h + 5.0)),
                        egui::vec2(cell_w, cell_h),
                    );
                    paint_smooth_gradient_rect(
                        p,
                        cr,
                        7.0,
                        mobile_pal.surface_top,
                        mobile_pal.surface_2,
                        None,
                        Some((0.8, mobile_pal.border)),
                    );
                    let ac = accent_color(&btn.accent, mobile_pal);
                    p.circle_filled(egui::pos2(cr.center().x, cr.min.y + 13.0), 4.2, ac);
                    p.rect_filled(
                        egui::Rect::from_center_size(egui::pos2(cr.center().x, cr.max.y - 3.0), egui::vec2(cr.width() * 0.42, 2.2)),
                        1.0,
                        ac,
                    );
                    p.text(
                        egui::pos2(cr.center().x, cr.center().y + 5.0),
                        egui::Align2::CENTER_CENTER,
                        truncate_chars(&btn.label, 9),
                        font_semibold(8.2),
                        mobile_pal.ink,
                    );
                }
            }
        }

        // Bottom pager pill dots
        let dot_y = scr.max.y - 7.0;
        let cx = scr.center().x;
        p.rect_filled(
            egui::Rect::from_center_size(
                egui::pos2(cx - 10.0, dot_y),
                egui::vec2(if self.preview_page == 0 { 16.0 } else { 5.0 }, 3.2),
            ),
            2.0,
            if self.preview_page == 0 { mobile_pal.accent } else { mobile_pal.border },
        );
        p.rect_filled(
            egui::Rect::from_center_size(
                egui::pos2(cx + 10.0, dot_y),
                egui::vec2(if self.preview_page == 1 { 16.0 } else { 5.0 }, 3.2),
            ),
            2.0,
            if self.preview_page == 1 { mobile_pal.accent } else { mobile_pal.border },
        );

        // Soft top-edge glass gloss sheen on dark themes (no hard diagonal seam over Clock card)
        if !mobile_pal.is_light {
            let sheen_r = egui::Rect::from_min_size(scr.min, egui::vec2(scr.width(), scr.height() * 0.14));
            paint_smooth_gradient_rect(
                &p.with_clip_rect(scr),
                sheen_r,
                11.0,
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 11),
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 0),
                None,
                None,
            );
        }
    }

    fn paint_ipad_clock_card(&self, p: &egui::Painter, rect: egui::Rect, mobile_pal: &ThemePalette) {
        paint_smooth_gradient_rect(
            p,
            rect,
            9.0,
            mobile_pal.surface_top,
            mobile_pal.surface,
            None,
            Some((0.8, mobile_pal.border)),
        );
        let clk_str = match self.cfg.dashboard.clock_style.as_str() {
            "24h" => "21:48",
            "12h" => "09:48 PM",
            _ => "21:48:32",
        };
        p.text(
            egui::pos2(rect.min.x + 9.0, rect.center().y - 6.0),
            egui::Align2::LEFT_CENTER,
            clk_str,
            font_bold(if self.cfg.dashboard.clock_style == "24h" { 17.0 } else { 14.5 }),
            mobile_pal.ink,
        );
        p.text(
            egui::pos2(rect.min.x + 9.0, rect.center().y + 11.0),
            egui::Align2::LEFT_CENTER,
            "Thứ Sáu · Studio Ready",
            egui::FontId::proportional(7.8),
            mobile_pal.ink_2,
        );
    }

    fn paint_ipad_dock(&self, p: &egui::Painter, rect: egui::Rect, mobile_pal: &ThemePalette) {
        paint_smooth_rect(p, rect, 8.0, mobile_pal.surface, Some((0.8, mobile_pal.border)));
        let pin_labels: Vec<String> = self
            .cfg
            .dashboard
            .pinned_indices
            .iter()
            .take(4)
            .map(|&i| truncate_chars(&self.cfg.deck_buttons[i.min(15)].label, 8))
            .collect();
        p.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("Âm lượng  ·  {}", pin_labels.join("  ·  ")),
            font_semibold(8.2),
            mobile_pal.ink_2,
        );
    }

    // =========================================================================
    // TAB 3: TACTILE ELGATO-STYLE 4x4 STREAM DECK & INSPECTOR
    // =========================================================================

    fn render_buttons_tab(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let mut changed = false;
        self.cfg.normalize_deck_pages();
        let page_idx = self
            .selected_deck_page
            .min(self.cfg.deck_pages.len().saturating_sub(1));
        self.selected_deck_page = page_idx;
        let idx = self
            .selected_btn_idx
            .min(self.cfg.deck_pages[page_idx].buttons.len().saturating_sub(1));

        let gap = 16.0;
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();
        let left_w = ((avail_w - gap) * 0.54).max(350.0);
        let right_w = (avail_w - gap - left_w).max(300.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // ---------------- LEFT COLUMN: Multi-Page Switcher + Tactile 4x4 Hardware Keycap Tray ----------------
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, avail_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(left_w);
                    ui.set_max_width(left_w);

                    studio_card(
                        ui,
                        "buttons_left_card",
                        pal,
                        Some(pal.accent),
                        avail_h,
                        egui::Margin::same(18),
                        |ui| {
                            let inner_w = (left_w - 36.0).max(280.0);
                            ui.set_min_width(inner_w);
                            ui.set_max_width(inner_w);
                            let scroll_h = (avail_h - 36.0).max(260.0);
                            egui::ScrollArea::vertical()
                                .id_salt("buttons_left_scroll_v6")
                                .max_width(inner_w)
                                .max_height(scroll_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_max_width(inner_w);
                                    ui.horizontal(|ui| {
                                        card_header(
                                            ui,
                                            pal,
                                            Icon::Grid4,
                                            pal.accent,
                                            "Bàn phím Stream Deck 4×4",
                                            "Hỗ trợ tới 8 trang profile — chạm ô để gán web, phím tắt hoặc macro.",
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if studio_btn(
                                                ui,
                                                "reset_deck_page_btn",
                                                Some(Icon::Refresh),
                                                "Mặc định",
                                                BtnKind::Secondary,
                                                egui::vec2(0.0, 28.0),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                if page_idx == 1 {
                                                    self.cfg.deck_pages[page_idx].buttons = default_macro_page_buttons();
                                                } else {
                                                    self.cfg.deck_pages[page_idx].buttons = default_deck_buttons();
                                                }
                                                if page_idx == 0 {
                                                    self.cfg.deck_buttons = self.cfg.deck_pages[0].buttons.clone();
                                                }
                                                changed = true;
                                                self.show_toast(
                                                    format!("Đã khôi phục '{}' về mặc định.", self.cfg.deck_pages[page_idx].name),
                                                    false,
                                                );
                                            }
                                        });
                                    });

                                    ui.add_space(12.0);
                                    // Multi-Page Profile Switcher Pills
                                    let mut switch_to_page: Option<usize> = None;
                                    let mut add_page_clicked = false;
                                    let mut remove_cur_page = false;
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                        for (pi, pg) in self.cfg.deck_pages.iter().enumerate() {
                                            let active = pi == page_idx;
                                            if studio_btn(
                                                ui,
                                                &format!("deck_page_pill_{}", pi),
                                                None,
                                                &format!("{}. {}", pi + 1, truncate_chars(&pg.name, 26)),
                                                if active { BtnKind::Primary } else { BtnKind::Secondary },
                                                egui::vec2(0.0, 28.0),
                                                pal,
                                            )
                                            .clicked()
                                                && !active
                                            {
                                                switch_to_page = Some(pi);
                                            }
                                        }
                                        if self.cfg.deck_pages.len() < 8
                                            && studio_btn(
                                                ui,
                                                "deck_add_page_btn",
                                                Some(Icon::Plus),
                                                "Thêm trang",
                                                BtnKind::Ghost,
                                                egui::vec2(0.0, 28.0),
                                                pal,
                                            )
                                            .clicked()
                                        {
                                            add_page_clicked = true;
                                        }
                                    });

                                    ui.add_space(7.0);
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new("Tên trang:").size(11.5).color(pal.ink_2));
                                        let name_w = (ui.available_width()
                                            - if self.cfg.deck_pages.len() > 1 { 98.0 } else { 4.0 })
                                        .max(110.0);
                                        if ui
                                            .add(
                                                egui::TextEdit::singleline(&mut self.cfg.deck_pages[page_idx].name)
                                                    .desired_width(name_w),
                                            )
                                            .changed()
                                        {
                                            changed = true;
                                        }
                                        if self.cfg.deck_pages.len() > 1 {
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if studio_btn(
                                                    ui,
                                                    "deck_del_page_btn",
                                                    Some(Icon::Trash),
                                                    "Xóa trang",
                                                    BtnKind::Danger,
                                                    egui::vec2(0.0, 26.0),
                                                    pal,
                                                )
                                                .clicked()
                                                {
                                                    remove_cur_page = true;
                                                }
                                            });
                                        }
                                    });

                                    if let Some(pi) = switch_to_page {
                                        self.selected_deck_page = pi;
                                        let act = self.cfg.deck_pages[pi].buttons[idx].action.clone();
                                        self.btn_editor_mode = detect_action_mode(&act);
                                    }
                                    if add_page_clicked {
                                        let next_num = self.cfg.deck_pages.len() + 1;
                                        self.cfg.deck_pages.push(DeckPage {
                                            name: format!("Trang {}", next_num),
                                            buttons: default_macro_page_buttons(),
                                        });
                                        self.selected_deck_page = self.cfg.deck_pages.len() - 1;
                                        changed = true;
                                    }
                                    if remove_cur_page && self.cfg.deck_pages.len() > 1 {
                                        self.cfg.deck_pages.remove(page_idx);
                                        self.selected_deck_page = page_idx.saturating_sub(1);
                                        self.cfg.deck_buttons = self.cfg.deck_pages[0].buttons.clone();
                                        changed = true;
                                    }
                                    let page_idx = self
                                        .selected_deck_page
                                        .min(self.cfg.deck_pages.len().saturating_sub(1));

                                    ui.add_space(10.0);
                                    // Recessed Tactile Elgato-Style 4x4 Hardware Keycap Tray
                                    studio_well(ui, pal, None, egui::Margin::same(10), |ui| {
                                        let tray_w = (inner_w - 20.0).max(240.0);
                                        ui.set_min_width(tray_w);
                                        ui.set_max_width(tray_w);
                                        let kgap = 8.0;
                                        let cell_w = ((tray_w - kgap * 3.0) / 4.0).max(66.0);
                                        let key_cell_h = ((avail_h - 385.0) / 4.0).clamp(58.0, 82.0);
                                        let label_chars = ((cell_w - 14.0) / 6.7).clamp(9.0, 20.0) as usize;
                                        let sub_chars = ((cell_w - 14.0) / 5.7).clamp(11.0, 24.0) as usize;

                                        for row in 0..4 {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = kgap;
                                                for col in 0..4 {
                                                    let i = row * 4 + col;
                                                    let btn = &self.cfg.deck_pages[page_idx].buttons[i];
                                                    let is_sel = self.selected_btn_idx == i;
                                                    let ac = accent_color(&btn.accent, pal);
                                                    let is_web = is_web_action(&btn.action);
                                                    let is_app = !is_web && btn.action.starts_with("open:");
                                                    let is_macro = btn.action.starts_with("macro:") || btn.action.starts_with("text:");

                                                    let (rect, resp) = ui.allocate_exact_size(
                                                        egui::vec2(cell_w, key_cell_h),
                                                        egui::Sense::click(),
                                                    );
                                                    let kid = ui.make_persistent_id(("keycap", page_idx, i));
                                                    let h_t = ui.ctx().animate_bool_with_time(kid.with("h"), resp.hovered(), 0.12);
                                                    let s_t = ui.ctx().animate_bool_with_time(kid.with("s"), is_sel, 0.15);
                                                    let draw_r = rect.translate(egui::vec2(0.0, -h_t * 1.4));
                                                    let p = ui.painter();

                                                    // Sculpted physical keycap drop shadow & active/hover glow
                                                    paint_smooth_shadow(
                                                        p,
                                                        rect.translate(egui::vec2(0.0, 2.0)),
                                                        11.0,
                                                        5.5,
                                                        egui::Color32::from_black_alpha(if pal.is_light { 28 } else { 105 }),
                                                    );
                                                    if s_t > 0.04 || h_t > 0.04 {
                                                        let glow_a = ((s_t * 52.0).max(h_t * 34.0)) as u8;
                                                        paint_smooth_shadow(p, draw_r, 11.0, 6.0, with_alpha(ac, glow_a));
                                                    }

                                                    // Glass keycap face with top-left subtle accent wash + crisp rim stroke
                                                    let top_face = lerp_color(
                                                        pal.surface_top,
                                                        lerp_color(pal.surface_top, ac, if pal.is_light { 0.12 } else { 0.18 }),
                                                        s_t.max(h_t * 0.5),
                                                    );
                                                    let bot_face = lerp_color(
                                                        pal.surface,
                                                        lerp_color(pal.surface, ac, if pal.is_light { 0.05 } else { 0.09 }),
                                                        s_t,
                                                    );
                                                    let key_stroke_w = if is_sel { 1.8_f32 } else { 1.0_f32 };
                                                    let key_stroke_c = lerp_color(
                                                        lerp_color(pal.border, with_alpha(ac, 180), h_t * 0.7),
                                                        pal.accent,
                                                        s_t,
                                                    );
                                                    use egui::emath::GuiRounding as _;
                                                    let snapped_draw_r = draw_r.round_to_pixels(p.pixels_per_point().max(1.0));
                                                    paint_smooth_gradient_rect(
                                                        p,
                                                        snapped_draw_r,
                                                        11.0,
                                                        top_face,
                                                        bot_face,
                                                        Some((
                                                            egui::pos2(snapped_draw_r.center().x, snapped_draw_r.max.y),
                                                            snapped_draw_r.width() * 0.72,
                                                            ac,
                                                            0.14 + s_t * 0.16 + h_t * 0.08,
                                                        )),
                                                        Some((key_stroke_w, key_stroke_c)),
                                                    );
                                                    let hi_inset = 11.0 + 2.5;
                                                    if snapped_draw_r.width() > hi_inset * 2.0 + 4.0 {
                                                        let hi_y = snapped_draw_r.min.y + if is_sel { 2.0 } else { 1.5 };
                                                        p.line_segment(
                                                            [
                                                                egui::pos2(snapped_draw_r.min.x + hi_inset, hi_y),
                                                                egui::pos2(snapped_draw_r.max.x - hi_inset, hi_y),
                                                            ],
                                                            egui::Stroke::new(1.0_f32, pal.border_hi),
                                                        );
                                                    }

                                                    // Top row: glowing indicator dot + badge
                                                    p.circle_filled(egui::pos2(draw_r.min.x + 11.0, draw_r.min.y + 11.0), 3.6, ac);
                                                    let badge = if is_web {
                                                        format!("WEB {}", i + 1)
                                                    } else if is_app {
                                                        format!("APP {}", i + 1)
                                                    } else if is_macro {
                                                        format!("MCR {}", i + 1)
                                                    } else {
                                                        format!("#{:02}", i + 1)
                                                    };
                                                    p.text(
                                                        egui::pos2(draw_r.max.x - 8.0, draw_r.min.y + 11.0),
                                                        egui::Align2::RIGHT_CENTER,
                                                        badge,
                                                        egui::FontId::monospace(8.6),
                                                        if is_web || is_macro { ac } else { pal.ink_2 },
                                                    );

                                                    // Center bold title + sublabel
                                                    p.text(
                                                        egui::pos2(draw_r.center().x, draw_r.center().y + 1.0),
                                                        egui::Align2::CENTER_CENTER,
                                                        truncate_chars(&btn.label, label_chars),
                                                        font_semibold(11.6),
                                                        pal.ink,
                                                    );
                                                    p.text(
                                                        egui::pos2(draw_r.center().x, draw_r.max.y - 14.5),
                                                        egui::Align2::CENTER_CENTER,
                                                        truncate_chars(&btn.sub, sub_chars),
                                                        egui::FontId::proportional(8.8),
                                                        pal.ink_2,
                                                    );

                                                    // Glowing bottom LED accent bar
                                                    let led_w = draw_r.width() * (0.34 + s_t * 0.28 + h_t * 0.14);
                                                    let led_r = egui::Rect::from_center_size(
                                                        egui::pos2(draw_r.center().x, draw_r.max.y - 4.2),
                                                        egui::vec2(led_w, 3.0),
                                                    );
                                                    paint_smooth_rect(p, led_r, 1.5, ac, None);

                                                    if resp.hovered() {
                                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                    }
                                                    if resp.clicked() {
                                                        self.selected_btn_idx = i;
                                                        self.btn_editor_mode = detect_action_mode(&self.cfg.deck_pages[page_idx].buttons[i].action);
                                                    }
                                                }
                                            });
                                            if row < 3 {
                                                ui.add_space(kgap);
                                            }
                                        }
                                    });

                                    ui.add_space(12.0);
                                    // Saved Websites Library
                                    ui.label(text_semibold(
                                        format!("Trang web hay bật (chạm để gán nhanh vào phím #{})", idx + 1),
                                        12.0,
                                        pal.ink,
                                    ));
                                    ui.add_space(6.0);

                                    let mut assign_site: Option<SavedWebsite> = None;
                                    let mut remove_site_idx: Option<usize> = None;
                                    let chip_gap = 6.0;
                                    let max_row_w = (inner_w - 4.0).max(220.0);
                                    let site_meta: Vec<(usize, f32)> = self
                                        .cfg
                                        .saved_websites
                                        .iter()
                                        .enumerate()
                                        .map(|(si, s)| {
                                            let g = ui.fonts(|f| {
                                                f.layout_no_wrap(s.name.clone(), font_semibold(11.1), pal.ink)
                                            });
                                            (si, (g.size().x + 38.0).min(max_row_w))
                                        })
                                        .collect();

                                    // Deterministic row wrapping strictly bounded inside inner_w
                                    let mut rows: Vec<Vec<(usize, f32)>> = Vec::new();
                                    let mut cur_row: Vec<(usize, f32)> = Vec::new();
                                    let mut cur_w = 0.0_f32;
                                    for (si, cw) in site_meta {
                                        let need = if cur_row.is_empty() { cw } else { chip_gap + cw };
                                        if !cur_row.is_empty() && cur_w + need > max_row_w {
                                            rows.push(cur_row);
                                            cur_row = vec![(si, cw)];
                                            cur_w = cw;
                                        } else {
                                            cur_row.push((si, cw));
                                            cur_w += need;
                                        }
                                    }
                                    if !cur_row.is_empty() {
                                        rows.push(cur_row);
                                    }

                                    for row_items in rows {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = chip_gap;
                                            for (si, cw) in row_items {
                                                let site = &self.cfg.saved_websites[si];
                                                let ac = accent_color(&site.accent, pal);
                                                let (rect, _) = ui.allocate_exact_size(
                                                    egui::vec2(cw, 26.0),
                                                    egui::Sense::hover(),
                                                );
                                                let del_r = egui::Rect::from_min_max(
                                                    egui::pos2(rect.max.x - 19.0, rect.min.y),
                                                    rect.max,
                                                );
                                                let main_r = egui::Rect::from_min_max(
                                                    rect.min,
                                                    egui::pos2(del_r.min.x, rect.max.y),
                                                );
                                                let main_resp = ui.interact(
                                                    main_r,
                                                    ui.make_persistent_id(("site_chip_main", si)),
                                                    egui::Sense::click(),
                                                );
                                                let del_resp = ui.interact(
                                                    del_r,
                                                    ui.make_persistent_id(("site_chip_del", si)),
                                                    egui::Sense::click(),
                                                );
                                                let hov = main_resp.hovered() || del_resp.hovered();
                                                let p = ui.painter();
                                                paint_smooth_rect(
                                                    p,
                                                    rect,
                                                    8.5,
                                                    if hov { pal.surface_2 } else { pal.well },
                                                    Some((1.0, if main_resp.hovered() { ac } else { pal.border })),
                                                );
                                                p.circle_filled(
                                                    egui::pos2(rect.min.x + 10.0, rect.center().y),
                                                    3.2,
                                                    ac,
                                                );
                                                p.text(
                                                    egui::pos2(rect.min.x + 18.0, rect.center().y),
                                                    egui::Align2::LEFT_CENTER,
                                                    &site.name,
                                                    font_semibold(11.1),
                                                    pal.ink,
                                                );
                                                p.text(
                                                    del_r.center(),
                                                    egui::Align2::CENTER_CENTER,
                                                    "×",
                                                    font_semibold(11.4),
                                                    if del_resp.hovered() { pal.danger } else { pal.ink_2 },
                                                );
                                                if hov {
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                if main_resp
                                                    .on_hover_text(format!("Gán {} vào phím #{}", site.url, idx + 1))
                                                    .clicked()
                                                {
                                                    assign_site = Some(site.clone());
                                                }
                                                if del_resp.on_hover_text("Xóa khỏi danh sách web").clicked() {
                                                    remove_site_idx = Some(si);
                                                }
                                            }
                                        });
                                        ui.add_space(5.0);
                                    }

                                    if let Some(site) = assign_site {
                                        let b = &mut self.cfg.deck_pages[page_idx].buttons[idx];
                                        b.label = site.name.clone();
                                        b.sub = short_domain(&site.url);
                                        b.icon = site.icon.clone();
                                        b.accent = site.accent.clone();
                                        b.action = format!("open:{}", normalize_url(&site.url));
                                        if page_idx == 0 {
                                            self.cfg.deck_buttons = self.cfg.deck_pages[0].buttons.clone();
                                        }
                                        self.btn_editor_mode = 0;
                                        changed = true;
                                        self.show_toast(format!("Đã gán '{}' vào phím #{}.", site.name, idx + 1), false);
                                    }
                                    if let Some(ri) = remove_site_idx {
                                        if ri < self.cfg.saved_websites.len() {
                                            let removed = self.cfg.saved_websites.remove(ri);
                                            self.save_cfg();
                                            self.show_toast(format!("Đã xóa '{}' khỏi danh sách web.", removed.name), false);
                                        }
                                    }

                                    ui.add_space(8.0);
                                    let mut add_web_clicked = false;
                                    ui.horizontal(|ui| {
                                        let name_w = (ui.available_width() * 0.28).clamp(92.0, 145.0);
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.new_web_name)
                                                .hint_text("Tên web (vd: Shopee)")
                                                .desired_width(name_w),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if studio_btn(
                                                ui,
                                                "add_saved_web_btn",
                                                Some(Icon::Plus),
                                                "Lưu & Gán",
                                                BtnKind::Primary,
                                                egui::vec2(96.0, 28.0),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                add_web_clicked = true;
                                            }
                                            ui.add(
                                                egui::TextEdit::singleline(&mut self.new_web_url)
                                                    .hint_text("Link (vd: shopee.vn)")
                                                    .desired_width(ui.available_width().max(80.0)),
                                            );
                                        });
                                    });
                                    if add_web_clicked {
                                        let url_clean = normalize_url(&self.new_web_url);
                                        if !url_clean.is_empty() {
                                            let label_clean = if self.new_web_name.trim().is_empty() {
                                                short_domain(&url_clean)
                                            } else {
                                                self.new_web_name.trim().to_string()
                                            };
                                            let (guess_icon, guess_accent) = guess_web_style(&url_clean);
                                            let entry = SavedWebsite {
                                                name: label_clean.clone(),
                                                url: url_clean.clone(),
                                                icon: guess_icon.to_string(),
                                                accent: guess_accent.to_string(),
                                            };
                                            if !self
                                                .cfg
                                                .saved_websites
                                                .iter()
                                                .any(|w| w.url.eq_ignore_ascii_case(&url_clean))
                                            {
                                                self.cfg.saved_websites.push(entry.clone());
                                            }
                                            let b = &mut self.cfg.deck_pages[page_idx].buttons[idx];
                                            b.label = entry.name.clone();
                                            b.sub = short_domain(&url_clean);
                                            b.icon = entry.icon;
                                            b.accent = entry.accent;
                                            b.action = format!("open:{}", url_clean);
                                            if page_idx == 0 {
                                                self.cfg.deck_buttons = self.cfg.deck_pages[0].buttons.clone();
                                            }
                                            self.btn_editor_mode = 0;
                                            self.new_web_name.clear();
                                            self.new_web_url.clear();
                                            changed = true;
                                            self.show_toast(
                                                format!("Đã lưu '{}' và gán vào phím #{}!", label_clean, idx + 1),
                                                false,
                                            );
                                        }
                                    }
                                });
                        },
                    );
                },
            );

            ui.add_space(gap);

            // ---------------- RIGHT COLUMN: Keycap Inspector Card ----------------
            let page_idx = self
                .selected_deck_page
                .min(self.cfg.deck_pages.len().saturating_sub(1));
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, avail_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(right_w);
                    ui.set_max_width(right_w);

                    let cur_btn_accent = accent_color(&self.cfg.deck_pages[page_idx].buttons[idx].accent, pal);
                    studio_card(
                        ui,
                        "buttons_right_card",
                        pal,
                        Some(cur_btn_accent),
                        avail_h,
                        egui::Margin::same(18),
                        |ui| {
                            let r_inner_w = (right_w - 36.0).max(260.0);
                            ui.set_min_width(r_inner_w);
                            ui.set_max_width(r_inner_w);
                            let scroll_h = (avail_h - 36.0).max(260.0);
                            egui::ScrollArea::vertical()
                                .id_salt("buttons_right_scroll_v6")
                                .max_width(r_inner_w)
                                .max_height(scroll_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_max_width(r_inner_w);
                                    let cur_act = self.cfg.deck_pages[page_idx].buttons[idx].action.clone();
                                    let page_title = truncate_chars(&self.cfg.deck_pages[page_idx].name, 16);
                                    ui.horizontal(|ui| {
                                        card_header(
                                            ui,
                                            pal,
                                            Icon::Sliders,
                                            cur_btn_accent,
                                            &format!("Chỉnh sửa phím #{}", idx + 1),
                                            &format!("Trang: {}", page_title),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if !cur_act.is_empty()
                                                && cur_act != "switch_monitor_tab"
                                                && studio_btn(
                                                    ui,
                                                    "test_deck_btn",
                                                    Some(Icon::Play),
                                                    "Thử ngay",
                                                    BtnKind::Success,
                                                    egui::vec2(0.0, 30.0),
                                                    pal,
                                                )
                                                .clicked()
                                            {
                                                self.engine.enqueue_deck(cur_act.clone());
                                                self.show_toast(format!("Đã gửi lệnh thử: {}", cur_act), false);
                                            }
                                        });
                                    });

                                    ui.add_space(14.0);
                                    // Animated 3-Mode Action Type Segmented Bar
                                    let mode_items = [
                                        (0u8, "Trang web", Some(Icon::Globe)),
                                        (1u8, "Phím tắt / Macro", Some(Icon::Keyboard)),
                                        (2u8, "Ứng dụng", Some(Icon::AppWindow)),
                                    ];
                                    animated_segmented_bar(
                                        ui,
                                        "btn_inspector_mode_seg",
                                        &mode_items,
                                        &mut self.btn_editor_mode,
                                        33.0,
                                        pal,
                                    );

                                    ui.add_space(9.0);
                                    let btn = &mut self.cfg.deck_pages[page_idx].buttons[idx];

                                    studio_well(ui, pal, None, egui::Margin::same(10), |ui| {
                                        ui.set_width(ui.available_width());
                                        match self.btn_editor_mode {
                                            0 => {
                                                ui.label(text_semibold("Địa chỉ trang web (URL)", 12.0, pal.ink));
                                                ui.add_space(4.0);
                                                let mut url_val = if is_web_action(&btn.action) {
                                                    btn.action.trim_start_matches("open:").to_string()
                                                } else {
                                                    String::new()
                                                };
                                                if ui
                                                    .add(
                                                        egui::TextEdit::singleline(&mut url_val)
                                                            .hint_text("https://youtube.com hoặc nhập tên miền bất kỳ...")
                                                            .font(egui::TextStyle::Monospace)
                                                            .desired_width(ui.available_width()),
                                                    )
                                                    .changed()
                                                {
                                                    let clean = normalize_url(&url_val);
                                                    if !clean.is_empty() {
                                                        btn.action = format!("open:{}", clean);
                                                        btn.sub = short_domain(&clean);
                                                        if btn.icon == "mute" || btn.icon == "vol_down" || btn.icon == "vol_up" {
                                                            let (gi, ga) = guess_web_style(&clean);
                                                            btn.icon = gi.to_string();
                                                            btn.accent = ga.to_string();
                                                        }
                                                        changed = true;
                                                    }
                                                }
                                                ui.add_space(4.0);
                                                ui.label(
                                                    egui::RichText::new("Bấm nút trên iPad sẽ mở ngay trang web bằng trình duyệt mặc định của PC.")
                                                        .size(11.0)
                                                        .color(pal.ink_2),
                                                );
                                            }
                                            1 => {
                                                ui.label(text_semibold("Chọn phím tắt có sẵn", 12.0, pal.ink));
                                                ui.add_space(4.0);
                                                let cur_act_lbl = ACTION_PRESETS
                                                    .iter()
                                                    .find(|(k, _)| *k == btn.action)
                                                    .map(|(_, v)| *v)
                                                    .unwrap_or("Tổ hợp phím tự nhập bên dưới");
                                                egui::ComboBox::from_id_salt("btn_action_preset_v6")
                                                    .selected_text(cur_act_lbl)
                                                    .width(ui.available_width())
                                                    .show_ui(ui, |ui| {
                                                        for &(code, name) in &ACTION_PRESETS {
                                                            if ui.selectable_label(btn.action == code, name).clicked() {
                                                                btn.action = code.to_string();
                                                                changed = true;
                                                            }
                                                        }
                                                    });

                                                ui.add_space(6.0);
                                                ui.label(egui::RichText::new("Tổ hợp phím tự chọn (vd: CTRL+SHIFT+T, ALT+F4)").size(11.2).color(pal.ink_2));
                                                ui.add_space(3.0);
                                                let mut hk_val = btn.action.strip_prefix("hotkey:").unwrap_or("").to_string();
                                                if ui
                                                    .add(
                                                        egui::TextEdit::singleline(&mut hk_val)
                                                            .hint_text("CTRL+SHIFT+T")
                                                            .font(egui::TextStyle::Monospace)
                                                            .desired_width(ui.available_width()),
                                                    )
                                                    .changed()
                                                {
                                                    let t = hk_val.trim();
                                                    if !t.is_empty() {
                                                        btn.action = format!("hotkey:{}", t.to_uppercase());
                                                        btn.sub = t.to_uppercase();
                                                        changed = true;
                                                    }
                                                }

                                                ui.add_space(6.0);
                                                ui.label(egui::RichText::new("Gõ nhanh / Macro chuỗi (text:... hoặc macro:copy;wait:120;paste)").size(11.1).color(pal.ink_2));
                                                ui.add_space(3.0);
                                                let mut raw_macro = if btn.action.starts_with("text:") || btn.action.starts_with("macro:") {
                                                    btn.action.clone()
                                                } else {
                                                    String::new()
                                                };
                                                if ui
                                                    .add(
                                                        egui::TextEdit::singleline(&mut raw_macro)
                                                            .hint_text("text:Xin chào! hoặc macro:copy;wait:120;paste")
                                                            .font(egui::TextStyle::Monospace)
                                                            .desired_width(ui.available_width()),
                                                    )
                                                    .changed()
                                                {
                                                    let t = raw_macro.trim();
                                                    if t.starts_with("text:") || t.starts_with("macro:") {
                                                        btn.action = t.to_string();
                                                        changed = true;
                                                    }
                                                }
                                            }
                                            _ => {
                                                ui.label(text_semibold("Chọn nhanh ứng dụng Windows", 12.0, pal.ink));
                                                ui.add_space(5.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);
                                                    for &(name, cmd, ico, acc) in &APP_PRESETS {
                                                        let act_str = format!("open:{}", cmd);
                                                        let active = btn.action.eq_ignore_ascii_case(&act_str);
                                                        if studio_btn(
                                                            ui,
                                                            &format!("app_preset_{}", name),
                                                            None,
                                                            name,
                                                            if active { BtnKind::Primary } else { BtnKind::Secondary },
                                                            egui::vec2(0.0, 26.0),
                                                            pal,
                                                        )
                                                        .clicked()
                                                        {
                                                            btn.label = name.to_string();
                                                            btn.sub = "App".to_string();
                                                            btn.icon = ico.to_string();
                                                            btn.accent = acc.to_string();
                                                            btn.action = act_str;
                                                            changed = true;
                                                        }
                                                    }
                                                });
                                                ui.add_space(6.0);
                                                ui.label(egui::RichText::new("Đường dẫn file .exe / lệnh hệ thống").size(11.2).color(pal.ink_2));
                                                ui.add_space(3.0);
                                                let mut app_val = if !is_web_action(&btn.action) {
                                                    btn.action.strip_prefix("open:").unwrap_or("").to_string()
                                                } else {
                                                    String::new()
                                                };
                                                if ui
                                                    .add(
                                                        egui::TextEdit::singleline(&mut app_val)
                                                            .hint_text(r"vd: C:\Program Files\...\app.exe hoặc calc.exe")
                                                            .font(egui::TextStyle::Monospace)
                                                            .desired_width(ui.available_width()),
                                                    )
                                                    .changed()
                                                {
                                                    let t = app_val.trim();
                                                    if !t.is_empty() {
                                                        btn.action = format!("open:{}", t);
                                                        changed = true;
                                                    }
                                                }
                                            }
                                        }
                                    });

                                    ui.add_space(9.0);
                                    ui.label(text_semibold("Giao diện & Màu đèn LED phím", 12.1, pal.ink));
                                    ui.add_space(5.0);

                                    ui.horizontal(|ui| {
                                        let half = ((ui.available_width() - 10.0) * 0.5).max(100.0);
                                        ui.vertical(|ui| {
                                            ui.label(egui::RichText::new("Tên hiển thị").size(11.2).color(pal.ink_2));
                                            ui.add_space(2.0);
                                            if ui.add(egui::TextEdit::singleline(&mut btn.label).desired_width(half)).changed() {
                                                changed = true;
                                            }
                                        });
                                        ui.add_space(10.0);
                                        ui.vertical(|ui| {
                                            ui.label(egui::RichText::new("Chú thích nhỏ").size(11.2).color(pal.ink_2));
                                            ui.add_space(2.0);
                                            if ui.add(egui::TextEdit::singleline(&mut btn.sub).desired_width(half)).changed() {
                                                changed = true;
                                            }
                                        });
                                    });

                                    ui.add_space(7.0);
                                    ui.label(egui::RichText::new("Biểu tượng trên nút").size(11.2).color(pal.ink_2));
                                    ui.add_space(3.0);
                                    let cur_icon_lbl = ICON_OPTIONS
                                        .iter()
                                        .find(|(k, _)| *k == btn.icon)
                                        .map(|(_, v)| *v)
                                        .unwrap_or("Web / Trình duyệt");
                                    egui::ComboBox::from_id_salt("btn_icon_combo_v6")
                                        .selected_text(cur_icon_lbl)
                                        .width(ui.available_width())
                                        .show_ui(ui, |ui| {
                                            for &(k, lbl) in &ICON_OPTIONS {
                                                if ui.selectable_label(btn.icon == k, lbl).clicked() {
                                                    btn.icon = k.to_string();
                                                    changed = true;
                                                }
                                            }
                                        });

                                    ui.add_space(8.0);
                                    ui.label(egui::RichText::new("Màu đèn LED điểm nhấn").size(11.2).color(pal.ink_2));
                                    ui.add_space(4.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
                                        for &(k, lbl) in &ACCENT_OPTIONS {
                                            let active = btn.accent == k;
                                            let col = accent_color(k, pal);
                                            let font = font_semibold(10.5);
                                            let fg = if active { egui::Color32::WHITE } else { pal.ink };
                                            let g = ui.fonts(|f| f.layout_no_wrap(lbl.to_string(), font, fg));
                                            let (r, resp) = ui.allocate_exact_size(
                                                egui::vec2(g.size().x + 21.0, 25.0),
                                                egui::Sense::click(),
                                            );
                                            let p = ui.painter();
                                            if active {
                                                paint_smooth_shadow(p, r, 7.5, 4.5, with_alpha(col, 52));
                                                paint_smooth_gradient_rect(
                                                    p,
                                                    r,
                                                    7.5,
                                                    lighten(col, 0.12),
                                                    darken(col, 0.10),
                                                    None,
                                                    None,
                                                );
                                            } else {
                                                paint_smooth_rect(
                                                    p,
                                                    r,
                                                    7.5,
                                                    if resp.hovered() { pal.surface_2 } else { pal.well },
                                                    Some((1.0, if resp.hovered() { col } else { pal.border })),
                                                );
                                            }
                                            p.circle_filled(
                                                egui::pos2(r.min.x + 8.5, r.center().y),
                                                3.4,
                                                if active { egui::Color32::WHITE } else { col },
                                            );
                                            p.galley(
                                                egui::pos2(r.min.x + 15.5, r.center().y - g.size().y * 0.5),
                                                g,
                                                fg,
                                            );
                                            if resp.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if resp.clicked() {
                                                btn.accent = k.to_string();
                                                changed = true;
                                            }
                                        }
                                    });

                                    // Live Oversized Hardware Keycap Preview
                                    ui.add_space(10.0);
                                    let preview_ac = accent_color(&btn.accent, pal);
                                    let preview_icon = map_deck_icon(&btn.icon);
                                    let preview_label = btn.label.clone();
                                    let preview_sub = btn.sub.clone();
                                    let preview_action = btn.action.clone();
                                    let kind_tag = if is_web_action(&preview_action) {
                                        "Mở Trang Web"
                                    } else if preview_action.starts_with("open:") {
                                        "Mở Ứng Dụng PC"
                                    } else if preview_action.starts_with("macro:") || preview_action.starts_with("text:") {
                                        "Macro / Gõ Nhanh"
                                    } else {
                                        "Phím Tắt Hệ Thống"
                                    };
                                    studio_well(ui, pal, Some(preview_ac), egui::Margin::same(10), |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 13.0;
                                            let (kr, _) = ui.allocate_exact_size(
                                                egui::vec2(114.0, 88.0),
                                                egui::Sense::hover(),
                                            );
                                            let p = ui.painter();
                                            // Ambient LED halo + sculpted keycap shadow
                                            paint_radial_bloom(
                                                p,
                                                kr.expand(14.0),
                                                egui::pos2(kr.center().x, kr.max.y - 8.0),
                                                72.0,
                                                preview_ac,
                                                if pal.is_light { 34 } else { 52 },
                                            );
                                            paint_smooth_shadow(
                                                p,
                                                kr.translate(egui::vec2(0.0, 2.5)),
                                                13.5,
                                                6.5,
                                                egui::Color32::from_black_alpha(if pal.is_light { 30 } else { 110 }),
                                            );
                                            use egui::emath::GuiRounding as _;
                                            let snapped_kr = kr.round_to_pixels(p.pixels_per_point().max(1.0));
                                            paint_smooth_gradient_rect(
                                                p,
                                                snapped_kr,
                                                13.5,
                                                lerp_color(pal.surface_top, preview_ac, if pal.is_light { 0.12 } else { 0.19 }),
                                                lerp_color(pal.surface, preview_ac, if pal.is_light { 0.04 } else { 0.08 }),
                                                Some((
                                                    egui::pos2(snapped_kr.center().x, snapped_kr.max.y),
                                                    snapped_kr.width() * 0.78,
                                                    preview_ac,
                                                    0.26,
                                                )),
                                                Some((1.5, with_alpha(preview_ac, 200))),
                                            );
                                            let hi_inset = 13.5 + 2.5;
                                            if snapped_kr.width() > hi_inset * 2.0 + 4.0 {
                                                let hi_y = snapped_kr.min.y + 1.8;
                                                p.line_segment(
                                                    [
                                                        egui::pos2(snapped_kr.min.x + hi_inset, hi_y),
                                                        egui::pos2(snapped_kr.max.x - hi_inset, hi_y),
                                                    ],
                                                    egui::Stroke::new(1.0_f32, pal.border_hi),
                                                );
                                            }
                                            // Top badge + vector icon squircle + title + subtitle + bottom LED strip
                                            p.circle_filled(egui::pos2(kr.min.x + 11.0, kr.min.y + 11.0), 3.4, preview_ac);
                                            p.text(
                                                egui::pos2(kr.max.x - 9.0, kr.min.y + 11.0),
                                                egui::Align2::RIGHT_CENTER,
                                                format!("#{:02}", idx + 1),
                                                egui::FontId::monospace(9.2),
                                                pal.ink_2,
                                            );
                                            let ic_c = egui::pos2(kr.center().x, kr.min.y + 29.0);
                                            p.circle_filled(ic_c, 12.5, with_alpha(preview_ac, if pal.is_light { 28 } else { 38 }));
                                            paint_icon(p, ic_c, 14.5, preview_icon, preview_ac);
                                            p.text(
                                                egui::pos2(kr.center().x, kr.min.y + 55.0),
                                                egui::Align2::CENTER_CENTER,
                                                truncate_chars(&preview_label, 14),
                                                font_semibold(12.0),
                                                pal.ink,
                                            );
                                            p.text(
                                                egui::pos2(kr.center().x, kr.min.y + 69.5),
                                                egui::Align2::CENTER_CENTER,
                                                truncate_chars(&preview_sub, 16),
                                                egui::FontId::proportional(9.3),
                                                pal.ink_2,
                                            );
                                            paint_smooth_rect(
                                                p,
                                                egui::Rect::from_center_size(
                                                    egui::pos2(kr.center().x, kr.max.y - 5.0),
                                                    egui::vec2(kr.width() * 0.56, 3.5),
                                                ),
                                                1.75,
                                                preview_ac,
                                                None,
                                            );

                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 4.0;
                                                ui.label(text_semibold("Xem trước phím trực tiếp", 12.2, pal.ink));
                                                let badge_g = ui.fonts(|f| {
                                                    f.layout_no_wrap(kind_tag.to_string(), font_semibold(10.2), preview_ac)
                                                });
                                                let (br, _) = ui.allocate_exact_size(
                                                    egui::vec2(badge_g.size().x + 14.0, 20.0),
                                                    egui::Sense::hover(),
                                                );
                                                paint_smooth_rect(
                                                    ui.painter(),
                                                    br,
                                                    6.0,
                                                    with_alpha(preview_ac, if pal.is_light { 24 } else { 32 }),
                                                    None,
                                                );
                                                ui.painter().galley(
                                                    egui::pos2(br.min.x + 7.0, br.center().y - badge_g.size().y * 0.5),
                                                    badge_g,
                                                    preview_ac,
                                                );
                                                let act_preview = if preview_action.is_empty() {
                                                    "(Chưa gán hành động)".to_string()
                                                } else {
                                                    truncate_chars(&preview_action, 28)
                                                };
                                                ui.label(
                                                    egui::RichText::new(format!("Lệnh: {}", act_preview))
                                                        .size(10.8)
                                                        .monospace()
                                                        .color(pal.ink),
                                                );
                                                ui.label(
                                                    egui::RichText::new("Mọi chỉnh sửa được lưu & đồng bộ tức thì tới iPad / Android.")
                                                        .size(10.6)
                                                        .color(pal.ink_2),
                                                );
                                            });
                                        });
                                    });
                                });
                        },
                    );
                },
            );
        });

        if changed {
            if !self.cfg.deck_pages.is_empty() {
                self.cfg.deck_buttons = self.cfg.deck_pages[0].buttons.clone();
            }
            self.sync_ui_to_mobile();
            self.show_toast("Đã lưu & đồng bộ phím Stream Deck sang iPad!", false);
        }
    }

    // =========================================================================
    // TAB 4: SYSTEM, LIVE SPARKLINE TELEMETRY, VDD, DWM/MPO & LOGS
    // =========================================================================

    fn render_system_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        pal: &ThemePalette,
        tele: &crate::telemetry::SystemTelemetry,
    ) {
        let vdd = self.engine.get_vdd_health();
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();

        // Top Live Rolling Telemetry & Sparkline Strip (3 cards)
        let spark_gap = 12.0;
        let spark_w = ((avail_w - spark_gap * 2.0) / 3.0).max(180.0);
        let cpu_slice: Vec<f32> = self.cpu_hist.iter().copied().collect();
        let ram_slice: Vec<f32> = self.ram_hist.iter().copied().collect();
        let gpu_slice: Vec<f32> = self.gpu_hist.iter().copied().collect();
        let cpu_val = cpu_slice.last().copied().unwrap_or(tele.cpu_percent as f32).round() as u32;
        let ram_val = ram_slice.last().copied().unwrap_or(tele.ram_percent as f32).round() as u32;
        let gpu_val = gpu_slice.last().copied().unwrap_or(tele.gpu_percent as f32).round() as u32;
        let bat_tag = match tele.battery_percent {
            Some(pct) if tele.battery_charging => format!("Pin {}% · Sạc", pct),
            Some(pct) => format!("Pin {}%", pct),
            None => "Nguồn AC".to_string(),
        };

        let spark_h = 112.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(
                egui::vec2(spark_w, spark_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(spark_w);
                    ui.set_max_width(spark_w);
                    sparkline_card(
                        ui,
                        "spark_cpu",
                        "VI XỬ LÝ (CPU)",
                        &format!("{}%", cpu_val),
                        "Live 40 mẫu",
                        pal.accent,
                        &cpu_slice,
                        pal,
                    );
                },
            );
            ui.add_space(spark_gap);
            ui.allocate_ui_with_layout(
                egui::vec2(spark_w, spark_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(spark_w);
                    ui.set_max_width(spark_w);
                    sparkline_card(
                        ui,
                        "spark_ram",
                        "BỘ NHỚ (RAM)",
                        &format!("{}%", ram_val),
                        &format!("{:.1}/{:.0} GB", tele.ram_used_gb, tele.ram_total_gb),
                        pal.accent_glow,
                        &ram_slice,
                        pal,
                    );
                },
            );
            ui.add_space(spark_gap);
            ui.allocate_ui_with_layout(
                egui::vec2(spark_w, spark_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(spark_w);
                    ui.set_max_width(spark_w);
                    sparkline_card(
                        ui,
                        "spark_gpu",
                        "ĐỒ HỌA (GPU)",
                        &format!("{}%", gpu_val),
                        &bat_tag,
                        pal.ok,
                        &gpu_slice,
                        pal,
                    );
                },
            );
        });

        ui.add_space(14.0);

        // Bottom 2-Column Studio Cards
        let gap = 16.0;
        let col_w = ((avail_w - gap) * 0.5).max(310.0);
        let col_h = (avail_h - spark_h - 18.0).max(250.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // ---------------- LEFT CARD: Virtual Display 3 (VDD) & Firewall ----------------
            ui.allocate_ui_with_layout(
                egui::vec2(col_w, col_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(col_w);
                    ui.set_max_width(col_w);

                    studio_card(
                        ui,
                        "sys_left_card",
                        pal,
                        Some(if vdd.healthy { pal.ok } else { pal.warn }),
                        col_h,
                        egui::Margin::same(18),
                        |ui| {
                            ui.set_width(ui.available_width());
                            let scroll_h = (col_h - 36.0).max(200.0);
                            egui::ScrollArea::vertical()
                                .id_salt("system_left_scroll_v6")
                                .max_height(scroll_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    card_header(
                                        ui,
                                        pal,
                                        Icon::Monitor,
                                        if vdd.healthy { pal.ok } else { pal.warn },
                                        "Màn hình ảo thứ 3 (VDD) & Tường lửa",
                                        "Quản lý driver Màn 3 ảo, chống lỗi Code 43 và mở cổng LAN / H.264.",
                                    );
                                    ui.add_space(14.0);

                                    // VDD Live Diagnostics Box
                                    studio_well(
                                        ui,
                                        pal,
                                        Some(if vdd.healthy { pal.ok } else { pal.warn }),
                                        egui::Margin::same(12),
                                        |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal(|ui| {
                                                ui.label(egui::RichText::new("Trạng thái driver").size(12.0).color(pal.ink_2));
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.label(text_semibold(
                                                        &vdd.status_label,
                                                        12.0,
                                                        if vdd.healthy { pal.ok } else { pal.warn },
                                                    ));
                                                });
                                            });
                                            if let Some(gpu) = &vdd.integrated_gpu {
                                                ui.add_space(4.0);
                                                ui.label(
                                                    egui::RichText::new(format!("iGPU cố định chống crash Sleep: {}", gpu))
                                                        .size(11.1)
                                                        .color(pal.ink_2),
                                                );
                                            }
                                        },
                                    );

                                    ui.add_space(10.0);
                                    if let Some(vstate) = self.vdd_display_state {
                                        let (t_lbl, t_kind) = if vstate.attached {
                                            ("Ngắt Màn 3 ảo khỏi Windows (Gọn 2 màn)", BtnKind::Danger)
                                        } else {
                                            ("Bật lại Màn 3 ảo (2048×1536 · 60Hz)", BtnKind::Success)
                                        };
                                        if studio_btn(
                                            ui,
                                            "sys_vdd_toggle_btn",
                                            Some(Icon::Monitor),
                                            t_lbl,
                                            t_kind,
                                            egui::vec2(ui.available_width(), 38.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            if vstate.attached {
                                                self.detach_vdd_now();
                                            } else {
                                                self.attach_vdd_now();
                                            }
                                        }

                                        // Quick Resolution Presets when attached
                                        if vstate.attached {
                                            ui.add_space(8.0);
                                            ui.horizontal(|ui| {
                                                ui.label(egui::RichText::new("Độ phân giải nhanh:").size(11.3).color(pal.ink_2));
                                                let cur_hz = vstate.hz.max(60);
                                                for (rw, rh, lbl) in [
                                                    (2048u32, 1536u32, "2048×1536"),
                                                    (1920, 1080, "1920×1080"),
                                                    (1600, 1200, "1600×1200"),
                                                ] {
                                                    let act = vstate.width == rw && vstate.height == rh;
                                                    if studio_btn(
                                                        ui,
                                                        &format!("vdd_res_{}x{}", rw, rh),
                                                        None,
                                                        lbl,
                                                        if act { BtnKind::Primary } else { BtnKind::Secondary },
                                                        egui::vec2(0.0, 25.0),
                                                        pal,
                                                    )
                                                    .clicked()
                                                    {
                                                        match set_vdd_resolution(rw, rh, cur_hz) {
                                                            Ok(m) => {
                                                                std::thread::sleep(Duration::from_millis(140));
                                                                self.engine.refresh_monitors();
                                                                self.vdd_display_state = self.engine.refresh_vdd_display_state();
                                                                self.cfg.vdd_saved_w = rw;
                                                                self.cfg.vdd_saved_h = rh;
                                                                self.save_cfg();
                                                                self.show_toast(m, false);
                                                            }
                                                            Err(e) => self.show_toast(e, true),
                                                        }
                                                    }
                                                }
                                            });
                                        }

                                        ui.add_space(6.0);
                                        if animated_toggle(
                                            ui,
                                            "sys_auto_vdd_toggle",
                                            &mut self.cfg.auto_toggle_vdd_with_app,
                                            "Tự bật Màn 3 khi mở app & tự tắt khi Thoát hẳn",
                                            None,
                                            pal,
                                        ) {
                                            self.save_cfg();
                                        }
                                        ui.add_space(8.0);
                                    }

                                    if studio_btn(
                                        ui,
                                        "sys_vdd_repair_btn",
                                        Some(Icon::Bolt),
                                        "Khởi động lại Màn 3 ảo (Tự sửa Code 43)",
                                        BtnKind::Primary,
                                        egui::vec2(ui.available_width(), 38.0),
                                        pal,
                                    )
                                    .clicked()
                                    {
                                        repair_vdd_driver(
                                            &self.root_dir,
                                            &vdd.instance_id,
                                            vdd.integrated_gpu.as_deref(),
                                        );
                                        self.show_toast("Đang tự Disable ➔ Enable Virtual Display Driver...", false);
                                    }

                                    ui.add_space(8.0);
                                    if let Some(gpu) = &vdd.integrated_gpu {
                                        if studio_btn(
                                            ui,
                                            "sys_pin_igpu_btn",
                                            Some(Icon::Cpu),
                                            "Gắn cố định Màn 3 vào iGPU (Chống crash Sleep)",
                                            BtnKind::Secondary,
                                            egui::vec2(ui.available_width(), 34.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            let ok = pin_vdd_xml_to_igpu(&self.root_dir, gpu);
                                            if ok {
                                                self.show_toast(format!("Đã gắn cố định vdd_settings.xml vào {}.", gpu), false);
                                            } else {
                                                self.show_toast(format!("vdd_settings.xml đã gắn sẵn vào {}.", gpu), false);
                                            }
                                        }
                                        ui.add_space(8.0);
                                    }

                                    // 2-up utility row: VDD Control + Display Settings
                                    ui.horizontal(|ui| {
                                        let half = ((ui.available_width() - 8.0) * 0.5).max(110.0);
                                        if studio_btn(
                                            ui,
                                            "sys_vdd_ctrl_btn",
                                            Some(Icon::Sliders),
                                            "Mở VDD Control",
                                            BtnKind::Secondary,
                                            egui::vec2(half, 34.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            let vdd_exe = self.root_dir.join("bin").join("VDD-Control").join("VDD Control.exe");
                                            if let (Some(f), Some(d)) =
                                                (vdd_exe.to_str(), vdd_exe.parent().and_then(|p| p.to_str()))
                                            {
                                                shell_execute("runas", f, "", d);
                                                self.show_toast("Đã mở VDD Control.", false);
                                            }
                                        }
                                        ui.add_space(8.0);
                                        if studio_btn(
                                            ui,
                                            "sys_win_disp_btn",
                                            Some(Icon::External),
                                            "Display Settings",
                                            BtnKind::Secondary,
                                            egui::vec2(half, 34.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            shell_execute("open", "ms-settings:display", "", "");
                                        }
                                    });

                                    ui.add_space(8.0);
                                    if studio_btn(
                                        ui,
                                        "sys_fw_btn",
                                        Some(Icon::Shield),
                                        "Mở tường lửa Windows cổng 8585 / 8587 / 8588",
                                        BtnKind::Secondary,
                                        egui::vec2(ui.available_width(), 35.0),
                                        pal,
                                    )
                                    .clicked()
                                    {
                                        self.open_windows_firewall();
                                    }
                                });
                        },
                    );
                },
            );

            ui.add_space(gap);

            // ---------------- RIGHT CARD: GPU / DWM / MPO Optimization & Collapsible Logs ----------------
            ui.allocate_ui_with_layout(
                egui::vec2(col_w, col_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(col_w);
                    ui.set_max_width(col_w);

                    studio_card(
                        ui,
                        "sys_right_card",
                        pal,
                        Some(pal.accent_glow),
                        col_h,
                        egui::Margin::same(18),
                        |ui| {
                            ui.set_width(ui.available_width());
                            let scroll_h = (col_h - 36.0).max(200.0);
                            egui::ScrollArea::vertical()
                                .id_salt("system_right_scroll_v6")
                                .max_height(scroll_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    card_header(
                                        ui,
                                        pal,
                                        Icon::Cpu,
                                        pal.accent_glow,
                                        "Tối ưu GPU / DWM & Nhật ký hệ thống",
                                        "Bảo vệ tần số quét 240Hz/144Hz trên 2 màn hình chính khi phát video.",
                                    );
                                    ui.add_space(14.0);

                                    // Màn 3 Refresh Rate Segmented Control (60Hz | 120Hz)
                                    let mut cur_hz = self.vdd_display_state.map(|s| s.hz).unwrap_or(60);
                                    let mut hz_sel = if cur_hz >= 100 { 120u32 } else { 60u32 };
                                    studio_well(ui, pal, None, egui::Margin::same(12), |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.label(text_semibold("Tần số quét Màn 3 ảo", 12.1, pal.ink));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                ui.label(
                                                    egui::RichText::new(format!("Hiện tại: {} Hz", cur_hz))
                                                        .font(font_mono_bold(11.0))
                                                        .color(pal.accent),
                                                );
                                            });
                                        });
                                        ui.add_space(7.0);
                                        let hz_items = [
                                            (60u32, "60 Hz (Tiết kiệm GPU)", None),
                                            (120u32, "120 Hz (Đồng bộ 240Hz)", None),
                                        ];
                                        if animated_segmented_bar(
                                            ui,
                                            "vdd_hz_seg",
                                            &hz_items,
                                            &mut hz_sel,
                                            32.0,
                                            pal,
                                        ) {
                                            cur_hz = hz_sel;
                                            match set_vdd_refresh_rate(cur_hz) {
                                                Ok(m) => {
                                                    self.vdd_display_state = self.engine.refresh_vdd_display_state();
                                                    self.show_toast(m, false);
                                                }
                                                Err(e) => self.show_toast(format!("Lỗi đổi Hz Màn 3: {}", e), true),
                                            }
                                        }
                                        ui.add_space(5.0);
                                        ui.label(
                                            egui::RichText::new("120Hz là ước số của 240Hz giúp DWM đồng bộ nhịp tốt hơn; 60Hz nhẹ GPU nhất.")
                                                .size(10.8)
                                                .color(pal.ink_2),
                                        );
                                    });

                                    ui.add_space(10.0);
                                    // Windows MPO Status Card
                                    let mpo_col = if self.mpo_disabled { pal.warn } else { pal.ok };
                                    studio_well(ui, pal, Some(mpo_col), egui::Margin::same(12), |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.vertical(|ui| {
                                                ui.label(text_semibold("Windows Multi-Plane Overlay (MPO)", 12.1, pal.ink));
                                                let mpo_txt = if self.mpo_disabled {
                                                    "Đang TẮT (OverlayTestMode = 5) — dễ lag 240Hz"
                                                } else {
                                                    "Đang BẬT (Mặc định Windows · Tối ưu)"
                                                };
                                                ui.label(egui::RichText::new(mpo_txt).size(11.0).color(mpo_col));
                                            });
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                let (lbl, target_on, kind) = if self.mpo_disabled {
                                                    ("Bật lại MPO", true, BtnKind::Primary)
                                                } else {
                                                    ("Tắt MPO", false, BtnKind::Secondary)
                                                };
                                                if studio_btn(
                                                    ui,
                                                    "mpo_toggle_btn",
                                                    None,
                                                    lbl,
                                                    kind,
                                                    egui::vec2(0.0, 29.0),
                                                    pal,
                                                )
                                                .on_hover_text("Thay đổi Registry DWM OverlayTestMode (cần khởi động lại Windows)")
                                                .clicked()
                                                {
                                                    set_mpo_enabled(target_on);
                                                    self.mpo_disabled = !target_on;
                                                    self.show_toast("Đã cập nhật Windows MPO — khởi động lại PC để áp dụng.", false);
                                                }
                                            });
                                        });
                                    });

                                    ui.add_space(10.0);
                                    // Architecture Highlights
                                    studio_well(ui, pal, None, egui::Margin::same(11), |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(text_semibold("Kiến trúc Zero-Copy & 0% Idle Tray", 11.9, pal.ink));
                                        ui.add_space(3.0);
                                        ui.label(
                                            egui::RichText::new("• Chụp Màn 3 đúng trên iGPU, nhả DWM <0.3ms với ưu tiên GPU (-7).\n• Bấm nút Đóng (×) hoặc 'Ẩn chạy ngầm' để ngủ hoàn toàn 0.0% CPU/GPU giao diện trong khi iPad vẫn chạy mượt.")
                                                .size(11.0)
                                                .color(pal.ink_2),
                                        );
                                    });

                                    ui.add_space(10.0);
                                    // Collapsible Monospace System Logs Console
                                    let log_entries: Vec<String> = self
                                        .tunnel_state
                                        .lock()
                                        .map(|s| s.history.iter().cloned().collect())
                                        .unwrap_or_default();
                                    ui.horizontal(|ui| {
                                        let toggle_lbl = if self.show_logs_panel {
                                            format!("Ẩn nhật ký hệ thống ({})", log_entries.len())
                                        } else {
                                            format!("Xem nhật ký hoạt động ({})", log_entries.len())
                                        };
                                        if studio_btn(
                                            ui,
                                            "toggle_logs_btn",
                                            Some(Icon::Terminal),
                                            &toggle_lbl,
                                            BtnKind::Secondary,
                                            egui::vec2(0.0, 30.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            self.show_logs_panel = !self.show_logs_panel;
                                        }
                                        if self.show_logs_panel {
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if studio_btn(
                                                    ui,
                                                    "copy_logs_btn",
                                                    Some(Icon::Copy),
                                                    "Copy log",
                                                    BtnKind::Ghost,
                                                    egui::vec2(0.0, 28.0),
                                                    pal,
                                                )
                                                .clicked()
                                                {
                                                    ctx.copy_text(log_entries.join("\n"));
                                                    self.show_toast("Đã sao chép nhật ký hệ thống.", false);
                                                }
                                            });
                                        }
                                    });

                                    if self.show_logs_panel {
                                        ui.add_space(7.0);
                                        studio_well(ui, pal, None, egui::Margin::same(10), |ui| {
                                            ui.set_width(ui.available_width());
                                            egui::ScrollArea::vertical()
                                                .id_salt("sys_logs_console_scroll")
                                                .max_height(115.0)
                                                .stick_to_bottom(true)
                                                .show(ui, |ui| {
                                                    for (li, entry) in log_entries.iter().enumerate() {
                                                        ui.label(
                                                            egui::RichText::new(format!("[{:02}] {}", li + 1, entry))
                                                                .size(10.6)
                                                                .monospace()
                                                                .color(if li + 1 == log_entries.len() { pal.ink } else { pal.ink_2 }),
                                                        );
                                                    }
                                                });
                                        });
                                    }
                                });
                        },
                    );
                },
            );
        });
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

        // Handle automated multi-tab screenshot QA harness if active
        self.step_screenshot_plan(ctx);

        // Pull live theme/layout/page updates made from Web/iPad clients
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

        let desired_desktop_theme = if self.cfg.sync_desktop_theme {
            self.cfg.theme.clone()
        } else {
            "obsidian".to_string()
        };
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
        let (tunnel_ready, log_msg) = self
            .tunnel_state
            .lock()
            .map(|s| (s.ready, s.log.clone()))
            .unwrap_or((false, String::new()));

        let full_url = self.active_full_url();
        self.ensure_qr_texture(ctx, &full_url);
        self.ensure_media_thumb_texture(ctx);

        // Gentle ~20fps ambient pulse ONLY while window is visible (never while minimized!)
        if !self.is_qa_mode() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }

        // =====================================================================
        // SLEEK STUDIO HEADER BAR
        // =====================================================================
        egui::TopBottomPanel::top("studio_header")
            .frame(
                egui::Frame::NONE
                    .fill(pal.rail)
                    .inner_margin(egui::Margin::symmetric(18, 11)),
            )
            .show(ctx, |ui| {
                // Crisp subtle bottom divider hairline
                let hr = ui.max_rect();
                ui.painter().line_segment(
                    [egui::pos2(hr.min.x - 18.0, hr.max.y + 10.5), egui::pos2(hr.max.x + 18.0, hr.max.y + 10.5)],
                    egui::Stroke::new(1.0_f32, pal.border),
                );

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;

                    // Brand Crest Icon Tile
                    let (crest_r, _) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
                    let p = ui.painter();
                    paint_smooth_shadow(p, crest_r, 9.0, 5.0, with_alpha(pal.accent, 42));
                    paint_smooth_gradient_rect(
                        p,
                        crest_r,
                        9.0,
                        lighten(pal.accent, 0.16),
                        darken(pal.accent, 0.12),
                        None,
                        None,
                    );
                    paint_icon(p, crest_r.center(), 15.5, Icon::Sparkles, pal.accent_ink);

                    ui.label(text_bold("StreamDesk Studio", 17.0, pal.ink));

                    // Version pill
                    let vg = ui.fonts(|f| f.layout_no_wrap("v6.1".to_string(), font_mono_bold(10.4), pal.accent));
                    let (vr, _) = ui.allocate_exact_size(egui::vec2(vg.size().x + 14.0, 21.0), egui::Sense::hover());
                    paint_smooth_rect(
                        ui.painter(),
                        vr,
                        6.5,
                        with_alpha(pal.accent, if pal.is_light { 24 } else { 30 }),
                        Some((0.9, with_alpha(pal.accent, 90))),
                    );
                    ui.painter().galley(egui::pos2(vr.min.x + 7.0, vr.center().y - vg.size().y * 0.5), vg, pal.accent);

                    // Live transport badges (USB / Video Engine / ADB)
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
                        status_pill(ui, &pal, pal.ok, &badge_text, true, time);
                    }
                    if let Some(ref serial) = adb_st.active_serial {
                        let model = adb_st
                            .devices
                            .iter()
                            .find(|d| &d.serial == serial)
                            .map(|d| d.model.as_str())
                            .unwrap_or("Android");
                        status_pill(ui, &pal, pal.ok, &format!("ADB · {}", model), true, time);
                    }

                    // Right Controls Cluster
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;

                        if studio_btn(
                            ui,
                            "hdr_quit_btn",
                            Some(Icon::Power),
                            "Thoát hẳn",
                            BtnKind::Danger,
                            egui::vec2(0.0, 29.0),
                            &pal,
                        )
                        .on_hover_text("Dừng Server, ngắt iPad, tự tắt Màn 3 ảo (nếu bật) và thoát app")
                        .clicked()
                        {
                            self.really_quit.store(true, Ordering::SeqCst);
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }

                        if studio_btn(
                            ui,
                            "hdr_tray_btn",
                            Some(Icon::Minimize),
                            "Ẩn chạy ngầm",
                            BtnKind::Secondary,
                            egui::vec2(0.0, 29.0),
                            &pal,
                        )
                        .on_hover_text("Ẩn xuống khay hệ thống (0.0% CPU giao diện) — iPad vẫn chạy mượt")
                        .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                            tray::hide_main_window();
                            self.set_log("Đang chạy ngầm trong khay hệ thống (click icon góc phải để mở lại).");
                        }

                        if let Some(vstate) = self.vdd_display_state {
                            if vstate.attached {
                                if studio_btn(
                                    ui,
                                    "hdr_vdd_off",
                                    Some(Icon::Monitor),
                                    "Tắt Màn 3",
                                    BtnKind::Ghost,
                                    egui::vec2(0.0, 29.0),
                                    &pal,
                                )
                                .on_hover_text("Ngắt nhanh Màn 3 ảo khỏi Windows")
                                .clicked()
                                {
                                    self.detach_vdd_now();
                                }
                            } else if studio_btn(
                                ui,
                                "hdr_vdd_on",
                                Some(Icon::Monitor),
                                "Bật Màn 3",
                                BtnKind::Primary,
                                egui::vec2(0.0, 29.0),
                                &pal,
                            )
                            .on_hover_text("Bật lại Màn 3 ảo 2048×1536 @ 60Hz")
                            .clicked()
                            {
                                self.attach_vdd_now();
                            }
                        }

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
                                pal.ok,
                                true,
                            )
                        } else {
                            ("Sẵn sàng · Chờ thiết bị".to_string(), pal.ok, true)
                        };
                        status_pill(ui, &pal, pill_col, &pill_txt, pill_pulse, time);
                    });
                });
            });

        // =====================================================================
        // SUBTLE FOOTER BAR
        // =====================================================================
        egui::TopBottomPanel::bottom("studio_footer")
            .frame(
                egui::Frame::NONE
                    .fill(pal.rail)
                    .inner_margin(egui::Margin::symmetric(18, 6)),
            )
            .show(ctx, |ui| {
                let fr = ui.max_rect();
                ui.painter().line_segment(
                    [egui::pos2(fr.min.x - 18.0, fr.min.y - 5.5), egui::pos2(fr.max.x + 18.0, fr.min.y - 5.5)],
                    egui::Stroke::new(1.0_f32, pal.border),
                );
                ui.horizontal(|ui| {
                    let (dr, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                    ui.painter().circle_filled(dr.center(), 3.2, if self.is_running { pal.ok } else { pal.ink_2 });
                    if ui
                        .add(
                            egui::Label::new(egui::RichText::new(&log_msg).size(11.2).color(pal.ink_2))
                                .sense(egui::Sense::click()),
                        )
                        .on_hover_text("Mở Nhật ký hệ thống")
                        .clicked()
                    {
                        self.active_tab = NavTab::System;
                        self.show_logs_panel = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mpal = palette_by_id(&self.cfg.theme);
                        ui.label(
                            egui::RichText::new(format!("Chủ đề iPad: {}", mpal.name))
                                .size(11.0)
                                .color(pal.ink_2),
                        );
                        let (tr, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                        ui.painter().circle_filled(tr.center(), 3.5, mpal.accent);
                    });
                });
            });

        // =====================================================================
        // ANIMATED LEFT STUDIO NAVIGATION RAIL
        // =====================================================================
        egui::SidePanel::left("studio_rail")
            .exact_width(226.0)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(pal.rail)
                    .inner_margin(egui::Margin::symmetric(13, 14)),
            )
            .show(ctx, |ui| {
                let rr = ui.max_rect();
                ui.painter().line_segment(
                    [egui::pos2(rr.max.x + 12.5, rr.min.y - 14.0), egui::pos2(rr.max.x + 12.5, rr.max.y + 14.0)],
                    egui::Stroke::new(1.0_f32, pal.border),
                );

                ui.label(
                    egui::RichText::new("KHÔNG GIAN LÀM VIỆC")
                        .font(font_semibold(9.8))
                        .color(with_alpha(pal.ink_2, 185)),
                );
                ui.add_space(9.0);

                let nav_items = [
                    (NavTab::Connect, Icon::Signal, "Kết nối", "QR, USB & Màn hình"),
                    (NavTab::Themes, Icon::Palette, "Tùy biến iPad", "Bố cục 4:3 & Giao diện"),
                    (NavTab::Buttons, Icon::Grid4, "Nút bấm Deck", "16 phím & Nhiều trang"),
                    (NavTab::System, Icon::Cpu, "Hệ thống", "Hiệu năng, VDD & DWM"),
                ];

                let item_h = 52.0;
                let item_gap = 6.0;
                let stride = item_h + item_gap;
                let nav_w = ui.available_width();
                let total_nav_h = nav_items.len() as f32 * item_h + (nav_items.len() - 1) as f32 * item_gap;
                let (nav_area, _) = ui.allocate_exact_size(egui::vec2(nav_w, total_nav_h), egui::Sense::hover());

                // Smoothly gliding active indicator pill with uniform surrounding border
                let active_y = ctx.animate_value_with_time(
                    egui::Id::new("rail_active_glide"),
                    self.active_tab.index() as f32 * stride,
                    0.18,
                );
                let glide_r = egui::Rect::from_min_size(
                    egui::pos2(nav_area.min.x, nav_area.min.y + active_y),
                    egui::vec2(nav_w, item_h),
                );
                let p = ui.painter();
                paint_smooth_shadow(
                    p,
                    glide_r,
                    11.5,
                    4.5,
                    with_alpha(pal.accent, if pal.is_light { 20 } else { 28 }),
                );
                {
                    use egui::emath::GuiRounding as _;
                    let snapped_glide = glide_r.round_to_pixels(p.pixels_per_point().max(1.0));
                    paint_smooth_gradient_rect(
                        p,
                        snapped_glide,
                        11.5,
                        pal.surface_top,
                        pal.surface,
                        Some((
                            egui::pos2(snapped_glide.min.x + 18.0, snapped_glide.center().y),
                            90.0,
                            pal.accent,
                            if pal.is_light { 0.12 } else { 0.20 },
                        )),
                        Some((1.0, lerp_color(pal.border, pal.accent, 0.50))),
                    );
                    let hi_inset = 11.5 + 2.5;
                    if snapped_glide.width() > hi_inset * 2.0 + 4.0 {
                        let hi_y = snapped_glide.min.y + 1.5;
                        p.line_segment(
                            [
                                egui::pos2(snapped_glide.min.x + hi_inset, hi_y),
                                egui::pos2(snapped_glide.max.x - hi_inset, hi_y),
                            ],
                            egui::Stroke::new(1.0_f32, pal.border_hi),
                        );
                    }
                }

                // Interactive Nav Rows over the gliding backdrop
                for (i, (tab, icon, title, sub)) in nav_items.iter().enumerate() {
                    let row_r = egui::Rect::from_min_size(
                        egui::pos2(nav_area.min.x, nav_area.min.y + i as f32 * stride),
                        egui::vec2(nav_w, item_h),
                    );
                    let resp = ui.interact(row_r, ui.make_persistent_id(("nav_tab", i)), egui::Sense::click());
                    let active = self.active_tab == *tab;
                    let h_t = ctx.animate_bool_with_time(ui.make_persistent_id(("nav_h", i)), resp.hovered(), 0.12);

                    if !active && h_t > 0.02 {
                        paint_smooth_rect(p, row_r, 11.5, with_alpha(pal.surface_2, (h_t * 140.0) as u8), None);
                    }

                    // Icon squircle
                    let ic_r = egui::Rect::from_center_size(
                        egui::pos2(row_r.min.x + 26.0, row_r.center().y),
                        egui::vec2(30.0, 30.0),
                    );
                    let ic_bg = if active {
                        with_alpha(pal.accent, if pal.is_light { 28 } else { 38 })
                    } else {
                        with_alpha(pal.surface_2, (120.0 + h_t * 90.0) as u8)
                    };
                    paint_smooth_rect(p, ic_r, 8.5, ic_bg, None);
                    let ic_col = if active { pal.accent } else { lerp_color(pal.ink_2, pal.ink, h_t) };
                    paint_icon(p, ic_r.center(), 15.0, *icon, ic_col);

                    p.text(
                        egui::pos2(ic_r.max.x + 10.0, row_r.min.y + 18.0),
                        egui::Align2::LEFT_CENTER,
                        *title,
                        font_semibold(13.0),
                        if active { pal.ink } else { lerp_color(pal.ink_2, pal.ink, h_t) },
                    );
                    p.text(
                        egui::pos2(ic_r.max.x + 10.0, row_r.min.y + 35.0),
                        egui::Align2::LEFT_CENTER,
                        *sub,
                        egui::FontId::proportional(10.3),
                        pal.ink_2,
                    );

                    if resp.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        self.active_tab = *tab;
                    }
                }

                // Bottom Pinned Mini Telemetry & Now-Playing Studio Card (compact height, flush to bottom)
                let tele_est_h = 198.0;
                let push_down = (ui.available_height() - tele_est_h).max(12.0);
                ui.add_space(push_down);
                studio_card(
                    ui,
                    "rail_tele_card",
                    &pal,
                    None,
                    0.0,
                    egui::Margin::same(12),
                    |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(text_semibold("Hiệu năng laptop", 11.6, pal.ink));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let bat = match tele.battery_percent {
                                    Some(pct) if tele.battery_charging => format!("{}% · Sạc", pct),
                                    Some(pct) => format!("{}%", pct),
                                    None => "AC".to_string(),
                                };
                                ui.label(egui::RichText::new(bat).font(font_mono_bold(10.5)).color(pal.ok));
                            });
                        });
                        ui.add_space(7.0);

                        let cpu_v = self.cpu_hist.back().copied().unwrap_or(tele.cpu_percent as f32);
                        let ram_v = self.ram_hist.back().copied().unwrap_or(tele.ram_percent as f32);
                        let gpu_v = self.gpu_hist.back().copied().unwrap_or(tele.gpu_percent as f32);
                        rail_meter_row(ui, "CPU", &format!("{:.0}%", cpu_v), cpu_v / 100.0, pal.accent, &pal);
                        rail_meter_row(
                            ui,
                            "RAM",
                            &format!("{:.1}/{:.0}G", tele.ram_used_gb, tele.ram_total_gb),
                            ram_v / 100.0,
                            pal.accent_glow,
                            &pal,
                        );
                        rail_meter_row(ui, "GPU", &format!("{:.0}%", gpu_v), gpu_v / 100.0, pal.ok, &pal);

                        ui.add_space(7.0);
                        ui.separator();
                        ui.add_space(6.0);

                        let playing = tele.media.status == "playing";
                        ui.horizontal(|ui| {
                            let (mr, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                            paint_icon(
                                ui.painter(),
                                mr.center(),
                                12.0,
                                Icon::Music,
                                if playing { pal.accent } else { pal.ink_2 },
                            );
                            ui.label(text_semibold(
                                if playing { "Đang phát" } else { "Trình phát Media" },
                                10.6,
                                if playing { pal.accent } else { pal.ink_2 },
                            ));
                        });
                        let media_lbl = if tele.media.title.is_empty() {
                            "Chờ nhạc / YouTube".to_string()
                        } else {
                            truncate_chars(&tele.media.title, 22)
                        };
                        ui.label(egui::RichText::new(media_lbl).size(11.1).color(pal.ink));
                    },
                );
            });

        // =====================================================================
        // MAIN WORKSPACE WITH GPU AMBIENT STUDIO BACKDROP
        // =====================================================================
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(egui::Margin::same(18)))
            .show(ctx, |ui| {
                // Paint full-canvas ambient gradient & radial corner blooms behind everything
                let panel_rect = ui.clip_rect();
                paint_studio_backdrop(ui.painter(), panel_rect, &pal, time);

                match self.active_tab {
                    NavTab::Connect => self.render_connect_tab(ui, ctx, &pal, &status, &full_url, time),
                    NavTab::Themes => self.render_themes_tab(ui, &pal, time),
                    NavTab::Buttons => self.render_buttons_tab(ui, &pal),
                    NavTab::System => self.render_system_tab(ui, ctx, &pal, &tele),
                }
            });

        // =====================================================================
        // FLOATING SLIDE-UP TOAST OVERLAY
        // =====================================================================
        if let Some(since) = self.toast_since {
            if !render_floating_toast(ctx, &pal, &self.toast_msg, since, self.toast_is_err) {
                self.toast_since = None;
            }
        }
    }
}

fn rail_meter_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &str,
    frac: f32,
    color: egui::Color32,
    pal: &ThemePalette,
) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).size(10.8).color(pal.ink_2));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(value).font(font_mono_bold(10.8)).color(pal.ink));
        });
    });
    let (bar_r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.5), egui::Sense::hover());
    let p = ui.painter();
    paint_smooth_rect(p, bar_r, 2.25, pal.well, None);
    let fill_w = (bar_r.width() * frac.clamp(0.04, 1.0)).max(6.0);
    let fill_r = egui::Rect::from_min_size(bar_r.min, egui::vec2(fill_w, bar_r.height()));
    paint_smooth_rect(p, fill_r, 2.25, color, None);
    ui.add_space(4.5);
}

fn is_web_action(action: &str) -> bool {
    if let Some(rest) = action.strip_prefix("open:") {
        let low = rest.trim().to_lowercase();
        low.starts_with("http://") || low.starts_with("https://")
    } else {
        false
    }
}

fn detect_action_mode(action: &str) -> u8 {
    if is_web_action(action) {
        0
    } else if action.starts_with("open:") {
        2
    } else {
        1
    }
}

fn normalize_url(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return String::new();
    }
    let low = t.to_lowercase();
    if low.starts_with("http://") || low.starts_with("https://") {
        t.to_string()
    } else {
        format!("https://{}", t)
    }
}

fn short_domain(url: &str) -> String {
    let s = url
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.");
    s.split('/').next().unwrap_or(s).to_string()
}

fn guess_web_style(url: &str) -> (&'static str, &'static str) {
    let low = url.to_lowercase();
    if low.contains("youtube")
        || low.contains("youtu.be")
        || low.contains("netflix")
        || low.contains("twitch")
    {
        ("youtube", "rose")
    } else if low.contains("mail.google") || low.contains("gmail") || low.contains("outlook") {
        ("mail", "rose")
    } else if low.contains("zalo")
        || low.contains("messenger")
        || low.contains("discord")
        || low.contains("telegram")
    {
        ("chat", "media")
    } else if low.contains("github") || low.contains("gitlab") || low.contains("stackoverflow") {
        ("code", "neutral")
    } else if low.contains("spotify")
        || low.contains("soundcloud")
        || low.contains("zingmp3")
        || low.contains("nhaccuatui")
    {
        ("music", "audio")
    } else if low.contains("chatgpt")
        || low.contains("openai")
        || low.contains("gemini")
        || low.contains("claude")
    {
        ("sparkle", "sys")
    } else if low.contains("drive.google") || low.contains("dropbox") || low.contains("onedrive") {
        ("folder", "edit")
    } else if low.contains("notion") || low.contains("docs.google") {
        ("book", "neutral")
    } else {
        ("browser", "media")
    }
}

fn map_deck_icon(icon_id: &str) -> Icon {
    match icon_id {
        "browser" | "mail" | "chat" => Icon::Globe,
        "youtube" | "play" | "prev" | "next" => Icon::Play,
        "sparkle" | "star" => Icon::Sparkles,
        "code" | "terminal" => Icon::Terminal,
        "music" | "mute" | "mic_mute" | "vol_down" | "vol_up" => Icon::Music,
        "monitor" | "camera" => Icon::Monitor,
        "grid" | "switch" => Icon::Grid4,
        "lock" => Icon::Shield,
        "folder" | "book" | "save" => Icon::AppWindow,
        "copy" | "paste" => Icon::Copy,
        "undo" | "redo" => Icon::Refresh,
        _ => Icon::Keyboard,
    }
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
