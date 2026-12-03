#![windows_subsystem = "windows"]

mod audio;
mod clipboard;
mod config;
mod gui;
mod server;
mod telemetry;
mod tray;
mod usb_mux;
mod usb_video;
mod wgc_capture;
mod win_capture;

use config::app_root_dir;
use eframe::egui;
use gui::StreamDeskGui;
use win_capture::enable_dpi_awareness;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--self-test") {
        let mut log = String::new();
        log.push_str("1:enable_dpi\n");
        let _ = std::fs::write("selftest.log", &log);
        enable_dpi_awareness();
        log.push_str("2:root_dir\n");
        let _ = std::fs::write("selftest.log", &log);
        let root_dir = app_root_dir();
        log.push_str(&format!("3:load_cfg:{:?}\n", root_dir));
        let _ = std::fs::write("selftest.log", &log);
        let cfg = config::load_or_create_config(&root_dir);
        log.push_str(&format!(
            "4:cfg_ok:pin={} theme={} buttons={}\n",
            cfg.pin,
            cfg.theme,
            cfg.deck_buttons.len()
        ));
        let _ = std::fs::write("selftest.log", &log);
        let mons = win_capture::list_monitors();
        log.push_str(&format!("5:mons_ok:{}\n", mons.len()));

        // Verify native Win32 telemetry snapshot (CPU + PDH GPU + RAM + Battery) + WinRT GSMTC
        let mut cpu = telemetry::CpuSampler::new();
        let mut gpu = telemetry::GpuSampler::new();
        std::thread::sleep(std::time::Duration::from_millis(120));
        let snap =
            telemetry::read_system_snapshot(&mut cpu, &mut gpu, telemetry::MediaInfo::default());
        let gsmtc_ok = telemetry::probe_native_gsmtc();
        let dash_roundtrip = serde_json::to_string(&cfg.dashboard)
            .ok()
            .and_then(|s| serde_json::from_str::<config::DashboardConfig>(&s).ok())
            .map(|d| d == cfg.dashboard)
            .unwrap_or(false);
        log.push_str(&format!(
            "6:telemetry_ok:host={} cpu={}% gpu={}% ram={:.1}/{:.1}GB bat={:?} gsmtc={} dash_rt={} mpo_disabled={}\n",
            snap.hostname,
            snap.cpu_percent,
            snap.gpu_percent,
            snap.ram_used_gb,
            snap.ram_total_gb,
            snap.battery_percent,
            gsmtc_ok,
            dash_roundtrip,
            win_capture::is_mpo_disabled()
        ));

        // Benchmark pure-Rust BGRA Smart Delta in 4:4:4 HD mode on 1440x1080
        let mut cap = win_capture::GdiCapturer::new();
        let preset = win_capture::preset_for("hd");
        let mut frame = vec![30u8; 1440 * 1080 * 4];
        cap.load_synthetic_bgra(&frame);
        let key = cap.encode_smart_bgra(1440, 1080, preset);
        let key_kb = key.as_ref().map(|(b, _)| b.len() as f64 / 1024.0).unwrap_or(0.0);
        let t0 = std::time::Instant::now();
        let mut delta_bytes = 0usize;
        for i in 0..120usize {
            let x0 = 200 + (i * 5) % 900;
            for y in 300..360 {
                for x in x0..(x0 + 60) {
                    let off = (y * 1440 + x) * 4;
                    frame[off] = 255;
                    frame[off + 1] = 132;
                    frame[off + 2] = 10;
                    frame[off + 3] = 255;
                }
            }
            cap.load_synthetic_bgra(&frame);
            if let Some((pkt, _)) = cap.encode_smart_bgra(1440, 1080, preset) {
                delta_bytes += pkt.len();
            }
        }
        let dt = t0.elapsed().as_secs_f64();
        log.push_str(&format!(
            "7:hd_bench:key={:.1}KB delta_fps={:.1} ({:.2}ms/frame) avg={:.1}KB\n",
            key_kb,
            120.0 / dt,
            dt * 1000.0 / 120.0,
            delta_bytes as f64 / 120.0 / 1024.0
        ));

        // Verify USB multiplexer round-trip over loopback TCP
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let mux_ok: bool = rt.block_on(async {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            // 1. Dummy local upstream echo server
            let Ok(up_listener) = tokio::net::TcpListener::bind("127.0.0.1:0").await else {
                return false;
            };
            let up_port = up_listener.local_addr().unwrap().port();
            tokio::spawn(async move {
                if let Ok((mut s, _)) = up_listener.accept().await {
                    let mut buf = [0u8; 64];
                    if let Ok(n) = s.read(&mut buf).await {
                        let _ = s.write_all(&buf[..n]).await;
                    }
                }
            });
            // 2. Pair of sockets simulating USB pipe
            let Ok(usb_listener) = tokio::net::TcpListener::bind("127.0.0.1:0").await else {
                return false;
            };
            let usb_port = usb_listener.local_addr().unwrap().port();
            let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let stop_c = std::sync::Arc::clone(&stop);
            let st_slot = std::sync::Arc::new(std::sync::RwLock::new(usb_mux::UsbStatus::default()));
            let cnt = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let srv = tokio::spawn(async move {
                if let Ok((sock, _)) = usb_listener.accept().await {
                    let _ = usb_mux::run_mux_session(sock, up_port, stop_c, st_slot, cnt).await;
                }
            });
            let Ok(mut fake_ipad) = tokio::net::TcpStream::connect(("127.0.0.1", usb_port)).await else {
                return false;
            };
            let _ = fake_ipad.write_all(&usb_mux::encode_mux_frame(1, 7, &[])).await;
            let _ = fake_ipad.write_all(&usb_mux::encode_mux_frame(2, 7, b"HELLO_USB")).await;
            let mut hdr = [0u8; 9];
            let mut got = Vec::new();
            let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(2);
            while tokio::time::Instant::now() < deadline {
                if tokio::time::timeout(std::time::Duration::from_millis(500), fake_ipad.read_exact(&mut hdr)).await.is_err() {
                    break;
                }
                let kind = hdr[0];
                let len = u32::from_le_bytes([hdr[5], hdr[6], hdr[7], hdr[8]]) as usize;
                let mut pay = vec![0u8; len];
                if len > 0 {
                    let _ = fake_ipad.read_exact(&mut pay).await;
                }
                if kind == 2 {
                    got.extend_from_slice(&pay);
                    if got == b"HELLO_USB" {
                        break;
                    }
                }
            }
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
            drop(fake_ipad);
            let _ = srv.await;
            got == b"HELLO_USB"
        });
        log.push_str(&format!("8:usb_mux_loopback={}\n", mux_ok));
        let vdd = win_capture::check_vdd_health();
        let vdd_disp = win_capture::get_vdd_display_state();
        log.push_str(&format!(
            "9:vdd_health:installed={} healthy={} id={} igpu={:?} disp={:?}\n",
            vdd.installed, vdd.healthy, vdd.instance_id, vdd.integrated_gpu, vdd_disp
        ));
        let dxgi_outs = win_capture::list_dxgi_outputs();
        let ff_found = usb_video::find_ffmpeg_exe(&root_dir).is_some();
        // Verify AVCDecoderConfigurationRecord + AVCC slice filtering
        let sample_cfg: &[u8] = &[
            1, 100, 0, 50, 0xFF, 0xE1, 0, 4, 0x67, 0x64, 0x00, 0x32, 1, 0, 4, 0x68, 0xEE, 0x3C,
            0x80,
        ];
        let cfg_parsed = usb_video::parse_avcc_decoder_config(sample_cfg).is_some();
        // AUD (9) + inline SPS (7) + IDR slice (5)
        let sample_au: &[u8] = &[
            0, 0, 0, 2, 0x09, 0x10, 0, 0, 0, 4, 0x67, 0x64, 0x00, 0x32, 0, 0, 0, 3, 0x65, 0x88,
            0x84,
        ];
        let mut s_sps = None;
        let mut s_pps = None;
        let mut dirty = false;
        let filtered = usb_video::filter_avcc_slices(sample_au, &mut s_sps, &mut s_pps, &mut dirty);
        let slices_ok = filtered == [0, 0, 0, 3, 0x65, 0x88, 0x84] && s_sps.is_some() && dirty;
        log.push_str(&format!(
            "10:usb_h264_ready:dxgi_outputs={} ffmpeg={} wgc_supported={} avcc_cfg={} avcc_slices={}\n",
            dxgi_outs.len(),
            ff_found,
            wgc_capture::is_wgc_supported(),
            cfg_parsed,
            slices_ok
        ));
        let _ = std::fs::write("selftest.log", &log);
        return Ok(());
    }

    enable_dpi_awareness();
    let root_dir = app_root_dir();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1160.0, 740.0])
            .with_min_inner_size([860.0, 560.0])
            .with_title(tray::MAIN_WINDOW_TITLE),
        ..Default::default()
    };

    eframe::run_native(
        "StreamDesk iOS",
        options,
        Box::new(move |cc| Ok(Box::new(StreamDeskGui::new(cc, root_dir)))),
    )
}
