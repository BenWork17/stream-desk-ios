use crate::config::{
    generate_pin, get_hostname, get_lan_ip, load_or_create_config, save_config, AppConfig, NetMode,
};
use crate::server::{build_router, SharedEngine};
use crate::tray;
use crate::win_capture::shell_execute;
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

const QUALITY_ITEMS: [(&str, &str); 4] = [
    ("hd", "Siêu nét Max 4:4:4 (2K • 120Hz Engine)"),
    ("smart", "Cân bằng 1440p + 90Hz Delta"),
    ("fast", "Siêu nhẹ 1024p + 120Hz Delta"),
    ("native", "Gốc 2560p 4:4:4 + 90Hz Delta"),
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
    capture_thread: Option<std::thread::JoinHandle<()>>,
    tunnel_child: Option<Child>,
    tunnel_state: Arc<Mutex<TunnelState>>,
    is_running: bool,
    lan_ip: String,
    hostname: String,
    qr_texture: Option<egui::TextureHandle>,
    qr_cached_url: String,
    last_repaint: Instant,
    really_quit: Arc<AtomicBool>,
}

impl StreamDeskGui {
    pub fn new(cc: &eframe::CreationContext<'_>, root_dir: PathBuf) -> Self {
        install_vietnamese_font(&cc.egui_ctx);
        apply_dark_theme(&cc.egui_ctx);

        let cfg = load_or_create_config(&root_dir);
        let engine = SharedEngine::new(cfg.pin.clone(), cfg.monitor_index, cfg.quality.clone());
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("Tokio runtime init failed");
        let really_quit = Arc::new(AtomicBool::new(false));
        tray::spawn_tray_icon(cc.egui_ctx.clone(), Arc::clone(&really_quit));

        let mut app = Self {
            root_dir,
            cfg,
            engine,
            rt,
            server_shutdown: None,
            capture_thread: None,
            tunnel_child: None,
            tunnel_state: Arc::new(Mutex::new(TunnelState {
                quick_url: String::new(),
                ready: false,
                log: "Đang khởi động Rust 60 FPS Engine...".to_string(),
            })),
            is_running: false,
            lan_ip: get_lan_ip(),
            hostname: get_hostname(),
            qr_texture: None,
            qr_cached_url: String::new(),
            last_repaint: Instant::now(),
            really_quit,
        };

        app.start_all();
        app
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
        self.engine.refresh_monitors();
        self.capture_thread = Some(self.engine.spawn_capture_thread());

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
                        st.log = format!("Lỗi mở cổng {}: {}", port, e);
                    }
                }
            }
        });

        self.restart_tunnel_if_needed();
    }

    fn restart_tunnel_if_needed(&mut self) {
        self.stop_tunnel();
        if !self.is_running {
            return;
        }

        match self.cfg.mode {
            NetMode::LanMdns => {
                self.lan_ip = get_lan_ip();
                if let Ok(mut st) = self.tunnel_state.lock() {
                    st.ready = true;
                    st.log = format!(
                        "Chế độ LAN cố định: http://{}.local:{} (IP dự phòng: http://{}:{})",
                        self.hostname, self.cfg.port, self.lan_ip, self.cfg.port
                    );
                }
            }
            NetMode::CloudflareQuick => {
                let exe = self.root_dir.join("bin").join("cloudflared.exe");
                if !exe.exists() {
                    self.set_log("Thiếu bin\\cloudflared.exe — hãy chuyển sang chế độ LAN.");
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
                    self.set_log("Hãy dán Cloudflare Tunnel Token & Domain cố định rồi bấm Áp dụng.");
                    return;
                }
                let exe = self.root_dir.join("bin").join("cloudflared.exe");
                if !exe.exists() {
                    self.set_log("Thiếu bin\\cloudflared.exe.");
                    return;
                }
                self.set_log("Đang kết nối Cloudflare Named Tunnel (Domain cố định)...");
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
                    self.set_log("Hãy nhập tên miền tĩnh ngrok (vd: ten-ban.ngrok-free.app) rồi bấm Áp dụng.");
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
                                            st.log = format!("Đã tạo link {} (đang đăng ký...)", url);
                                        }
                                    }
                                }
                            }
                            if line.contains("Registered tunnel connection") {
                                if let Ok(mut st) = st_arc.lock() {
                                    st.ready = true;
                                    st.log = "Sẵn sàng 100%! Quét mã QR bằng Camera iPad để vào ngay.".to_string();
                                }
                            }
                        }
                    });
                }
                if !parse_quick_url {
                    // For named CF token or ngrok, mark ready once process is running cleanly
                    let st_arc2 = Arc::clone(&self.tunnel_state);
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_secs(3));
                        if let Ok(mut st) = st_arc2.lock() {
                            if !st.ready {
                                st.ready = true;
                                st.log = "Tunnel cố định đã kết nối! Ghim icon iPad 1 lần dùng mãi mãi.".to_string();
                            }
                        }
                    });
                }
                self.tunnel_child = Some(child);
            }
            Err(e) => {
                self.set_log(format!("Không chạy được {:?}: {}", exe.file_name().unwrap_or_default(), e));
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
        self.engine.stop_flag.store(true, Ordering::Relaxed);
        if let Some(tx) = self.server_shutdown.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.capture_thread.take() {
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
}

impl Drop for StreamDeskGui {
    fn drop(&mut self) {
        self.stop_all();
        tray::remove_tray_icon();
    }
}

impl eframe::App for StreamDeskGui {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Intercept window X button: hide cleanly to System Tray without disconnecting iPad!
        if ctx.input(|i| i.viewport().close_requested()) && !self.really_quit.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            tray::hide_main_window();
            self.set_log("Đã thu gọn xuống khay hệ thống — iPad vẫn đang kết nối liên tục!");
            return;
        }

        if self.last_repaint.elapsed() >= Duration::from_millis(500) {
            self.last_repaint = Instant::now();
            ctx.request_repaint_after(Duration::from_millis(500));
        }

        let status = self.engine.get_status();
        let (tunnel_ready, log_msg) = self
            .tunnel_state
            .lock()
            .map(|s| (s.ready, s.log.clone()))
            .unwrap_or((false, String::new()));

        let full_url = self.active_full_url();
        self.ensure_qr_texture(ctx, &full_url);

        // Top Header
        egui::TopBottomPanel::top("header")
            .frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(13, 16, 23)).inner_margin(egui::Margin::symmetric(20, 14)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("StreamDesk iOS")
                                .size(22.0)
                                .strong()
                                .color(egui::Color32::from_rgb(243, 245, 249)),
                        );
                        ui.label(
                            egui::RichText::new("Rust Native • 60 FPS Smart Delta WebSocket • Stream Deck cho iPad")
                                .size(11.5)
                                .color(egui::Color32::from_rgb(148, 163, 184)),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Thoát hẳn")
                                        .size(11.5)
                                        .color(egui::Color32::from_rgb(255, 110, 100)),
                                )
                                .fill(egui::Color32::from_rgb(42, 22, 26))
                                .corner_radius(10.0),
                            )
                            .on_hover_text("Dừng hẳn Server, ngắt iPad và đóng ứng dụng")
                            .clicked()
                        {
                            self.really_quit.store(true, Ordering::SeqCst);
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }

                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Ẩn chạy ngầm")
                                        .size(11.5)
                                        .strong()
                                        .color(egui::Color32::from_rgb(147, 197, 253)),
                                )
                                .fill(egui::Color32::from_rgb(22, 34, 54))
                                .corner_radius(10.0),
                            )
                            .on_hover_text("Ẩn cửa sổ xuống khay hệ thống — iPad vẫn kết nối bình thường!")
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                            tray::hide_main_window();
                            self.set_log("Đang chạy ngầm trong khay hệ thống (click icon góc phải để mở lại).");
                        }

                        let (pill_txt, pill_col) = if !self.is_running {
                            ("● ĐÃ DỪNG".to_string(), egui::Color32::from_rgb(148, 163, 184))
                        } else if !tunnel_ready && self.cfg.mode != NetMode::LanMdns {
                            ("● ĐANG KẾT NỐI TUNNEL...".to_string(), egui::Color32::from_rgb(255, 159, 10))
                        } else if status.clients > 0 {
                            (
                                format!("● LIVE • {:.0} FPS • {} iPad", status.capture_fps, status.clients),
                                egui::Color32::from_rgb(48, 209, 88),
                            )
                        } else {
                            ("● SẴN SÀNG • Chờ iPad".to_string(), egui::Color32::from_rgb(48, 209, 88))
                        };

                        egui::Frame::NONE
                            .fill(egui::Color32::from_rgb(25, 30, 42))
                            .corner_radius(14.0)
                            .inner_margin(egui::Margin::symmetric(12, 6))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(pill_txt).size(12.0).strong().color(pill_col));
                            });
                    });
                });
            });

        // Bottom Status Log Bar
        egui::TopBottomPanel::bottom("footer")
            .frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(11, 13, 19)).inner_margin(egui::Margin::symmetric(16, 8)))
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(log_msg)
                        .size(11.5)
                        .color(egui::Color32::from_rgb(148, 163, 184)),
                );
            });

        // Central 2-Column Dashboard
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(13, 16, 23)).inner_margin(egui::Margin::symmetric(20, 8)))
            .show(ctx, |ui| {
                ui.columns(2, |cols| {
                    // LEFT COLUMN: Controls + Fixed URL Settings
                    card_frame().show(&mut cols[0], |ui| {
                        ui.set_min_height(460.0);
                        ui.label(
                            egui::RichText::new("ĐIỀU KHIỂN & KẾT NỐI CỐ ĐỊNH")
                                .size(11.0)
                                .strong()
                                .color(egui::Color32::from_rgb(120, 134, 158)),
                        );
                        ui.add_space(10.0);

                        // Big Start/Stop Button
                        let (btn_txt, btn_bg) = if self.is_running {
                            ("■  DỪNG SERVER", egui::Color32::from_rgb(235, 64, 52))
                        } else {
                            ("▶  BẮT ĐẦU PHÁT", egui::Color32::from_rgb(10, 132, 255))
                        };
                        let btn = egui::Button::new(egui::RichText::new(btn_txt).size(14.0).strong().color(egui::Color32::WHITE))
                            .fill(btn_bg)
                            .corner_radius(10.0)
                            .min_size(egui::vec2(ui.available_width(), 40.0));
                        if ui.add(btn).clicked() {
                            if self.is_running {
                                self.stop_all();
                            } else {
                                self.start_all();
                            }
                        }

                        ui.add_space(12.0);
                        ui.label(egui::RichText::new("Chế độ địa chỉ (lưu cố định vào config.json):").size(12.0).strong());
                        ui.add_space(4.0);

                        let old_mode = self.cfg.mode.clone();
                        ui.horizontal_wrapped(|ui| {
                            ui.radio_value(&mut self.cfg.mode, NetMode::CloudflareQuick, "Cloudflare nhanh");
                            ui.radio_value(&mut self.cfg.mode, NetMode::LanMdns, "LAN cố định (.local)");
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.radio_value(&mut self.cfg.mode, NetMode::CloudflareToken, "Cloudflare Domain cố định");
                            ui.radio_value(&mut self.cfg.mode, NetMode::NgrokStatic, "ngrok Tĩnh (Free)");
                        });
                        if self.cfg.mode != old_mode {
                            self.save_cfg();
                            self.restart_tunnel_if_needed();
                        }

                        // Extra inputs for Fixed Domain modes (Permanent iPad Home Screen Icon!)
                        if self.cfg.mode == NetMode::CloudflareToken {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label("Domain:");
                                ui.add(egui::TextEdit::singleline(&mut self.cfg.cf_domain).hint_text("https://ipad.tenmien.com").desired_width(220.0));
                            });
                            ui.horizontal(|ui| {
                                ui.label("Token:  ");
                                ui.add(egui::TextEdit::singleline(&mut self.cfg.cf_token).password(true).hint_text("eyJhIjo...").desired_width(160.0));
                                if ui.button("Áp dụng").clicked() {
                                    self.save_cfg();
                                    self.restart_tunnel_if_needed();
                                }
                            });
                        } else if self.cfg.mode == NetMode::NgrokStatic {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label("Domain:");
                                ui.add(egui::TextEdit::singleline(&mut self.cfg.ngrok_domain).hint_text("ten-ban.ngrok-free.app").desired_width(175.0));
                                if ui.button("Áp dụng").clicked() {
                                    self.save_cfg();
                                    self.restart_tunnel_if_needed();
                                }
                            });
                        } else if self.cfg.mode == NetMode::LanMdns {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(format!("IP LAN dự phòng: http://{}:{}", self.lan_ip, self.cfg.port))
                                    .size(11.0)
                                    .color(egui::Color32::from_rgb(120, 175, 255)),
                            );
                        }

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(8.0);

                        // Monitor Picker
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Màn hình gửi sang iPad:").size(12.0).strong());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("↻ Quét màn hình").clicked() {
                                    self.engine.refresh_monitors();
                                    self.set_log("Đã quét lại danh sách màn hình Windows!");
                                }
                            });
                        });
                        ui.add_space(4.0);

                        let selected_mon_label = status
                            .screens
                            .get(status.monitor)
                            .map(|m| {
                                format!(
                                    "Màn {} ({}x{} • {})",
                                    m.index + 1,
                                    m.width,
                                    m.height,
                                    if m.primary { "Chính" } else { "Phụ" }
                                )
                            })
                            .unwrap_or_else(|| "Màn 1".to_string());

                        egui::ComboBox::from_id_salt("mon_combo")
                            .selected_text(selected_mon_label)
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for m in &status.screens {
                                    let lbl = format!(
                                        "Màn {} ({}x{} • {})",
                                        m.index + 1,
                                        m.width,
                                        m.height,
                                        if m.primary { "Chính" } else { "Phụ" }
                                    );
                                    if ui.selectable_label(m.index == status.monitor, lbl).clicked() {
                                        self.cfg.monitor_index = m.index;
                                        self.engine.set_monitor(m.index);
                                        self.save_cfg();
                                        self.set_log(format!("Đã chuyển phát sang Màn {}", m.index + 1));
                                    }
                                }
                            });

                        ui.add_space(10.0);
                        ui.label(egui::RichText::new("Chất lượng & FPS mục tiêu:").size(12.0).strong());
                        ui.add_space(4.0);

                        let cur_q_label = QUALITY_ITEMS
                            .iter()
                            .find(|(k, _)| *k == self.cfg.quality)
                            .map(|(_, v)| *v)
                            .unwrap_or(QUALITY_ITEMS[0].1);

                        egui::ComboBox::from_id_salt("qual_combo")
                            .selected_text(cur_q_label)
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for &(k, lbl) in &QUALITY_ITEMS {
                                    if ui.selectable_label(self.cfg.quality == k, lbl).clicked() {
                                        self.cfg.quality = k.to_string();
                                        self.engine.set_quality(k.to_string());
                                        self.save_cfg();
                                        self.set_log(format!("Đã chọn: {}", lbl));
                                    }
                                }
                            });

                        ui.add_space(14.0);
                        ui.separator();
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("CÔNG CỤ MÀN HÌNH ẢO & HỆ THỐNG")
                                .size(11.0)
                                .strong()
                                .color(egui::Color32::from_rgb(120, 134, 158)),
                        );
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            if ui
                                .add(egui::Button::new("Mở VDD Control (Màn 3)").min_size(egui::vec2(172.0, 32.0)))
                                .clicked()
                            {
                                let vdd = self.root_dir.join("bin").join("VDD-Control").join("VDD Control.exe");
                                if let (Some(f), Some(d)) = (vdd.to_str(), vdd.parent().and_then(|p| p.to_str())) {
                                    shell_execute("runas", f, "", d);
                                    self.set_log("Đã mở VDD Control — sau khi bật Màn 3 bấm 'Quét màn hình'.");
                                }
                            }
                            if ui
                                .add(egui::Button::new("Display Settings").min_size(egui::vec2(140.0, 32.0)))
                                .clicked()
                            {
                                shell_execute("open", "ms-settings:display", "", "");
                            }
                        });
                        ui.add_space(6.0);
                        if ui
                            .add(egui::Button::new("Mở Firewall Windows cổng 8585 (Chế độ LAN)").min_size(egui::vec2(ui.available_width(), 28.0)))
                            .clicked()
                        {
                            let params = format!(
                                "/c netsh advfirewall firewall delete rule name=\"StreamDesk iOS {0}\" >nul 2>&1 & netsh advfirewall firewall add rule name=\"StreamDesk iOS {0}\" dir=in action=allow protocol=TCP localport={0} profile=any",
                                self.cfg.port
                            );
                            shell_execute("runas", "cmd.exe", &params, "");
                            self.set_log("Đã mở tường lửa Windows cho cổng 8585!");
                        }
                    });

                    // RIGHT COLUMN: QR Code + Fixed PIN + Copy URL
                    card_frame().show(&mut cols[1], |ui| {
                        ui.set_min_height(460.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new("QUÉT MÃ QR BẰNG CAMERA IPAD")
                                    .size(11.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(120, 134, 158)),
                            );
                            ui.add_space(10.0);

                            egui::Frame::NONE
                                .fill(egui::Color32::WHITE)
                                .corner_radius(14.0)
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    if let Some(tex) = &self.qr_texture {
                                        ui.image((tex.id(), egui::vec2(196.0, 196.0)));
                                    } else {
                                        ui.allocate_ui(egui::vec2(196.0, 196.0), |ui| {
                                            ui.centered_and_justified(|ui| {
                                                ui.label(
                                                    egui::RichText::new("Đang tạo mã QR...")
                                                        .color(egui::Color32::from_rgb(60, 65, 80)),
                                                );
                                            });
                                        });
                                    }
                                });

                            ui.add_space(12.0);
                        });

                        // Fixed PIN Box
                        egui::Frame::NONE
                            .fill(egui::Color32::from_rgb(15, 18, 26))
                            .corner_radius(10.0)
                            .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(40, 48, 66)))
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("PIN cố định:").color(egui::Color32::from_rgb(148, 163, 184)));
                                    ui.label(
                                        egui::RichText::new(&self.cfg.pin)
                                            .size(18.0)
                                            .strong()
                                            .monospace()
                                            .color(egui::Color32::from_rgb(52, 211, 153)),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("Đổi PIN").clicked() {
                                            let new_pin = generate_pin();
                                            self.cfg.pin = new_pin.clone();
                                            self.engine.set_pin(new_pin);
                                            self.save_cfg();
                                            self.set_log(format!("Đã đổi và lưu PIN cố định mới: {}", self.cfg.pin));
                                        }
                                    });
                                });
                            });

                        ui.add_space(10.0);
                        ui.label(egui::RichText::new("Link truy cập (kèm PIN cố định):").size(11.5).color(egui::Color32::from_rgb(148, 163, 184)));
                        ui.add_space(4.0);

                        let mut url_display = if full_url.is_empty() {
                            "Đang khởi tạo link...".to_string()
                        } else {
                            full_url.clone()
                        };
                        ui.add(
                            egui::TextEdit::singleline(&mut url_display)
                                .desired_width(ui.available_width())
                                .font(egui::TextStyle::Monospace),
                        );

                        ui.add_space(8.0);
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("Copy Link kèm mã PIN").strong())
                                    .min_size(egui::vec2(ui.available_width(), 34.0)),
                            )
                            .clicked()
                            && !full_url.is_empty()
                        {
                            ctx.copy_text(full_url.clone());
                            self.set_log("Đã copy link kèm mã PIN vào Clipboard!");
                        }

                        ui.add_space(12.0);
                        egui::Frame::NONE
                            .fill(egui::Color32::from_rgb(18, 25, 38))
                            .corner_radius(10.0)
                            .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(30, 58, 95)))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new("Ghim Màn hình chính iPad 1 lần dùng vĩnh viễn:")
                                        .size(11.5)
                                        .strong()
                                        .color(egui::Color32::from_rgb(96, 165, 250)),
                                );
                                ui.add_space(3.0);
                                ui.label(
                                    egui::RichText::new("• Mã PIN đã được lưu cố định trong config.json.\n• Chọn chế độ 'LAN cố định (.local)', 'ngrok Tĩnh' hoặc 'Cloudflare Domain cố định' để link không bao giờ thay đổi — chỉ cần Thêm vào MH chính 1 lần duy nhất!")
                                        .size(10.8)
                                        .color(egui::Color32::from_rgb(176, 190, 212)),
                                );
                            });
                    });
                });
            });
    }
}

fn card_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(egui::Color32::from_rgb(21, 25, 36))
        .corner_radius(16.0)
        .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(38, 45, 62)))
        .inner_margin(egui::Margin::same(16))
}

fn apply_dark_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = egui::Color32::from_rgb(13, 16, 23);
    visuals.panel_fill = egui::Color32::from_rgb(13, 16, 23);
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(32, 38, 54);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(44, 52, 74);
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(10, 132, 255);
    visuals.selection.bg_fill = egui::Color32::from_rgb(10, 132, 255);
    ctx.set_visuals(visuals);
}

fn install_vietnamese_font(ctx: &egui::Context) {
    let candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\tahoma.ttf",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "win_ui".to_owned(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "win_ui".to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push("win_ui".to_owned());
            ctx.set_fonts(fonts);
            return;
        }
    }
}
