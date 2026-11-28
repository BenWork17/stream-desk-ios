#![windows_subsystem = "windows"]

mod config;
mod gui;
mod server;
mod telemetry;
mod tray;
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

        // Verify native Win32 telemetry snapshot
        let mut cpu = telemetry::CpuSampler::new();
        std::thread::sleep(std::time::Duration::from_millis(120));
        let snap = telemetry::read_system_snapshot(&mut cpu, telemetry::MediaInfo::default());
        log.push_str(&format!(
            "6:telemetry_ok:host={} cpu={}% ram={:.1}/{:.1}GB bat={:?}\n",
            snap.hostname, snap.cpu_percent, snap.ram_used_gb, snap.ram_total_gb, snap.battery_percent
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
        let _ = std::fs::write("selftest.log", &log);
        return Ok(());
    }

    enable_dpi_awareness();
    let root_dir = app_root_dir();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1020.0, 660.0])
            .with_min_inner_size([920.0, 600.0])
            .with_title(tray::MAIN_WINDOW_TITLE),
        ..Default::default()
    };

    eframe::run_native(
        "StreamDesk iOS",
        options,
        Box::new(move |cc| Ok(Box::new(StreamDeskGui::new(cc, root_dir)))),
    )
}
