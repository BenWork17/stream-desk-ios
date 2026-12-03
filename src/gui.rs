use crate::config::{
    default_deck_buttons, default_macro_page_buttons, generate_pin, get_hostname, get_lan_ip,
    load_or_create_config, save_config, AppConfig, DeckPage, NetMode, SavedWebsite,
};
use crate::server::{build_router, SharedEngine};
use crate::tray;
use crate::win_capture::{
    attach_vdd_display, detach_vdd_display, ensure_vdd_display_60hz,
    ensure_vdd_multi_device_resolutions, is_mpo_disabled, pin_vdd_xml_to_igpu, repair_vdd_driver,
    set_mpo_enabled, set_vdd_refresh_rate, set_vdd_resolution, shell_execute, VddDisplayState,
};
use eframe::egui;
use qrcode::{Color as QrColor, QrCode};
use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Connect,
    Themes,
    Buttons,
    System,
}

#[derive(Clone, Copy)]
struct ThemePalette {
    id: &'static str,
    name: &'static str,
    subtitle: &'static str,
    is_light: bool,
    bg: egui::Color32,
    rail: egui::Color32,
    surface: egui::Color32,
    surface_2: egui::Color32,
    well: egui::Color32,
    border: egui::Color32,
    ink: egui::Color32,
    ink_2: egui::Color32,
    accent: egui::Color32,
    accent_ink: egui::Color32,
    ok: egui::Color32,
    danger: egui::Color32,
}

const THEMES: [ThemePalette; 6] = [
    ThemePalette {
        id: "obsidian",
        name: "Obsidian Studio",
        subtitle: "Than chì công nghiệp & điểm nhấn cam tín hiệu",
        is_light: false,
        bg: egui::Color32::from_rgb(17, 18, 20),
        rail: egui::Color32::from_rgb(13, 14, 16),
        surface: egui::Color32::from_rgb(24, 26, 30),
        surface_2: egui::Color32::from_rgb(33, 36, 42),
        well: egui::Color32::from_rgb(12, 13, 15),
        border: egui::Color32::from_rgb(43, 47, 54),
        ink: egui::Color32::from_rgb(243, 244, 246),
        ink_2: egui::Color32::from_rgb(154, 161, 173),
        accent: egui::Color32::from_rgb(249, 115, 22),
        accent_ink: egui::Color32::WHITE,
        ok: egui::Color32::from_rgb(34, 197, 94),
        danger: egui::Color32::from_rgb(239, 68, 68),
    },
    ThemePalette {
        id: "midnight",
        name: "Midnight Cobalt",
        subtitle: "Xanh đậm chuẩn Apple Pro & đèn xanh dương",
        is_light: false,
        bg: egui::Color32::from_rgb(10, 13, 20),
        rail: egui::Color32::from_rgb(8, 10, 16),
        surface: egui::Color32::from_rgb(18, 23, 36),
        surface_2: egui::Color32::from_rgb(27, 35, 54),
        well: egui::Color32::from_rgb(8, 10, 16),
        border: egui::Color32::from_rgb(36, 46, 68),
        ink: egui::Color32::from_rgb(241, 245, 249),
        ink_2: egui::Color32::from_rgb(148, 163, 184),
        accent: egui::Color32::from_rgb(10, 132, 255),
        accent_ink: egui::Color32::WHITE,
        ok: egui::Color32::from_rgb(52, 211, 153),
        danger: egui::Color32::from_rgb(248, 113, 113),
    },
    ThemePalette {
        id: "paper",
        name: "Daylight Paper",
        subtitle: "Nền giấy sáng tương phản cao cho bàn làm việc ban ngày",
        is_light: true,
        bg: egui::Color32::from_rgb(243, 241, 235),
        rail: egui::Color32::from_rgb(235, 232, 224),
        surface: egui::Color32::from_rgb(255, 255, 255),
        surface_2: egui::Color32::from_rgb(244, 242, 236),
        well: egui::Color32::from_rgb(232, 228, 218),
        border: egui::Color32::from_rgb(214, 209, 198),
        ink: egui::Color32::from_rgb(24, 24, 27),
        ink_2: egui::Color32::from_rgb(92, 97, 109),
        accent: egui::Color32::from_rgb(29, 78, 216),
        accent_ink: egui::Color32::WHITE,
        ok: egui::Color32::from_rgb(5, 150, 105),
        danger: egui::Color32::from_rgb(220, 38, 38),
    },
    ThemePalette {
        id: "matcha",
        name: "Forest Console",
        subtitle: "Xanh rừng dịu mắt kết hợp phím ngọc lục bảo",
        is_light: false,
        bg: egui::Color32::from_rgb(12, 20, 17),
        rail: egui::Color32::from_rgb(9, 15, 13),
        surface: egui::Color32::from_rgb(19, 32, 27),
        surface_2: egui::Color32::from_rgb(27, 45, 38),
        well: egui::Color32::from_rgb(9, 15, 13),
        border: egui::Color32::from_rgb(38, 61, 52),
        ink: egui::Color32::from_rgb(236, 245, 240),
        ink_2: egui::Color32::from_rgb(148, 180, 163),
        accent: egui::Color32::from_rgb(34, 197, 94),
        accent_ink: egui::Color32::from_rgb(5, 46, 22),
        ok: egui::Color32::from_rgb(74, 222, 128),
        danger: egui::Color32::from_rgb(248, 113, 113),
    },
    ThemePalette {
        id: "sakura",
        name: "Rose Quartz",
        subtitle: "Tím nhung trầm kết hợp điểm nhấn đỏ san hô",
        is_light: false,
        bg: egui::Color32::from_rgb(21, 15, 23),
        rail: egui::Color32::from_rgb(16, 11, 18),
        surface: egui::Color32::from_rgb(32, 22, 36),
        surface_2: egui::Color32::from_rgb(44, 31, 51),
        well: egui::Color32::from_rgb(15, 10, 17),
        border: egui::Color32::from_rgb(63, 45, 72),
        ink: egui::Color32::from_rgb(250, 242, 246),
        ink_2: egui::Color32::from_rgb(187, 161, 180),
        accent: egui::Color32::from_rgb(244, 63, 94),
        accent_ink: egui::Color32::WHITE,
        ok: egui::Color32::from_rgb(52, 211, 153),
        danger: egui::Color32::from_rgb(251, 113, 133),
    },
    ThemePalette {
        id: "cyber",
        name: "Amber Terminal",
        subtitle: "Đen nhám cổ điển & đèn hổ phách tương phản cao",
        is_light: false,
        bg: egui::Color32::from_rgb(9, 10, 11),
        rail: egui::Color32::from_rgb(6, 7, 8),
        surface: egui::Color32::from_rgb(18, 20, 23),
        surface_2: egui::Color32::from_rgb(27, 30, 35),
        well: egui::Color32::from_rgb(6, 7, 8),
        border: egui::Color32::from_rgb(64, 49, 24),
        ink: egui::Color32::from_rgb(248, 244, 232),
        ink_2: egui::Color32::from_rgb(168, 159, 139),
        accent: egui::Color32::from_rgb(245, 158, 11),
        accent_ink: egui::Color32::from_rgb(17, 18, 20),
        ok: egui::Color32::from_rgb(20, 184, 166),
        danger: egui::Color32::from_rgb(239, 68, 68),
    },
];

fn palette_by_id(id: &str) -> ThemePalette {
    THEMES
        .iter()
        .copied()
        .find(|t| t.id == id)
        .unwrap_or(THEMES[0])
}

fn accent_color(accent: &str, theme: &ThemePalette) -> egui::Color32 {
    match accent {
        "audio" => egui::Color32::from_rgb(16, 185, 129),
        "media" => egui::Color32::from_rgb(14, 165, 233),
        "sys" => egui::Color32::from_rgb(139, 92, 246),
        "edit" => egui::Color32::from_rgb(245, 158, 11),
        "rose" => egui::Color32::from_rgb(244, 63, 94),
        _ => theme.accent,
    }
}

const QUALITY_ITEMS: [(&str, &str); 4] = [
    ("hd", "Siêu nét Max 4:4:4 (2K • 120Hz)"),
    ("smart", "Cân bằng 1440p • 90Hz"),
    ("fast", "Siêu nhẹ 1024p • 120Hz"),
    ("native", "Gốc 2560p 4:4:4 • 90Hz"),
];

const USB_PROFILE_ITEMS: [(&str, &str); 4] = [
    ("ultra_60", "Siêu nét 2048×1536 · 60 FPS (Retina gốc)"),
    ("balanced_60", "Cân bằng 1600×1200 · 60 FPS (Nhẹ GPU hơn 40%)"),
    ("eco_30", "Chơi game 2 màn chính · 30 FPS (Nhẹ GPU hơn 70%)"),
    ("pro_120", "ProMotion 120 FPS (iPad Pro / iPhone Pro / Android 120Hz)"),
];

const DASH_LAYOUTS: [(&str, &str, &str); 3] = [
    ("studio", "Studio 4:3", "Bento + Dock đáy"),
    ("media_focus", "Tập trung Video", "Nền video lớn"),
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
    last_repaint: Instant,
    really_quit: Arc<AtomicBool>,
    active_tab: NavTab,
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
}

