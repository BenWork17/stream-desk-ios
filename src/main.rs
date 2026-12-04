#![windows_subsystem = "windows"]

mod adb_bridge;
mod audio;
mod clipboard;
mod config;
mod gui;
mod server;
mod telemetry;
mod tray;
mod ui_theme;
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

        // Stage 11: Multi-device TCP 8587 handshake (SDVID01/SDVID02), PKT_CLIENT_CAPS, audio, clipboard, deck_pages
        let test_engine = server::SharedEngine::new(
            "654321".to_string(),
            0,
            cfg.quality.clone(),
            cfg.usb_video_profile.clone(),
            cfg.mobile_ui_config(),
        );
        let (hs_v1_ok, hs_v2_ok, hs_v2_deny_ok) = rt.block_on(async {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let Ok(listener) = tokio::net::TcpListener::bind("127.0.0.1:0").await else {
                return (false, false, false);
            };
            let port = listener.local_addr().unwrap().port();
            let eng_srv = std::sync::Arc::clone(&test_engine);
            let srv = tokio::spawn(async move {
                let mut results = Vec::new();
                for _ in 0..3 {
                    if let Ok((mut s, peer)) = listener.accept().await {
                        let r = usb_video::accept_inbound_video_handshake(&mut s, peer, &eng_srv).await;
                        results.push(r.is_ok());
                    }
                }
                results
            });

            // 1) SDVID01 loopback -> SDVIDOK
            let mut v1_ok = false;
            if let Ok(mut c) = tokio::net::TcpStream::connect(("127.0.0.1", port)).await {
                if c.write_all(b"SDVID01\n").await.is_ok() {
                    let mut ack = [0u8; 8];
                    if c.read_exact(&mut ack).await.is_ok() && &ack == b"SDVIDOK\n" {
                        v1_ok = true;
                    }
                }
            }
            // 2) SDVID02 valid PIN -> SDVIDOK
            let mut v2_ok = false;
            if let Ok(mut c) = tokio::net::TcpStream::connect(("127.0.0.1", port)).await {
                let mut hs = Vec::new();
                hs.extend_from_slice(b"SDVID02\n");
                hs.push(6u8);
                hs.extend_from_slice(b"654321");
                if c.write_all(&hs).await.is_ok() {
                    let mut ack = [0u8; 8];
                    if c.read_exact(&mut ack).await.is_ok() && &ack == b"SDVIDOK\n" {
                        v2_ok = true;
                    }
                }
            }
            // 3) SDVID02 wrong PIN -> SDVIDNO
            let mut v2_deny_ok = false;
            if let Ok(mut c) = tokio::net::TcpStream::connect(("127.0.0.1", port)).await {
                let mut hs = Vec::new();
                hs.extend_from_slice(b"SDVID02\n");
                hs.push(6u8);
                hs.extend_from_slice(b"000000");
                if c.write_all(&hs).await.is_ok() {
                    let mut ack = [0u8; 8];
                    if c.read_exact(&mut ack).await.is_ok() && &ack == b"SDVIDNO\n" {
                        v2_deny_ok = true;
                    }
                }
            }
            let srv_res = srv.await.unwrap_or_default();
            let srv_match = srv_res == vec![true, true, false];
            (v1_ok && srv_match, v2_ok && srv_match, v2_deny_ok && srv_match)
        });
        test_engine.request_stop();

        let caps_json = br#"{"w":2556,"h":1179,"hz":120,"platform":"ios","transport":"wifi","profile":"pro_120","name":"iPhone 15 Pro"}"#;
        let caps_ok = usb_video::parse_client_caps(caps_json)
            .map(|c| {
                c.w == 2556
                    && c.h == 1179
                    && c.hz == 120
                    && c.platform == "ios"
                    && c.transport == "wifi"
                    && c.profile == "pro_120"
                    && c.name == "iPhone 15 Pro"
            })
            .unwrap_or(false);
        let dummy_mon = win_capture::MonitorDesc {
            index: 0,
            x: 0,
            y: 0,
            width: 2048,
            height: 1536,
            primary: false,
        };
        let (_, _, fps_u, _, _) = usb_video::resolve_video_profile("ultra_60", &dummy_mon);
        let (_, _, fps_p, _, _) = usb_video::resolve_video_profile_ex("pro_120", &dummy_mon, true, 120);
        let prof_ok = fps_u == 60 && fps_p == 120;
        let audio_q = audio::read_quick_audio();
        let audio_m = audio::list_audio_mixer();
        let audio_ok = audio_q.master_vol <= 100 && audio_m.master_vol <= 100;
        let clip_snap = clipboard::get_clipboard_snapshot();
        let clip_ok = clipboard::is_valid_http_url("https://example.com")
            && !clipboard::is_valid_http_url("javascript:alert(1)")
            && clip_snap.current.len() <= 1_048_576;
        let mut cfg_mig = cfg.clone();
        cfg_mig.deck_pages.clear();
        cfg_mig.normalize_deck_pages();
        let deck_pages_ok = !cfg_mig.deck_pages.is_empty();
        let vdd_res_count = win_capture::MULTI_DEVICE_VDD_RES.len();
        let adb_framing = adb_bridge::self_test_adb_framing();

        log.push_str(&format!(
            "11:multi_device_ok:hs_v1={} hs_v2={} hs_v2_deny={} caps={} prof={} audio={} clip={} deck_pages={} vdd_res={} adb_framing={}\n",
            hs_v1_ok,
            hs_v2_ok,
            hs_v2_deny_ok,
            caps_ok,
            prof_ok,
            audio_ok,
            clip_ok,
            deck_pages_ok,
            vdd_res_count,
            adb_framing
        ));

        // Stage 12: Shared H264Broadcaster framing, cached PKT_CONFIG, late-joiner rate-limited IDR & RAII ref-counting
        let bcast_engine = server::SharedEngine::new(
            "654321".to_string(),
            0,
            cfg.quality.clone(),
            cfg.usb_video_profile.clone(),
            cfg.mobile_ui_config(),
        );
        let bcast = std::sync::Arc::clone(&bcast_engine.h264_broadcaster);
        let (sub1, mut rx1, init_cfg1) =
            bcast.subscribe_test_only(&bcast_engine, false, false, 60, false);
        let sub1_ok =
            bcast.active_subscribers() == 1 && bcast_engine.is_native_video_active() && init_cfg1.is_none();

        let sps_sample = vec![0x67u8, 0x4D, 0x40, 0x2A];
        let pps_sample = vec![0x68u8, 0xEE, 0x3C, 0x80];
        let pub_cfg = bcast.publish_config(1920, 1080, sps_sample.clone(), pps_sample.clone());
        let cfg_pkt_ok = pub_cfg.config_pkt.len() == 5 + 8 + sps_sample.len() + pps_sample.len()
            && pub_cfg.config_pkt[0] == usb_video::PKT_CONFIG
            && u16::from_le_bytes([pub_cfg.config_pkt[5], pub_cfg.config_pkt[6]]) == 1920
            && u16::from_le_bytes([pub_cfg.config_pkt[7], pub_cfg.config_pkt[8]]) == 1080
            && matches!(rx1.try_recv(), Ok(ev) if matches!(&*ev, usb_video::H264Event::Config(c) if c.w == 1920 && c.h == 1080));

        let idr_avcc: &[u8] = &[0, 0, 0, 3, 0x65, 0x88, 0x84];
        let delta_avcc: &[u8] = &[0, 0, 0, 3, 0x41, 0x9A, 0x22];
        let idr_detect_ok = usb_video::avcc_slices_has_idr(idr_avcc)
            && !usb_video::avcc_slices_has_idr(delta_avcc);
        let ws_idr_pkt = usb_video::encode_ws_h264_au(true, idr_avcc);
        let ws_delta_pkt = usb_video::encode_ws_h264_au(false, delta_avcc);
        let ws_frame_ok = idr_detect_ok
            && ws_idr_pkt.len() == 6 + idr_avcc.len()
            && ws_idr_pkt[0] == usb_video::PKT_H264_AU
            && u32::from_le_bytes([ws_idr_pkt[1], ws_idr_pkt[2], ws_idr_pkt[3], ws_idr_pkt[4]])
                as usize
                == 1 + idr_avcc.len()
            && ws_idr_pkt[5] == 1
            && &ws_idr_pkt[6..] == idr_avcc
            && ws_delta_pkt[0] == usb_video::PKT_H264_AU
            && ws_delta_pkt[5] == 0
            && &ws_delta_pkt[6..] == delta_avcc;

        bcast.publish_au(true, bytes::Bytes::from_static(idr_avcc));
        bcast.publish_au(false, bytes::Bytes::from_static(delta_avcc));
        let rx1_au_ok = matches!(rx1.try_recv(), Ok(ev) if matches!(&*ev, usb_video::H264Event::Au { is_keyframe: true, .. }))
            && matches!(rx1.try_recv(), Ok(ev) if matches!(&*ev, usb_video::H264Event::Au { is_keyframe: false, .. }));

        // Late joiner (WebCodecs /ws-h264) gets cached PKT_CONFIG immediately & triggers rate-limited IDR
        let (sub2, _rx2, init_cfg2) =
            bcast.subscribe_test_only(&bcast_engine, true, true, 60, false);
        let late_join_ok = bcast.active_subscribers() == 2
            && init_cfg2
                .as_ref()
                .map(|c| c.w == 1920 && c.h == 1080 && c.sps == sps_sample && c.pps == pps_sample)
                .unwrap_or(false)
            && bcast.is_idr_requested();

        let idr_first = bcast.take_idr_if_ready(std::time::Duration::from_millis(1500));
        bcast.request_idr();
        let idr_throttled = !bcast.take_idr_if_ready(std::time::Duration::from_millis(1500))
            && bcast.is_idr_requested();
        let rate_limit_ok = idr_first && idr_throttled;

        sub1.set_paused(true);
        let pause_ok = bcast.active_subscribers() == 1 && bcast_engine.is_native_video_active();
        drop(sub2);
        let zero_after_drop =
            bcast.active_subscribers() == 0 && !bcast_engine.is_native_video_active();
        drop(sub1);
        bcast_engine.request_stop();
        let refcount_ok = sub1_ok && pause_ok && zero_after_drop;
        let bcast_ok = cfg_pkt_ok && ws_frame_ok && rx1_au_ok && late_join_ok && rate_limit_ok && refcount_ok;

        log.push_str(&format!(
            "12:h264_broadcaster_ok:cfg={} ws_frame={} rx_au={} late_join={} rate_limit={} refcount={}\n",
            cfg_pkt_ok, ws_frame_ok, rx1_au_ok, late_join_ok, rate_limit_ok, refcount_ok
        ));
        let _ = std::fs::write("selftest.log", &log);
        if !(hs_v1_ok
            && hs_v2_ok
            && hs_v2_deny_ok
            && caps_ok
            && prof_ok
            && audio_ok
            && clip_ok
            && deck_pages_ok
            && adb_framing
            && bcast_ok)
        {
            std::process::exit(1);
        }
        return Ok(());
    }

    enable_dpi_awareness();
    let root_dir = app_root_dir();

    let screenshot_dir = args
        .iter()
        .position(|a| a == "--screenshot-tabs")
        .and_then(|idx| args.get(idx + 1))
        .map(std::path::PathBuf::from);

    let init_size = if screenshot_dir.is_some() {
        [1280.0, 800.0]
    } else {
        [1240.0, 780.0]
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(init_size)
            .with_min_inner_size([900.0, 580.0])
            .with_title(tray::MAIN_WINDOW_TITLE),
        ..Default::default()
    };

    eframe::run_native(
        "StreamDesk iOS",
        options,
        Box::new(move |cc| {
            Ok(Box::new(StreamDeskGui::new_with_screenshot_dir(
                cc,
                root_dir,
                screenshot_dir,
            )))
        }),
    )
}
