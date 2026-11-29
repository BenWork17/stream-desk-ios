use crate::server::SharedEngine;
use crate::usb_mux::{connect_usbmux_raw, IPAD_VIDEO_PORT};
use crate::win_capture::{find_dxgi_for_monitor, handle_touch_input, MonitorDesc};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const VID_MAGIC_HOST: &[u8; 8] = b"SDVID01\n";
const VID_MAGIC_IPAD: &[u8; 8] = b"SDVIDOK\n";

// Binary wire protocol on dedicated raw USB port 8587:
// [u8 kind][u32_le payload_len][payload...]
const PKT_CONFIG: u8 = 1;     // Host -> iPad: [u16 w][u16 h][u16 sps_len][sps][u16 pps_len][pps]
const PKT_H264_AU: u8 = 2;    // Host -> iPad: AVCC 4-byte-BE length-prefixed NAL unit(s)
const PKT_TOUCH: u8 = 3;      // iPad -> Host: UTF-8 JSON touch input payload
const PKT_PING: u8 = 4;       // Bidirectional heartbeat
const PKT_PONG: u8 = 5;
const PKT_PAUSE: u8 = 6;      // iPad -> Host: pause H.264 stream (user opened Stream Deck)
const PKT_RESUME: u8 = 7;     // iPad -> Host: resume H.264 stream (user returned to Monitor)
const PKT_SET_MON: u8 = 8;    // iPad -> Host: [u8 mon_idx] switch monitor directly
const PKT_MON_INFO: u8 = 9;   // Host -> iPad: UTF-8 JSON {"count":3,"monitor":2,"w":2048,"h":1536}

/// Locate FFmpeg executable: bundled `bin\ffmpeg.exe`, PATH, or WinGet Gyan.FFmpeg package.
pub fn find_ffmpeg_exe(root_dir: &Path) -> Option<PathBuf> {
    let local = root_dir.join("bin").join("ffmpeg.exe");
    if local.exists() {
        return Some(local);
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let cand = dir.join("ffmpeg.exe");
            if cand.exists() {
                return Some(cand);
            }
        }
    }
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let pkgs = PathBuf::from(local_app).join("Microsoft").join("WinGet").join("Packages");
        if let Ok(entries) = std::fs::read_dir(pkgs) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                if name.contains("ffmpeg") {
                    if let Ok(sub) = std::fs::read_dir(e.path()) {
                        for s in sub.flatten() {
                            let cand = s.path().join("bin").join("ffmpeg.exe");
                            if cand.exists() {
                                return Some(cand);
                            }
                        }
                    }
                    let direct = e.path().join("bin").join("ffmpeg.exe");
                    if direct.exists() {
                        return Some(direct);
                    }
                }
            }
        }
    }
    None
}

pub fn encode_vid_packet(kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(5 + payload.len());
    out.push(kind);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    out
}

pub fn encode_config_payload(w: u16, h: u16, sps: &[u8], pps: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + sps.len() + pps.len());
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&h.to_le_bytes());
    out.extend_from_slice(&(sps.len() as u16).to_le_bytes());
    out.extend_from_slice(sps);
    out.extend_from_slice(&(pps.len() as u16).to_le_bytes());
    out.extend_from_slice(pps);
    out
}

/// Incremental Annex-B byte-stream parser (handles both 3-byte `00 00 01` and 4-byte `00 00 00 01` start codes).
pub struct AnnexBParser {
    buf: Vec<u8>,
}

impl AnnexBParser {
    pub fn new() -> Self {
        Self {
            buf: Vec::with_capacity(256 * 1024),
        }
    }

    pub fn push(&mut self, chunk: &[u8]) -> Vec<Vec<u8>> {
        self.buf.extend_from_slice(chunk);
        let mut nals = Vec::new();
        let Some(mut cur_start) = find_start_code(&self.buf, 0) else {
            if self.buf.len() > 1024 * 1024 {
                self.buf.clear();
            }
            return nals;
        };

        loop {
            let nal_begin = cur_start.0 + cur_start.1;
            let Some(next_sc) = find_start_code(&self.buf, nal_begin) else {
                break;
            };
            if next_sc.0 > nal_begin {
                nals.push(self.buf[nal_begin..next_sc.0].to_vec());
            }
            cur_start = next_sc;
        }

        if cur_start.0 > 0 {
            self.buf.drain(..cur_start.0);
        }
        nals
    }
}