impl StreamDeskGui {
    pub fn new(cc: &eframe::CreationContext<'_>, root_dir: PathBuf) -> Self {
        install_studio_fonts(&cc.egui_ctx);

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
        let eng_tray = Arc::clone(&engine);
        tray::spawn_tray_icon(
            cc.egui_ctx.clone(),
            Arc::clone(&really_quit),
            Arc::clone(&engine.gui_visible),
            Arc::new(move || eng_tray.wake_idle()),
        );

        let desktop_theme_id = if cfg.sync_desktop_theme {
            cfg.theme.clone()
        } else {
            "obsidian".to_string()
        };
        apply_desktop_theme(&cc.egui_ctx, &palette_by_id(&desktop_theme_id));

        let init_vdd_state = engine.get_vdd_display_state();
        let init_ui_rev = engine.ui_config_rev();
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
                ready: false,
                log: "Đang khởi động Rust 4:4:4 Engine & bộ đọc thông số laptop...".to_string(),
            })),
            is_running: false,
            lan_ip: get_lan_ip(),
            hostname: get_hostname(),
            qr_texture: None,
            qr_cached_url: String::new(),
            media_thumb_tex: None,
            media_thumb_cached_rev: 0,
            last_repaint: Instant::now(),
            really_quit,
            active_tab: NavTab::Connect,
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
        };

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
        app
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
                self.set_log("Đã tắt Màn 3 ảo khỏi laptop (gọn còn 2 màn hình). Bấm 'Bật Màn 3' khi cần dùng lại.");
            }
            Err(e) => {
                self.set_log(format!("Không thể tắt Màn 3 ảo: {}", e));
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
                self.set_log(msg);
            }
            Err(e) => {
                self.set_log(format!("Không thể bật Màn 3 ảo: {}", e));
            }
        }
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
        if let Ok(mut st) = self.tunnel_state.lock() {
            st.log = msg.into();
        }
    }

    fn save_cfg(&self) {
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
                        st.log = format!("Không mở được cổng {}: {}", port, e);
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
        if !self.is_running {
            return;
        }

        match self.cfg.mode {
            NetMode::UsbLightning => {
                if let Ok(mut st) = self.tunnel_state.lock() {
                    st.ready = true;
                    st.log = "Chế độ Cáp USB (Type-C to Lightning): cắm dây và mở app StreamDesk trên iPad.".to_string();
                }
            }
            NetMode::LanMdns => {
                self.lan_ip = get_lan_ip();
                if let Ok(mut st) = self.tunnel_state.lock() {
                    st.ready = true;
                    st.log = format!(
                        "LAN cố định: http://{}.local:{} (IP dự phòng: http://{}:{})",
                        self.hostname, self.cfg.port, self.lan_ip, self.cfg.port
                    );
                }
            }
            NetMode::CloudflareQuick => {
                let exe = self.root_dir.join("bin").join("cloudflared.exe");
                if !exe.exists() {
                    self.set_log("Thiếu bin\\cloudflared.exe — hãy chuyển sang chế độ LAN hoặc chạy scripts\\download-deps.ps1.");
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
                                            st.log = format!("Đã tạo link {} (đang đăng ký kết nối...)", url);
                                        }
                                    }
                                }
                            }
                            if line.contains("Registered tunnel connection") {
                                if let Ok(mut st) = st_arc.lock() {
                                    st.ready = true;
                                    st.log = "Sẵn sàng kết nối — quét mã QR bằng Camera iPad để mở ngay.".to_string();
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
                                st.log = "Tunnel cố định đã hoạt động — ghim icon iPad 1 lần dùng vĩnh viễn.".to_string();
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
            let thumb_img = dyn_img.thumbnail(320, 320).to_rgba8();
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

    fn render_connect_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        pal: &ThemePalette,
        status: &crate::server::EngineStatus,
        full_url: &str,
    ) {
        let card_h = (ui.available_height() - 38.0).max(340.0);
        ui.columns(2, |cols| {
            // Left: Stream & Display Controls (ScrollArea prevents bottom clipping on 125-150% DPI laptops)
            panel_card(pal).show(&mut cols[0], |ui| {
                ui.set_min_height(card_h);
                egui::ScrollArea::vertical()
                    .id_salt("connect_left_scroll")
                    .max_height(card_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Kết nối & Màn hình phát")
                        .size(17.0)
                        .strong()
                        .color(pal.ink),
                );
                ui.label(
                    egui::RichText::new("Khởi chạy server, chọn màn hình gửi sang iPad và chế độ địa chỉ.")
                        .size(12.0)
                        .color(pal.ink_2),
                );
                ui.add_space(14.0);

                // Primary Start / Stop CTA
                let (btn_txt, btn_bg, btn_fg) = if self.is_running {
                    ("■  Dừng phát tới iPad", pal.danger, egui::Color32::WHITE)
                } else {
                    ("▶  Bắt đầu phát", pal.accent, pal.accent_ink)
                };
                let start_btn = egui::Button::new(
                    egui::RichText::new(btn_txt).size(14.0).strong().color(btn_fg),
                )
                .fill(btn_bg)
                .corner_radius(11.0)
                .min_size(egui::vec2(ui.available_width(), 42.0));
                if ui.add(start_btn).clicked() {
                    if self.is_running {
                        self.stop_all();
                    } else {
                        self.start_all();
                    }
                }

                ui.add_space(14.0);
                // Live Màn 3 (Virtual Display Driver) Auto-Heal Alert Banner whenever Code 43 / Disabled is detected!
                let vdd = self.engine.get_vdd_health();
                if vdd.installed && !vdd.healthy {
                    egui::Frame::NONE
                        .fill(pal.well)
                        .corner_radius(11.0)
                        .stroke(egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(245, 158, 11)))
                        .inner_margin(egui::Margin::symmetric(11, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new("Màn 3 ảo đang bị lỗi / tắt")
                                            .size(12.2)
                                            .strong()
                                            .color(egui::Color32::from_rgb(245, 158, 11)),
                                    );
                                    ui.label(
                                        egui::RichText::new(&vdd.status_label)
                                            .size(11.0)
                                            .color(pal.ink_2),
                                    );
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new("⚡ Khôi phục Màn 3")
                                                    .size(11.8)
                                                    .strong()
                                                    .color(egui::Color32::from_rgb(17, 18, 20)),
                                            )
                                            .fill(egui::Color32::from_rgb(245, 158, 11))
                                            .corner_radius(8.0),
                                        )
                                        .clicked()
                                    {
                                        repair_vdd_driver(
                                            &self.root_dir,
                                            &vdd.instance_id,
                                            vdd.integrated_gpu.as_deref(),
                                        );
                                        self.set_log("Đang tự động khởi động lại Màn 3 ảo (tự cập nhật sau 4 giây)...");
                                    }
                                });
                            });
                        });
                    ui.add_space(10.0);
                }

                // Display Picker
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Màn hình gửi sang iPad").size(13.0).strong().color(pal.ink));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("↻ Quét lại").clicked() {
                            self.engine.refresh_monitors();
                            self.engine.refresh_vdd_health();
                            self.set_log("Đã quét lại màn hình và kiểm tra driver Màn 3.");
                        }
                        if vdd.installed
                            && ui
                                .small_button("⚡ Fix Màn 3")
                                .on_hover_text("Tự động Disable ➔ Enable lại Virtual Display Driver & bật Extend")
                                .clicked()
                        {
                            repair_vdd_driver(
                                &self.root_dir,
                                &vdd.instance_id,
                                vdd.integrated_gpu.as_deref(),
                            );
                            self.set_log("Đang khởi động lại Màn 3 ảo (sẽ tự chọn lại Màn 3 sau ~4 giây)...");
                        }
                    });
                });
                ui.add_space(6.0);

                let selected_mon_label = status
                    .screens
                    .get(status.monitor)
                    .map(|m| {
                        format!(
                            "Màn {} ({}×{} • {})",
                            m.index + 1,
                            m.width,
                            m.height,
                            if m.primary { "Chính" } else { "Phụ" }
                        )
                    })
                    .unwrap_or_else(|| "Màn 1".to_string());

                egui::ComboBox::from_id_salt("mon_combo_v3")
                    .selected_text(selected_mon_label)
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for m in &status.screens {
                            let lbl = format!(
                                "Màn {} ({}×{} • {})",
                                m.index + 1,
                                m.width,
                                m.height,
                                if m.primary { "Chính" } else { "Phụ" }
                            );
                            if ui.selectable_label(m.index == status.monitor, lbl).clicked() {
                                self.cfg.monitor_index = m.index;
                                self.engine.set_monitor(m.index);
                                self.save_cfg();
                                self.set_log(format!("Đã chuyển sang phát Màn {}.", m.index + 1));
                            }
                        }
                    });

                // Quick 1-click Virtual Monitor 3 ON / OFF control (zero UAC!)
                if let Some(vstate) = self.vdd_display_state {
                    ui.add_space(10.0);
                    egui::Frame::NONE
                        .fill(pal.well)
                        .corner_radius(10.0)
                        .stroke(egui::Stroke::new(1.0_f32, pal.border))
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let low_res = vstate.attached
                                    && (vstate.width < 1600 || vstate.height < 1200);
                                let (st_txt, st_col) = if vstate.attached {
                                    (
                                        format!(
                                            "Màn ảo: {}×{} • {}Hz",
                                            vstate.width, vstate.height, vstate.hz
                                        ),
                                        if low_res {
                                            egui::Color32::from_rgb(245, 158, 11)
                                        } else {
                                            pal.ok
                                        },
                                    )
                                } else {
                                    ("Màn 3 ảo: Đã tắt (laptop gọn 2 màn)".to_string(), pal.ink_2)
                                };
                                ui.label(egui::RichText::new(st_txt).size(11.6).strong().color(st_col));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if vstate.attached {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new("Tắt Màn 3 ảo")
                                                        .size(11.5)
                                                        .strong()
                                                        .color(pal.danger),
                                                )
                                                .fill(pal.surface)
                                                .stroke(egui::Stroke::new(1.0_f32, pal.border))
                                                .corner_radius(8.0),
                                            )
                                            .on_hover_text("Ngắt Màn 3 khỏi Windows ngay lập tức (không cần quyền Admin)")
                                            .clicked()
                                        {
                                            self.detach_vdd_now();
                                        }
                                        if low_res
                                            && ui
                                                .add(
                                                    egui::Button::new(
                                                        egui::RichText::new("Đặt 2048×1536")
                                                            .size(11.2)
                                                            .strong()
                                                            .color(egui::Color32::from_rgb(17, 18, 20)),
                                                    )
                                                    .fill(egui::Color32::from_rgb(245, 158, 11))
                                                    .corner_radius(8.0),
                                                )
                                                .on_hover_text("Nâng ngay Màn ảo về chuẩn Retina 2048×1536 @ 60Hz")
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
                                                    self.set_log(msg);
                                                }
                                                Err(e) => self.set_log(e),
                                            }
                                        }
                                    } else if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new("Bật Màn 3 ảo")
                                                    .size(11.5)
                                                    .strong()
                                                    .color(pal.accent_ink),
                                            )
                                            .fill(pal.accent)
                                            .corner_radius(8.0),
                                        )
                                        .on_hover_text("Bật lại Màn 3 ảo 2048×1536 @ 60Hz và tự chọn phát sang iPad")
                                        .clicked()
                                    {
                                        self.attach_vdd_now();
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            if ui
                                .checkbox(
                                    &mut self.cfg.auto_toggle_vdd_with_app,
                                    egui::RichText::new("Tự bật Màn 3 khi mở app & tự tắt khi Thoát hẳn")
                                        .size(11.3)
                                        .color(pal.ink_2),
                                )
                                .changed()
                            {
                                self.save_cfg();
                            }
                        });
                }

                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new("Hiệu năng USB Video (Chống tụt FPS 2 màn chính)")
                        .size(13.0)
                        .strong()
                        .color(pal.ink),
                );
                ui.add_space(5.0);
                let cur_prof_label = USB_PROFILE_ITEMS
                    .iter()
                    .find(|(k, _)| *k == self.cfg.usb_video_profile)
                    .map(|(_, v)| *v)
                    .unwrap_or(USB_PROFILE_ITEMS[0].1);

                egui::ComboBox::from_id_salt("usb_prof_combo_v5")
                    .selected_text(cur_prof_label)
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for &(k, lbl) in &USB_PROFILE_ITEMS {
                            if ui
                                .selectable_label(self.cfg.usb_video_profile == k, lbl)
                                .clicked()
                            {
                                self.cfg.usb_video_profile = k.to_string();
                                self.engine.set_usb_video_profile(k.to_string());
                                self.save_cfg();
                                self.set_log(format!("Đã chuyển USB Video sang: {}", lbl));
                            }
                        }
                    });

                ui.add_space(10.0);
                ui.label(egui::RichText::new("Chất lượng Web / Wi-Fi (Dự phòng)").size(12.2).color(pal.ink_2));
                ui.add_space(4.0);
                let cur_q_label = QUALITY_ITEMS
                    .iter()
                    .find(|(k, _)| *k == self.cfg.quality)
                    .map(|(_, v)| *v)
                    .unwrap_or(QUALITY_ITEMS[0].1);

                egui::ComboBox::from_id_salt("qual_combo_v3")
                    .selected_text(cur_q_label)
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for &(k, lbl) in &QUALITY_ITEMS {
                            if ui.selectable_label(self.cfg.quality == k, lbl).clicked() {
                                self.cfg.quality = k.to_string();
                                self.engine.set_quality(k.to_string());
                                self.save_cfg();
                                self.set_log(format!("Đã chọn chế độ Web: {}", lbl));
                            }
                        }
                    });

                ui.add_space(16.0);
                ui.separator();
                ui.add_space(12.0);
                ui.label(egui::RichText::new("Chế độ địa chỉ kết nối").size(13.0).strong().color(pal.ink));
                ui.add_space(8.0);

                let old_mode = self.cfg.mode.clone();
                let mode_choices = [
                    (NetMode::UsbLightning, "Cáp USB (Lightning)"),
                    (NetMode::CloudflareQuick, "Cloudflare nhanh"),
                    (NetMode::LanMdns, "LAN (.local)"),
                    (NetMode::CloudflareToken, "CF Domain cố định"),
                    (NetMode::NgrokStatic, "ngrok Tĩnh"),
                ];
                ui.horizontal_wrapped(|ui| {
                    for (m, lbl) in mode_choices {
                        let active = self.cfg.mode == m;
                        let pill = egui::Button::new(
                            egui::RichText::new(lbl)
                                .size(12.0)
                                .strong()
                                .color(if active { pal.accent_ink } else { pal.ink }),
                        )
                        .fill(if active { pal.accent } else { pal.surface_2 })
                        .corner_radius(9.0)
                        .min_size(egui::vec2(0.0, 30.0));
                        if ui.add(pill).clicked() {
                            self.cfg.mode = m;
                        }
                    }
                });
                if self.cfg.mode != old_mode {
                    self.save_cfg();
                    self.restart_tunnel_if_needed();
                }

                ui.add_space(10.0);
                match self.cfg.mode {
                    NetMode::UsbLightning => {
                        let usb = self.engine.get_usb_status();
                        ui.label(
                            egui::RichText::new(&usb.status_text)
                                .size(12.0)
                                .strong()
                                .color(if usb.connected { pal.ok } else { pal.accent }),
                        );
                        ui.add_space(3.0);
                        ui.label(
                            egui::RichText::new("Truyền trực tiếp qua cáp Type-C to Lightning — không cần Wi-Fi hay Internet (< 2 ms).")
                                .size(11.6)
                                .color(pal.ink_2),
                        );
                    }
                    NetMode::CloudflareToken => {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Domain:").color(pal.ink_2));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.cfg.cf_domain)
                                    .hint_text("https://ipad.tenmien.com")
                                    .desired_width(ui.available_width().max(80.0)),
                            );
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Token:  ").color(pal.ink_2));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Áp dụng").clicked() {
                                    self.save_cfg();
                                    self.restart_tunnel_if_needed();
                                }
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.cfg.cf_token)
                                        .password(true)
                                        .hint_text("eyJhIjo...")
                                        .desired_width(ui.available_width().max(80.0)),
                                );
                            });
                        });
                    }
                    NetMode::NgrokStatic => {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Domain:").color(pal.ink_2));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Áp dụng").clicked() {
                                    self.save_cfg();
                                    self.restart_tunnel_if_needed();
                                }
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.cfg.ngrok_domain)
                                        .hint_text("ten-ban.ngrok-free.app")
                                        .desired_width(ui.available_width().max(80.0)),
                                );
                            });
                        });
                    }
                    NetMode::LanMdns => {
                        ui.label(
                            egui::RichText::new(format!(
                                "IP LAN dự phòng: http://{}:{}",
                                self.lan_ip, self.cfg.port
                            ))
                            .size(12.0)
                            .monospace()
                            .color(pal.accent),
                        );
                    }
                    NetMode::CloudflareQuick => {
                        ui.label(
                            egui::RichText::new("Hoạt động qua mọi mạng Wi-Fi / 4G mà không cần mở cổng router.")
                                .size(11.8)
                                .color(pal.ink_2),
                        );
                    }
                }
                });
            });

            // Right: USB-C to Lightning Live Card OR Elevated QR Pairing Card
            panel_card(pal).show(&mut cols[1], |ui| {
                ui.set_min_height(card_h);
                egui::ScrollArea::vertical()
                    .id_salt("connect_right_scroll")
                    .max_height(card_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                if self.cfg.mode == NetMode::UsbLightning {
                    let usb = self.engine.get_usb_status();
                    let adb = self.engine.get_adb_status();
                    ui.label(
                        egui::RichText::new("Kết nối USB trực tiếp (iOS & Android)")
                            .size(16.5)
                            .strong()
                            .color(pal.ink),
                    );
                    ui.label(
                        egui::RichText::new("Truyền hình H.264 60–120 FPS và Stream Deck thẳng qua dây USB — không cần mạng.")
                            .size(12.0)
                            .color(pal.ink_2),
                    );
                    ui.add_space(14.0);

                    // 3 live diagnostic rows
                    egui::Frame::NONE
                        .fill(pal.well)
                        .corner_radius(13.0)
                        .stroke(egui::Stroke::new(1.0_f32, pal.border))
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {
                            let rows = [
                                (
                                    "Apple Mobile Device Service",
                                    if usb.service_available { "Đang chạy ✓" } else { "Chưa chạy ✕" },
                                    if usb.service_available { pal.ok } else { pal.danger },
                                ),
                                (
                                    "Thiết bị cắm cáp USB",
                                    if usb.devices.is_empty() {
                                        "Chưa phát hiện cáp"
                                    } else {
                                        "Đã nhận iPad / iPhone ✓"
                                    },
                                    if usb.devices.is_empty() { pal.ink_2 } else { pal.ok },
                                ),
                                (
                                    "Đường hầm StreamDesk USB",
                                    if usb.connected {
                                        "Đang truyền (< 2 ms) ✓"
                                    } else {
                                        "Chờ mở app StreamDesk trên iPad"
                                    },
                                    if usb.connected { pal.ok } else { pal.accent },
                                ),
                            ];
                            for (idx, (lbl, val, col)) in rows.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(*lbl).size(12.3).color(pal.ink_2));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(egui::RichText::new(*val).size(12.3).strong().color(*col));
                                    });
                                });
                                if idx < 2 {
                                    ui.add_space(6.0);
                                    ui.separator();
                                    ui.add_space(6.0);
                                }
                            }
                        });

                    ui.add_space(14.0);
                    egui::Frame::NONE
                        .fill(pal.surface_2)
                        .corner_radius(13.0)
                        .stroke(egui::Stroke::new(1.0_f32, pal.border))
                        .inner_margin(egui::Margin::same(13))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new("Cách sử dụng qua dây trên iPad Air 1 (iOS 12.5.8)")
                                    .size(12.8)
                                    .strong()
                                    .color(pal.ink),
                            );
                            ui.add_space(5.0);
                            ui.label(
                                egui::RichText::new("1. Cài file StreamDesk-iOS12.ipa lên iPad bằng Sideloadly (1 lần).\n2. Cắm cáp Type-C to Lightning vào laptop (bấm 'Tin cậy' trên iPad nếu hỏi).\n3. Mở app StreamDesk trên iPad — màn hình 4:4:4 & Stream Deck tự kết nối ngay không cần mã PIN!")
                                    .size(11.6)
                                    .color(pal.ink_2),
                            );
                        });

                    ui.add_space(12.0);
                    let local_ipa = self.root_dir.join("StreamDesk-iOS12.ipa");
                    let ipa_btn_lbl = if local_ipa.exists() {
                        "Mở thư mục chứa StreamDesk-iOS12.ipa"
                    } else {
                        "Tải StreamDesk-iOS12.ipa từ GitHub Releases"
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(ipa_btn_lbl)
                                    .size(12.8)
                                    .strong()
                                    .color(pal.accent_ink),
                            )
                            .fill(pal.accent)
                            .corner_radius(10.0)
                            .min_size(egui::vec2(ui.available_width(), 38.0)),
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
                    // Android USB (ADB Reverse) live card
                    let adb_ready = adb.active_serial.is_some();
                    let adb_unauth = adb.devices.iter().any(|d| d.state == "unauthorized");
                    let adb_border = if adb_ready {
                        pal.ok
                    } else if adb_unauth {
                        pal.accent
                    } else {
                        pal.border
                    };
                    egui::Frame::NONE
                        .fill(pal.well)
                        .corner_radius(13.0)
                        .stroke(egui::Stroke::new(1.0_f32, adb_border))
                        .inner_margin(egui::Margin::same(13))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("Android USB (ADB Reverse)")
                                        .size(13.0)
                                        .strong()
                                        .color(pal.ink),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let (pill_txt, pill_col) = if adb_ready {
                                        ("Sẵn sàng :8585 & :8587 ✓", pal.ok)
                                    } else if adb_unauth {
                                        ("Cần bấm Cho phép USB", pal.accent)
                                    } else if adb.adb_available {
                                        ("ADB sẵn sàng", pal.ink_2)
                                    } else {
                                        ("Chưa thấy ADB", pal.ink_2)
                                    };
                                    ui.label(egui::RichText::new(pill_txt).size(11.6).strong().color(pill_col));
                                });
                            });
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(&adb.status_text)
                                    .size(11.6)
                                    .color(if adb_ready { pal.ok } else { pal.ink_2 }),
                            );
                            if !adb.devices.is_empty() {
                                ui.add_space(4.0);
                                for dev in &adb.devices {
                                    let rev_tag = if dev.reversed { " · ADB :8585/:8587 ✓" } else { "" };
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "• {} ({}) [{}]{}",
                                            dev.model, dev.serial, dev.state, rev_tag
                                        ))
                                        .size(11.3)
                                        .monospace()
                                        .color(if dev.reversed { pal.ink } else { pal.ink_2 }),
                                    );
                                }
                            }
                            ui.add_space(6.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("Tải StreamDesk-Android.apk (GitHub Releases)")
                                            .size(11.8)
                                            .color(pal.ink),
                                    )
                                    .fill(pal.surface_2)
                                    .corner_radius(8.0)
                                    .min_size(egui::vec2(ui.available_width(), 30.0)),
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

                    if let Some(tether_ip) = usb.tether_ip {
                        let tether_url = format!("http://{}:{}/?pin={}", tether_ip, self.cfg.port, self.cfg.pin);
                        ui.add_space(12.0);
                        egui::Frame::NONE
                            .fill(pal.well)
                            .corner_radius(11.0)
                            .stroke(egui::Stroke::new(1.0_f32, pal.ok))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new("Phát hiện USB Tethering (iPhone / iPad có SIM):")
                                        .size(11.8)
                                        .strong()
                                        .color(pal.ok),
                                );
                                ui.label(
                                    egui::RichText::new(&tether_url)
                                        .size(11.5)
                                        .monospace()
                                        .color(pal.ink),
                                );
                                if ui.small_button("Sao chép link USB Safari").clicked() {
                                    ctx.copy_text(tether_url);
                                    self.set_log("Đã sao chép link USB Tethering Safari!");
                                }
                            });
                    }
                    return;
                }

                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new("Quét QR bằng Camera iPad")
                            .size(16.0)
                            .strong()
                            .color(pal.ink),
                    );
                    ui.label(
                        egui::RichText::new("Tự động đăng nhập bằng mã PIN cố định")
                            .size(12.0)
                            .color(pal.ink_2),
                    );
                    ui.add_space(14.0);

                    egui::Frame::NONE
                        .fill(egui::Color32::WHITE)
                        .corner_radius(18.0)
                        .stroke(egui::Stroke::new(1.0_f32, pal.border))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            let qr_sz = (ui.available_width() * 0.56)
                                .min((card_h * 0.46).max(190.0))
                                .clamp(196.0, 290.0);
                            if let Some(tex) = &self.qr_texture {
                                ui.image((tex.id(), egui::vec2(qr_sz, qr_sz)));
                            } else {
                                ui.allocate_ui(egui::vec2(qr_sz, qr_sz), |ui| {
                                    ui.centered_and_justified(|ui| {
                                        ui.label(
                                            egui::RichText::new("Đang tạo mã QR...")
                                                .color(egui::Color32::from_rgb(70, 75, 88)),
                                        );
                                    });
                                });
                            }
                        });
                });

                ui.add_space(16.0);
                // Fixed PIN well
                egui::Frame::NONE
                    .fill(pal.well)
                    .corner_radius(12.0)
                    .stroke(egui::Stroke::new(1.0_f32, pal.border))
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Mã PIN cố định").size(12.5).color(pal.ink_2));
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new(&self.cfg.pin)
                                    .size(22.0)
                                    .strong()
                                    .monospace()
                                    .color(pal.ok),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Tạo PIN mới").clicked() {
                                    let new_pin = generate_pin();
                                    self.cfg.pin = new_pin.clone();
                                    self.engine.set_pin(new_pin);
                                    self.save_cfg();
                                    self.set_log(format!("Đã cập nhật PIN cố định mới: {}", self.cfg.pin));
                                }
                            });
                        });
                    });

                ui.add_space(12.0);
                ui.label(egui::RichText::new("Địa chỉ truy cập kèm PIN").size(12.0).color(pal.ink_2));
                ui.add_space(4.0);
                let mut url_display = if full_url.is_empty() {
                    "Đang khởi tạo link kết nối...".to_string()
                } else {
                    full_url.to_string()
                };
                ui.add(
                    egui::TextEdit::singleline(&mut url_display)
                        .desired_width(ui.available_width())
                        .font(egui::TextStyle::Monospace),
                );

                ui.add_space(8.0);
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Sao chép link kèm mã PIN")
                                .size(13.0)
                                .strong()
                                .color(pal.ink),
                        )
                        .fill(pal.surface_2)
                        .corner_radius(10.0)
                        .min_size(egui::vec2(ui.available_width(), 36.0)),
                    )
                    .clicked()
                    && !full_url.is_empty()
                {
                    ctx.copy_text(full_url.to_string());
                    self.set_log("Đã sao chép link kèm mã PIN vào Clipboard.");
                }
                });
            });
        });
    }

    fn render_themes_tab(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let mobile_pal = palette_by_id(&self.cfg.theme);
        let mut ui_changed = false;

        // Guarantee 4 pinned shortcut slots
        if self.cfg.dashboard.pinned_indices.len() < 4 {
            let defaults = [6usize, 7, 8, 9];
            while self.cfg.dashboard.pinned_indices.len() < 4 {
                self.cfg
                    .dashboard
                    .pinned_indices
                    .push(defaults[self.cfg.dashboard.pinned_indices.len()]);
            }
        }

        let card_h = (ui.available_height() - 38.0).max(340.0);
        ui.columns(2, |cols| {
            // Left: iPad 4:3 Dashboard Customizer (Layouts, Media Artwork, Clock, Pinned Keys, 6 Themes)
            panel_card(pal).show(&mut cols[0], |ui| {
                ui.set_min_height(card_h);
                ui.label(
                    egui::RichText::new("Tùy biến Dashboard iPad 4:3")
                        .size(16.5)
                        .strong()
                        .color(pal.ink),
                );
                ui.label(
                    egui::RichText::new("Chỉnh bố cục màn ngang, ảnh nền video, phím ghim & màu — đồng bộ tức thì.")
                        .size(11.6)
                        .color(pal.ink_2),
                );
                ui.add_space(10.0);

                egui::ScrollArea::vertical()
                    .id_salt("ipad_customizer_scroll")
                    .max_height((card_h - 56.0).max(200.0))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // 1. 3 Visual iPad 4:3 Layout Cards
                        ui.label(
                            egui::RichText::new("1. Bố cục màn hình ngang iPad")
                                .size(12.5)
                                .strong()
                                .color(pal.ink),
                        );
                        ui.add_space(6.0);
                        let avail_w = ui.available_width();
                        let card_w = ((avail_w - 14.0) / 3.0).max(90.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 7.0;
                            for (lid, lname, lsub) in DASH_LAYOUTS {
                                let sel = self.cfg.dashboard.layout == lid;
                                let (rect, resp) = ui.allocate_exact_size(
                                    egui::vec2(card_w, 82.0),
                                    egui::Sense::click(),
                                );
                                let p = ui.painter();
                                p.rect_filled(
                                    rect,
                                    10.0,
                                    if sel { pal.surface_2 } else { pal.well },
                                );
                                p.rect_stroke(
                                    rect,
                                    10.0,
                                    egui::Stroke::new(
                                        if sel { 2.0_f32 } else { 1.0_f32 },
                                        if sel { pal.accent } else { pal.border },
                                    ),
                                    egui::StrokeKind::Inside,
                                );

                                // Mini 4:3 wireframe diagram inside card
                                let wf = egui::Rect::from_min_size(
                                    egui::pos2(rect.min.x + 8.0, rect.min.y + 7.0),
                                    egui::vec2(rect.width() - 16.0, 38.0),
                                );
                                p.rect_filled(wf, 4.0, pal.bg);
                                let ac_fill = if sel { pal.accent } else { pal.ink_2 };
                                match lid {
                                    "media_focus" => {
                                        p.rect_filled(
                                            egui::Rect::from_min_size(
                                                wf.min + egui::vec2(2.0, 2.0),
                                                egui::vec2(wf.width() - 4.0, 22.0),
                                            ),
                                            3.0,
                                            ac_fill,
                                        );
                                        p.rect_filled(
                                            egui::Rect::from_min_size(
                                                egui::pos2(wf.min.x + 2.0, wf.min.y + 26.0),
                                                egui::vec2(wf.width() - 4.0, 10.0),
                                            ),
                                            2.5,
                                            pal.surface_2,
                                        );
                                    }
                                    "command" => {
                                        let left_w = (wf.width() - 6.0) * 0.38;
                                        p.rect_filled(
                                            egui::Rect::from_min_size(
                                                wf.min + egui::vec2(2.0, 2.0),
                                                egui::vec2(left_w, 16.0),
                                            ),
                                            2.5,
                                            pal.surface_2,
                                        );
                                        p.rect_filled(
                                            egui::Rect::from_min_size(
                                                egui::pos2(wf.min.x + left_w + 4.0, wf.min.y + 2.0),
                                                egui::vec2(wf.width() - left_w - 6.0, 16.0),
                                            ),
                                            2.5,
                                            ac_fill,
                                        );
                                        // 2x4 tiny dots for 8 keys
                                        let kw = (wf.width() - 10.0) / 4.0;
                                        for r in 0..2 {
                                            for c in 0..4 {
                                                p.rect_filled(
                                                    egui::Rect::from_min_size(
                                                        egui::pos2(
                                                            wf.min.x + 2.0 + c as f32 * (kw + 2.0),
                                                            wf.min.y + 20.0 + r as f32 * 8.5,
                                                        ),
                                                        egui::vec2(kw, 6.5),
                                                    ),
                                                    2.0,
                                                    pal.surface_2,
                                                );
                                            }
                                        }
                                    }
                                    _ => {
                                        let left_w = (wf.width() - 6.0) * 0.40;
                                        p.rect_filled(
                                            egui::Rect::from_min_size(
                                                wf.min + egui::vec2(2.0, 2.0),
                                                egui::vec2(left_w, 11.0),
                                            ),
                                            2.0,
                                            pal.surface_2,
                                        );
                                        p.rect_filled(
                                            egui::Rect::from_min_size(
                                                egui::pos2(wf.min.x + 2.0, wf.min.y + 15.0),
                                                egui::vec2(left_w, 13.0),
                                            ),
                                            2.0,
                                            pal.surface_2,
                                        );
                                        p.rect_filled(
                                            egui::Rect::from_min_size(
                                                egui::pos2(wf.min.x + left_w + 4.0, wf.min.y + 2.0),
                                                egui::vec2(wf.width() - left_w - 6.0, 26.0),
                                            ),
                                            3.0,
                                            ac_fill,
                                        );
                                        p.rect_filled(
                                            egui::Rect::from_min_size(
                                                egui::pos2(wf.min.x + 2.0, wf.min.y + 30.0),
                                                egui::vec2(wf.width() - 4.0, 6.0),
                                            ),
                                            2.0,
                                            pal.surface_2,
                                        );
                                    }
                                }

                                p.text(
                                    egui::pos2(rect.center().x, rect.min.y + 56.0),
                                    egui::Align2::CENTER_CENTER,
                                    lname,
                                    egui::FontId::proportional(11.3),
                                    if sel { pal.ink } else { pal.ink_2 },
                                );
                                p.text(
                                    egui::pos2(rect.center().x, rect.min.y + 70.0),
                                    egui::Align2::CENTER_CENTER,
                                    lsub,
                                    egui::FontId::proportional(9.4),
                                    pal.ink_2,
                                );

                                if resp.clicked() && self.cfg.dashboard.layout != lid {
                                    self.cfg.dashboard.layout = lid.to_string();
                                    ui_changed = true;
                                    self.set_log(format!("Đã đổi bố cục iPad sang '{}'.", lname));
                                }
                            }
                        });

                        ui.add_space(12.0);
                        // 2. Media & Widget Toggles + Clock Style
                        ui.label(
                            egui::RichText::new("2. Trình phát Video & Đồng hồ")
                                .size(12.5)
                                .strong()
                                .color(pal.ink),
                        );
                        ui.add_space(5.0);
                        if ui
                            .checkbox(
                                &mut self.cfg.dashboard.show_media_backdrop,
                                egui::RichText::new("Lấy ảnh nền mờ từ video / nhạc đang phát")
                                    .size(11.8)
                                    .color(pal.ink),
                            )
                            .changed()
                        {
                            ui_changed = true;
                        }
                        if ui
                            .checkbox(
                                &mut self.cfg.dashboard.show_media_timeline,
                                egui::RichText::new("Hiện thanh tiến trình tua chạm & nút ±10s")
                                    .size(11.8)
                                    .color(pal.ink),
                            )
                            .changed()
                        {
                            ui_changed = true;
                        }
                        if self.cfg.dashboard.layout != "command"
                            && ui
                                .checkbox(
                                    &mut self.cfg.dashboard.show_quick_dock,
                                    egui::RichText::new("Hiện thanh Dock âm lượng & 4 phím ghim đáy")
                                        .size(11.8)
                                        .color(pal.ink),
                                )
                                .changed()
                        {
                            ui_changed = true;
                        }

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Đồng hồ:").size(11.6).color(pal.ink_2));
                            for (ck, clbl) in CLOCK_STYLES {
                                let active = self.cfg.dashboard.clock_style == ck;
                                let b = egui::Button::new(
                                    egui::RichText::new(clbl)
                                        .size(11.2)
                                        .color(if active { pal.accent_ink } else { pal.ink }),
                                )
                                .fill(if active { pal.accent } else { pal.surface_2 })
                                .corner_radius(7.0);
                                if ui.add(b).clicked() && !active {
                                    self.cfg.dashboard.clock_style = ck.to_string();
                                    ui_changed = true;
                                }
                            }
                        });

                        ui.add_space(12.0);
                        // 3. 4 Pinned Quick Shortcuts Selector (2x2 ComboBox grid)
                        ui.label(
                            egui::RichText::new("3. 4 phím ghim nhanh trên Dashboard")
                                .size(12.5)
                                .strong()
                                .color(pal.ink),
                        );
                        ui.add_space(5.0);
                        let combo_w = ((ui.available_width() - 8.0) * 0.5).max(110.0);
                        for row in 0..2 {
                            ui.horizontal(|ui| {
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
                                    egui::ComboBox::from_id_salt(format!("pin_slot_{}", slot))
                                        .selected_text(cur_lbl)
                                        .width(combo_w)
                                        .show_ui(ui, |ui| {
                                            for (bi, btn) in self.cfg.deck_buttons.iter().enumerate()
                                            {
                                                let txt = format!("#{} {}", bi + 1, btn.label);
                                                if ui.selectable_label(cur_idx == bi, txt).clicked()
                                                {
                                                    self.cfg.dashboard.pinned_indices[slot] = bi;
                                                    ui_changed = true;
                                                }
                                            }
                                        });
                                }
                            });
                            ui.add_space(4.0);
                        }

                        ui.add_space(10.0);
                        // 4. Compact 2x3 Theme Swatch Grid
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("4. Bảng màu chủ đề")
                                    .size(12.5)
                                    .strong()
                                    .color(pal.ink),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .checkbox(
                                            &mut self.cfg.sync_desktop_theme,
                                            egui::RichText::new("Đồng bộ app PC")
                                                .size(11.3)
                                                .color(pal.ink_2),
                                        )
                                        .changed()
                                    {
                                        self.save_cfg();
                                    }
                                },
                            );
                        });
                        ui.add_space(6.0);

                        let sw_w = ((ui.available_width() - 8.0) * 0.5).max(120.0);
                        for row in 0..3 {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                for col in 0..2 {
                                    let theme = THEMES[row * 2 + col];
                                    let is_sel = self.cfg.theme == theme.id;
                                    let (rect, resp) = ui.allocate_exact_size(
                                        egui::vec2(sw_w, 40.0),
                                        egui::Sense::click(),
                                    );
                                    let p = ui.painter();
                                    p.rect_filled(
                                        rect,
                                        9.0,
                                        if is_sel { pal.surface_2 } else { pal.well },
                                    );
                                    p.rect_stroke(
                                        rect,
                                        9.0,
                                        egui::Stroke::new(
                                            if is_sel { 2.0_f32 } else { 1.0_f32 },
                                            if is_sel { pal.accent } else { pal.border },
                                        ),
                                        egui::StrokeKind::Inside,
                                    );
                                    // Swatch chip
                                    let chip = egui::Rect::from_min_size(
                                        egui::pos2(rect.min.x + 7.0, rect.min.y + 7.0),
                                        egui::vec2(32.0, 26.0),
                                    );
                                    p.rect_filled(chip, 5.0, theme.bg);
                                    p.rect_filled(
                                        egui::Rect::from_min_size(
                                            chip.min + egui::vec2(4.0, 4.0),
                                            egui::vec2(10.0, 18.0),
                                        ),
                                        2.5,
                                        theme.surface,
                                    );
                                    p.rect_filled(
                                        egui::Rect::from_min_size(
                                            chip.min + egui::vec2(17.0, 4.0),
                                            egui::vec2(11.0, 8.0),
                                        ),
                                        2.5,
                                        theme.accent,
                                    );
                                    p.rect_filled(
                                        egui::Rect::from_min_size(
                                            chip.min + egui::vec2(17.0, 14.0),
                                            egui::vec2(11.0, 8.0),
                                        ),
                                        2.5,
                                        theme.ok,
                                    );

                                    p.text(
                                        egui::pos2(chip.max.x + 8.0, rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        theme.name,
                                        egui::FontId::proportional(11.6),
                                        if is_sel { pal.ink } else { pal.ink_2 },
                                    );

                                    if resp
                                        .on_hover_text(theme.subtitle)
                                        .clicked()
                                        && self.cfg.theme != theme.id
                                    {
                                        self.cfg.theme = theme.id.to_string();
                                        ui_changed = true;
                                        self.set_log(format!(
                                            "Đã đổi giao diện iPad sang '{}'.",
                                            theme.name
                                        ));
                                    }
                                }
                            });
                            ui.add_space(6.0);
                        }
                    });
            });

            // Right: Exact 4:3 Landscape iPad Live Preview (with REAL live video artwork texture!)
            panel_card(pal).show(&mut cols[1], |ui| {
                ui.set_min_height(card_h);
                let layout_name = DASH_LAYOUTS
                    .iter()
                    .find(|(id, _, _)| *id == self.cfg.dashboard.layout)
                    .map(|(_, n, _)| *n)
                    .unwrap_or("Studio 4:3");

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("Xem trước iPad 4:3 (Thời gian thực)")
                                .size(15.5)
                                .strong()
                                .color(pal.ink),
                        );
                        ui.label(
                            egui::RichText::new(format!("{} • {}", layout_name, mobile_pal.name))
                                .size(11.6)
                                .color(pal.ink_2),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let p1 = egui::Button::new(
                            egui::RichText::new("16 Phím")
                                .size(11.3)
                                .color(if self.preview_page == 1 { pal.accent_ink } else { pal.ink }),
                        )
                        .fill(if self.preview_page == 1 { pal.accent } else { pal.surface_2 })
                        .corner_radius(8.0);
                        if ui.add(p1).clicked() {
                            self.preview_page = 1;
                        }
                        let p0 = egui::Button::new(
                            egui::RichText::new("Dashboard")
                                .size(11.3)
                                .color(if self.preview_page == 0 { pal.accent_ink } else { pal.ink }),
                        )
                        .fill(if self.preview_page == 0 { pal.accent } else { pal.surface_2 })
                        .corner_radius(8.0);
                        if ui.add(p0).clicked() {
                            self.preview_page = 0;
                        }
                    });
                });

                ui.add_space(12.0);
                let tele = self.engine.get_telemetry();
                let avail_w = ui.available_width();
                let max_h = (card_h - 148.0).max(220.0);
                let preview_w = avail_w.min(max_h * 4.0 / 3.0).max(260.0).min(avail_w);
                let preview_h = preview_w * 0.75;
                let outer_rect = ui
                    .horizontal(|ui| {
                        let pad_x = ((avail_w - preview_w) * 0.5).max(0.0);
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

                let p = ui.painter();
                // Hardware 4:3 iPad Frame
                p.rect_filled(outer_rect, 18.0, egui::Color32::from_rgb(16, 17, 20));
                p.rect_stroke(
                    outer_rect,
                    18.0,
                    egui::Stroke::new(2.0_f32, pal.border),
                    egui::StrokeKind::Inside,
                );
                let scr = outer_rect.shrink(9.0);
                p.rect_filled(scr, 11.0, mobile_pal.bg);

                // Top Studio Header inside iPad mockup
                p.circle_filled(
                    egui::pos2(scr.min.x + 12.0, scr.min.y + 12.0),
                    3.2,
                    mobile_pal.accent,
                );
                p.text(
                    egui::pos2(scr.min.x + 20.0, scr.min.y + 12.0),
                    egui::Align2::LEFT_CENTER,
                    "StreamDesk Studio",
                    egui::FontId::proportional(10.0),
                    mobile_pal.ink,
                );
                p.text(
                    egui::pos2(scr.max.x - 10.0, scr.min.y + 12.0),
                    egui::Align2::RIGHT_CENTER,
                    &tele.hostname,
                    egui::FontId::proportional(8.8),
                    mobile_pal.ink_2,
                );

                let content = egui::Rect::from_min_max(
                    egui::pos2(scr.min.x + 8.0, scr.min.y + 24.0),
                    egui::pos2(scr.max.x - 8.0, scr.max.y - 15.0),
                );

                let paint_media_hero = |p: &egui::Painter,
                                        rect: egui::Rect,
                                        compact: bool,
                                        wide: bool| {
                    p.rect_filled(rect, 9.0, mobile_pal.surface);
                    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                    let has_bg =
                        self.cfg.dashboard.show_media_backdrop && self.media_thumb_tex.is_some();
                    if let Some(tex) = &self.media_thumb_tex {
                        if self.cfg.dashboard.show_media_backdrop {
                            p.image(
                                tex.id(),
                                rect.shrink(1.0),
                                uv,
                                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 115),
                            );
                            p.rect_filled(
                                rect.shrink(1.0),
                                8.0,
                                egui::Color32::from_rgba_unmultiplied(10, 12, 16, 150),
                            );
                        }
                    }
                    p.rect_stroke(
                        rect,
                        9.0,
                        egui::Stroke::new(
                            1.0_f32,
                            if has_bg {
                                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 55)
                            } else {
                                mobile_pal.border
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );

                    let fg_ink = if has_bg {
                        egui::Color32::WHITE
                    } else {
                        mobile_pal.ink
                    };
                    let fg_sub = if has_bg {
                        egui::Color32::from_rgba_unmultiplied(235, 240, 248, 210)
                    } else {
                        mobile_pal.ink_2
                    };
                    let pad = 8.0;
                    let sc = (rect.width() / 220.0).clamp(0.9, 1.75);
                    let base_w = if wide {
                        78.0
                    } else if compact {
                        44.0
                    } else {
                        54.0
                    };
                    let base_h = if wide {
                        48.0
                    } else if compact {
                        32.0
                    } else {
                        38.0
                    };
                    let art_h = (base_h * sc).min((rect.height() * 0.44).max(28.0));
                    let art_w = (base_w * (art_h / base_h)).min(rect.width() * 0.42);
                    let art_rect = egui::Rect::from_min_size(
                        egui::pos2(rect.min.x + pad, rect.min.y + pad + 12.0),
                        egui::vec2(art_w, art_h),
                    );

                    p.text(
                        egui::pos2(rect.min.x + pad, rect.min.y + 6.0),
                        egui::Align2::LEFT_TOP,
                        if tele.media.app.is_empty() {
                            "Trình phát Media"
                        } else {
                            &tele.media.app
                        },
                        egui::FontId::proportional(8.2),
                        fg_sub,
                    );

                    if let Some(tex) = &self.media_thumb_tex {
                        p.image(tex.id(), art_rect, uv, egui::Color32::WHITE);
                        p.rect_stroke(
                            art_rect,
                            5.0,
                            egui::Stroke::new(1.0_f32, egui::Color32::from_white_alpha(65)),
                            egui::StrokeKind::Inside,
                        );
                    } else {
                        p.rect_filled(art_rect, 5.0, mobile_pal.well);
                        p.text(
                            art_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "▶",
                            egui::FontId::proportional(13.0),
                            mobile_pal.accent,
                        );
                    }

                    let title_x = art_rect.max.x + 8.0;
                    let max_chars = if wide { 30 } else { 18 };
                    let track_title = if tele.media.title.is_empty() {
                        "Ảnh nền tự đồng bộ"
                    } else {
                        &tele.media.title
                    };
                    p.text(
                        egui::pos2(title_x, art_rect.min.y + 3.0),
                        egui::Align2::LEFT_TOP,
                        truncate_chars(track_title, max_chars),
                        egui::FontId::proportional(if wide { 11.5 } else { 9.8 }),
                        fg_ink,
                    );
                    let artist_txt = if tele.media.artist.is_empty() {
                        "YouTube / Spotify"
                    } else {
                        &tele.media.artist
                    };
                    p.text(
                        egui::pos2(title_x, art_rect.min.y + (if wide { 19.0 } else { 16.0 })),
                        egui::Align2::LEFT_TOP,
                        truncate_chars(artist_txt, max_chars + 4),
                        egui::FontId::proportional(8.3),
                        fg_sub,
                    );

                    // Optional Timeline
                    let ctrl_h = if compact { 18.0 } else { 22.0 };
                    let ctrl_y = rect.max.y - ctrl_h - 7.0;
                    if self.cfg.dashboard.show_media_timeline {
                        let tl_y = ctrl_y - 9.0;
                        let tl_rect = egui::Rect::from_min_size(
                            egui::pos2(rect.min.x + pad, tl_y),
                            egui::vec2(rect.width() - pad * 2.0, 3.5),
                        );
                        p.rect_filled(
                            tl_rect,
                            2.0,
                            if has_bg {
                                egui::Color32::from_white_alpha(60)
                            } else {
                                mobile_pal.well
                            },
                        );
                        let frac = if tele.media.dur_secs > 0 {
                            (tele.media.pos_secs as f32 / tele.media.dur_secs as f32)
                                .clamp(0.05, 1.0)
                        } else {
                            0.35
                        };
                        p.rect_filled(
                            egui::Rect::from_min_size(
                                tl_rect.min,
                                egui::vec2(tl_rect.width() * frac, 3.5),
                            ),
                            2.0,
                            mobile_pal.accent,
                        );
                    }

                    // 5 Pro Transport Buttons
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
                        } else if has_bg {
                            egui::Color32::from_white_alpha(36)
                        } else {
                            mobile_pal.surface_2
                        };
                        p.rect_filled(br, 5.0, fill);
                        p.text(
                            br.center(),
                            egui::Align2::CENTER_CENTER,
                            *bl,
                            egui::FontId::proportional(8.2),
                            if is_mid { mobile_pal.accent_ink } else { fg_ink },
                        );
                    }
                };

                if self.preview_page == 0 {
                    let gap = 6.0;
                    let layout = self.cfg.dashboard.layout.as_str();
                    let metrics = [
                        ("CPU", format!("{}%", tele.cpu_percent), tele.cpu_percent as f32 / 100.0, mobile_pal.accent),
                        ("RAM", format!("{}%", tele.ram_percent), tele.ram_percent as f32 / 100.0, mobile_pal.accent),
                        ("GPU", format!("{}%", tele.gpu_percent), tele.gpu_percent as f32 / 100.0, mobile_pal.accent),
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
                        let media_rect = egui::Rect::from_min_size(
                            content.min,
                            egui::vec2(content.width(), media_h.max(90.0)),
                        );
                        paint_media_hero(p, media_rect, false, true);

                        let tele_rect = egui::Rect::from_min_size(
                            egui::pos2(content.min.x, media_rect.max.y + gap),
                            egui::vec2(content.width(), tele_h),
                        );
                        p.rect_filled(tele_rect, 8.0, mobile_pal.surface);
                        let tw = (tele_rect.width() - 10.0 - 15.0) / 4.0;
                        for (mi, (ml, mv, mf, mc)) in metrics.iter().enumerate() {
                            let tr = egui::Rect::from_min_size(
                                egui::pos2(tele_rect.min.x + 5.0 + mi as f32 * (tw + 5.0), tele_rect.min.y + 5.0),
                                egui::vec2(tw, tele_h - 10.0),
                            );
                            p.rect_filled(tr, 5.0, mobile_pal.well);
                            p.text(
                                egui::pos2(tr.min.x + 5.0, tr.min.y + 4.0),
                                egui::Align2::LEFT_TOP,
                                *ml,
                                egui::FontId::proportional(7.5),
                                mobile_pal.ink_2,
                            );
                            p.text(
                                egui::pos2(tr.max.x - 5.0, tr.min.y + 4.0),
                                egui::Align2::RIGHT_TOP,
                                mv,
                                egui::FontId::proportional(8.8),
                                mobile_pal.ink,
                            );
                            let bar = egui::Rect::from_min_size(
                                egui::pos2(tr.min.x + 5.0, tr.max.y - 7.0),
                                egui::vec2((tr.width() - 10.0) * mf.clamp(0.1, 1.0), 3.0),
                            );
                            p.rect_filled(bar, 1.5, *mc);
                        }
                        if dock_h > 0.0 {
                            let dock_rect = egui::Rect::from_min_max(
                                egui::pos2(content.min.x, tele_rect.max.y + gap),
                                content.max,
                            );
                            p.rect_filled(dock_rect, 7.0, mobile_pal.surface);
                            p.text(
                                dock_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "Âm lượng  |  4 Phím ghim nhanh",
                                egui::FontId::proportional(8.5),
                                mobile_pal.ink_2,
                            );
                        }
                    } else if layout == "command" {
                        let top_h = content.height() * 0.50;
                        let left_w = (content.width() - gap) * 0.38;
                        let clk_rect = egui::Rect::from_min_size(
                            content.min,
                            egui::vec2(left_w, top_h),
                        );
                        p.rect_filled(clk_rect, 8.0, mobile_pal.surface);
                        p.text(
                            egui::pos2(clk_rect.min.x + 8.0, clk_rect.min.y + 8.0),
                            egui::Align2::LEFT_TOP,
                            "17:30",
                            egui::FontId::proportional(20.0),
                            mobile_pal.ink,
                        );
                        p.text(
                            egui::pos2(clk_rect.min.x + 8.0, clk_rect.min.y + 34.0),
                            egui::Align2::LEFT_TOP,
                            format!("CPU {}% • GPU {}%", tele.cpu_percent, tele.gpu_percent),
                            egui::FontId::proportional(8.2),
                            mobile_pal.ink_2,
                        );
                        p.text(
                            egui::pos2(clk_rect.min.x + 8.0, clk_rect.min.y + 48.0),
                            egui::Align2::LEFT_TOP,
                            format!("RAM {}% • Pin {}%", tele.ram_percent, tele.battery_percent.unwrap_or(100)),
                            egui::FontId::proportional(8.2),
                            mobile_pal.ok,
                        );

                        let media_rect = egui::Rect::from_min_max(
                            egui::pos2(clk_rect.max.x + gap, content.min.y),
                            egui::pos2(content.max.x, content.min.y + top_h),
                        );
                        paint_media_hero(p, media_rect, true, false);

                        let cmd_rect = egui::Rect::from_min_max(
                            egui::pos2(content.min.x, content.min.y + top_h + gap),
                            content.max,
                        );
                        p.rect_filled(cmd_rect, 9.0, mobile_pal.surface);
                        let inner = cmd_rect.shrink(6.0);
                        let kw = (inner.width() - 12.0) / 4.0;
                        let kh = (inner.height() - 5.0) / 2.0;
                        for r in 0..2 {
                            for c in 0..4 {
                                let slot = r * 4 + c;
                                let bi = self
                                    .cfg
                                    .dashboard
                                    .pinned_indices
                                    .get(slot)
                                    .copied()
                                    .unwrap_or(slot)
                                    .min(15);
                                let btn = &self.cfg.deck_buttons[bi];
                                let kr = egui::Rect::from_min_size(
                                    egui::pos2(inner.min.x + c as f32 * (kw + 4.0), inner.min.y + r as f32 * (kh + 5.0)),
                                    egui::vec2(kw, kh),
                                );
                                p.rect_filled(kr, 6.0, mobile_pal.surface_2);
                                p.circle_filled(
                                    egui::pos2(kr.min.x + 10.0, kr.center().y),
                                    3.8,
                                    accent_color(&btn.accent, &mobile_pal),
                                );
                                p.text(
                                    egui::pos2(kr.min.x + 18.0, kr.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    truncate_chars(&btn.label, 8),
                                    egui::FontId::proportional(8.2),
                                    mobile_pal.ink,
                                );
                            }
                        }
                    } else {
                        // Default: Studio 4:3 (Left 40% Clock+2x2 Tele | Right 60% Cinematic Media | Bottom Dock)
                        let dock_h = if self.cfg.dashboard.show_quick_dock { 28.0 } else { 0.0 };
                        let main_h = content.height() - dock_h - (if dock_h > 0.0 { gap } else { 0.0 });
                        let left_w = (content.width() - gap) * 0.40;

                        let clk_rect = egui::Rect::from_min_size(
                            content.min,
                            egui::vec2(left_w, main_h * 0.42),
                        );
                        let tele_rect = egui::Rect::from_min_max(
                            egui::pos2(content.min.x, clk_rect.max.y + gap),
                            egui::pos2(content.min.x + left_w, content.min.y + main_h),
                        );
                        let media_rect = egui::Rect::from_min_max(
                            egui::pos2(clk_rect.max.x + gap, content.min.y),
                            egui::pos2(content.max.x, content.min.y + main_h),
                        );

                        p.rect_filled(clk_rect, 9.0, mobile_pal.surface);
                        p.rect_stroke(clk_rect, 9.0, egui::Stroke::new(1.0_f32, mobile_pal.border), egui::StrokeKind::Inside);
                        p.text(
                            egui::pos2(clk_rect.min.x + 9.0, clk_rect.min.y + 8.0),
                            egui::Align2::LEFT_TOP,
                            if self.cfg.dashboard.clock_style == "12h" { "05:30 PM" } else { "17:30" },
                            egui::FontId::proportional(if self.cfg.dashboard.clock_style == "12h" { 17.0 } else { 22.0 }),
                            mobile_pal.ink,
                        );
                        p.text(
                            egui::pos2(clk_rect.min.x + 9.0, clk_rect.min.y + 36.0),
                            egui::Align2::LEFT_TOP,
                            "Thứ Hai, 30 tháng 11",
                            egui::FontId::proportional(8.4),
                            mobile_pal.ink_2,
                        );

                        // 2x2 Telemetry Bento
                        p.rect_filled(tele_rect, 9.0, mobile_pal.surface);
                        p.rect_stroke(tele_rect, 9.0, egui::Stroke::new(1.0_f32, mobile_pal.border), egui::StrokeKind::Inside);
                        let ti = tele_rect.shrink(6.0);
                        let tw = (ti.width() - 4.0) * 0.5;
                        let th = (ti.height() - 4.0) * 0.5;
                        for (mi, (ml, mv, mf, mc)) in metrics.iter().enumerate() {
                            let r = mi / 2;
                            let c = mi % 2;
                            let cell = egui::Rect::from_min_size(
                                egui::pos2(ti.min.x + c as f32 * (tw + 4.0), ti.min.y + r as f32 * (th + 4.0)),
                                egui::vec2(tw, th),
                            );
                            p.rect_filled(cell, 5.0, mobile_pal.well);
                            p.text(
                                egui::pos2(cell.min.x + 5.0, cell.min.y + 4.0),
                                egui::Align2::LEFT_TOP,
                                *ml,
                                egui::FontId::proportional(7.5),
                                mobile_pal.ink_2,
                            );
                            p.text(
                                egui::pos2(cell.min.x + 5.0, cell.min.y + 15.0),
                                egui::Align2::LEFT_TOP,
                                mv,
                                egui::FontId::proportional(10.5),
                                mobile_pal.ink,
                            );
                            p.rect_filled(
                                egui::Rect::from_min_size(
                                    egui::pos2(cell.min.x + 5.0, cell.max.y - 6.0),
                                    egui::vec2((cell.width() - 10.0) * mf.clamp(0.1, 1.0), 3.0),
                                ),
                                1.5,
                                *mc,
                            );
                        }

                        paint_media_hero(p, media_rect, false, false);

                        if dock_h > 0.0 {
                            let dock_rect = egui::Rect::from_min_max(
                                egui::pos2(content.min.x, content.min.y + main_h + gap),
                                content.max,
                            );
                            p.rect_filled(dock_rect, 8.0, mobile_pal.surface);
                            p.rect_stroke(dock_rect, 8.0, egui::Stroke::new(1.0_f32, mobile_pal.border), egui::StrokeKind::Inside);
                            let pin_labels: Vec<String> = self
                                .cfg
                                .dashboard
                                .pinned_indices
                                .iter()
                                .take(4)
                                .map(|&i| truncate_chars(&self.cfg.deck_buttons[i.min(15)].label, 8))
                                .collect();
                            p.text(
                                dock_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                format!("🔊 Âm lượng  |  {}", pin_labels.join(" · ")),
                                egui::FontId::proportional(8.3),
                                mobile_pal.ink_2,
                            );
                        }
                    }
                } else {
                    // Page 2: 4x4 Stream Deck grid preview
                    p.rect_filled(content, 10.0, mobile_pal.surface);
                    let inner = content.shrink(6.0);
                    let cell_w = (inner.width() - 3.0 * 5.0) / 4.0;
                    let cell_h = (inner.height() - 3.0 * 5.0) / 4.0;
                    for r in 0..4 {
                        for c in 0..4 {
                            let idx = r * 4 + c;
                            let btn = &self.cfg.deck_buttons[idx];
                            let cr = egui::Rect::from_min_size(
                                egui::pos2(
                                    inner.min.x + c as f32 * (cell_w + 5.0),
                                    inner.min.y + r as f32 * (cell_h + 5.0),
                                ),
                                egui::vec2(cell_w, cell_h),
                            );
                            p.rect_filled(cr, 7.0, mobile_pal.surface_2);
                            p.rect_stroke(
                                cr,
                                7.0,
                                egui::Stroke::new(0.8_f32, mobile_pal.border),
                                egui::StrokeKind::Inside,
                            );
                            let ac = accent_color(&btn.accent, &mobile_pal);
                            p.circle_filled(egui::pos2(cr.center().x, cr.min.y + 13.0), 4.5, ac);
                            p.text(
                                egui::pos2(cr.center().x, cr.max.y - 10.0),
                                egui::Align2::CENTER_CENTER,
                                truncate_chars(&btn.label, 9),
                                egui::FontId::proportional(8.3),
                                mobile_pal.ink,
                            );
                        }
                    }
                }

                // Bottom pager dots
                let dot_y = scr.max.y - 7.5;
                let cx = scr.center().x;
                p.rect_filled(
                    egui::Rect::from_center_size(
                        egui::pos2(cx - 10.0, dot_y),
                        egui::vec2(if self.preview_page == 0 { 14.0 } else { 5.0 }, 3.5),
                    ),
                    2.0,
                    if self.preview_page == 0 { mobile_pal.accent } else { mobile_pal.border },
                );
                p.rect_filled(
                    egui::Rect::from_center_size(
                        egui::pos2(cx + 10.0, dot_y),
                        egui::vec2(if self.preview_page == 1 { 14.0 } else { 5.0 }, 3.5),
                    ),
                    2.0,
                    if self.preview_page == 1 { mobile_pal.accent } else { mobile_pal.border },
                );

                ui.add_space(12.0);
                egui::Frame::NONE
                    .fill(pal.well)
                    .corner_radius(11.0)
                    .stroke(egui::Stroke::new(1.0_f32, pal.border))
                    .inner_margin(egui::Margin::same(11))
                    .show(ui, |ui| {
                        let art_status = if self.media_thumb_tex.is_some() {
                            format!(
                                "Đang đồng bộ ảnh nền thật từ {} — hiển thị trực tiếp trên iPad!",
                                if tele.media.app.is_empty() { "Windows Media" } else { &tele.media.app }
                            )
                        } else {
                            "Mở YouTube, Spotify hoặc trình phát video trên laptop để thấy ảnh nền tự hiện trong khung Media.".to_string()
                        };
                        ui.label(
                            egui::RichText::new("Đồng bộ ảnh nền & tua nhanh (WinRT GSMTC)")
                                .size(12.0)
                                .strong()
                                .color(if self.media_thumb_tex.is_some() { pal.ok } else { pal.ink }),
                        );
                        ui.add_space(3.0);
                        ui.label(egui::RichText::new(art_status).size(11.2).color(pal.ink_2));
                    });
            });
        });

        if ui_changed {
            self.sync_ui_to_mobile();
        }
    }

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

        let card_h = (ui.available_height() - 38.0).max(340.0);
        ui.columns(2, |cols| {
            // Left: Interactive 4x4 Button Matrix + Personal Saved Websites Library
            panel_card(pal).show(&mut cols[0], |ui| {
                ui.set_min_height(card_h);
                egui::ScrollArea::vertical()
                    .id_salt("buttons_left_scroll")
                    .max_height(card_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("Bố cục 16 phím Stream Deck")
                                .size(16.0)
                                .strong()
                                .color(pal.ink),
                        );
                        ui.label(
                            egui::RichText::new("Hỗ trợ nhiều trang profile — bấm ô để gán web, phím tắt, text hoặc macro.")
                                .size(11.5)
                                .color(pal.ink_2),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Mặc định").clicked() {
                            if page_idx == 1 {
                                self.cfg.deck_pages[page_idx].buttons = default_macro_page_buttons();
                            } else {
                                self.cfg.deck_pages[page_idx].buttons = default_deck_buttons();
                            }
                            if page_idx == 0 {
                                self.cfg.deck_buttons = self.cfg.deck_pages[0].buttons.clone();
                            }
                            changed = true;
                            self.set_log(format!(
                                "Đã khôi phục 16 phím của '{}' về mặc định.",
                                self.cfg.deck_pages[page_idx].name
                            ));
                        }
                    });
                });

                ui.add_space(8.0);
                // Multi-Page Profile Switcher Bar
                let mut switch_to_page: Option<usize> = None;
                let mut add_page_clicked = false;
                let mut remove_cur_page = false;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
                    for (pi, pg) in self.cfg.deck_pages.iter().enumerate() {
                        let active = pi == page_idx;
                        let pill = egui::Button::new(
                            egui::RichText::new(format!("{}. {}", pi + 1, truncate_chars(&pg.name, 14)))
                                .size(11.3)
                                .strong()
                                .color(if active { pal.accent_ink } else { pal.ink }),
                        )
                        .fill(if active { pal.accent } else { pal.surface_2 })
                        .corner_radius(8.0);
                        if ui.add(pill).clicked() && !active {
                            switch_to_page = Some(pi);
                        }
                    }
                    if self.cfg.deck_pages.len() < 8 {
                        let add_b = egui::Button::new(
                            egui::RichText::new("+ Thêm trang").size(11.2).color(pal.accent),
                        )
                        .fill(pal.well)
                        .stroke(egui::Stroke::new(1.0_f32, pal.border))
                        .corner_radius(8.0);
                        if ui.add(add_b).clicked() {
                            add_page_clicked = true;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Tên trang:").size(11.4).color(pal.ink_2));
                    let name_resp = ui.add(
                        egui::TextEdit::singleline(&mut self.cfg.deck_pages[page_idx].name)
                            .desired_width((ui.available_width() - 92.0).max(110.0)),
                    );
                    if name_resp.changed() {
                        changed = true;
                    }
                    if self.cfg.deck_pages.len() > 1 {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("Xóa trang").size(11.0).color(pal.danger),
                                    )
                                    .fill(pal.surface_2)
                                    .corner_radius(7.0),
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

                ui.add_space(8.0);
                let avail_w = ui.available_width();
                let gap = 6.0;
                let cell_w = ((avail_w - gap * 3.0) / 4.0).max(70.0);
                let cell_h = ((card_h - 300.0) / 4.0).clamp(58.0, 98.0);
                let label_chars = ((cell_w - 14.0) / 6.8).clamp(10.0, 22.0) as usize;
                let sub_chars = ((cell_w - 14.0) / 5.8).clamp(12.0, 26.0) as usize;

                for row in 0..4 {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for col in 0..4 {
                            let i = row * 4 + col;
                            let btn = &self.cfg.deck_pages[page_idx].buttons[i];
                            let is_sel = self.selected_btn_idx == i;
                            let ac = accent_color(&btn.accent, pal);
                            let is_web = is_web_action(&btn.action);
                            let is_app = !is_web && btn.action.starts_with("open:");
                            let is_macro = btn.action.starts_with("macro:") || btn.action.starts_with("text:");

                            let (rect, resp) = ui.allocate_exact_size(
                                egui::vec2(cell_w, cell_h),
                                egui::Sense::click(),
                            );
                            let p = ui.painter();
                            let fill = if is_sel || resp.hovered() {
                                pal.surface_2
                            } else {
                                pal.well
                            };
                            p.rect_filled(rect, 11.0, fill);
                            p.rect_stroke(
                                rect,
                                11.0,
                                egui::Stroke::new(
                                    if is_sel { 2.0_f32 } else { 1.0_f32 },
                                    if is_sel { pal.accent } else { pal.border },
                                ),
                                egui::StrokeKind::Inside,
                            );

                            p.circle_filled(
                                egui::pos2(rect.min.x + 11.0, rect.min.y + 12.0),
                                4.0,
                                ac,
                            );
                            let badge = if is_web {
                                format!("Web #{}", i + 1)
                            } else if is_app {
                                format!("App #{}", i + 1)
                            } else if is_macro {
                                format!("Macro #{}", i + 1)
                            } else {
                                format!("#{}", i + 1)
                            };
                            p.text(
                                egui::pos2(rect.max.x - 8.0, rect.min.y + 12.0),
                                egui::Align2::RIGHT_CENTER,
                                badge,
                                egui::FontId::monospace(9.0),
                                if is_web || is_macro { pal.accent } else { pal.ink_2 },
                            );

                            p.text(
                                egui::pos2(rect.center().x, rect.center().y + 3.0),
                                egui::Align2::CENTER_CENTER,
                                truncate_chars(&btn.label, label_chars),
                                egui::FontId::proportional(11.8),
                                pal.ink,
                            );
                            p.text(
                                egui::pos2(rect.center().x, rect.max.y - 12.0),
                                egui::Align2::CENTER_CENTER,
                                truncate_chars(&btn.sub, sub_chars),
                                egui::FontId::proportional(9.0),
                                pal.ink_2,
                            );

                            if resp.clicked() {
                                self.selected_btn_idx = i;
                                self.btn_editor_mode = detect_action_mode(&self.cfg.deck_pages[page_idx].buttons[i].action);
                            }
                        }
                    });
                    ui.add_space(gap);
                }

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);

                // Personal Saved Websites Quick-Assign Library
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("Trang web hay bật (bấm để gán vào phím #{})", idx + 1))
                            .size(12.2)
                            .strong()
                            .color(pal.ink),
                    );
                });
                ui.add_space(6.0);

                let mut assign_site: Option<SavedWebsite> = None;
                let mut remove_site_idx: Option<usize> = None;
                let sites_h = (card_h - 4.0 * (cell_h + gap) - 165.0).clamp(84.0, 220.0);
                egui::ScrollArea::vertical()
                    .id_salt("saved_sites_scroll")
                    .max_height(sites_h)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                            for (si, site) in self.cfg.saved_websites.iter().enumerate() {
                                let ac = accent_color(&site.accent, pal);
                                egui::Frame::NONE
                                    .fill(pal.well)
                                    .corner_radius(8.0)
                                    .stroke(egui::Stroke::new(1.0_f32, pal.border))
                                    .inner_margin(egui::Margin::symmetric(7, 4))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            let (dr, _) = ui.allocate_exact_size(
                                                egui::vec2(6.0, 6.0),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().circle_filled(dr.center(), 3.0, ac);
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        egui::RichText::new(&site.name)
                                                            .size(11.3)
                                                            .color(pal.ink),
                                                    )
                                                    .frame(false),
                                                )
                                                .on_hover_text(format!("Gán {} vào phím #{}", site.url, idx + 1))
                                                .clicked()
                                            {
                                                assign_site = Some(site.clone());
                                            }
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        egui::RichText::new("×")
                                                            .size(11.0)
                                                            .color(pal.ink_2),
                                                    )
                                                    .frame(false),
                                                )
                                                .on_hover_text("Xóa khỏi danh sách web")
                                                .clicked()
                                            {
                                                remove_site_idx = Some(si);
                                            }
                                        });
                                    });
                            }
                        });
                    });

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
                    self.set_log(format!("Đã gán trang web '{}' vào phím #{}.", site.name, idx + 1));
                }
                if let Some(ri) = remove_site_idx {
                    if ri < self.cfg.saved_websites.len() {
                        let removed = self.cfg.saved_websites.remove(ri);
                        self.save_cfg();
                        self.set_log(format!("Đã xóa '{}' khỏi danh sách web hay bật.", removed.name));
                    }
                }

                ui.add_space(8.0);
                // Inline "+ Add Your Own Website" bar (DPI-safe RTL trailing button)
                let mut add_web_clicked = false;
                ui.horizontal(|ui| {
                    let name_w = (ui.available_width() * 0.28).clamp(96.0, 150.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_web_name)
                            .hint_text("Tên web (vd: Shopee)")
                            .desired_width(name_w),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("+ Lưu & Gán")
                                        .size(11.5)
                                        .strong()
                                        .color(pal.accent_ink),
                                )
                                .fill(pal.accent)
                                .corner_radius(8.0),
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
                        self.set_log(format!(
                            "Đã lưu '{}' và gán vào phím #{} — tự đồng bộ sang iPad!",
                            label_clean,
                            idx + 1
                        ));
                    }
                }
                });
            });

            // Right: Button Inspector (3 Clean Modes: Mở trang web / Phím tắt PC / Mở ứng dụng)
            let page_idx = self
                .selected_deck_page
                .min(self.cfg.deck_pages.len().saturating_sub(1));
            panel_card(pal).show(&mut cols[1], |ui| {
                ui.set_min_height(card_h);
                egui::ScrollArea::vertical()
                    .id_salt("buttons_right_scroll")
                    .max_height(card_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "Chỉnh sửa phím #{} ({})",
                            idx + 1,
                            truncate_chars(&self.cfg.deck_pages[page_idx].name, 16)
                        ))
                            .size(16.0)
                            .strong()
                            .color(pal.ink),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let cur_act = self.cfg.deck_pages[page_idx].buttons[idx].action.clone();
                        if !cur_act.is_empty()
                            && cur_act != "switch_monitor_tab"
                            && ui.small_button("▶ Thử ngay").clicked()
                        {
                            self.engine.enqueue_deck(cur_act.clone());
                            self.set_log(format!("Đã gửi lệnh thử: {}", cur_act));
                        }
                    });
                });
                ui.add_space(10.0);

                // 3-Mode Action Type Segmented Bar (fluid equal-width segments)
                let seg_w = ((ui.available_width() - 16.0) / 3.0).max(88.0);
                ui.horizontal(|ui| {
                    let modes = [(0u8, "Mở trang web"), (1u8, "Phím tắt / Macro"), (2u8, "Mở ứng dụng")];
                    for (m, lbl) in modes {
                        let active = self.btn_editor_mode == m;
                        let pill = egui::Button::new(
                            egui::RichText::new(lbl)
                                .size(12.0)
                                .strong()
                                .color(if active { pal.accent_ink } else { pal.ink }),
                        )
                        .fill(if active { pal.accent } else { pal.surface_2 })
                        .corner_radius(9.0)
                        .min_size(egui::vec2(seg_w, 32.0));
                        if ui.add(pill).clicked() {
                            self.btn_editor_mode = m;
                        }
                    }
                });

                ui.add_space(12.0);
                let btn = &mut self.cfg.deck_pages[page_idx].buttons[idx];

                match self.btn_editor_mode {
                    0 => {
                        // WEBSITE MODE
                        ui.label(
                            egui::RichText::new("Địa chỉ trang web (URL)")
                                .size(12.5)
                                .strong()
                                .color(pal.ink),
                        );
                        ui.add_space(4.0);
                        let mut url_val = if is_web_action(&btn.action) {
                            btn.action.trim_start_matches("open:").to_string()
                        } else {
                            String::new()
                        };
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut url_val)
                                .hint_text("https://youtube.com hoặc nhập tên miền bất kỳ...")
                                .font(egui::TextStyle::Monospace)
                                .desired_width(ui.available_width()),
                        );
                        if resp.changed() {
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
                        ui.label(
                            egui::RichText::new("Khi bấm nút này trên iPad, trang web sẽ mở ngay trên trình duyệt mặc định của laptop.")
                                .size(11.3)
                                .color(pal.ink_2),
                        );
                    }
                    1 => {
                        // SHORTCUT / HOTKEY MODE
                        ui.label(
                            egui::RichText::new("Chọn phím tắt có sẵn")
                                .size(12.5)
                                .strong()
                                .color(pal.ink),
                        );
                        ui.add_space(4.0);
                        let cur_act_lbl = ACTION_PRESETS
                            .iter()
                            .find(|(k, _)| *k == btn.action)
                            .map(|(_, v)| *v)
                            .unwrap_or("Tổ hợp phím tự nhập bên dưới");

                        egui::ComboBox::from_id_salt("btn_action_preset")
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

                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("Hoặc tổ hợp phím tự chọn (vd: CTRL+SHIFT+T, ALT+F4)")
                                .size(11.8)
                                .color(pal.ink_2),
                        );
                        ui.add_space(4.0);
                        let mut hk_val = btn
                            .action
                            .strip_prefix("hotkey:")
                            .unwrap_or("")
                            .to_string();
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

                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("Hoặc lệnh gõ nhanh / Macro chuỗi (text:... hoặc macro:copy;wait:120;paste)")
                                .size(11.5)
                                .color(pal.ink_2),
                        );
                        ui.add_space(4.0);
                        let mut raw_macro = if btn.action.starts_with("text:") || btn.action.starts_with("macro:") {
                            btn.action.clone()
                        } else {
                            String::new()
                        };
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut raw_macro)
                                    .hint_text("text:Xin chào! hoặc macro:copy;wait:120;alt_tab;wait:180;paste")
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
                        // PC APP LAUNCHER MODE
                        ui.label(
                            egui::RichText::new("Chọn nhanh ứng dụng Windows")
                                .size(12.5)
                                .strong()
                                .color(pal.ink),
                        );
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for &(name, cmd, ico, acc) in &APP_PRESETS {
                                let act_str = format!("open:{}", cmd);
                                let active = btn.action.eq_ignore_ascii_case(&act_str);
                                let b = egui::Button::new(
                                    egui::RichText::new(name)
                                        .size(11.5)
                                        .color(if active { pal.accent_ink } else { pal.ink }),
                                )
                                .fill(if active { pal.accent } else { pal.surface_2 })
                                .corner_radius(8.0);
                                if ui.add(b).clicked() {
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
                        ui.label(
                            egui::RichText::new("Hoặc đường dẫn file .exe / lệnh hệ thống")
                                .size(11.8)
                                .color(pal.ink_2),
                        );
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

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(10.0);

                // Shared Button Appearance Fields
                ui.horizontal(|ui| {
                    let half = (ui.available_width() - 10.0) * 0.5;
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Tên hiển thị").size(12.0).strong().color(pal.ink));
                        ui.add_space(3.0);
                        if ui
                            .add(egui::TextEdit::singleline(&mut btn.label).desired_width(half))
                            .changed()
                        {
                            changed = true;
                        }
                    });
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Chú thích nhỏ").size(12.0).strong().color(pal.ink));
                        ui.add_space(3.0);
                        if ui
                            .add(egui::TextEdit::singleline(&mut btn.sub).desired_width(half))
                            .changed()
                        {
                            changed = true;
                        }
                    });
                });

                ui.add_space(10.0);
                ui.label(egui::RichText::new("Biểu tượng trên nút").size(12.0).strong().color(pal.ink));
                ui.add_space(4.0);
                let cur_icon_lbl = ICON_OPTIONS
                    .iter()
                    .find(|(k, _)| *k == btn.icon)
                    .map(|(_, v)| *v)
                    .unwrap_or("Web / Trình duyệt");
                egui::ComboBox::from_id_salt("btn_icon_combo")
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

                ui.add_space(10.0);
                ui.label(egui::RichText::new("Màu điểm nhấn").size(12.0).strong().color(pal.ink));
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for &(k, lbl) in &ACCENT_OPTIONS {
                        let active = btn.accent == k;
                        let col = accent_color(k, pal);
                        let b = egui::Button::new(
                            egui::RichText::new(lbl)
                                .size(11.3)
                                .color(if active { egui::Color32::WHITE } else { pal.ink }),
                        )
                        .fill(if active { col } else { pal.surface_2 })
                        .corner_radius(7.0);
                        if ui.add(b).clicked() {
                            btn.accent = k.to_string();
                            changed = true;
                        }
                    }
                });
                });
            });
        });

        if changed {
            if !self.cfg.deck_pages.is_empty() {
                self.cfg.deck_buttons = self.cfg.deck_pages[0].buttons.clone();
            }
            self.sync_ui_to_mobile();
            self.set_log("Đã lưu và đồng bộ thay đổi nút sang iPad ngay lập tức.");
        }
    }

    fn render_system_tab(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let vdd = self.engine.get_vdd_health();
        let card_h = (ui.available_height() - 38.0).max(340.0);
        ui.columns(2, |cols| {
            panel_card(pal).show(&mut cols[0], |ui| {
                ui.set_min_height(card_h);
                egui::ScrollArea::vertical()
                    .id_salt("system_left_scroll")
                    .max_height(card_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Màn hình ảo & Hệ thống Windows")
                        .size(16.5)
                        .strong()
                        .color(pal.ink),
                );
                ui.label(
                    egui::RichText::new("Tự động theo dõi driver Màn 3 ảo, chống lỗi Code 43 khi ngủ máy và cấu hình tường lửa.")
                        .size(12.0)
                        .color(pal.ink_2),
                );
                ui.add_space(14.0);

                // Live VDD Health Diagnostics Box
                egui::Frame::NONE
                    .fill(pal.well)
                    .corner_radius(12.0)
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        if vdd.healthy { pal.ok } else { pal.border },
                    ))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Trạng thái Màn 3 ảo").size(12.2).color(pal.ink_2));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    egui::RichText::new(&vdd.status_label)
                                        .size(12.2)
                                        .strong()
                                        .color(if vdd.healthy { pal.ok } else { egui::Color32::from_rgb(245, 158, 11) }),
                                );
                            });
                        });
                        if let Some(gpu) = &vdd.integrated_gpu {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(format!("iGPU cố định chống crash Sleep: {}", gpu))
                                    .size(11.3)
                                    .color(pal.ink_2),
                            );
                        }
                    });

                ui.add_space(12.0);
                if let Some(vstate) = self.vdd_display_state {
                    let (t_lbl, t_bg, t_fg) = if vstate.attached {
                        ("Ngắt Màn 3 ảo khỏi Windows (Gọn còn 2 màn hình)", pal.surface_2, pal.danger)
                    } else {
                        ("Bật lại Màn 3 ảo (2048×1536 • 60Hz)", pal.ok, egui::Color32::from_rgb(10, 20, 14))
                    };
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new(t_lbl).size(12.8).strong().color(t_fg))
                                .fill(t_bg)
                                .stroke(egui::Stroke::new(1.0_f32, pal.border))
                                .corner_radius(10.0)
                                .min_size(egui::vec2(ui.available_width(), 38.0)),
                        )
                        .clicked()
                    {
                        if vstate.attached {
                            self.detach_vdd_now();
                        } else {
                            self.attach_vdd_now();
                        }
                    }
                    ui.add_space(6.0);
                    if ui
                        .checkbox(
                            &mut self.cfg.auto_toggle_vdd_with_app,
                            egui::RichText::new("Tự bật Màn 3 ảo khi mở app & tự tắt khi Thoát hẳn")
                                .size(11.8)
                                .color(pal.ink),
                        )
                        .changed()
                    {
                        self.save_cfg();
                    }
                    ui.add_space(10.0);
                }

                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("⚡ Khởi động lại Màn 3 ảo (Tự sửa lỗi Code 43)")
                                .size(13.0)
                                .strong()
                                .color(pal.accent_ink),
                        )
                        .fill(pal.accent)
                        .corner_radius(10.0)
                        .min_size(egui::vec2(ui.available_width(), 40.0)),
                    )
                    .clicked()
                {
                    repair_vdd_driver(
                        &self.root_dir,
                        &vdd.instance_id,
                        vdd.integrated_gpu.as_deref(),
                    );
                    self.set_log("Đang tự Disable ➔ Enable lại Virtual Display Driver và bật Extend Màn 3...");
                }

                ui.add_space(8.0);
                if let Some(gpu) = &vdd.integrated_gpu {
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("Gắn cố định Màn 3 vào iGPU (Chống crash khi Sleep)")
                                    .size(12.3)
                                    .color(pal.ink),
                            )
                            .fill(pal.surface_2)
                            .corner_radius(10.0)
                            .min_size(egui::vec2(ui.available_width(), 34.0)),
                        )
                        .clicked()
                    {
                        let ok = pin_vdd_xml_to_igpu(&self.root_dir, gpu);
                        if ok {
                            self.set_log(format!("Đã gắn cố định vdd_settings.xml vào {}.", gpu));
                        } else {
                            self.set_log(format!("vdd_settings.xml đã được gắn sẵn vào {}.", gpu));
                        }
                    }
                    ui.add_space(8.0);
                }

                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Mở VDD Control (Cài / Gỡ driver)")
                                .size(12.8)
                                .color(pal.ink),
                        )
                        .fill(pal.surface_2)
                        .corner_radius(10.0)
                        .min_size(egui::vec2(ui.available_width(), 36.0)),
                    )
                    .clicked()
                {
                    let vdd_exe = self
                        .root_dir
                        .join("bin")
                        .join("VDD-Control")
                        .join("VDD Control.exe");
                    if let (Some(f), Some(d)) =
                        (vdd_exe.to_str(), vdd_exe.parent().and_then(|p| p.to_str()))
                    {
                        shell_execute("runas", f, "", d);
                        self.set_log("Đã mở VDD Control.");
                    }
                }

                ui.add_space(10.0);
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Mở Windows Display Settings")
                                .size(13.0)
                                .color(pal.ink),
                        )
                        .fill(pal.surface_2)
                        .corner_radius(10.0)
                        .min_size(egui::vec2(ui.available_width(), 36.0)),
                    )
                    .clicked()
                {
                    shell_execute("open", "ms-settings:display", "", "");
                }

                ui.add_space(10.0);
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Mở tường lửa Windows cổng 8585 / 8587 / 8588 (LAN & Wi-Fi H.264)")
                                .size(13.0)
                                .color(pal.ink),
                        )
                        .fill(pal.surface_2)
                        .corner_radius(10.0)
                        .min_size(egui::vec2(ui.available_width(), 36.0)),
                    )
                    .clicked()
                {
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
                    self.set_log(format!(
                        "Đã mở tường lửa Windows cho TCP {} / TCP {} / UDP {}.",
                        http_p, vid_p, disc_p
                    ));
                }
                });
            });

            panel_card(pal).show(&mut cols[1], |ui| {
                ui.set_min_height(card_h);
                egui::ScrollArea::vertical()
                    .id_salt("system_right_scroll")
                    .max_height(card_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Tối ưu DWM & Chống tụt FPS 2 màn chính")
                        .size(16.0)
                        .strong()
                        .color(pal.ink),
                );
                ui.label(
                    egui::RichText::new("Điều chỉnh tần số quét Màn 3 ảo và Windows MPO khi phát video liên tục.")
                        .size(11.6)
                        .color(pal.ink_2),
                );
                ui.add_space(10.0);

                // Màn 3 Refresh Rate 60Hz / 120Hz (zero UAC!)
                egui::Frame::NONE
                    .fill(pal.well)
                    .corner_radius(11.0)
                    .stroke(egui::Stroke::new(1.0_f32, pal.border))
                    .inner_margin(egui::Margin::same(11))
                    .show(ui, |ui| {
                        let cur_hz = self.vdd_display_state.map(|s| s.hz).unwrap_or(60);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("Tần số quét Màn 3 ảo (hiện tại: {}Hz)", cur_hz))
                                    .size(12.0)
                                    .strong()
                                    .color(pal.ink),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                for hz in [120u32, 60u32] {
                                    let active = cur_hz == hz;
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new(format!("{} Hz", hz))
                                                    .size(11.5)
                                                    .strong()
                                                    .color(if active { pal.accent_ink } else { pal.ink }),
                                            )
                                            .fill(if active { pal.accent } else { pal.surface_2 })
                                            .corner_radius(7.0),
                                        )
                                        .clicked()
                                    {
                                        match set_vdd_refresh_rate(hz) {
                                            Ok(m) => {
                                                self.vdd_display_state = self.engine.refresh_vdd_display_state();
                                                self.set_log(m);
                                            }
                                            Err(e) => self.set_log(format!("Lỗi đổi Hz Màn 3: {}", e)),
                                        }
                                    }
                                }
                            });
                        });
                        ui.add_space(3.0);
                        ui.label(
                            egui::RichText::new("120Hz là ước số của 240Hz (Màn 1) giúp DWM đồng bộ nhịp tốt hơn; 60Hz tiêu thụ GPU thấp nhất.")
                                .size(11.0)
                                .color(pal.ink_2),
                        );
                    });

                ui.add_space(9.0);
                // Windows MPO Status & Explicit Toggle
                egui::Frame::NONE
                    .fill(pal.well)
                    .corner_radius(11.0)
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        if self.mpo_disabled {
                            egui::Color32::from_rgb(245, 158, 11)
                        } else {
                            pal.ok
                        },
                    ))
                    .inner_margin(egui::Margin::same(11))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new("Windows Multi-Plane Overlay (MPO)")
                                        .size(12.0)
                                        .strong()
                                        .color(pal.ink),
                                );
                                let (mpo_txt, mpo_col) = if self.mpo_disabled {
                                    (
                                        "Đang TẮT (OverlayTestMode = 5) — dễ lag 240Hz khi phát video",
                                        egui::Color32::from_rgb(245, 158, 11),
                                    )
                                } else {
                                    ("Đang BẬT (Mặc định Windows) ✓", pal.ok)
                                };
                                ui.label(egui::RichText::new(mpo_txt).size(11.0).color(mpo_col));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let (btn_lbl, target_enable) = if self.mpo_disabled {
                                    ("Bật lại MPO", true)
                                } else {
                                    ("Tắt MPO", false)
                                };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new(btn_lbl)
                                                .size(11.5)
                                                .strong()
                                                .color(if target_enable { pal.accent_ink } else { pal.ink }),
                                        )
                                        .fill(if target_enable { pal.accent } else { pal.surface_2 })
                                        .corner_radius(8.0),
                                    )
                                    .on_hover_text("Thay đổi khóa Registry DWM OverlayTestMode (cần Admin & khởi động lại Windows)")
                                    .clicked()
                                {
                                    set_mpo_enabled(target_enable);
                                    self.mpo_disabled = !target_enable;
                                    self.set_log("Đã gửi lệnh cập nhật Windows MPO — cần khởi động lại Windows để có hiệu lực.");
                                }
                            });
                        });
                    });

                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new("Mẹo sử dụng tối ưu")
                        .size(14.5)
                        .strong()
                        .color(pal.ink),
                );
                ui.add_space(8.0);

                let tips = [
                    (
                        "Tách GPU chụp & nén trong v5.0",
                        "Engine mới chụp Màn 3 đúng trên AMD iGPU (chấm dứt copy chéo sang GTX 1650), nhả DWM trong <0.3ms và đặt độ ưu tiên GPU thấp nhất (-7) để bảo vệ 240Hz/144Hz.",
                    ),
                    (
                        "Thu gọn chạy ngầm không mất kết nối",
                        "Bấm nút ✕ hoặc 'Ẩn chạy ngầm' để ẩn gọn xuống khay hệ thống — iPad vẫn phát màn hình và điều khiển bình thường.",
                    ),
                ];

                for (title, body) in tips {
                    egui::Frame::NONE
                        .fill(pal.well)
                        .corner_radius(11.0)
                        .stroke(egui::Stroke::new(1.0_f32, pal.border))
                        .inner_margin(egui::Margin::same(11))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(title).size(12.4).strong().color(pal.ink));
                            ui.add_space(3.0);
                            ui.label(egui::RichText::new(body).size(11.3).color(pal.ink_2));
                        });
                    ui.add_space(8.0);
                }
                });
            });
        });
    }
}

