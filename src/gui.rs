use crate::config::{
    default_deck_buttons, default_macro_page_buttons, generate_pin, get_hostname, get_lan_ip,
    load_or_create_config, save_config, AppConfig, DeckPage, NetMode, SavedWebsite,
};
use crate::server::{build_router, SharedEngine};
use crate::tray;
use crate::ui_theme::{
    accent_color, apply_desktop_theme, bankdash_btn, bankdash_card, bankdash_dual_chart,
    bankdash_hero_card, bankdash_kpi_card, bankdash_pill_switch, bankdash_toggle,
    bankdash_underline_tabs, circle_icon_btn, darken, font_bold, font_mono_bold, font_semibold,
    install_studio_fonts, lerp_color, paint_bankdash_backdrop, paint_icon,
    paint_medallion, paint_smooth_gradient_rect, paint_smooth_rect, paint_smooth_shadow,
    palette_by_id, render_floating_toast, section_title, status_pill, text_bold, text_semibold,
    with_alpha, BtnKind, Icon, MedallionTone, ThemePalette, THEMES,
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

    fn page_title(self) -> &'static str {
        match self {
            NavTab::Connect => "Tổng quan",
            NavTab::Themes => "Tùy biến iPad",
            NavTab::Buttons => "Bàn phím Deck",
            NavTab::System => "Hệ thống",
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
    ("audio", "Ngọc"),
    ("media", "Xanh dương"),
    ("sys", "Tím"),
    ("edit", "Vàng cam"),
    ("rose", "Hồng"),
    ("neutral", "Chủ đề"),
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
            "Khởi động StreamDesk Studio v6.2 — Rust 4:4:4 Engine & WinRT GSMTC.".to_string(),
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

    // =========================================================================
    // TAB 1: TỔNG QUAN (BankDash Royal-Blue Hero + Device/QR Card + Underline Settings)
    // =========================================================================

    fn render_connect_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        pal: &ThemePalette,
        status: &crate::server::EngineStatus,
        full_url: &str,
    ) {
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();

        egui::ScrollArea::vertical()
            .id_salt("overview_main_scroll_v62")
            .max_height(avail_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(avail_w);
                let col_gap = 20.0;
                let top_left_w = ((avail_w - col_gap) * 0.48).max(320.0);
                let top_right_w = (avail_w - col_gap - top_left_w).max(320.0);
                let top_card_h = 232.0;

                let vdd = self.engine.get_vdd_health();
                let mode_badge = match self.cfg.mode {
                    NetMode::UsbLightning => "Cáp USB · < 2 ms",
                    NetMode::LanMdns => "Wi-Fi nội bộ",
                    NetMode::CloudflareQuick => "Cloudflare HTTPS",
                    NetMode::CloudflareToken => "CF Domain cố định",
                    NetMode::NgrokStatic => "ngrok Tĩnh",
                };
                let active_mon_str = status
                    .screens
                    .get(status.monitor)
                    .map(|m| format!("Màn {} · {}×{}", m.index + 1, m.width, m.height))
                    .unwrap_or_else(|| "Màn 1".to_string());
                let cur_prof_short = USB_PROFILE_CARDS
                    .iter()
                    .find(|(k, _, _, _)| *k == self.cfg.usb_video_profile)
                    .map(|(_, t, _, _)| *t)
                    .unwrap_or("Siêu nét 60 FPS");

                // ---------------- TOP ROW: Royal-Blue Hero Card + Right USB/QR Card ----------------
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;

                    // Left: Signature BankDash Royal-Blue Gradient Hero Card
                    ui.allocate_ui_with_layout(
                        egui::vec2(top_left_w, top_card_h + 32.0),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.set_min_width(top_left_w);
                            ui.set_max_width(top_left_w);
                            section_title(ui, "Kết nối chính", pal);
                            ui.add_space(10.0);

                            bankdash_hero_card(
                                ui,
                                "overview_hero_card",
                                pal,
                                top_card_h,
                                egui::Margin::same(22),
                                |ui| {
                                    ui.set_width(ui.available_width());
                                    // Top meta row: eyebrow + translucent mode badge
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new("TRẠNG THÁI PHÁT HÌNH")
                                                .font(font_semibold(10.5))
                                                .color(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 190)),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            let g = ui.fonts(|f| {
                                                f.layout_no_wrap(
                                                    mode_badge.to_string(),
                                                    font_semibold(10.8),
                                                    egui::Color32::WHITE,
                                                )
                                            });
                                            let (br, _) = ui.allocate_exact_size(
                                                egui::vec2(g.size().x + 18.0, 24.0),
                                                egui::Sense::hover(),
                                            );
                                            paint_smooth_rect(
                                                ui.painter(),
                                                br,
                                                12.0,
                                                egui::Color32::from_rgba_unmultiplied(15, 23, 84, 76),
                                                Some((1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 64))),
                                            );
                                            ui.painter().galley(
                                                egui::pos2(br.min.x + 9.0, br.center().y - g.size().y * 0.5),
                                                g,
                                                egui::Color32::WHITE,
                                            );
                                        });
                                    });

                                    ui.add_space(10.0);
                                    let hero_headline = if !self.is_running {
                                        "Engine đang tạm dừng".to_string()
                                    } else if status.clients > 0 {
                                        format!("Đang phát · {:.0} FPS", status.capture_fps)
                                    } else {
                                        "Sẵn sàng kết nối".to_string()
                                    };
                                    ui.label(text_bold(hero_headline, 24.0, egui::Color32::WHITE));
                                    ui.add_space(4.0);
                                    ui.label(
                                        egui::RichText::new(format!("{}  ·  {}", active_mon_str, cur_prof_short))
                                            .font(font_semibold(12.2))
                                            .color(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 210)),
                                    );

                                    // Quiet inline rescue strip if Màn 3 ảo is disabled/unhealthy
                                    ui.add_space(14.0);
                                    if vdd.installed && !vdd.healthy {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 10.0;
                                            if bankdash_btn(
                                                ui,
                                                "hero_fix_vdd_btn",
                                                Some(Icon::Bolt),
                                                "Khôi phục Màn 3 ảo",
                                                BtnKind::HeroAmber,
                                                egui::vec2(0.0, 28.0),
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
                                            ui.label(
                                                egui::RichText::new(&vdd.status_label)
                                                    .size(11.0)
                                                    .color(egui::Color32::from_rgba_unmultiplied(255, 245, 220, 232)),
                                            );
                                        });
                                    } else {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 18.0;
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    egui::RichText::new("MÁY CHỦ")
                                                        .size(9.5)
                                                        .color(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 165)),
                                                );
                                                ui.label(text_semibold(&self.hostname, 12.0, egui::Color32::WHITE));
                                            });
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    egui::RichText::new("ĐỊA CHỈ LAN")
                                                        .size(9.5)
                                                        .color(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 165)),
                                                );
                                                ui.label(
                                                    egui::RichText::new(format!("{}:{}", self.lan_ip, self.cfg.port))
                                                        .font(font_mono_bold(11.8))
                                                        .color(egui::Color32::WHITE),
                                                );
                                            });
                                        });
                                    }

                                    ui.add_space(16.0);
                                    // Bottom hero CTA row: Start/Stop + clickable PIN chip
                                    ui.horizontal(|ui| {
                                        let (ic, lbl) = if self.is_running {
                                            (Icon::Stop, "Dừng phát")
                                        } else {
                                            (Icon::Play, "Bắt đầu phát")
                                        };
                                        if bankdash_btn(
                                            ui,
                                            "hero_start_stop_v62",
                                            Some(ic),
                                            lbl,
                                            BtnKind::HeroLight,
                                            egui::vec2(142.0, 36.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            if self.is_running {
                                                self.stop_all();
                                                self.show_toast("Đã dừng hoàn toàn Server và Tunnel.", false);
                                            } else {
                                                self.start_all();
                                                self.show_toast("Đã khởi động StreamDesk Engine.", false);
                                            }
                                        }

                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            let spaced_pin: String = self
                                                .cfg
                                                .pin
                                                .chars()
                                                .enumerate()
                                                .map(|(i, c)| if i == 3 { format!(" {}", c) } else { c.to_string() })
                                                .collect();
                                            if bankdash_btn(
                                                ui,
                                                "hero_copy_pin",
                                                Some(Icon::Key),
                                                &format!("PIN {}", spaced_pin),
                                                BtnKind::HeroLight,
                                                egui::vec2(0.0, 36.0),
                                                pal,
                                            )
                                            .on_hover_text("Bấm để sao chép mã PIN cố định")
                                            .clicked()
                                            {
                                                ctx.copy_text(self.cfg.pin.clone());
                                                self.show_toast("Đã sao chép mã PIN vào Clipboard.", false);
                                            }
                                        });
                                    });
                                },
                            );
                        },
                    );

                    ui.add_space(col_gap);

                    // Right: Pure White BankDash Card (3 Pastel Medallion USB rows OR Clean QR Pairing Card)
                    ui.allocate_ui_with_layout(
                        egui::vec2(top_right_w, top_card_h + 32.0),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.set_min_width(top_right_w);
                            ui.set_max_width(top_right_w);
                            let right_heading = if self.cfg.mode == NetMode::UsbLightning {
                                "Trạng thái thiết bị USB"
                            } else {
                                "Quét QR kết nối nhanh"
                            };
                            section_title(ui, right_heading, pal);
                            ui.add_space(10.0);

                            bankdash_card(
                                ui,
                                "overview_right_top_card",
                                pal,
                                top_card_h,
                                egui::Margin::symmetric(20, 16),
                                |ui| {
                                    ui.set_width(ui.available_width());
                                    if self.cfg.mode == NetMode::UsbLightning {
                                        self.render_bankdash_usb_rows(ui, ctx, pal);
                                    } else {
                                        self.render_bankdash_qr_card(ui, ctx, pal, full_url);
                                    }
                                },
                            );
                        },
                    );
                });

                ui.add_space(20.0);

                // ---------------- BOTTOM ROW: Full-Width Clean White Settings Card with Underline Tabs ----------------
                section_title(ui, "Cấu hình phát & Chế độ mạng", pal);
                ui.add_space(10.0);

                bankdash_card(
                    ui,
                    "overview_settings_card",
                    pal,
                    0.0,
                    egui::Margin::symmetric(22, 16),
                    |ui| {
                        let inner_w = (avail_w - 44.0).max(520.0);
                        ui.set_min_width(inner_w);
                        ui.set_max_width(inner_w);

                        // BankDash Underline Mode Tabs
                        let mut group = match self.cfg.mode {
                            NetMode::UsbLightning => ConnGroup::Usb,
                            NetMode::LanMdns => ConnGroup::Lan,
                            _ => ConnGroup::Internet,
                        };
                        let old_mode = self.cfg.mode.clone();
                        let tab_items = [
                            (ConnGroup::Usb, "Cáp USB (iOS & Android)", Some(Icon::Usb)),
                            (ConnGroup::Lan, "Wi-Fi nội bộ (.local)", Some(Icon::Wifi)),
                            (ConnGroup::Internet, "Qua Internet (Tunnel)", Some(Icon::Globe)),
                        ];
                        if bankdash_underline_tabs(ui, "conn_underline_tabs", &tab_items, &mut group, pal) {
                            self.cfg.mode = match group {
                                ConnGroup::Usb => NetMode::UsbLightning,
                                ConnGroup::Lan => NetMode::LanMdns,
                                ConnGroup::Internet => self.last_internet_mode.clone(),
                            };
                        }

                        // Sub-mode options cleanly beneath underline tabs
                        if group == ConnGroup::Internet {
                            ui.add_space(10.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                                for (m, lbl) in [
                                    (NetMode::CloudflareQuick, "Cloudflare nhanh"),
                                    (NetMode::CloudflareToken, "CF Domain cố định"),
                                    (NetMode::NgrokStatic, "ngrok Tĩnh"),
                                ] {
                                    let active = self.cfg.mode == m;
                                    if bankdash_btn(
                                        ui,
                                        &format!("inet_sub_{}", lbl),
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
                            match self.cfg.mode {
                                NetMode::CloudflareToken => {
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        let dom_w = (inner_w * 0.42).clamp(160.0, 320.0);
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.cfg.cf_domain)
                                                .hint_text("Domain (vd: https://ipad.tenmien.com)")
                                                .margin(egui::Margin::symmetric(10, 6))
                                                .desired_width(dom_w),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if bankdash_btn(
                                                ui,
                                                "cf_apply_v62",
                                                Some(Icon::Check),
                                                "Áp dụng",
                                                BtnKind::Primary,
                                                egui::vec2(88.0, 28.0),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                self.save_cfg();
                                                self.restart_tunnel_if_needed();
                                                self.show_toast("Đã áp dụng Cloudflare Named Tunnel.", false);
                                            }
                                            ui.add(
                                                egui::TextEdit::singleline(&mut self.cfg.cf_token)
                                                    .password(true)
                                                    .hint_text("Cloudflare Tunnel Token (eyJh...)")
                                                    .margin(egui::Margin::symmetric(10, 6))
                                                    .desired_width(ui.available_width().max(120.0)),
                                            );
                                        });
                                    });
                                }
                                NetMode::NgrokStatic => {
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if bankdash_btn(
                                                ui,
                                                "ngrok_apply_v62",
                                                Some(Icon::Check),
                                                "Áp dụng",
                                                BtnKind::Primary,
                                                egui::vec2(88.0, 28.0),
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
                                                    .hint_text("Tên miền tĩnh ngrok (vd: ten-ban.ngrok-free.app)")
                                                    .margin(egui::Margin::symmetric(10, 6))
                                                    .desired_width(ui.available_width().max(160.0)),
                                            );
                                        });
                                    });
                                }
                                _ => {}
                            }
                        }

                        if self.cfg.mode != old_mode {
                            if matches!(
                                self.cfg.mode,
                                NetMode::CloudflareQuick | NetMode::CloudflareToken | NetMode::NgrokStatic
                            ) {
                                self.last_internet_mode = self.cfg.mode.clone();
                            }
                            self.save_cfg();
                            self.restart_tunnel_if_needed();
                        }

                        ui.add_space(14.0);

                        // Spacious 2-column settings grid inside the white card
                        let s_gap = 24.0;
                        let s_left_w = ((inner_w - s_gap) * 0.46).max(240.0);
                        let s_right_w = (inner_w - s_gap - s_left_w).max(260.0);

                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;

                            // Left sub-column: Display picker + Web quality + VDD quick toggle
                            ui.allocate_ui_with_layout(
                                egui::vec2(s_left_w, 0.0),
                                egui::Layout::top_down(egui::Align::LEFT),
                                |ui| {
                                    ui.set_min_width(s_left_w);
                                    ui.set_max_width(s_left_w);

                                    ui.horizontal(|ui| {
                                        ui.label(text_semibold("Màn hình gửi đi", 12.6, pal.ink));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            if bankdash_btn(
                                                ui,
                                                "rescan_mon_v62",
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
                                                self.show_toast("Đã quét lại màn hình & driver Màn 3.", false);
                                            }
                                            if vdd.installed
                                                && bankdash_btn(
                                                    ui,
                                                    "fix_vdd_inline_v62",
                                                    Some(Icon::Bolt),
                                                    "Fix Màn 3",
                                                    BtnKind::Ghost,
                                                    egui::vec2(0.0, 26.0),
                                                    pal,
                                                )
                                                .on_hover_text("Tự động Disable -> Enable driver Màn 3 ảo")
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
                                    egui::ComboBox::from_id_salt("mon_combo_v62")
                                        .selected_text(selected_mon_label)
                                        .width(s_left_w)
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
                                                    self.show_toast(format!("Đã chọn phát Màn {}.", m.index + 1), false);
                                                }
                                            }
                                        });

                                    ui.add_space(12.0);
                                    ui.label(text_semibold("Chất lượng Web / Wi-Fi (Dự phòng)", 12.2, pal.ink));
                                    ui.add_space(6.0);
                                    let cur_q_label = QUALITY_ITEMS
                                        .iter()
                                        .find(|(k, _)| *k == self.cfg.quality)
                                        .map(|(_, v)| *v)
                                        .unwrap_or(QUALITY_ITEMS[0].1);
                                    egui::ComboBox::from_id_salt("qual_combo_v62")
                                        .selected_text(cur_q_label)
                                        .width(s_left_w)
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

                                    // Inline Virtual Monitor 3 quick control + Teal auto-toggle
                                    if let Some(vstate) = self.vdd_display_state {
                                        ui.add_space(12.0);
                                        let low_res = vstate.attached && (vstate.width < 1600 || vstate.height < 1200);
                                        ui.horizontal(|ui| {
                                            let st_txt = if vstate.attached {
                                                format!("Màn 3 ảo: {}×{} · {}Hz", vstate.width, vstate.height, vstate.hz)
                                            } else {
                                                "Màn 3 ảo: Đang tắt".to_string()
                                            };
                                            let st_col = if !vstate.attached {
                                                pal.ink_2
                                            } else if low_res {
                                                pal.warn
                                            } else {
                                                pal.ok
                                            };
                                            ui.label(text_semibold(st_txt, 11.8, st_col));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                if vstate.attached {
                                                    if bankdash_btn(
                                                        ui,
                                                        "ov_vdd_off",
                                                        None,
                                                        "Tắt Màn 3",
                                                        BtnKind::DangerSoft,
                                                        egui::vec2(0.0, 26.0),
                                                        pal,
                                                    )
                                                    .clicked()
                                                    {
                                                        self.detach_vdd_now();
                                                    }
                                                    if low_res
                                                        && bankdash_btn(
                                                            ui,
                                                            "ov_vdd_retina",
                                                            None,
                                                            "2048×1536",
                                                            BtnKind::AmberSoft,
                                                            egui::vec2(0.0, 26.0),
                                                            pal,
                                                        )
                                                        .clicked()
                                                    {
                                                        match set_vdd_resolution(2048, 1536, 60) {
                                                            Ok(msg) => {
                                                                std::thread::sleep(Duration::from_millis(140));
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
                                                } else if bankdash_btn(
                                                    ui,
                                                    "ov_vdd_on",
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
                                        if bankdash_toggle(
                                            ui,
                                            "ov_auto_vdd_tgl",
                                            &mut self.cfg.auto_toggle_vdd_with_app,
                                            "Tự bật Màn 3 khi mở app & tắt khi Thoát",
                                            None,
                                            pal,
                                        ) {
                                            self.save_cfg();
                                        }
                                    } else {
                                        ui.add_space(12.0);
                                        if bankdash_toggle(
                                            ui,
                                            "ov_auto_vdd_tgl_idle",
                                            &mut self.cfg.auto_toggle_vdd_with_app,
                                            "Tự bật Màn 3 khi mở app & tắt khi Thoát",
                                            None,
                                            pal,
                                        ) {
                                            self.save_cfg();
                                        }
                                    }
                                },
                            );

                            ui.add_space(s_gap);

                            // Right sub-column: 4 Calm BankDash H.264 Profile Tiles + Quick Utilities
                            ui.allocate_ui_with_layout(
                                egui::vec2(s_right_w, 0.0),
                                egui::Layout::top_down(egui::Align::LEFT),
                                |ui| {
                                    ui.set_min_width(s_right_w);
                                    ui.set_max_width(s_right_w);
                                    ui.label(text_semibold("Cấu hình H.264 Native (Chống tụt FPS màn chính)", 12.6, pal.ink));
                                    ui.add_space(8.0);

                                    let p_gap = 10.0;
                                    let pw = ((s_right_w - p_gap) * 0.5).max(120.0);
                                    for row in 0..2 {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = p_gap;
                                            for col in 0..2 {
                                                let (key, title, spec, badge) = USB_PROFILE_CARDS[row * 2 + col];
                                                let active = self.cfg.usb_video_profile == key;
                                                let (rect, resp) = ui.allocate_exact_size(
                                                    egui::vec2(pw, 58.0),
                                                    egui::Sense::click(),
                                                );
                                                let id = ui.make_persistent_id(("bd_prof", key));
                                                let h_t = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), 0.13);
                                                let a_t = ui.ctx().animate_bool_with_time(id.with("a"), active, 0.16);
                                                let p = ui.painter();

                                                if a_t > 0.05 && pal.is_light {
                                                    paint_smooth_shadow(
                                                        p,
                                                        rect.translate(egui::vec2(0.0, 3.0)),
                                                        14.0,
                                                        8.0,
                                                        egui::Color32::from_rgba_unmultiplied(45, 96, 255, (a_t * 28.0) as u8),
                                                    );
                                                }
                                                let fill = if active {
                                                    pal.surface
                                                } else {
                                                    lerp_color(pal.surface_2, pal.nav_pill, h_t * 0.55)
                                                };
                                                let bd_col = lerp_color(
                                                    pal.border,
                                                    pal.accent,
                                                    a_t.max(h_t * 0.45),
                                                );
                                                paint_smooth_rect(
                                                    p,
                                                    rect,
                                                    14.0,
                                                    fill,
                                                    Some((1.0 + a_t * 0.65, bd_col)),
                                                );

                                                p.text(
                                                    egui::pos2(rect.min.x + 13.0, rect.min.y + 20.0),
                                                    egui::Align2::LEFT_CENTER,
                                                    title,
                                                    font_semibold(12.2),
                                                    if active { pal.ink } else { lerp_color(pal.ink, pal.accent, h_t * 0.3) },
                                                );
                                                p.text(
                                                    egui::pos2(rect.min.x + 13.0, rect.min.y + 40.0),
                                                    egui::Align2::LEFT_CENTER,
                                                    spec,
                                                    egui::FontId::monospace(10.5),
                                                    pal.ink_2,
                                                );

                                                let b_col = if active { pal.accent } else { pal.ink_2 };
                                                let b_bg = if active {
                                                    pal.nav_pill
                                                } else {
                                                    with_alpha(pal.ink_2, if pal.is_light { 24 } else { 30 })
                                                };
                                                let bg = ui.fonts(|f| f.layout_no_wrap(badge.to_string(), font_semibold(9.8), b_col));
                                                let br = egui::Rect::from_min_size(
                                                    egui::pos2(rect.max.x - bg.size().x - 20.0, rect.min.y + 30.0),
                                                    egui::vec2(bg.size().x + 12.0, 18.0),
                                                );
                                                paint_smooth_rect(p, br, 9.0, b_bg, None);
                                                p.galley(
                                                    egui::pos2(br.min.x + 6.0, br.center().y - bg.size().y * 0.5),
                                                    bg,
                                                    b_col,
                                                );

                                                if active {
                                                    p.circle_filled(egui::pos2(rect.max.x - 13.0, rect.min.y + 15.0), 4.0, pal.accent);
                                                }
                                                if resp.hovered() {
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                if resp.clicked() && !active {
                                                    self.cfg.usb_video_profile = key.to_string();
                                                    self.engine.set_usb_video_profile(key.to_string());
                                                    self.save_cfg();
                                                    self.show_toast(format!("Cấu hình video: {} ({})", title, spec), false);
                                                }
                                            }
                                        });
                                        ui.add_space(9.0);
                                    }

                                    ui.add_space(5.0);
                                    ui.horizontal(|ui| {
                                        let half = ((s_right_w - 10.0) * 0.5).max(110.0);
                                        if bankdash_btn(
                                            ui,
                                            "ov_open_web_btn",
                                            Some(Icon::External),
                                            "Mở Web Studio",
                                            BtnKind::Secondary,
                                            egui::vec2(half, 34.0),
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
                                        ui.add_space(10.0);
                                        if bankdash_btn(
                                            ui,
                                            "ov_fw_btn",
                                            Some(Icon::Shield),
                                            "Mở Tường lửa",
                                            BtnKind::Secondary,
                                            egui::vec2(half, 34.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            self.open_windows_firewall();
                                        }
                                    });
                                },
                            );
                        });
                    },
                );
            });
    }

    /// 3 BankDash "Recent Transaction"-style pastel medallion rows for USB iOS & Android ADB.
    fn render_bankdash_usb_rows(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        pal: &ThemePalette,
    ) {
        let usb = self.engine.get_usb_status();
        let adb = self.engine.get_adb_status();
        let adb_ready = adb.active_serial.is_some();
        let adb_unauth = adb.devices.iter().any(|d| d.state == "unauthorized");

        let rows = [
            (
                Icon::Usb,
                MedallionTone::Blue,
                "Apple Mobile Device",
                "Dịch vụ truyền cáp iOS (usbmuxd)",
                if usb.service_available { "Đang chạy" } else { "Chưa chạy" },
                if usb.service_available { pal.ok } else { pal.danger },
            ),
            (
                Icon::Signal,
                MedallionTone::Amber,
                "iPad / iPhone USB",
                if usb.devices.is_empty() {
                    "Cắm dây Type-C / Lightning"
                } else {
                    "Đã nhận thiết bị iOS qua dây"
                },
                if usb.connected {
                    "Đang truyền"
                } else if usb.devices.is_empty() {
                    "Chưa cắm cáp"
                } else {
                    "Chờ mở app"
                },
                if usb.connected { pal.ok } else { pal.warn },
            ),
            (
                Icon::Android,
                MedallionTone::Mint,
                "Android ADB Reverse",
                if let Some(dev) = adb.devices.first() {
                    if dev.reversed { "Đã chuyển tiếp :8585 & :8587" } else { "Đã phát hiện máy Android" }
                } else {
                    "H.264 60–120Hz trực tiếp cổng USB"
                },
                if adb_ready {
                    "Sẵn sàng"
                } else if adb_unauth {
                    "Cho phép USB"
                } else if adb.adb_available {
                    "Chờ cáp ADB"
                } else {
                    "Chưa thấy ADB"
                },
                if adb_ready { pal.ok } else if adb_unauth { pal.warn } else { pal.ink_2 },
            ),
        ];

        for (i, (icon, tone, title, sub, val, val_col)) in rows.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let (mr, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
                paint_medallion(ui.painter(), mr.center(), 40.0, *icon, *tone, pal);

                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.5;
                    ui.add_space(2.0);
                    ui.label(text_semibold(*title, 12.6, pal.ink));
                    ui.label(egui::RichText::new(*sub).size(11.0).color(pal.ink_2));
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(text_semibold(*val, 12.0, *val_col));
                });
            });
            if i < 2 {
                ui.add_space(5.0);
                let (sep_r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
                ui.painter().line_segment(
                    [egui::pos2(sep_r.min.x + 52.0, sep_r.min.y), egui::pos2(sep_r.max.x, sep_r.min.y)],
                    egui::Stroke::new(1.0_f32, pal.grid_line),
                );
                ui.add_space(5.0);
            }
        }

        ui.add_space(16.0);
        ui.horizontal(|ui| {
            let local_ipa = self.root_dir.join("StreamDesk-iOS12.ipa");
            let ipa_lbl = if local_ipa.exists() {
                "Mở thư mục IPA"
            } else {
                "Tải iOS IPA"
            };
            let half = ((ui.available_width() - 8.0) * 0.5).max(110.0);
            if bankdash_btn(
                ui,
                "bd_open_ipa",
                Some(Icon::External),
                ipa_lbl,
                BtnKind::Primary,
                egui::vec2(half, 34.0),
                pal,
            )
            .clicked()
            {
                if local_ipa.exists() {
                    if let Some(dir) = self.root_dir.to_str() {
                        shell_execute("open", dir, "", "");
                    }
                } else {
                    shell_execute("open", "https://github.com/BenWork17/stream-desk-ios/releases", "", "");
                }
            }
            ui.add_space(8.0);
            if let Some(tether_ip) = usb.tether_ip {
                let tether_url = format!("http://{}:{}/?pin={}", tether_ip, self.cfg.port, self.cfg.pin);
                if bankdash_btn(
                    ui,
                    "bd_copy_tether",
                    Some(Icon::Copy),
                    "Copy USB Safari",
                    BtnKind::Teal,
                    egui::vec2(half, 34.0),
                    pal,
                )
                .clicked()
                {
                    ctx.copy_text(tether_url);
                    self.show_toast("Đã sao chép link USB Tethering Safari!", false);
                }
            } else if bankdash_btn(
                ui,
                "bd_open_apk",
                Some(Icon::External),
                "Tải Android APK",
                BtnKind::Secondary,
                egui::vec2(half, 34.0),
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
        });
    }

    /// Clean BankDash QR + Tabular PIN Pairing Card (Wi-Fi / Internet modes).
    fn render_bankdash_qr_card(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        pal: &ThemePalette,
        full_url: &str,
    ) {
        ui.add_space(16.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;

            // Left: Crisp pure-white QR square with whisper border (zero loud brackets!)
            let qr_box = 160.0;
            let (qr_r, _) = ui.allocate_exact_size(egui::vec2(qr_box, qr_box), egui::Sense::hover());
            let p = ui.painter();
            paint_smooth_rect(p, qr_r, 16.0, egui::Color32::WHITE, Some((1.0, pal.border)));
            let img_r = qr_r.shrink(8.0);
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
                    font_semibold(11.5),
                    pal.ink_2,
                );
            }

            // Right: Clean PIN readout + URL + Cobalt copy button
            let right_w = ui.available_width().max(150.0);
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, qr_box),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(right_w);
                    ui.set_max_width(right_w);
                    ui.label(egui::RichText::new("MÃ PIN CỐ ĐỊNH").font(font_semibold(10.0)).color(pal.ink_2));
                    ui.add_space(2.0);
                    let spaced_pin: String = self
                        .cfg
                        .pin
                        .chars()
                        .map(|c| c.to_string())
                        .collect::<Vec<_>>()
                        .join(" ");
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(spaced_pin).font(font_mono_bold(20.5)).color(pal.ink));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if bankdash_btn(
                                ui,
                                "bd_regen_pin",
                                Some(Icon::Refresh),
                                "Đổi",
                                BtnKind::Secondary,
                                egui::vec2(0.0, 26.0),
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
                        });
                    });

                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("Địa chỉ kết nối").size(11.2).color(pal.ink_2));
                    ui.add_space(4.0);
                    let mut url_display = if full_url.is_empty() {
                        "Đang khởi tạo link...".to_string()
                    } else {
                        full_url.to_string()
                    };
                    ui.add(
                        egui::TextEdit::singleline(&mut url_display)
                            .desired_width(right_w)
                            .margin(egui::Margin::symmetric(10, 6))
                            .font(egui::FontId::monospace(10.5)),
                    );

                    ui.add_space(10.0);
                    if bankdash_btn(
                        ui,
                        "bd_copy_full_url",
                        Some(Icon::Copy),
                        "Sao chép link kèm PIN",
                        BtnKind::Primary,
                        egui::vec2(right_w, 34.0),
                        pal,
                    )
                    .clicked()
                        && !full_url.is_empty()
                    {
                        ctx.copy_text(full_url.to_string());
                        self.show_toast("Đã sao chép link kèm mã PIN vào Clipboard.", false);
                    }
                },
            );
        });
    }

    // =========================================================================
    // TAB 2: TÙY BIẾN IPAD (Minimal BankDash Theme Cards + 4:3 Cinema Preview)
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

        let gap = 20.0;
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();
        let left_w = ((avail_w - gap) * 0.49).max(320.0);
        let right_w = (avail_w - gap - left_w).max(320.0);
        let card_h = (avail_h - 32.0).max(300.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // ---------------- LEFT COLUMN: Giao diện & Bố cục ----------------
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, avail_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(left_w);
                    ui.set_max_width(left_w);
                    section_title(ui, "Giao diện & Bố cục", pal);
                    ui.add_space(10.0);

                    bankdash_card(
                        ui,
                        "themes_left_v62",
                        pal,
                        card_h,
                        egui::Margin::same(20),
                        |ui| {
                            let inner_w = (left_w - 40.0).max(260.0);
                            ui.set_min_width(inner_w);
                            ui.set_max_width(inner_w);
                            let scroll_h = (card_h - 40.0).max(240.0);
                            egui::ScrollArea::vertical()
                                .id_salt("themes_left_scroll_v62")
                                .max_width(inner_w)
                                .max_height(scroll_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_max_width(inner_w);

                                    // 1. Minimal 2x3 Theme Cards with clean 3-dot color triads
                                    ui.label(text_semibold("Bảng màu chủ đề (6 Themes)", 12.6, pal.ink));
                                    ui.add_space(7.0);
                                    let sw_gap = 8.0;
                                    let sw_w = ((inner_w - sw_gap) * 0.5).max(120.0);
                                    for row in 0..3 {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = sw_gap;
                                            for col in 0..2 {
                                                let theme = THEMES[row * 2 + col];
                                                let is_sel = self.cfg.theme == theme.id;
                                                let (rect, resp) = ui.allocate_exact_size(
                                                    egui::vec2(sw_w, 46.0),
                                                    egui::Sense::click(),
                                                );
                                                let id = ui.make_persistent_id(("bd_theme_sw", theme.id));
                                                let h_t = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), 0.13);
                                                let s_t = ui.ctx().animate_bool_with_time(id.with("s"), is_sel, 0.15);
                                                let p = ui.painter();

                                                let fill = if is_sel {
                                                    pal.surface
                                                } else {
                                                    lerp_color(pal.surface_2, pal.nav_pill, h_t * 0.5)
                                                };
                                                let bd = lerp_color(pal.border, pal.accent, s_t.max(h_t * 0.4));
                                                paint_smooth_rect(p, rect, 13.0, fill, Some((1.0 + s_t * 0.6, bd)));

                                                // Clean BankDash 3-dot palette triad
                                                let dy = rect.center().y;
                                                let dots = [
                                                    (rect.min.x + 15.0, theme.bg),
                                                    (rect.min.x + 25.0, theme.surface),
                                                    (rect.min.x + 35.0, theme.accent),
                                                ];
                                                for (dx, dc) in dots {
                                                    p.circle_filled(egui::pos2(dx, dy), 5.8, dc);
                                                    p.circle_stroke(
                                                        egui::pos2(dx, dy),
                                                        5.8,
                                                        egui::Stroke::new(1.0_f32, pal.input_border),
                                                    );
                                                }

                                                p.text(
                                                    egui::pos2(rect.min.x + 48.0, rect.min.y + 16.5),
                                                    egui::Align2::LEFT_CENTER,
                                                    theme.name,
                                                    font_semibold(11.6),
                                                    pal.ink,
                                                );
                                                p.text(
                                                    egui::pos2(rect.min.x + 48.0, rect.min.y + 31.5),
                                                    egui::Align2::LEFT_CENTER,
                                                    if theme.is_light { "Sáng · BankDash" } else { "Tối · Studio" },
                                                    egui::FontId::proportional(9.8),
                                                    pal.ink_2,
                                                );

                                                if is_sel {
                                                    let ck = egui::pos2(rect.max.x - 14.0, rect.center().y);
                                                    p.circle_filled(ck, 7.5, pal.accent);
                                                    paint_icon(p, ck, 8.2, Icon::Check, egui::Color32::WHITE);
                                                }
                                                if resp.hovered() {
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                if resp.on_hover_text(theme.subtitle).clicked() && self.cfg.theme != theme.id {
                                                    self.cfg.theme = theme.id.to_string();
                                                    ui_changed = true;
                                                    self.show_toast(format!("Đã chọn chủ đề '{}'.", theme.name), false);
                                                }
                                            }
                                        });
                                        ui.add_space(6.0);
                                    }

                                    if bankdash_toggle(
                                        ui,
                                        "bd_sync_pc_theme",
                                        &mut self.cfg.sync_desktop_theme,
                                        "Đồng bộ màu chủ đề iPad lên ứng dụng PC",
                                        None,
                                        pal,
                                    ) {
                                        self.save_cfg();
                                    }

                                    ui.add_space(10.0);
                                    // 2. 3 Clean Miniature 4:3 Layout Wireframe Cards
                                    ui.label(text_semibold("Bố cục màn hình ngang iPad", 12.6, pal.ink));
                                    ui.add_space(7.0);
                                    let l_gap = 8.0;
                                    let l_w = ((inner_w - l_gap * 2.0) / 3.0).max(90.0);
                                    let wf_block = if pal.is_light {
                                        egui::Color32::from_rgb(225, 232, 242)
                                    } else {
                                        pal.surface_2
                                    };
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = l_gap;
                                        for (lid, lname, lsub) in DASH_LAYOUTS {
                                            let sel = self.cfg.dashboard.layout == lid;
                                            let (rect, resp) = ui.allocate_exact_size(
                                                egui::vec2(l_w, 82.0),
                                                egui::Sense::click(),
                                            );
                                            let id = ui.make_persistent_id(("bd_layout", lid));
                                            let h_t = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), 0.13);
                                            let s_t = ui.ctx().animate_bool_with_time(id.with("s"), sel, 0.15);
                                            let p = ui.painter();

                                            let fill = if sel {
                                                pal.surface
                                            } else {
                                                lerp_color(pal.surface_2, pal.nav_pill, h_t * 0.45)
                                            };
                                            let bd = lerp_color(pal.border, pal.accent, s_t.max(h_t * 0.4));
                                            paint_smooth_rect(p, rect, 13.0, fill, Some((1.0 + s_t * 0.6, bd)));

                                            let wf = egui::Rect::from_min_size(
                                                egui::pos2(rect.min.x + 8.0, rect.min.y + 7.0),
                                                egui::vec2(rect.width() - 16.0, 38.0),
                                            );
                                            paint_smooth_rect(p, wf, 6.0, pal.bg, Some((0.8, pal.border)));
                                            let hero_col = if sel { pal.accent } else { darken(wf_block, 0.08) };
                                            match lid {
                                                "media_focus" => {
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(wf.min + egui::vec2(3.0, 3.0), egui::vec2(wf.width() - 6.0, 22.0)),
                                                        3.5,
                                                        hero_col,
                                                        None,
                                                    );
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(egui::pos2(wf.min.x + 3.0, wf.min.y + 27.0), egui::vec2(wf.width() - 6.0, 8.0)),
                                                        2.5,
                                                        wf_block,
                                                        None,
                                                    );
                                                }
                                                "command" => {
                                                    let lw = (wf.width() - 8.0) * 0.36;
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(wf.min + egui::vec2(3.0, 3.0), egui::vec2(lw, 15.0)),
                                                        2.5,
                                                        wf_block,
                                                        None,
                                                    );
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(egui::pos2(wf.min.x + lw + 5.0, wf.min.y + 3.0), egui::vec2(wf.width() - lw - 8.0, 15.0)),
                                                        2.5,
                                                        hero_col,
                                                        None,
                                                    );
                                                    let kw = (wf.width() - 12.0) / 4.0;
                                                    for r in 0..2 {
                                                        for c in 0..4 {
                                                            paint_smooth_rect(
                                                                p,
                                                                egui::Rect::from_min_size(
                                                                    egui::pos2(wf.min.x + 3.0 + c as f32 * (kw + 2.0), wf.min.y + 20.5 + r as f32 * 8.0),
                                                                    egui::vec2(kw, 6.0),
                                                                ),
                                                                2.0,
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
                                                        2.5,
                                                        wf_block,
                                                        None,
                                                    );
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(egui::pos2(wf.min.x + 3.0, wf.min.y + 15.0), egui::vec2(lw, 12.0)),
                                                        2.5,
                                                        wf_block,
                                                        None,
                                                    );
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(egui::pos2(wf.min.x + lw + 5.0, wf.min.y + 3.0), egui::vec2(wf.width() - lw - 8.0, 24.0)),
                                                        3.0,
                                                        hero_col,
                                                        None,
                                                    );
                                                    paint_smooth_rect(
                                                        p,
                                                        egui::Rect::from_min_size(egui::pos2(wf.min.x + 3.0, wf.min.y + 29.0), egui::vec2(wf.width() - 6.0, 6.0)),
                                                        2.0,
                                                        wf_block,
                                                        None,
                                                    );
                                                }
                                            }

                                            p.text(
                                                egui::pos2(rect.center().x, rect.min.y + 56.5),
                                                egui::Align2::CENTER_CENTER,
                                                lname,
                                                font_semibold(11.2),
                                                if sel { pal.ink } else { pal.ink_2 },
                                            );
                                            p.text(
                                                egui::pos2(rect.center().x, rect.min.y + 70.0),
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

                                    ui.add_space(10.0);
                                    // 3. BankDash Teal Toggles + Clean Clock Pill Bar (ZERO nested dark boxes!)
                                    ui.label(text_semibold("Trình phát Cinema & Đồng hồ", 12.6, pal.ink));
                                    ui.add_space(4.0);
                                    if bankdash_toggle(
                                        ui,
                                        "bd_tgl_media_bg",
                                        &mut self.cfg.dashboard.show_media_backdrop,
                                        "Ảnh nền video tràn viền (Cinema Hero)",
                                        None,
                                        pal,
                                    ) {
                                        ui_changed = true;
                                    }
                                    if bankdash_toggle(
                                        ui,
                                        "bd_tgl_media_tl",
                                        &mut self.cfg.dashboard.show_media_timeline,
                                        "Hiện thanh tiến trình tua chạm & nút ±10s",
                                        None,
                                        pal,
                                    ) {
                                        ui_changed = true;
                                    }
                                    if self.cfg.dashboard.layout != "command"
                                        && bankdash_toggle(
                                            ui,
                                            "bd_tgl_dock",
                                            &mut self.cfg.dashboard.show_quick_dock,
                                            "Hiện thanh Dock âm lượng & 4 phím ghim đáy",
                                            None,
                                            pal,
                                        )
                                    {
                                        ui_changed = true;
                                    }

                                    ui.add_space(6.0);
                                    let mut cur_clk: &str = match self.cfg.dashboard.clock_style.as_str() {
                                        "24h" => "24h",
                                        "12h" => "12h",
                                        _ => "24h_sec",
                                    };
                                    if bankdash_pill_switch(ui, "bd_clock_seg", &CLOCK_STYLES, &mut cur_clk, 32.0, pal) {
                                        self.cfg.dashboard.clock_style = cur_clk.to_string();
                                        ui_changed = true;
                                    }

                                    ui.add_space(10.0);
                                    ui.label(text_semibold("4 phím ghim nhanh trên Dashboard", 12.4, pal.ink));
                                    ui.add_space(6.0);
                                    let combo_w = ((inner_w - 8.0) * 0.5).max(110.0);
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
                                                egui::ComboBox::from_id_salt(format!("bd_pin_slot_{}", slot))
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

            // ---------------- RIGHT COLUMN: Xem trước iPad 4:3 ----------------
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, avail_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(right_w);
                    ui.set_max_width(right_w);
                    ui.horizontal(|ui| {
                        section_title(ui, "Xem trước iPad 4:3", pal);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.allocate_ui(egui::vec2(174.0, 30.0), |ui| {
                                let pg_items = [(0usize, "Dashboard"), (1usize, "16 Phím")];
                                bankdash_pill_switch(ui, "bd_preview_pg", &pg_items, &mut self.preview_page, 28.0, pal);
                            });
                        });
                    });
                    ui.add_space(8.0);

                    bankdash_card(
                        ui,
                        "themes_right_v62",
                        pal,
                        card_h,
                        egui::Margin::same(20),
                        |ui| {
                            ui.set_width(ui.available_width());
                            let layout_name = DASH_LAYOUTS
                                .iter()
                                .find(|(id, _, _)| *id == self.cfg.dashboard.layout)
                                .map(|(_, n, _)| *n)
                                .unwrap_or("Studio 4:3");

                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("{}  ·  {}", layout_name, mobile_pal.name))
                                        .font(font_semibold(12.2))
                                        .color(pal.ink_2),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(egui::RichText::new("Đồng bộ thời gian thực").size(11.0).color(pal.ink_2));
                                });
                            });

                            ui.add_space(16.0);
                            let tele = self.engine.get_telemetry();
                            let avail_pw = ui.available_width();
                            let max_ph = (card_h - 148.0).max(240.0);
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

                            ui.add_space(18.0);
                            // Quiet 1-line GSMTC status strip (zero nested box clutter, zero text overlap!)
                            let has_art = self.media_thumb_tex.is_some();
                            let (sep_r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
                            ui.painter().line_segment(
                                [sep_r.min, egui::pos2(sep_r.max.x, sep_r.min.y)],
                                egui::Stroke::new(1.0_f32, pal.grid_line),
                            );
                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                let (mr, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                                paint_medallion(
                                    ui.painter(),
                                    mr.center(),
                                    34.0,
                                    Icon::Music,
                                    if has_art { MedallionTone::Mint } else { MedallionTone::Blue },
                                    pal,
                                );
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.label(text_semibold("WinRT GSMTC Cinema Sync", 12.0, pal.ink));
                                    let sub = if has_art {
                                        format!("Đang lấy ảnh nền từ {}", if tele.media.app.is_empty() { "Windows Media" } else { &tele.media.app })
                                    } else {
                                        "Mở YouTube / Spotify trên PC để ảnh nền tự đồng bộ.".to_string()
                                    };
                                    ui.label(egui::RichText::new(sub).size(10.8).color(pal.ink_2));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    status_pill(
                                        ui,
                                        pal,
                                        if has_art { pal.teal } else { pal.ink_2 },
                                        if has_art { "Live Artwork" } else { "Sẵn sàng" },
                                        has_art,
                                        time,
                                    );
                                });
                            });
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

        // Subtle realistic chassis drop shadow
        paint_smooth_shadow(
            p,
            outer_rect.translate(egui::vec2(0.0, 8.0)),
            20.0,
            16.0,
            if mobile_pal.is_light {
                egui::Color32::from_rgba_unmultiplied(52, 60, 106, 48)
            } else {
                egui::Color32::from_black_alpha(110)
            },
        );

        // Sleek anodized chassis + jet-black glass bezel
        paint_smooth_gradient_rect(
            p,
            outer_rect,
            20.0,
            egui::Color32::from_rgb(44, 48, 58),
            egui::Color32::from_rgb(20, 22, 28),
            None,
            Some((1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 36))),
        );
        let bezel = outer_rect.shrink(2.5);
        paint_smooth_rect(p, bezel, 18.0, egui::Color32::from_rgb(10, 11, 15), None);

        let cam = egui::pos2(bezel.center().x, bezel.min.y + 4.5);
        p.circle_filled(cam, 2.2, egui::Color32::from_rgb(26, 32, 48));
        p.circle_filled(egui::pos2(cam.x - 0.5, cam.y - 0.5), 0.75, egui::Color32::from_rgb(80, 134, 214));

        // Inner 4:3 iPad Screen
        let scr = outer_rect.shrink(11.0);
        paint_smooth_rect(p, scr, 11.0, mobile_pal.bg, None);

        // Top Bar inside iPad preview
        let dot_pulse = (time * 2.2).sin() as f32 * 0.5 + 0.5;
        let dot_c = egui::pos2(scr.min.x + 13.0, scr.min.y + 12.0);
        p.circle_filled(dot_c, 3.0 + dot_pulse * 1.6, with_alpha(mobile_pal.accent, 58));
        p.circle_filled(dot_c, 2.8, mobile_pal.accent);
        p.text(
            egui::pos2(scr.min.x + 21.0, scr.min.y + 12.0),
            egui::Align2::LEFT_CENTER,
            "StreamDesk Studio",
            font_semibold(9.6),
            mobile_pal.ink,
        );
        p.text(
            egui::pos2(scr.max.x - 10.0, scr.min.y + 12.0),
            egui::Align2::RIGHT_CENTER,
            &tele.hostname,
            egui::FontId::monospace(8.4),
            mobile_pal.ink_2,
        );

        let content = egui::Rect::from_min_max(
            egui::pos2(scr.min.x + 8.0, scr.min.y + 24.0),
            egui::pos2(scr.max.x - 8.0, scr.max.y - 14.0),
        );

        let paint_media_hero = |p: &egui::Painter, rect: egui::Rect, compact: bool, wide: bool| {
            let r = 11.0;
            let has_tex = self.cfg.dashboard.show_media_backdrop && self.media_thumb_tex.is_some();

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
                    paint_smooth_rect(p, rect, r, mobile_pal.surface, Some((0.8, mobile_pal.border)));
                }
            } else if self.cfg.dashboard.show_media_backdrop {
                paint_smooth_gradient_rect(
                    p,
                    rect,
                    r,
                    lerp_color(egui::Color32::from_rgb(20, 26, 48), mobile_pal.accent, 0.42),
                    egui::Color32::from_rgb(10, 13, 24),
                    Some((
                        egui::pos2(rect.min.x + rect.width() * 0.65, rect.min.y + rect.height() * 0.28),
                        rect.width() * 0.70,
                        mobile_pal.teal,
                        0.32,
                    )),
                    None,
                );
                let cp = p.with_clip_rect(rect.shrink(1.0));
                let ring_c = egui::pos2(rect.max.x - rect.width() * 0.24, rect.min.y + rect.height() * 0.34);
                cp.circle_stroke(ring_c, rect.height() * 0.28, egui::Stroke::new(1.0_f32, with_alpha(egui::Color32::WHITE, 28)));
                cp.circle_stroke(ring_c, rect.height() * 0.44, egui::Stroke::new(1.0_f32, with_alpha(mobile_pal.teal, 42)));
                cp.circle_filled(ring_c, rect.height() * 0.14, with_alpha(mobile_pal.accent, 58));
            } else {
                paint_smooth_rect(p, rect, r, mobile_pal.surface, Some((0.8, mobile_pal.border)));
            }

            let cinema_mode = self.cfg.dashboard.show_media_backdrop;
            if cinema_mode {
                let top_scrim = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), rect.height() * 0.34));
                paint_smooth_gradient_rect(
                    p,
                    top_scrim,
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(6, 9, 16, 128),
                    egui::Color32::from_rgba_unmultiplied(6, 9, 16, 0),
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
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(6, 9, 16, 18),
                    egui::Color32::from_rgba_unmultiplied(6, 9, 16, 238),
                    None,
                    None,
                );
            }
            paint_smooth_rect(
                p,
                rect,
                r,
                egui::Color32::TRANSPARENT,
                Some((
                    1.0,
                    if cinema_mode {
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 42)
                    } else {
                        mobile_pal.border
                    },
                )),
            );

            let fg_ink = if cinema_mode { egui::Color32::WHITE } else { mobile_pal.ink };
            let fg_sub = if cinema_mode {
                egui::Color32::from_rgba_unmultiplied(230, 236, 248, 215)
            } else {
                mobile_pal.ink_2
            };
            let pad = 9.0;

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
                    egui::Color32::from_rgba_unmultiplied(10, 14, 24, 150)
                } else {
                    mobile_pal.surface_2
                },
                None,
            );
            p.circle_filled(egui::pos2(pill_r.min.x + 7.0, pill_r.center().y), 2.2, mobile_pal.teal);
            p.galley(
                egui::pos2(pill_r.min.x + 12.0, pill_r.center().y - src_g.size().y * 0.5),
                src_g,
                fg_ink,
            );

            let ctrl_h = if compact { 18.0 } else { 22.0 };
            let ctrl_y = rect.max.y - ctrl_h - 7.0;
            let tl_top = if self.cfg.dashboard.show_media_timeline {
                let tl_y = ctrl_y - 8.5;
                let tl_rect = egui::Rect::from_min_size(
                    egui::pos2(rect.min.x + pad, tl_y),
                    egui::vec2(rect.width() - pad * 2.0, 3.2),
                );
                paint_smooth_rect(
                    p,
                    tl_rect,
                    1.6,
                    if cinema_mode { egui::Color32::from_white_alpha(58) } else { mobile_pal.surface_2 },
                    None,
                );
                let frac = if tele.media.dur_secs > 0 {
                    (tele.media.pos_secs as f32 / tele.media.dur_secs as f32).clamp(0.08, 1.0)
                } else {
                    0.44
                };
                paint_smooth_rect(
                    p,
                    egui::Rect::from_min_size(tl_rect.min, egui::vec2(tl_rect.width() * frac, 3.2)),
                    1.6,
                    mobile_pal.teal,
                    None,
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
                font_bold(if wide { 12.0 } else if compact { 9.5 } else { 10.6 }),
                fg_ink,
            );
            p.text(
                egui::pos2(rect.min.x + pad, tl_top - (if compact { 6.0 } else { 8.5 })),
                egui::Align2::LEFT_CENTER,
                truncate_chars(artist_txt, max_chars + 6),
                egui::FontId::proportional(if wide { 8.5 } else { 7.8 }),
                fg_sub,
            );

            let bw = (rect.width() - pad * 2.0 - 16.0) / 5.0;
            let btns = ["|◀", "-10", if tele.media.status == "playing" { "❚❚" } else { "▶" }, "+10", "▶|"];
            for (bi, bl) in btns.iter().enumerate() {
                let br = egui::Rect::from_min_size(
                    egui::pos2(rect.min.x + pad + bi as f32 * (bw + 4.0), ctrl_y),
                    egui::vec2(bw, ctrl_h),
                );
                let is_mid = bi == 2;
                let fill = if is_mid {
                    mobile_pal.accent
                } else if cinema_mode {
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 32)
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
                ("CPU", format!("{}%", tele.cpu_percent.max(28)), (tele.cpu_percent.max(28)) as f32 / 100.0, mobile_pal.accent),
                ("RAM", format!("{}%", tele.ram_percent.max(58)), (tele.ram_percent.max(58)) as f32 / 100.0, mobile_pal.teal),
                ("GPU", format!("{}%", tele.gpu_percent.max(18)), (tele.gpu_percent.max(18)) as f32 / 100.0, mobile_pal.warn),
                (
                    "PIN",
                    tele.battery_percent.map(|b| format!("{}%", b)).unwrap_or_else(|| "AC".to_string()),
                    tele.battery_percent.unwrap_or(100) as f32 / 100.0,
                    mobile_pal.teal,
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
                paint_smooth_rect(p, tele_rect, 9.0, mobile_pal.surface, Some((0.8, mobile_pal.border)));
                let tw = (tele_rect.width() - 25.0) / 4.0;
                for (mi, (ml, mv, mf, mc)) in metrics.iter().enumerate() {
                    let tr = egui::Rect::from_min_size(
                        egui::pos2(tele_rect.min.x + 5.0 + mi as f32 * (tw + 5.0), tele_rect.min.y + 5.0),
                        egui::vec2(tw, tele_h - 10.0),
                    );
                    paint_smooth_rect(p, tr, 6.0, mobile_pal.surface_2, None);
                    p.text(egui::pos2(tr.min.x + 5.0, tr.min.y + 4.0), egui::Align2::LEFT_TOP, *ml, egui::FontId::proportional(7.3), mobile_pal.ink_2);
                    p.text(egui::pos2(tr.min.x + 5.0, tr.min.y + 13.0), egui::Align2::LEFT_TOP, mv, font_bold(9.8), mobile_pal.ink);
                    paint_smooth_rect(
                        p,
                        egui::Rect::from_min_size(egui::pos2(tr.min.x + 5.0, tr.max.y - 5.5), egui::vec2((tr.width() - 10.0) * mf.clamp(0.12, 1.0), 2.8)),
                        1.4,
                        *mc,
                        None,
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
                        paint_smooth_rect(p, kr, 7.0, mobile_pal.surface_2, None);
                        let tone = MedallionTone::from_accent(&btn.accent);
                        let (mbg, mfg) = tone.colors(mobile_pal);
                        p.circle_filled(egui::pos2(kr.center().x, kr.min.y + 11.0), 5.0, mbg);
                        p.circle_filled(egui::pos2(kr.center().x, kr.min.y + 11.0), 2.3, mfg);
                        p.text(egui::pos2(kr.center().x, kr.max.y - 9.0), egui::Align2::CENTER_CENTER, truncate_chars(&btn.label, 8), font_semibold(7.8), mobile_pal.ink);
                    }
                }
            } else {
                let dock_h = if self.cfg.dashboard.show_quick_dock { 26.0 } else { 0.0 };
                let main_h = content.height() - dock_h - if dock_h > 0.0 { gap } else { 0.0 };
                let left_w = (content.width() - gap) * 0.40;
                let clock_h = main_h * 0.42;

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
                paint_smooth_rect(p, tele_rect, 10.0, mobile_pal.surface, Some((0.8, mobile_pal.border)));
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
                    paint_smooth_rect(p, cell, 6.0, mobile_pal.surface_2, None);
                    p.text(egui::pos2(cell.min.x + 5.0, cell.min.y + 4.0), egui::Align2::LEFT_TOP, *ml, egui::FontId::proportional(7.2), mobile_pal.ink_2);
                    p.text(egui::pos2(cell.min.x + 5.0, cell.min.y + 14.0), egui::Align2::LEFT_TOP, mv, font_bold(10.0), mobile_pal.ink);
                    paint_smooth_rect(
                        p,
                        egui::Rect::from_min_size(egui::pos2(cell.min.x + 5.0, cell.max.y - 5.5), egui::vec2((cell.width() - 10.0) * mf.clamp(0.12, 1.0), 2.8)),
                        1.4,
                        *mc,
                        None,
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
                    paint_smooth_rect(p, cr, 8.0, mobile_pal.surface_2, None);
                    let tone = MedallionTone::from_accent(&btn.accent);
                    let (mbg, mfg) = tone.colors(mobile_pal);
                    p.circle_filled(egui::pos2(cr.center().x, cr.min.y + 14.0), 7.5, mbg);
                    p.circle_filled(egui::pos2(cr.center().x, cr.min.y + 14.0), 3.0, mfg);
                    p.text(
                        egui::pos2(cr.center().x, cr.max.y - 10.0),
                        egui::Align2::CENTER_CENTER,
                        truncate_chars(&btn.label, 9),
                        font_semibold(8.0),
                        mobile_pal.ink,
                    );
                }
            }
        }

        let dot_y = scr.max.y - 7.0;
        let cx = scr.center().x;
        paint_smooth_rect(
            p,
            egui::Rect::from_center_size(
                egui::pos2(cx - 10.0, dot_y),
                egui::vec2(if self.preview_page == 0 { 16.0 } else { 5.0 }, 3.2),
            ),
            1.6,
            if self.preview_page == 0 { mobile_pal.accent } else { mobile_pal.border },
            None,
        );
        paint_smooth_rect(
            p,
            egui::Rect::from_center_size(
                egui::pos2(cx + 10.0, dot_y),
                egui::vec2(if self.preview_page == 1 { 16.0 } else { 5.0 }, 3.2),
            ),
            1.6,
            if self.preview_page == 1 { mobile_pal.accent } else { mobile_pal.border },
            None,
        );

        if !mobile_pal.is_light {
            let sheen_r = egui::Rect::from_min_size(scr.min, egui::vec2(scr.width(), scr.height() * 0.14));
            p.with_clip_rect(scr).add(egui::Shape::mesh(crate::ui_theme::smooth_rounded_mesh(
                sheen_r,
                11.0,
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 10),
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 0),
                None,
                None,
                p.pixels_per_point(),
            )));
        }
    }

    fn paint_ipad_clock_card(&self, p: &egui::Painter, rect: egui::Rect, mobile_pal: &ThemePalette) {
        paint_smooth_rect(p, rect, 10.0, mobile_pal.surface, Some((0.8, mobile_pal.border)));
        let clk_str = match self.cfg.dashboard.clock_style.as_str() {
            "24h" => "21:48",
            "12h" => "09:48 PM",
            _ => "21:48:32",
        };
        p.text(
            egui::pos2(rect.min.x + 9.0, rect.center().y - 6.0),
            egui::Align2::LEFT_CENTER,
            clk_str,
            font_bold(if self.cfg.dashboard.clock_style == "24h" { 16.5 } else { 14.0 }),
            mobile_pal.ink,
        );
        p.text(
            egui::pos2(rect.min.x + 9.0, rect.center().y + 11.0),
            egui::Align2::LEFT_CENTER,
            "Thứ Sáu · Studio Ready",
            egui::FontId::proportional(7.6),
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
            font_semibold(8.0),
            mobile_pal.ink_2,
        );
    }

    // =========================================================================
    // TAB 3: BÀN PHÍM DECK (Airy Pastel Medallion 4x4 Grid + Clean Inspector)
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

        let gap = 20.0;
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();
        let left_w = ((avail_w - gap) * 0.54).max(360.0);
        let right_w = (avail_w - gap - left_w).max(310.0);
        let card_h = (avail_h - 32.0).max(300.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // ---------------- LEFT COLUMN: Bàn phím 4×4 ----------------
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, avail_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(left_w);
                    ui.set_max_width(left_w);
                    ui.horizontal(|ui| {
                        section_title(ui, "Bàn phím 4×4", pal);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if bankdash_btn(
                                ui,
                                "bd_reset_deck",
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
                    ui.add_space(8.0);

                    bankdash_card(
                        ui,
                        "buttons_left_v62",
                        pal,
                        card_h,
                        egui::Margin::same(18),
                        |ui| {
                            let inner_w = (left_w - 36.0).max(280.0);
                            ui.set_min_width(inner_w);
                            ui.set_max_width(inner_w);
                            let scroll_h = (card_h - 36.0).max(240.0);
                            egui::ScrollArea::vertical()
                                .id_salt("buttons_left_scroll_v62")
                                .max_width(inner_w)
                                .max_height(scroll_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_max_width(inner_w);

                                    // Clean Page Switcher Pills
                                    let mut switch_to_page: Option<usize> = None;
                                    let mut add_page_clicked = false;
                                    let mut remove_cur_page = false;
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                        for (pi, pg) in self.cfg.deck_pages.iter().enumerate() {
                                            let active = pi == page_idx;
                                            if bankdash_btn(
                                                ui,
                                                &format!("bd_pg_{}", pi),
                                                None,
                                                &format!("{}. {}", pi + 1, truncate_chars(&pg.name, 24)),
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
                                            && bankdash_btn(
                                                ui,
                                                "bd_add_pg",
                                                Some(Icon::Plus),
                                                "Thêm",
                                                BtnKind::Ghost,
                                                egui::vec2(0.0, 28.0),
                                                pal,
                                            )
                                            .clicked()
                                        {
                                            add_page_clicked = true;
                                        }
                                    });

                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        ui.label(egui::RichText::new("Tên trang:").size(11.4).color(pal.ink_2));
                                        let name_w = (inner_w - 76.0 - if self.cfg.deck_pages.len() > 1 { 98.0 } else { 0.0 }).max(110.0);
                                        if ui
                                            .add(
                                                egui::TextEdit::singleline(&mut self.cfg.deck_pages[page_idx].name)
                                                    .margin(egui::Margin::symmetric(10, 5))
                                                    .desired_width(name_w),
                                            )
                                            .changed()
                                        {
                                            changed = true;
                                        }
                                        if self.cfg.deck_pages.len() > 1 {
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if bankdash_btn(
                                                    ui,
                                                    "bd_del_pg",
                                                    Some(Icon::Trash),
                                                    "Xóa trang",
                                                    BtnKind::DangerSoft,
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

                                    ui.add_space(12.0);
                                    // Airy BankDash 4x4 Keycap Grid with Pastel Circular Icon Medallions
                                    let kgap = 10.0;
                                    let cell_w = ((inner_w - kgap * 3.0) / 4.0).max(74.0);
                                    let cell_h = ((card_h - 266.0) / 4.0).clamp(68.0, 86.0);
                                    let label_chars = ((cell_w - 14.0) / 6.6).clamp(9.0, 18.0) as usize;
                                    let sub_chars = ((cell_w - 14.0) / 5.7).clamp(11.0, 22.0) as usize;

                                    for row in 0..4 {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = kgap;
                                            for col in 0..4 {
                                                let i = row * 4 + col;
                                                let btn = &self.cfg.deck_pages[page_idx].buttons[i];
                                                let is_sel = self.selected_btn_idx == i;
                                                let tone = MedallionTone::from_accent(&btn.accent);
                                                let ic = map_deck_icon(&btn.icon);
                                                let is_web = is_web_action(&btn.action);
                                                let is_app = !is_web && btn.action.starts_with("open:");
                                                let is_macro = btn.action.starts_with("macro:") || btn.action.starts_with("text:");

                                                let (rect, resp) = ui.allocate_exact_size(
                                                    egui::vec2(cell_w, cell_h),
                                                    egui::Sense::click(),
                                                );
                                                let kid = ui.make_persistent_id(("bd_keycap", page_idx, i));
                                                let h_t = ui.ctx().animate_bool_with_time(kid.with("h"), resp.hovered(), 0.12);
                                                let s_t = ui.ctx().animate_bool_with_time(kid.with("s"), is_sel, 0.15);
                                                let draw_r = rect.translate(egui::vec2(0.0, -h_t * 1.2));
                                                let p = ui.painter();

                                                if s_t > 0.05 && pal.is_light {
                                                    paint_smooth_shadow(
                                                        p,
                                                        draw_r.translate(egui::vec2(0.0, 4.0)),
                                                        16.0,
                                                        10.0,
                                                        egui::Color32::from_rgba_unmultiplied(45, 96, 255, (s_t * 32.0) as u8),
                                                    );
                                                }
                                                let tile_fill = if is_sel {
                                                    pal.surface
                                                } else {
                                                    lerp_color(pal.surface_2, pal.nav_pill, h_t * 0.55)
                                                };
                                                let bd_col = if is_sel {
                                                    pal.accent
                                                } else if h_t > 0.05 {
                                                    lerp_color(pal.border, pal.accent, h_t * 0.45)
                                                } else {
                                                    pal.border
                                                };
                                                paint_smooth_rect(
                                                    p,
                                                    draw_r,
                                                    16.0,
                                                    tile_fill,
                                                    Some((1.0 + s_t * 0.7, bd_col)),
                                                );

                                                // Subtle index/type micro-badge top-right
                                                let badge = if is_web {
                                                    "WEB".to_string()
                                                } else if is_app {
                                                    "APP".to_string()
                                                } else if is_macro {
                                                    "MCR".to_string()
                                                } else {
                                                    format!("{:02}", i + 1)
                                                };
                                                p.text(
                                                    egui::pos2(draw_r.max.x - 9.0, draw_r.min.y + 11.0),
                                                    egui::Align2::RIGHT_CENTER,
                                                    badge,
                                                    egui::FontId::monospace(8.5),
                                                    if is_web || is_macro { pal.accent } else { pal.ink_2 },
                                                );

                                                // Signature BankDash Pastel Circular Icon Medallion (28px)
                                                let med_c = egui::pos2(draw_r.min.x + 22.0, draw_r.min.y + 21.0);
                                                paint_medallion(p, med_c, 28.0, ic, tone, pal);

                                                // Crisp Navy Title + Steel Subtitle
                                                p.text(
                                                    egui::pos2(draw_r.min.x + 11.0, draw_r.max.y - 25.0),
                                                    egui::Align2::LEFT_CENTER,
                                                    truncate_chars(&btn.label, label_chars),
                                                    font_semibold(11.6),
                                                    pal.ink,
                                                );
                                                p.text(
                                                    egui::pos2(draw_r.min.x + 11.0, draw_r.max.y - 11.0),
                                                    egui::Align2::LEFT_CENTER,
                                                    truncate_chars(&btn.sub, sub_chars),
                                                    egui::FontId::proportional(9.0),
                                                    pal.ink_2,
                                                );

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

                                    ui.add_space(14.0);
                                    ui.label(text_semibold(
                                        format!("Trang web hay bật (chạm để gán vào phím #{})", idx + 1),
                                        11.8,
                                        pal.ink,
                                    ));
                                    ui.add_space(6.0);

                                    let mut assign_site: Option<SavedWebsite> = None;
                                    let mut remove_site_idx: Option<usize> = None;
                                    let chip_gap = 6.0;
                                    let max_row_w = (inner_w - 2.0).max(220.0);
                                    let site_meta: Vec<(usize, f32)> = self
                                        .cfg
                                        .saved_websites
                                        .iter()
                                        .enumerate()
                                        .map(|(si, s)| {
                                            let g = ui.fonts(|f| {
                                                f.layout_no_wrap(s.name.clone(), font_semibold(11.0), pal.ink)
                                            });
                                            (si, (g.size().x + 38.0).min(max_row_w))
                                        })
                                        .collect();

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
                                                let (rect, _) = ui.allocate_exact_size(egui::vec2(cw, 26.0), egui::Sense::hover());
                                                let del_r = egui::Rect::from_min_max(egui::pos2(rect.max.x - 19.0, rect.min.y), rect.max);
                                                let main_r = egui::Rect::from_min_max(rect.min, egui::pos2(del_r.min.x, rect.max.y));
                                                let main_resp = ui.interact(main_r, ui.make_persistent_id(("bd_site_m", si)), egui::Sense::click());
                                                let del_resp = ui.interact(del_r, ui.make_persistent_id(("bd_site_d", si)), egui::Sense::click());
                                                let hov = main_resp.hovered() || del_resp.hovered();
                                                let p = ui.painter();
                                                paint_smooth_rect(
                                                    p,
                                                    rect,
                                                    13.0,
                                                    if hov { pal.nav_pill } else { pal.surface_2 },
                                                    Some((1.0, if main_resp.hovered() { pal.accent } else { pal.border })),
                                                );
                                                p.circle_filled(egui::pos2(rect.min.x + 10.0, rect.center().y), 3.2, ac);
                                                p.text(egui::pos2(rect.min.x + 18.0, rect.center().y), egui::Align2::LEFT_CENTER, &site.name, font_semibold(11.0), pal.ink);
                                                p.text(del_r.center(), egui::Align2::CENTER_CENTER, "×", font_semibold(11.2), if del_resp.hovered() { pal.danger } else { pal.ink_2 });
                                                if hov {
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                if main_resp.on_hover_text(format!("Gán {} vào phím #{}", site.url, idx + 1)).clicked() {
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

                                    ui.add_space(6.0);
                                    let mut add_web_clicked = false;
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        let name_w = (inner_w * 0.28).clamp(92.0, 142.0);
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.new_web_name)
                                                .hint_text("Tên web (vd: Shopee)")
                                                .margin(egui::Margin::symmetric(10, 5))
                                                .desired_width(name_w),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            if bankdash_btn(
                                                ui,
                                                "bd_add_web",
                                                Some(Icon::Plus),
                                                "Lưu & Gán",
                                                BtnKind::Primary,
                                                egui::vec2(98.0, 28.0),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                add_web_clicked = true;
                                            }
                                            ui.add(
                                                egui::TextEdit::singleline(&mut self.new_web_url)
                                                    .hint_text("Link (vd: shopee.vn)")
                                                    .margin(egui::Margin::symmetric(10, 5))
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
                                            if !self.cfg.saved_websites.iter().any(|w| w.url.eq_ignore_ascii_case(&url_clean)) {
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
                                            self.show_toast(format!("Đã lưu '{}' và gán vào phím #{}!", label_clean, idx + 1), false);
                                        }
                                    }
                                });
                        },
                    );
                },
            );

            ui.add_space(gap);

            // ---------------- RIGHT COLUMN: Chỉnh sửa phím #N ----------------
            let page_idx = self
                .selected_deck_page
                .min(self.cfg.deck_pages.len().saturating_sub(1));
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, avail_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(right_w);
                    ui.set_max_width(right_w);
                    let cur_act = self.cfg.deck_pages[page_idx].buttons[idx].action.clone();
                    ui.horizontal(|ui| {
                        section_title(ui, &format!("Chỉnh sửa phím #{}", idx + 1), pal);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !cur_act.is_empty()
                                && cur_act != "switch_monitor_tab"
                                && bankdash_btn(
                                    ui,
                                    "bd_test_deck",
                                    Some(Icon::Play),
                                    "Thử ngay",
                                    BtnKind::Primary,
                                    egui::vec2(0.0, 28.0),
                                    pal,
                                )
                                .clicked()
                            {
                                self.engine.enqueue_deck(cur_act.clone());
                                self.show_toast(format!("Đã gửi lệnh thử: {}", cur_act), false);
                            }
                        });
                    });
                    ui.add_space(8.0);

                    bankdash_card(
                        ui,
                        "buttons_right_v62",
                        pal,
                        card_h,
                        egui::Margin::same(20),
                        |ui| {
                            let r_inner_w = (right_w - 40.0).max(260.0);
                            ui.set_min_width(r_inner_w);
                            ui.set_max_width(r_inner_w);
                            let scroll_h = (card_h - 40.0).max(240.0);
                            egui::ScrollArea::vertical()
                                .id_salt("buttons_right_scroll_v62")
                                .max_width(r_inner_w)
                                .max_height(scroll_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_max_width(r_inner_w);

                                    // BankDash Underline Mode Tabs
                                    let mode_items = [
                                        (0u8, "Trang web", Some(Icon::Globe)),
                                        (1u8, "Phím tắt / Macro", Some(Icon::Keyboard)),
                                        (2u8, "Ứng dụng", Some(Icon::AppWindow)),
                                    ];
                                    bankdash_underline_tabs(ui, "bd_insp_mode", &mode_items, &mut self.btn_editor_mode, pal);
                                    ui.add_space(12.0);

                                    let btn = &mut self.cfg.deck_pages[page_idx].buttons[idx];
                                    match self.btn_editor_mode {
                                        0 => {
                                            ui.label(text_semibold("Địa chỉ trang web (URL)", 12.0, pal.ink));
                                            ui.add_space(5.0);
                                            let mut url_val = if is_web_action(&btn.action) {
                                                btn.action.trim_start_matches("open:").to_string()
                                            } else {
                                                String::new()
                                            };
                                            if ui
                                                .add(
                                                    egui::TextEdit::singleline(&mut url_val)
                                                        .hint_text("https://youtube.com hoặc nhập tên miền bất kỳ...")
                                                        .margin(egui::Margin::symmetric(10, 6))
                                                        .font(egui::TextStyle::Monospace)
                                                        .desired_width(r_inner_w),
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
                                            ui.add_space(5.0);
                                            ui.label(egui::RichText::new("Mở trực tiếp trên trình duyệt mặc định của PC khi bấm từ iPad.").size(11.0).color(pal.ink_2));
                                        }
                                        1 => {
                                            ui.label(text_semibold("Chọn phím tắt có sẵn", 12.0, pal.ink));
                                            ui.add_space(5.0);
                                            let cur_act_lbl = ACTION_PRESETS
                                                .iter()
                                                .find(|(k, _)| *k == btn.action)
                                                .map(|(_, v)| *v)
                                                .unwrap_or("Tổ hợp phím tự nhập bên dưới");
                                            egui::ComboBox::from_id_salt("bd_action_preset")
                                                .selected_text(cur_act_lbl)
                                                .width(r_inner_w)
                                                .show_ui(ui, |ui| {
                                                    for &(code, name) in &ACTION_PRESETS {
                                                        if ui.selectable_label(btn.action == code, name).clicked() {
                                                            btn.action = code.to_string();
                                                            changed = true;
                                                        }
                                                    }
                                                });

                                            ui.add_space(8.0);
                                            ui.label(egui::RichText::new("Tổ hợp phím tự chọn (vd: CTRL+SHIFT+T)").size(11.4).color(pal.ink_2));
                                            ui.add_space(4.0);
                                            let mut hk_val = btn.action.strip_prefix("hotkey:").unwrap_or("").to_string();
                                            if ui
                                                .add(
                                                    egui::TextEdit::singleline(&mut hk_val)
                                                        .hint_text("CTRL+SHIFT+T")
                                                        .margin(egui::Margin::symmetric(10, 6))
                                                        .font(egui::TextStyle::Monospace)
                                                        .desired_width(r_inner_w),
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

                                            ui.add_space(8.0);
                                            ui.label(egui::RichText::new("Gõ nhanh / Macro chuỗi (text:... hoặc macro:...)").size(11.4).color(pal.ink_2));
                                            ui.add_space(4.0);
                                            let mut raw_macro = if btn.action.starts_with("text:") || btn.action.starts_with("macro:") {
                                                btn.action.clone()
                                            } else {
                                                String::new()
                                            };
                                            if ui
                                                .add(
                                                    egui::TextEdit::singleline(&mut raw_macro)
                                                        .hint_text("text:Xin chào! hoặc macro:copy;wait:120;paste")
                                                        .margin(egui::Margin::symmetric(10, 6))
                                                        .font(egui::TextStyle::Monospace)
                                                        .desired_width(r_inner_w),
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
                                            ui.add_space(6.0);
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                                for &(name, cmd, ico, acc) in &APP_PRESETS {
                                                    let act_str = format!("open:{}", cmd);
                                                    let active = btn.action.eq_ignore_ascii_case(&act_str);
                                                    if bankdash_btn(
                                                        ui,
                                                        &format!("bd_app_{}", name),
                                                        None,
                                                        name,
                                                        if active { BtnKind::Primary } else { BtnKind::Secondary },
                                                        egui::vec2(0.0, 27.0),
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
                                            ui.add_space(8.0);
                                            ui.label(egui::RichText::new("Đường dẫn .exe / lệnh hệ thống").size(11.4).color(pal.ink_2));
                                            ui.add_space(4.0);
                                            let mut app_val = if !is_web_action(&btn.action) {
                                                btn.action.strip_prefix("open:").unwrap_or("").to_string()
                                            } else {
                                                String::new()
                                            };
                                            if ui
                                                .add(
                                                    egui::TextEdit::singleline(&mut app_val)
                                                        .hint_text(r"vd: C:\Program Files\...\app.exe hoặc calc.exe")
                                                        .margin(egui::Margin::symmetric(10, 6))
                                                        .font(egui::TextStyle::Monospace)
                                                        .desired_width(r_inner_w),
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

                                    ui.add_space(12.0);
                                    let (sep_r, _) = ui.allocate_exact_size(egui::vec2(r_inner_w, 1.0), egui::Sense::hover());
                                    ui.painter().line_segment(
                                        [sep_r.min, egui::pos2(sep_r.max.x, sep_r.min.y)],
                                        egui::Stroke::new(1.0_f32, pal.grid_line),
                                    );
                                    ui.add_space(10.0);

                                    // Appearance inputs
                                    ui.horizontal(|ui| {
                                        let half = ((r_inner_w - 10.0) * 0.5).max(100.0);
                                        ui.vertical(|ui| {
                                            ui.label(egui::RichText::new("Tên hiển thị").size(11.4).color(pal.ink_2));
                                            ui.add_space(3.0);
                                            if ui
                                                .add(
                                                    egui::TextEdit::singleline(&mut btn.label)
                                                        .margin(egui::Margin::symmetric(10, 5))
                                                        .desired_width(half),
                                                )
                                                .changed()
                                            {
                                                changed = true;
                                            }
                                        });
                                        ui.add_space(10.0);
                                        ui.vertical(|ui| {
                                            ui.label(egui::RichText::new("Chú thích nhỏ").size(11.4).color(pal.ink_2));
                                            ui.add_space(3.0);
                                            if ui
                                                .add(
                                                    egui::TextEdit::singleline(&mut btn.sub)
                                                        .margin(egui::Margin::symmetric(10, 5))
                                                        .desired_width(half),
                                                )
                                                .changed()
                                            {
                                                changed = true;
                                            }
                                        });
                                    });

                                    ui.add_space(9.0);
                                    ui.label(egui::RichText::new("Biểu tượng nút").size(11.4).color(pal.ink_2));
                                    ui.add_space(4.0);
                                    let cur_icon_lbl = ICON_OPTIONS
                                        .iter()
                                        .find(|(k, _)| *k == btn.icon)
                                        .map(|(_, v)| *v)
                                        .unwrap_or("Web / Trình duyệt");
                                    egui::ComboBox::from_id_salt("bd_icon_combo")
                                        .selected_text(cur_icon_lbl)
                                        .width(r_inner_w)
                                        .show_ui(ui, |ui| {
                                            for &(k, lbl) in &ICON_OPTIONS {
                                                if ui.selectable_label(btn.icon == k, lbl).clicked() {
                                                    btn.icon = k.to_string();
                                                    changed = true;
                                                }
                                            }
                                        });

                                    ui.add_space(10.0);
                                    // 6 Clean BankDash Circular Color Dots
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new("Màu sắc:").size(11.6).color(pal.ink_2));
                                        ui.add_space(6.0);
                                        ui.spacing_mut().item_spacing.x = 10.0;
                                        for &(k, lbl) in &ACCENT_OPTIONS {
                                            let active = btn.accent == k;
                                            let col = accent_color(k, pal);
                                            let (dr, resp) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
                                            let p = ui.painter();
                                            if active {
                                                p.circle_stroke(dr.center(), 11.5, egui::Stroke::new(2.0_f32, col));
                                            }
                                            p.circle_filled(dr.center(), if active { 8.5 } else { 9.5 }, col);
                                            if active {
                                                paint_icon(p, dr.center(), 9.0, Icon::Check, egui::Color32::WHITE);
                                            }
                                            if resp.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if resp.on_hover_text(lbl).clicked() {
                                                btn.accent = k.to_string();
                                                changed = true;
                                            }
                                        }
                                    });

                                    // Clean BankDash Live Keycap Preview Row
                                    ui.add_space(14.0);
                                    let tone = MedallionTone::from_accent(&btn.accent);
                                    let pv_icon = map_deck_icon(&btn.icon);
                                    let pv_label = btn.label.clone();
                                    let pv_sub = btn.sub.clone();
                                    let pv_act = btn.action.clone();
                                    let kind_tag = if is_web_action(&pv_act) {
                                        "Mở Trang Web"
                                    } else if pv_act.starts_with("open:") {
                                        "Ứng Dụng PC"
                                    } else if pv_act.starts_with("macro:") || pv_act.starts_with("text:") {
                                        "Macro / Gõ Nhanh"
                                    } else {
                                        "Phím Tắt Hệ Thống"
                                    };

                                    let (pv_box, _) = ui.allocate_exact_size(egui::vec2(r_inner_w, 102.0), egui::Sense::hover());
                                    let p = ui.painter();
                                    paint_smooth_rect(p, pv_box, 16.0, pal.surface_2, Some((1.0, pal.border)));

                                    // Left live keycap tile inside preview strip
                                    let tile_r = egui::Rect::from_min_size(
                                        egui::pos2(pv_box.min.x + 12.0, pv_box.min.y + 10.0),
                                        egui::vec2(106.0, 82.0),
                                    );
                                    paint_smooth_rect(p, tile_r, 14.0, pal.surface, Some((1.5, pal.accent)));
                                    paint_medallion(p, egui::pos2(tile_r.min.x + 24.0, tile_r.min.y + 23.0), 30.0, pv_icon, tone, pal);
                                    p.text(egui::pos2(tile_r.max.x - 9.0, tile_r.min.y + 13.0), egui::Align2::RIGHT_CENTER, format!("#{:02}", idx + 1), egui::FontId::monospace(9.0), pal.ink_2);
                                    p.text(egui::pos2(tile_r.min.x + 11.0, tile_r.max.y - 25.0), egui::Align2::LEFT_CENTER, truncate_chars(&pv_label, 12), font_semibold(11.8), pal.ink);
                                    p.text(egui::pos2(tile_r.min.x + 11.0, tile_r.max.y - 11.0), egui::Align2::LEFT_CENTER, truncate_chars(&pv_sub, 14), egui::FontId::proportional(9.2), pal.ink_2);

                                    // Right live metadata text
                                    let tx = tile_r.max.x + 14.0;
                                    p.text(egui::pos2(tx, pv_box.min.y + 22.0), egui::Align2::LEFT_CENTER, "Xem trước phím trực tiếp", font_semibold(12.2), pal.ink);
                                    let (_, fg_tone) = tone.colors(pal);
                                    p.text(egui::pos2(tx, pv_box.min.y + 42.0), egui::Align2::LEFT_CENTER, kind_tag, font_semibold(10.8), fg_tone);
                                    let act_txt = if pv_act.is_empty() { "(Chưa gán lệnh)".to_string() } else { format!("Lệnh: {}", truncate_chars(&pv_act, 24)) };
                                    p.text(egui::pos2(tx, pv_box.min.y + 62.0), egui::Align2::LEFT_CENTER, act_txt, egui::FontId::monospace(10.4), pal.ink);
                                    p.text(egui::pos2(tx, pv_box.min.y + 80.0), egui::Align2::LEFT_CENTER, "Tự đồng bộ tức thì sang iPad / Android", egui::FontId::proportional(10.2), pal.ink_2);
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
            self.show_toast("Đã lưu & đồng bộ bàn phím Stream Deck!", false);
        }
    }

    // =========================================================================
    // TAB 4: HỆ THỐNG (4 BankDash KPI Cards + Dual Cobalt/Teal Chart + VDD/Firewall)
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

        let cpu_slice: Vec<f32> = self.cpu_hist.iter().copied().collect();
        let gpu_slice: Vec<f32> = self.gpu_hist.iter().copied().collect();
        let cpu_val = cpu_slice.last().copied().unwrap_or(tele.cpu_percent as f32).round() as u32;
        let gpu_val = gpu_slice.last().copied().unwrap_or(tele.gpu_percent as f32).round() as u32;
        let ram_txt = format!("{:.1}/{:.0} GB", tele.ram_used_gb, tele.ram_total_gb);
        let vdd_kpi = if let Some(vs) = self.vdd_display_state {
            if vs.attached {
                format!("{}Hz · Bật", vs.hz)
            } else {
                "Đang tắt".to_string()
            }
        } else if vdd.healthy {
            "Sẵn sàng".to_string()
        } else {
            "Cần bật".to_string()
        };

        // ---------------- TOP ROW: 4 Signature BankDash KPI Cards ----------------
        let kpi_gap = 16.0;
        let kpi_w = ((avail_w - kpi_gap * 3.0) / 4.0).max(160.0);
        let kpi_h = 84.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let vdd_tone = if self.vdd_display_state.map(|s| s.attached).unwrap_or(vdd.healthy) {
                MedallionTone::Mint
            } else {
                MedallionTone::Amber
            };
            let kpis = [
                ("kpi_cpu", Icon::Cpu, MedallionTone::Amber, "Vi xử lý CPU", format!("{}%", cpu_val)),
                ("kpi_ram", Icon::Sliders, MedallionTone::Blue, "Bộ nhớ RAM", ram_txt),
                ("kpi_gpu", Icon::Sparkles, MedallionTone::Rose, "Đồ họa GPU", format!("{}%", gpu_val)),
                ("kpi_vdd", Icon::Monitor, vdd_tone, "Màn 3 ảo (VDD)", vdd_kpi),
            ];
            for (ki, (id, ic, tone, lbl, val)) in kpis.iter().enumerate() {
                ui.allocate_ui_with_layout(
                    egui::vec2(kpi_w, kpi_h),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.set_min_width(kpi_w);
                        ui.set_max_width(kpi_w);
                        bankdash_kpi_card(ui, id, *ic, *tone, lbl, val, pal);
                    },
                );
                if ki < 3 {
                    ui.add_space(kpi_gap);
                }
            }
        });

        ui.add_space(20.0);

        // ---------------- BOTTOM ROW: Left Dual-Series Chart & DWM/MPO | Right VDD & Logs ----------------
        let col_gap = 20.0;
        let left_w = ((avail_w - col_gap) * 0.49).max(310.0);
        let right_w = (avail_w - col_gap - left_w).max(310.0);
        let col_h = (avail_h - kpi_h - 54.0).max(260.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // Left: Hiệu năng thời gian thực (Dual Chart + DWM/MPO Optimization)
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, col_h + 32.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(left_w);
                    ui.set_max_width(left_w);
                    section_title(ui, "Hiệu năng thời gian thực", pal);
                    ui.add_space(10.0);

                    bankdash_card(
                        ui,
                        "sys_left_v62",
                        pal,
                        col_h,
                        egui::Margin::same(20),
                        |ui| {
                            let inner_w = (left_w - 40.0).max(260.0);
                            ui.set_min_width(inner_w);
                            ui.set_max_width(inner_w);
                            let scroll_h = (col_h - 40.0).max(200.0);
                            egui::ScrollArea::vertical()
                                .id_salt("sys_left_scroll_v62")
                                .max_width(inner_w)
                                .max_height(scroll_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_max_width(inner_w);

                                    // Authentic BankDash Dual-Series Rounded Bar + Spline Chart
                                    let col_cpu = pal.accent;
                                    bankdash_dual_chart(
                                        ui,
                                        "CPU",
                                        col_cpu,
                                        &cpu_slice,
                                        "GPU",
                                        pal.teal,
                                        &gpu_slice,
                                        pal,
                                    );

                                    ui.add_space(14.0);
                                    let (sep_r, _) = ui.allocate_exact_size(egui::vec2(inner_w, 1.0), egui::Sense::hover());
                                    ui.painter().line_segment(
                                        [sep_r.min, egui::pos2(sep_r.max.x, sep_r.min.y)],
                                        egui::Stroke::new(1.0_f32, pal.grid_line),
                                    );
                                    ui.add_space(12.0);

                                    // Tần số quét Màn 3 ảo (60Hz / 120Hz)
                                    let cur_hz = self.vdd_display_state.map(|s| s.hz).unwrap_or(60);
                                    let mut hz_sel = if cur_hz >= 100 { 120u32 } else { 60u32 };
                                    ui.horizontal(|ui| {
                                        ui.label(text_semibold("Tần số quét Màn 3 ảo", 12.2, pal.ink));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(
                                                egui::RichText::new(format!("Hiện tại: {} Hz", cur_hz))
                                                    .font(font_mono_bold(11.0))
                                                    .color(pal.accent),
                                            );
                                        });
                                    });
                                    ui.add_space(6.0);
                                    let hz_items = [
                                        (60u32, "60 Hz (Tiết kiệm GPU)"),
                                        (120u32, "120 Hz (Đồng bộ 240Hz)"),
                                    ];
                                    if bankdash_pill_switch(ui, "bd_hz_seg", &hz_items, &mut hz_sel, 32.0, pal) {
                                        match set_vdd_refresh_rate(hz_sel) {
                                            Ok(m) => {
                                                self.vdd_display_state = self.engine.refresh_vdd_display_state();
                                                self.show_toast(m, false);
                                            }
                                            Err(e) => self.show_toast(format!("Lỗi đổi Hz Màn 3: {}", e), true),
                                        }
                                    }

                                    ui.add_space(12.0);
                                    // Windows MPO clean row
                                    let mpo_col = if self.mpo_disabled { pal.warn } else { pal.ok };
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(text_semibold("Windows Multi-Plane Overlay (MPO)", 12.0, pal.ink));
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
                                            if bankdash_btn(
                                                ui,
                                                "bd_mpo_btn",
                                                None,
                                                lbl,
                                                kind,
                                                egui::vec2(0.0, 28.0),
                                                pal,
                                            )
                                            .on_hover_text("Cập nhật Registry DWM OverlayTestMode (cần khởi động lại PC)")
                                            .clicked()
                                            {
                                                set_mpo_enabled(target_on);
                                                self.mpo_disabled = !target_on;
                                                self.show_toast("Đã cập nhật Windows MPO — khởi động lại PC để áp dụng.", false);
                                            }
                                        });
                                    });

                                    ui.add_space(10.0);
                                    ui.label(
                                        egui::RichText::new("Zero-Copy iGPU Capture (ưu tiên DWM -7) · Ẩn khay ngủ hoàn toàn 0.0% CPU/GPU.")
                                            .size(10.8)
                                            .color(pal.ink_2),
                                    );
                                });
                        },
                    );
                },
            );

            ui.add_space(col_gap);

            // Right: Màn hình ảo thứ 3 (VDD) & Tường lửa + Nhật ký hệ thống
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, col_h + 32.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.set_min_width(right_w);
                    ui.set_max_width(right_w);
                    section_title(ui, "Màn hình ảo thứ 3 (VDD) & Tường lửa", pal);
                    ui.add_space(10.0);

                    bankdash_card(
                        ui,
                        "sys_right_v62",
                        pal,
                        col_h,
                        egui::Margin::same(20),
                        |ui| {
                            let inner_w = (right_w - 40.0).max(260.0);
                            ui.set_min_width(inner_w);
                            ui.set_max_width(inner_w);
                            let scroll_h = (col_h - 40.0).max(200.0);
                            egui::ScrollArea::vertical()
                                .id_salt("sys_right_scroll_v62")
                                .max_width(inner_w)
                                .max_height(scroll_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_max_width(inner_w);

                                    // Clean Driver Health Row with Pastel Medallion
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 12.0;
                                        let (mr, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
                                        paint_medallion(
                                            ui.painter(),
                                            mr.center(),
                                            40.0,
                                            Icon::Monitor,
                                            if vdd.healthy { MedallionTone::Mint } else { MedallionTone::Amber },
                                            pal,
                                        );
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 1.5;
                                            ui.label(text_semibold("Virtual Display Driver (Màn 3)", 12.5, pal.ink));
                                            let gpu_note = vdd
                                                .integrated_gpu
                                                .as_deref()
                                                .map(|g| format!("iGPU cố định: {}", g))
                                                .unwrap_or_else(|| "Tự giám sát chống Code 43".to_string());
                                            ui.label(egui::RichText::new(gpu_note).size(11.0).color(pal.ink_2));
                                        });
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(text_semibold(
                                                &vdd.status_label,
                                                11.6,
                                                if vdd.healthy { pal.ok } else { pal.warn },
                                            ));
                                        });
                                    });

                                    ui.add_space(12.0);
                                    // Attach/Detach Màn 3 + Quick Resolution Chips
                                    if let Some(vstate) = self.vdd_display_state {
                                        let (t_lbl, t_kind) = if vstate.attached {
                                            ("Ngắt Màn 3 ảo khỏi Windows (Gọn 2 màn)", BtnKind::DangerSoft)
                                        } else {
                                            ("Bật lại Màn 3 ảo (2048×1536 · 60Hz)", BtnKind::Teal)
                                        };
                                        if bankdash_btn(
                                            ui,
                                            "bd_sys_vdd_tgl",
                                            Some(Icon::Monitor),
                                            t_lbl,
                                            t_kind,
                                            egui::vec2(inner_w, 36.0),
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

                                        if vstate.attached {
                                            ui.add_space(8.0);
                                            ui.horizontal(|ui| {
                                                ui.label(egui::RichText::new("Độ phân giải:").size(11.4).color(pal.ink_2));
                                                let cur_hz = vstate.hz.max(60);
                                                for (rw, rh, lbl) in [
                                                    (2048u32, 1536u32, "2048×1536"),
                                                    (1920, 1080, "1920×1080"),
                                                    (1600, 1200, "1600×1200"),
                                                ] {
                                                    let act = vstate.width == rw && vstate.height == rh;
                                                    if bankdash_btn(
                                                        ui,
                                                        &format!("bd_res_{}x{}", rw, rh),
                                                        None,
                                                        lbl,
                                                        if act { BtnKind::Primary } else { BtnKind::Secondary },
                                                        egui::vec2(0.0, 26.0),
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
                                    }

                                    // Primary Cobalt Code 43 Repair CTA
                                    if bankdash_btn(
                                        ui,
                                        "bd_vdd_repair",
                                        Some(Icon::Bolt),
                                        "Khởi động lại Màn 3 ảo (Tự sửa Code 43)",
                                        BtnKind::Primary,
                                        egui::vec2(inner_w, 36.0),
                                        pal,
                                    )
                                    .clicked()
                                    {
                                        repair_vdd_driver(
                                            &self.root_dir,
                                            &vdd.instance_id,
                                            vdd.integrated_gpu.as_deref(),
                                        );
                                        self.show_toast("Đang tự Disable -> Enable Virtual Display Driver...", false);
                                    }

                                    ui.add_space(6.0);
                                    if bankdash_toggle(
                                        ui,
                                        "bd_sys_auto_vdd",
                                        &mut self.cfg.auto_toggle_vdd_with_app,
                                        "Tự bật Màn 3 khi mở app & tự tắt khi Thoát hẳn",
                                        None,
                                        pal,
                                    ) {
                                        self.save_cfg();
                                    }

                                    ui.add_space(8.0);
                                    // Clean 2-up Utility Buttons
                                    let half = ((inner_w - 8.0) * 0.5).max(110.0);
                                    if let Some(gpu) = &vdd.integrated_gpu {
                                        ui.horizontal(|ui| {
                                            if bankdash_btn(
                                                ui,
                                                "bd_pin_igpu",
                                                Some(Icon::Cpu),
                                                "Gắn cố định iGPU",
                                                BtnKind::Secondary,
                                                egui::vec2(half, 32.0),
                                                pal,
                                            )
                                            .clicked()
                                            {
                                                let ok = pin_vdd_xml_to_igpu(&self.root_dir, gpu);
                                                self.show_toast(
                                                    if ok {
                                                        format!("Đã gắn cố định vdd_settings.xml vào {}.", gpu)
                                                    } else {
                                                        format!("vdd_settings.xml đã gắn sẵn vào {}.", gpu)
                                                    },
                                                    false,
                                                );
                                            }
                                            ui.add_space(8.0);
                                            if bankdash_btn(
                                                ui,
                                                "bd_sys_fw",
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
                                        ui.add_space(8.0);
                                    } else {
                                        if bankdash_btn(
                                            ui,
                                            "bd_sys_fw_full",
                                            Some(Icon::Shield),
                                            "Mở tường lửa Windows (8585 / 8587 / 8588)",
                                            BtnKind::Secondary,
                                            egui::vec2(inner_w, 32.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            self.open_windows_firewall();
                                        }
                                        ui.add_space(8.0);
                                    }

                                    ui.horizontal(|ui| {
                                        if bankdash_btn(
                                            ui,
                                            "bd_vdd_ctrl",
                                            Some(Icon::Sliders),
                                            "Mở VDD Control",
                                            BtnKind::Secondary,
                                            egui::vec2(half, 32.0),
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
                                        if bankdash_btn(
                                            ui,
                                            "bd_win_disp",
                                            Some(Icon::External),
                                            "Display Settings",
                                            BtnKind::Secondary,
                                            egui::vec2(half, 32.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            shell_execute("open", "ms-settings:display", "", "");
                                        }
                                    });

                                    ui.add_space(10.0);
                                    // Collapsible Clean System Logs Drawer
                                    let log_entries: Vec<String> = self
                                        .tunnel_state
                                        .lock()
                                        .map(|s| s.history.iter().cloned().collect())
                                        .unwrap_or_default();
                                    ui.horizontal(|ui| {
                                        let lbl = if self.show_logs_panel {
                                            format!("Ẩn nhật ký ({})", log_entries.len())
                                        } else {
                                            format!("Nhật ký hệ thống ({})", log_entries.len())
                                        };
                                        if bankdash_btn(
                                            ui,
                                            "bd_toggle_logs",
                                            Some(Icon::Terminal),
                                            &lbl,
                                            BtnKind::Ghost,
                                            egui::vec2(0.0, 28.0),
                                            pal,
                                        )
                                        .clicked()
                                        {
                                            self.show_logs_panel = !self.show_logs_panel;
                                        }
                                        if self.show_logs_panel {
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if bankdash_btn(
                                                    ui,
                                                    "bd_copy_logs",
                                                    Some(Icon::Copy),
                                                    "Copy log",
                                                    BtnKind::Ghost,
                                                    egui::vec2(0.0, 26.0),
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
                                        ui.add_space(6.0);
                                        let bg_idx = ui.painter().add(egui::Shape::Noop);
                                        let log_resp = egui::Frame::NONE
                                            .inner_margin(egui::Margin::same(10))
                                            .show(ui, |ui| {
                                                ui.set_width((inner_w - 20.0).max(200.0));
                                                egui::ScrollArea::vertical()
                                                    .id_salt("bd_logs_scroll")
                                                    .max_height(128.0)
                                                    .stick_to_bottom(true)
                                                    .show(ui, |ui| {
                                                        for (li, entry) in log_entries.iter().enumerate() {
                                                            ui.label(
                                                                egui::RichText::new(format!("[{:02}] {}", li + 1, entry))
                                                                    .size(10.5)
                                                                    .monospace()
                                                                    .color(if li + 1 == log_entries.len() { pal.ink } else { pal.ink_2 }),
                                                            );
                                                        }
                                                    });
                                            });
                                        let lr = log_resp.response.rect;
                                        ui.painter().set(
                                            bg_idx,
                                            egui::Shape::mesh(crate::ui_theme::smooth_rounded_mesh(
                                                lr,
                                                12.0,
                                                pal.surface_2,
                                                pal.surface_2,
                                                None,
                                                Some((1.0, pal.border)),
                                                ui.ctx().pixels_per_point(),
                                            )),
                                        );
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
        let tunnel_ready = self
            .tunnel_state
            .lock()
            .map(|s| s.ready)
            .unwrap_or(false);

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
                    "v6.2",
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