fn find_start_code(data: &[u8], from: usize) -> Option<(usize, usize)> {
    if data.len() < from + 3 {
        return None;
    }
    let mut i = from;
    while i + 3 <= data.len() {
        if data[i] == 0 && data[i + 1] == 0 {
            if data[i + 2] == 1 {
                return Some((i, 3));
            }
            if i + 4 <= data.len() && data[i + 2] == 0 && data[i + 3] == 1 {
                return Some((i, 4));
            }
        }
        i += 1;
    }
    None
}

fn spawn_h264_ffmpeg(ffmpeg_exe: &Path, mon: &MonitorDesc, use_dda: bool) -> Option<Child> {
    // Ensure even dimensions for yuv420p H.264
    let w = (mon.width & !1).max(2);
    let h = (mon.height & !1).max(2);

    let mut cmd = Command::new(ffmpeg_exe);
    cmd.args(["-hide_banner", "-loglevel", "error", "-fflags", "nobuffer", "-flags", "low_delay"]);

    if use_dda {
        if let Some((adapter_idx, output_idx)) = find_dxgi_for_monitor(mon) {
            // CRITICAL: `-filter_hw_device` ONLY applies to `-filter_complex` (NOT `-f lavfi -i`!)
            // Using `-filter_complex` routes `ddagrab` to the exact AMD/NVIDIA DXGI adapter & output!
            cmd.args([
                "-init_hw_device",
                &format!("d3d11va=dda:{}", adapter_idx),
                "-filter_hw_device",
                "dda",
                "-filter_complex",
                &format!(
                    "ddagrab=output_idx={}:framerate=60:draw_mouse=1:dup_frames=1,hwdownload,format=bgra",
                    output_idx
                ),
            ]);
        } else {
            return None;
        }
    } else {
        cmd.args([
            "-f",
            "gdigrab",
            "-framerate",
            "60",
            "-draw_mouse",
            "1",
            "-offset_x",
            &mon.x.to_string(),
            "-offset_y",
            &mon.y.to_string(),
            "-video_size",
            &format!("{}x{}", w, h),
            "-i",
            "desktop",
        ]);
    }

    cmd.args([
        "-pix_fmt",
        "yuv420p",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-tune",
        "zerolatency",
        "-profile:v",
        "high",
        "-bf",
        "0",
        "-g",
        "60",
        "-keyint_min",
        "60",
        "-crf",
        "19",
        "-maxrate",
        "20M",
        "-bufsize",
        "4M",
        "-x264-params",
        "repeat-headers=1:annexb=1:sliced-threads=0:rc-lookahead=0:sync-lookahead=0",
        "-flush_packets",
        "1",
        "-f",
        "h264",
        "pipe:1",
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .creation_flags(CREATE_NO_WINDOW);

    cmd.spawn().ok()
}

/// Dedicated raw USB H.264 60 FPS video loop for a single attached iOS device (port 8587).
pub async fn run_device_video_loop(
    device_id: u32,
    root_dir: PathBuf,
    engine: Arc<SharedEngine>,
    stop_flag: Arc<AtomicBool>,
    is_attached: Arc<dyn Fn(u32) -> bool + Send + Sync>,
) {
    let Some(ffmpeg_exe) = find_ffmpeg_exe(&root_dir) else {
        return;
    };

    while !stop_flag.load(Ordering::Relaxed) && is_attached(device_id) {
        match connect_usbmux_raw(device_id, IPAD_VIDEO_PORT, VID_MAGIC_HOST, VID_MAGIC_IPAD).await {
            Ok(usb_stream) => {
                let _ = run_video_session(
                    usb_stream,
                    ffmpeg_exe.clone(),
                    Arc::clone(&engine),
                    Arc::clone(&stop_flag),
                )
                .await;
            }
            Err(_) => {
                // iPad might be running older IPA (without port 8587) or app not open yet
            }
        }

        for _ in 0..15 {
            if stop_flag.load(Ordering::Relaxed) || !is_attached(device_id) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

async fn run_video_session(
    usb_stream: tokio::net::TcpStream,
    ffmpeg_exe: PathBuf,
    engine: Arc<SharedEngine>,
    stop_flag: Arc<AtomicBool>,
) -> std::io::Result<()> {
    let _ = usb_stream.set_nodelay(true);
    let (mut usb_rd, mut usb_wr) = usb_stream.into_split();

    let session_stop = Arc::new(AtomicBool::new(false));
    let paused = Arc::new(AtomicBool::new(false));
    let mon_generation = Arc::new(AtomicU64::new(0));
    // Ultra-tight 3-frame channel: zero H.264 queue delay over <1ms USB!
    let (tx_pkt, mut rx_pkt) = mpsc::channel::<Vec<u8>>(3);
    engine.native_video_active.store(true, Ordering::Relaxed);

    // Send initial monitor info
    send_mon_info(&engine, &tx_pkt).await;

    // Writer task: pumps framed H.264 packets + 2s PING heartbeat directly to USB socket
    let stop_w = Arc::clone(&stop_flag);
    let sess_w = Arc::clone(&session_stop);
    let writer_task = tokio::spawn(async move {
        let mut ping_iv = tokio::time::interval(Duration::from_secs(2));
        loop {
            tokio::select! {
                maybe_pkt = rx_pkt.recv() => {
                    match maybe_pkt {
                        Some(pkt) => {
                            if usb_wr.write_all(&pkt).await.is_err() {
                                break;
                            }
                        }
                        None => break,
                    }
                }
                _ = ping_iv.tick() => {
                    if stop_w.load(Ordering::Relaxed) || sess_w.load(Ordering::Relaxed) {
                        break;
                    }
                    if usb_wr.write_all(&encode_vid_packet(PKT_PING, &[])).await.is_err() {
                        break;
                    }
                }
            }
        }
        sess_w.store(true, Ordering::Relaxed);
    });

    // Producer blocking thread: captures DXGI 60 FPS H.264 via FFmpeg & streams AVCC frames
    let eng_prod = Arc::clone(&engine);
    let stop_p = Arc::clone(&stop_flag);
    let sess_p = Arc::clone(&session_stop);
    let paused_p = Arc::clone(&paused);
    let gen_p = Arc::clone(&mon_generation);
    let tx_prod = tx_pkt.clone();

    let producer_handle = std::thread::spawn(move || {
        let mut prefer_dda = true;
        let mut last_mon_idx: Option<usize> = None;

        while !stop_p.load(Ordering::Relaxed) && !sess_p.load(Ordering::Relaxed) {
            if paused_p.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(80));
                continue;
            }

            let Some((mon, mon_idx, _)) = eng_prod.active_monitor() else {
                eng_prod.refresh_monitors();
                std::thread::sleep(Duration::from_millis(150));
                continue;
            };
            if last_mon_idx != Some(mon_idx) {
                prefer_dda = true;
                last_mon_idx = Some(mon_idx);
            }
            let start_gen = gen_p.load(Ordering::Relaxed);
            let _ = tx_prod.blocking_send(encode_vid_packet(
                PKT_MON_INFO,
                serde_json::json!({
                    "count": eng_prod.get_status().count,
                    "monitor": mon_idx,
                    "w": mon.width,
                    "h": mon.height
                })
                .to_string()
                .as_bytes(),
            ));

            // Prefer DXGI ddagrab (60 FPS zero-stall GPU capture!), auto-fallback to gdigrab
            let mut child = if prefer_dda {
                match spawn_h264_ffmpeg(&ffmpeg_exe, &mon, true) {
                    Some(c) => c,
                    None => {
                        prefer_dda = false;
                        match spawn_h264_ffmpeg(&ffmpeg_exe, &mon, false) {
                            Some(c) => c,
                            None => {
                                std::thread::sleep(Duration::from_millis(400));
                                continue;
                            }
                        }
                    }
                }
            } else {
                match spawn_h264_ffmpeg(&ffmpeg_exe, &mon, false) {
                    Some(c) => c,
                    None => {
                        std::thread::sleep(Duration::from_millis(400));
                        continue;
                    }
                }
            };

            let Some(mut stdout) = child.stdout.take() else {
                let _ = child.kill();
                let _ = child.wait();
                std::thread::sleep(Duration::from_millis(200));
                continue;
            };

            // Watchdog thread to kill FFmpeg immediately when monitor changes, paused, or session ends
            let child_kill_flag = Arc::new(AtomicBool::new(false));
            let kill_done = Arc::clone(&child_kill_flag);
            let stop_wd = Arc::clone(&stop_p);
            let sess_wd = Arc::clone(&sess_p);
            let paused_wd = Arc::clone(&paused_p);
            let eng_wd = Arc::clone(&eng_prod);
            let gen_wd = Arc::clone(&gen_p);
            let child_pid = child.id();
            let mon_rect = (mon.x, mon.y, mon.width, mon.height);

            let wd = std::thread::spawn(move || {
                while !kill_done.load(Ordering::Relaxed) {
                    let cur_mon = eng_wd.active_monitor();
                    let mon_changed = cur_mon
                        .map(|(m, idx, _)| idx != mon_idx || (m.x, m.y, m.width, m.height) != mon_rect)
                        .unwrap_or(true);
                    if stop_wd.load(Ordering::Relaxed)
                        || sess_wd.load(Ordering::Relaxed)
                        || paused_wd.load(Ordering::Relaxed)
                        || gen_wd.load(Ordering::Relaxed) != start_gen
                        || mon_changed
                    {
                        let _ = Command::new("taskkill")
                            .args(["/PID", &child_pid.to_string(), "/F"])
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .creation_flags(CREATE_NO_WINDOW)
                            .status();
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(80));
                }
            });

            let mut parser = AnnexBParser::new();
            let mut sps: Option<Vec<u8>> = None;
            let mut pps: Option<Vec<u8>> = None;
            let mut sent_config = false;
            let mut read_buf = vec![0u8; 64 * 1024];
            let mut got_any_frame = false;
            let mut fps_frames = 0u32;
            let mut fps_win = Instant::now();

            loop {
                match stdout.read(&mut read_buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let nals = parser.push(&read_buf[..n]);
                        for nal in nals {
                            if nal.is_empty() {
                                continue;
                            }
                            let nal_type = nal[0] & 0x1F;
                            match nal_type {
                                7 => {
                                    if sps.as_deref() != Some(nal.as_slice()) {
                                        sps = Some(nal);
                                        sent_config = false;
                                    }
                                }
                                8 => {
                                    if pps.as_deref() != Some(nal.as_slice()) {
                                        pps = Some(nal);
                                        sent_config = false;
                                    }
                                    if !sent_config {
                                        if let (Some(s), Some(p)) = (&sps, &pps) {
                                            let cfg = encode_config_payload(
                                                (mon.width & !1) as u16,
                                                (mon.height & !1) as u16,
                                                s,
                                                p,
                                            );
                                            if tx_prod.blocking_send(encode_vid_packet(PKT_CONFIG, &cfg)).is_err() {
                                                sess_p.store(true, Ordering::Relaxed);
                                                break;
                                            }
                                            sent_config = true;
                                        }
                                    }
                                }
                                1 | 5 => {
                                    if !sent_config {
                                        continue;
                                    }
                                    // Convert single Annex-B slice NAL to 4-byte-BE AVCC format for Apple VideoToolbox
                                    let mut avcc = Vec::with_capacity(4 + nal.len());
                                    avcc.extend_from_slice(&(nal.len() as u32).to_be_bytes());
                                    avcc.extend_from_slice(&nal);
                                    got_any_frame = true;
                                    fps_frames += 1;
                                    let dt = fps_win.elapsed().as_secs_f32();
                                    if dt >= 1.0 {
                                        eng_prod.set_external_fps((fps_frames as f32 / dt).round());
                                        fps_frames = 0;
                                        fps_win = Instant::now();
                                    }
                                    // Always send keyframes (IDR=5); drop non-IDR P-frame only if channel full?
                                    // Wait: H.264 P-frames depend on previous P-frame, so blocking_send keeps decode clean!
                                    if tx_prod.blocking_send(encode_vid_packet(PKT_H264_AU, &avcc)).is_err() {
                                        sess_p.store(true, Ordering::Relaxed);
                                        break;
                                    }
                                }
                                _ => {}
                            }
                        }
                        if sess_p.load(Ordering::Relaxed) {
                            break;
                        }
                    }
                }
            }

            child_kill_flag.store(true, Ordering::Relaxed);
            let _ = child.kill();
            let _ = child.wait();
            let _ = wd.join();
            eng_prod.set_external_fps(0.0);

            // If ddagrab exited immediately without frames, fall back cleanly to gdigrab
            if !got_any_frame && !sess_p.load(Ordering::Relaxed) && !stop_p.load(Ordering::Relaxed) {
                if prefer_dda {
                    prefer_dda = false;
                }
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    });

    // Reader loop: handles Touch input, Pause/Resume, Monitor Switch, and Ping/Pong from iPad
    let mut hdr = [0u8; 5];
    let res: std::io::Result<()> = loop {
        if stop_flag.load(Ordering::Relaxed) || session_stop.load(Ordering::Relaxed) {
            break Ok(());
        }
        let rd = tokio::time::timeout(Duration::from_secs(8), usb_rd.read_exact(&mut hdr)).await;
        match rd {
            Err(_) => break Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "video ping timeout")),
            Ok(Err(e)) => break Err(e),
            Ok(Ok(_)) => {}
        }
        let kind = hdr[0];
        let len = u32::from_le_bytes([hdr[1], hdr[2], hdr[3], hdr[4]]) as usize;
        if len > 64 * 1024 {
            break Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid iPad ctrl frame"));
        }
        let mut payload = vec![0u8; len];
        if len > 0 {
            if let Err(e) = usb_rd.read_exact(&mut payload).await {
                break Err(e);
            }
        }
        match kind {
            PKT_TOUCH => {
                if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&payload) {
                    if let Some((mon, _, _)) = engine.active_monitor() {
                        tokio::task::spawn_blocking(move || handle_touch_input(&mon, &val));
                    }
                }
            }
            PKT_PAUSE => {
                paused.store(true, Ordering::Relaxed);
            }
            PKT_RESUME => {
                paused.store(false, Ordering::Relaxed);
                mon_generation.fetch_add(1, Ordering::Relaxed);
            }
            PKT_SET_MON => {
                if let Some(&m) = payload.first() {
                    engine.set_monitor(m as usize);
                    mon_generation.fetch_add(1, Ordering::Relaxed);
                    send_mon_info(&engine, &tx_pkt).await;
                }
            }
            PKT_PING => {
                let _ = tx_pkt.send(encode_vid_packet(PKT_PONG, &[])).await;
            }
            PKT_PONG => {}
            _ => {}
        }
    };

    session_stop.store(true, Ordering::Relaxed);
    engine.native_video_active.store(false, Ordering::Relaxed);
    drop(tx_pkt);
    let _ = writer_task.await;
    let _ = producer_handle.join();
    res
}

async fn send_mon_info(engine: &SharedEngine, tx: &mpsc::Sender<Vec<u8>>) {
    let st = engine.get_status();
    let (w, h) = st
        .screens
        .get(st.monitor)
        .map(|m| (m.width, m.height))
        .unwrap_or((1920, 1080));
    let info = serde_json::json!({
        "count": st.count,
        "monitor": st.monitor,
        "w": w,
        "h": h
    })
    .to_string();
    let _ = tx.send(encode_vid_packet(PKT_MON_INFO, info.as_bytes())).await;
}