impl Drop for StreamDeskGui {
    fn drop(&mut self) {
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

        // True 0% GPU/CPU repaint while hidden in system tray!
        if !self.engine.is_gui_visible() {
            return;
        }

        // Pull live theme/layout/page updates made from Web/iPad clients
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

        let desired_desktop_theme = if self.cfg.sync_desktop_theme {
            self.cfg.theme.clone()
        } else {
            "obsidian".to_string()
        };
        if self.applied_visual_theme != desired_desktop_theme {
            apply_desktop_theme(ctx, &palette_by_id(&desired_desktop_theme));
            self.applied_visual_theme = desired_desktop_theme;
        }

        if self.last_repaint.elapsed() >= Duration::from_millis(500) {
            self.last_repaint = Instant::now();
            self.vdd_display_state = self.engine.get_vdd_display_state();
            ctx.request_repaint_after(Duration::from_millis(500));
        }

        let pal = self.current_desktop_palette();
        let status = self.engine.get_status();
        let tele = self.engine.get_telemetry();
        let usb_st = self.engine.get_usb_status();
        let (tunnel_ready, log_msg) = self
            .tunnel_state
            .lock()
            .map(|s| (s.ready, s.log.clone()))
            .unwrap_or((false, String::new()));

        let full_url = self.active_full_url();
        self.ensure_qr_texture(ctx, &full_url);
        self.ensure_media_thumb_texture(ctx);

        // Top Bar
        egui::TopBottomPanel::top("studio_header")
            .frame(
                egui::Frame::NONE
                    .fill(pal.rail)
                    .stroke(egui::Stroke::new(1.0_f32, pal.border))
                    .inner_margin(egui::Margin::symmetric(18, 12)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (dot_rect, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().circle_filled(dot_rect.center(), 5.0, pal.accent);
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("StreamDesk iOS")
                            .size(18.0)
                            .strong()
                            .color(pal.ink),
                    );
                    egui::Frame::NONE
                        .fill(pal.surface_2)
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::symmetric(7, 2))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new("v5.2")
                                    .size(11.0)
                                    .monospace()
                                    .color(pal.ink_2),
                            );
                        });
                    let adb_st = self.engine.get_adb_status();
                    if usb_st.connected || !status.video_engine.is_empty() {
                        let badge_text = if usb_st.connected {
                            if !status.video_engine.is_empty() {
                                format!("⚡ USB · {}", status.video_engine)
                            } else {
                                "⚡ USB Trực tiếp".to_string()
                            }
                        } else {
                            format!("📡 {}", status.video_engine)
                        };
                        egui::Frame::NONE
                            .fill(pal.surface)
                            .stroke(egui::Stroke::new(1.0_f32, pal.ok))
                            .corner_radius(8.0)
                            .inner_margin(egui::Margin::symmetric(8, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(badge_text)
                                        .size(11.0)
                                        .strong()
                                        .color(pal.ok),
                                );
                            });
                    }
                    if let Some(ref serial) = adb_st.active_serial {
                        let model = adb_st
                            .devices
                            .iter()
                            .find(|d| &d.serial == serial)
                            .map(|d| d.model.as_str())
                            .unwrap_or("Android");
                        egui::Frame::NONE
                            .fill(pal.surface)
                            .stroke(egui::Stroke::new(1.0_f32, pal.ok))
                            .corner_radius(8.0)
                            .inner_margin(egui::Margin::symmetric(8, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(format!("⚡ ADB · {}", model))
                                        .size(11.0)
                                        .strong()
                                        .color(pal.ok),
                                );
                            });
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Thoát hẳn").size(12.0).color(pal.danger),
                                )
                                .fill(pal.surface)
                                .stroke(egui::Stroke::new(1.0_f32, pal.border))
                                .corner_radius(9.0),
                            )
                            .on_hover_text("Dừng Server, ngắt iPad, tự tắt Màn 3 ảo (nếu bật tùy chọn) và đóng app")
                            .clicked()
                        {
                            self.really_quit.store(true, Ordering::SeqCst);
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }

                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Ẩn chạy ngầm")
                                        .size(12.0)
                                        .strong()
                                        .color(pal.ink),
                                )
                                .fill(pal.surface_2)
                                .corner_radius(9.0),
                            )
                            .on_hover_text("Ẩn cửa sổ xuống khay hệ thống — iPad và Màn 3 vẫn chạy bình thường")
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                            tray::hide_main_window();
                            self.set_log("Đang chạy ngầm trong khay hệ thống (click icon góc phải để mở lại).");
                        }

                        if let Some(vstate) = self.vdd_display_state {
                            if vstate.attached {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new("Tắt Màn 3")
                                                .size(12.0)
                                                .color(pal.ink_2),
                                        )
                                        .fill(pal.surface)
                                        .stroke(egui::Stroke::new(1.0_f32, pal.border))
                                        .corner_radius(9.0),
                                    )
                                    .on_hover_text("Ngắt nhanh Màn 3 ảo khỏi laptop (gọn còn 2 màn hình)")
                                    .clicked()
                                {
                                    self.detach_vdd_now();
                                }
                            } else if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("Bật Màn 3")
                                            .size(12.0)
                                            .strong()
                                            .color(pal.accent_ink),
                                    )
                                    .fill(pal.accent)
                                    .corner_radius(9.0),
                                )
                                .on_hover_text("Bật lại Màn 3 ảo (2048×1536 @ 60Hz) để phát sang iPad")
                                .clicked()
                            {
                                self.attach_vdd_now();
                            }
                        }

                        let (pill_txt, pill_col) = if !self.is_running {
                            ("● Đã dừng".to_string(), pal.ink_2)
                        } else if !tunnel_ready
                            && self.cfg.mode != NetMode::LanMdns
                            && self.cfg.mode != NetMode::UsbLightning
                        {
                            ("● Đang nối Tunnel...".to_string(), egui::Color32::from_rgb(245, 158, 11))
                        } else if status.clients > 0 {
                            (
                                format!(
                                    "● Trực tuyến · {:.0} FPS · {} thiết bị",
                                    status.capture_fps, status.clients
                                ),
                                pal.ok,
                            )
                        } else {
                            ("● Sẵn sàng · Chờ iPad".to_string(), pal.ok)
                        };

                        egui::Frame::NONE
                            .fill(pal.surface)
                            .stroke(egui::Stroke::new(1.0_f32, pal.border))
                            .corner_radius(12.0)
                            .inner_margin(egui::Margin::symmetric(11, 5))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(pill_txt)
                                        .size(12.0)
                                        .strong()
                                        .color(pill_col),
                                );
                            });
                    });
                });
            });

        // Bottom Status Strip
        egui::TopBottomPanel::bottom("studio_footer")
            .frame(
                egui::Frame::NONE
                    .fill(pal.rail)
                    .stroke(egui::Stroke::new(1.0_f32, pal.border))
                    .inner_margin(egui::Margin::symmetric(18, 7)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(log_msg).size(11.5).color(pal.ink_2));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!("Theme iPad: {}", palette_by_id(&self.cfg.theme).name))
                                .size(11.2)
                                .color(pal.ink_2),
                        );
                    });
                });
            });

        // Left Navigation Rail + Live Telemetry Mini-Panel
        egui::SidePanel::left("studio_rail")
            .exact_width(206.0)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(pal.rail)
                    .stroke(egui::Stroke::new(1.0_f32, pal.border))
                    .inner_margin(egui::Margin::symmetric(12, 14)),
            )
            .show(ctx, |ui| {
                let nav_items = [
                    (NavTab::Connect, "Kết nối & Màn hình", "QR, USB & Hiệu năng"),
                    (NavTab::Themes, "Tùy biến iPad", "Bố cục 4:3, ảnh nền & màu"),
                    (NavTab::Buttons, "Tùy chỉnh nút", "16 phím Stream Deck"),
                    (NavTab::System, "Hệ thống & Màn ảo", "VDD, Hz & Tối ưu DWM"),
                ];

                for (tab, title, sub) in nav_items {
                    let active = self.active_tab == tab;
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 48.0),
                        egui::Sense::click(),
                    );
                    let p = ui.painter();
                    if active {
                        p.rect_filled(rect, 11.0, pal.surface);
                        p.rect_stroke(
                            rect,
                            11.0,
                            egui::Stroke::new(1.0_f32, pal.border),
                            egui::StrokeKind::Inside,
                        );
                        let bar = egui::Rect::from_min_size(
                            egui::pos2(rect.min.x + 2.0, rect.min.y + 10.0),
                            egui::vec2(3.5, rect.height() - 20.0),
                        );
                        p.rect_filled(bar, 2.0, pal.accent);
                    } else if resp.hovered() {
                        p.rect_filled(rect, 11.0, pal.surface_2);
                    }

                    p.text(
                        egui::pos2(rect.min.x + 14.0, rect.min.y + 15.0),
                        egui::Align2::LEFT_CENTER,
                        title,
                        egui::FontId::proportional(13.0),
                        if active { pal.ink } else { pal.ink_2 },
                    );
                    p.text(
                        egui::pos2(rect.min.x + 14.0, rect.min.y + 32.0),
                        egui::Align2::LEFT_CENTER,
                        sub,
                        egui::FontId::proportional(10.5),
                        pal.ink_2,
                    );

                    if resp.clicked() {
                        self.active_tab = tab;
                    }
                    ui.add_space(6.0);
                }

                // Push live telemetry summary to bottom of rail
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    egui::Frame::NONE
                        .fill(pal.surface)
                        .corner_radius(13.0)
                        .stroke(egui::Stroke::new(1.0_f32, pal.border))
                        .inner_margin(egui::Margin::same(11))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new("Thông số laptop")
                                    .size(11.8)
                                    .strong()
                                    .color(pal.ink),
                            );
                            ui.add_space(6.0);
                            rail_metric_row(ui, "CPU", &format!("{}%", tele.cpu_percent), pal);
                            rail_metric_row(
                                ui,
                                "RAM",
                                &format!("{:.1}/{:.0}G", tele.ram_used_gb, tele.ram_total_gb),
                                pal,
                            );
                            rail_metric_row(ui, "GPU", &format!("{}%", tele.gpu_percent), pal);
                            let bat_str = match tele.battery_percent {
                                Some(pct) if tele.battery_charging => format!("{}% ⚡", pct),
                                Some(pct) => format!("{}%", pct),
                                None => "AC".to_string(),
                            };
                            rail_metric_row(ui, "Pin", &bat_str, pal);

                            ui.add_space(6.0);
                            ui.separator();
                            ui.add_space(5.0);
                            let media_lbl = if tele.media.title.is_empty() {
                                "Chưa phát nhạc".to_string()
                            } else {
                                truncate_chars(&tele.media.title, 22)
                            };
                            ui.label(
                                egui::RichText::new(if tele.media.status == "playing" {
                                    "♪ Đang phát"
                                } else {
                                    "♪ Trình phát"
                                })
                                .size(10.5)
                                .color(if tele.media.status == "playing" {
                                    pal.accent
                                } else {
                                    pal.ink_2
                                }),
                            );
                            ui.label(egui::RichText::new(media_lbl).size(11.2).color(pal.ink));
                        });
                });
            });

        // Main Workspace
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg)
                    .inner_margin(egui::Margin::same(18)),
            )
            .show(ctx, |ui| match self.active_tab {
                NavTab::Connect => self.render_connect_tab(ui, ctx, &pal, &status, &full_url),
                NavTab::Themes => self.render_themes_tab(ui, &pal),
                NavTab::Buttons => self.render_buttons_tab(ui, &pal),
                NavTab::System => self.render_system_tab(ui, &pal),
            });
    }
}

fn rail_metric_row(ui: &mut egui::Ui, label: &str, value: &str, pal: ThemePalette) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).size(11.3).color(pal.ink_2));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(value)
                    .size(11.5)
                    .monospace()
                    .strong()
                    .color(pal.ink),
            );
        });
    });
}

fn panel_card(pal: &ThemePalette) -> egui::Frame {
    egui::Frame::NONE
        .fill(pal.surface)
        .corner_radius(16.0)
        .stroke(egui::Stroke::new(1.0_f32, pal.border))
        .inner_margin(egui::Margin::same(18))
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
    if low.contains("youtube") || low.contains("youtu.be") || low.contains("netflix") || low.contains("twitch") {
        ("youtube", "rose")
    } else if low.contains("mail.google") || low.contains("gmail") || low.contains("outlook") {
        ("mail", "rose")
    } else if low.contains("zalo") || low.contains("messenger") || low.contains("discord") || low.contains("telegram") {
        ("chat", "media")
    } else if low.contains("github") || low.contains("gitlab") || low.contains("stackoverflow") {
        ("code", "neutral")
    } else if low.contains("spotify") || low.contains("soundcloud") || low.contains("zingmp3") || low.contains("nhaccuatui") {
        ("music", "audio")
    } else if low.contains("chatgpt") || low.contains("openai") || low.contains("gemini") || low.contains("claude") {
        ("sparkle", "sys")
    } else if low.contains("drive.google") || low.contains("dropbox") || low.contains("onedrive") {
        ("folder", "edit")
    } else if low.contains("notion") || low.contains("docs.google") {
        ("book", "neutral")
    } else {
        ("browser", "media")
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

fn apply_desktop_theme(ctx: &egui::Context, pal: &ThemePalette) {
    let mut visuals = if pal.is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    visuals.window_fill = pal.bg;
    visuals.panel_fill = pal.bg;
    visuals.extreme_bg_color = pal.well;
    visuals.faint_bg_color = pal.surface;
    visuals.widgets.noninteractive.bg_fill = pal.surface;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, pal.border);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, pal.ink);
    visuals.widgets.inactive.bg_fill = pal.surface_2;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, pal.border);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, pal.ink);
    visuals.widgets.hovered.bg_fill = pal.surface_2;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, pal.accent);
    visuals.widgets.active.bg_fill = pal.accent;
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, pal.accent_ink);
    visuals.selection.bg_fill = pal.accent;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, pal.accent_ink);
    ctx.set_visuals(visuals);
}

fn install_studio_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let prop_candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\tahoma.ttf",
    ];
    for path in prop_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                "win_ui".to_owned(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "win_ui".to_owned());
            break;
        }
    }
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\consola.ttf") {
        fonts.font_data.insert(
            "win_mono".to_owned(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .insert(0, "win_mono".to_owned());
    }
    if fonts.font_data.contains_key("win_ui") {
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .push("win_ui".to_owned());
    }
    ctx.set_fonts(fonts);
}
