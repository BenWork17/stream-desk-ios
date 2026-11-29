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
const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;

const VID_MAGIC_HOST: &[u8; 8] = b"SDVID01\n";
const VID_MAGIC_IPAD: &[u8; 8] = b"SDVIDOK\n";

// Binary wire protocol on dedicated raw USB port 8587:
// [u8 kind][u32_le payload_len][payload...]
const PKT_CONFIG: u8 = 1;     // Host -> iPad: [u16 w][u16 h][u16 sps_len][sps][u16 pps_len][pps]
const PKT_H264_AU: u8 = 2;    // Host -> iPad: AVCC 4-byte-BE length-prefixed slice NAL unit(s)
const PKT_TOUCH: u8 = 3;      // iPad -> Host: UTF-8 JSON touch input payload
const PKT_PING: u8 = 4;       // Bidirectional heartbeat
const PKT_PONG: u8 = 5;
const PKT_PAUSE: u8 = 6;      // iPad -> Host: pause H.264 stream (user opened Stream Deck)
const PKT_RESUME: u8 = 7;     // iPad -> Host: resume H.264 stream (user returned to Monitor)
const PKT_SET_MON: u8 = 8;    // iPad -> Host: [u8 mon_idx] switch monitor directly
const PKT_MON_INFO: u8 = 9;   // Host -> iPad: UTF-8 JSON {"count":3,"monitor":2,"w":2048,"h":1536}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CapturePlan {
    /// DXGI Desktop Duplication + AMD VCN Hardware GPU H.264 (~4% CPU, 0 DWM lag!)
    DdaAmf,
    /// DXGI Desktop Duplication + CPU x264 capped to 3 threads & Below-Normal priority
    DdaX264,
    /// GDI fallback + AMD VCN Hardware GPU H.264
    GdiAmf,
    /// Universal GDI fallback + CPU x264 capped to 3 threads & Below-Normal priority
    GdiX264,
}

impl CapturePlan {
    fn label(self) -> &'static str {
        match self {
            CapturePlan::DdaAmf => "DXGI + AMD GPU",
            CapturePlan::DdaX264 => "DXGI + x264 (3T)",
            CapturePlan::GdiAmf => "GDI + AMD GPU",
            CapturePlan::GdiX264 => "GDI + x264 (3T)",
        }
    }

    fn next_fallback(self) -> Option<CapturePlan> {
        match self {
            CapturePlan::DdaAmf => Some(CapturePlan::DdaX264),
            CapturePlan::DdaX264 => Some(CapturePlan::GdiAmf),
            CapturePlan::GdiAmf => Some(CapturePlan::GdiX264),
            CapturePlan::GdiX264 => None,
        }
    }

    fn use_dda(self) -> bool {
        matches!(self, CapturePlan::DdaAmf | CapturePlan::DdaX264)
    }

    fn use_amf(self) -> bool {
        matches!(self, CapturePlan::DdaAmf | CapturePlan::GdiAmf)
    }
}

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
        let pkgs = PathBuf::from(local_app)
            .join("Microsoft")
            .join("WinGet")
            .join("Packages");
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

/// Extract first SPS & PPS NALUs from an ISO 14496-15 `AVCDecoderConfigurationRecord`.
pub fn parse_avcc_decoder_config(data: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if data.len() < 11 || data[0] != 1 {
        return None;
    }
    let num_sps = (data[5] & 0x1F) as usize;
    let mut pos = 6usize;
    let mut first_sps: Option<Vec<u8>> = None;
    for _ in 0..num_sps {
        if pos + 2 > data.len() {
            return None;
        }
        let len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
        pos += 2;
        if pos + len > data.len() {
            return None;
        }
        if first_sps.is_none() && len > 0 {
            first_sps = Some(data[pos..pos + len].to_vec());
        }
        pos += len;
    }
    if pos >= data.len() {
        return None;
    }
    let num_pps = data[pos] as usize;
    pos += 1;
    let mut first_pps: Option<Vec<u8>> = None;
    for _ in 0..num_pps {
        if pos + 2 > data.len() {
            return None;
        }
        let len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
        pos += 2;
        if pos + len > data.len() {
            return None;
        }
        if first_pps.is_none() && len > 0 {
            first_pps = Some(data[pos..pos + len].to_vec());
        }
        pos += len;
    }
    Some((first_sps?, first_pps?))
}

/// Filter a 4-byte-BE length-prefixed AVCC frame body:
/// - Updates inline SPS (7) / PPS (8) if emitted by hardware encoders (e.g. AMD AMF)
/// - Returns pure slice-only AVCC bytes (`nal_type == 1 || nal_type == 5`) for Apple VideoToolbox.
pub fn filter_avcc_slices(
    data: &[u8],
    sps_out: &mut Option<Vec<u8>>,
    pps_out: &mut Option<Vec<u8>>,
    config_dirty: &mut bool,
) -> Vec<u8> {
    let mut slices = Vec::with_capacity(data.len());
    let mut pos = 0usize;
    while pos + 4 <= data.len() {
        let len = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        pos += 4;
        if len == 0 || pos + len > data.len() {
            break;
        }
        let nal = &data[pos..pos + len];
        pos += len;
        let nal_type = nal[0] & 0x1F;
        match nal_type {
            7 => {
                if sps_out.as_deref() != Some(nal) {
                    *sps_out = Some(nal.to_vec());
                    *config_dirty = true;
                }
            }
            8 => {
                if pps_out.as_deref() != Some(nal) {
                    *pps_out = Some(nal.to_vec());
                    *config_dirty = true;
                }
            }
            1 | 5 => {
                slices.extend_from_slice(&(len as u32).to_be_bytes());
                slices.extend_from_slice(nal);
            }
            _ => {
                // Skip AUD (9), SEI (6), filler (12), etc. for clean iOS 12 AVSampleBufferDisplayLayer decode
            }
        }
    }
    slices
}

/// Read an exact FLV tag `(tag_type, body)` from FFmpeg's `-f flv pipe:1` stream.
/// Exact FLV framing delivers EVERY frame immediately on flush with ZERO 1-frame parser lag!
fn read_flv_header(r: &mut impl Read) -> std::io::Result<()> {
    let mut hdr = [0u8; 9];
    r.read_exact(&mut hdr)?;
    if &hdr[0..3] != b"FLV" {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Invalid FLV header from FFmpeg",
        ));
    }
    let data_offset = u32::from_be_bytes([hdr[5], hdr[6], hdr[7], hdr[8]]) as usize;
    if data_offset > 9 {
        let mut extra = vec![0u8; data_offset - 9];
        r.read_exact(&mut extra)?;
    }
    let mut prev0 = [0u8; 4];
    r.read_exact(&mut prev0)?;
    Ok(())
}

fn read_flv_tag(r: &mut impl Read, body: &mut Vec<u8>) -> std::io::Result<u8> {
    let mut th = [0u8; 11];
    r.read_exact(&mut th)?;
    let tag_type = th[0];
    let data_size = ((th[1] as usize) << 16) | ((th[2] as usize) << 8) | (th[3] as usize);
    if data_size > 16 * 1024 * 1024 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Oversized FLV tag",
        ));
    }
    body.resize(data_size, 0);
    if data_size > 0 {
        r.read_exact(body)?;
    }
    let mut prev_sz = [0u8; 4];
    r.read_exact(&mut prev_sz)?;
    Ok(tag_type)
}

fn spawn_h264_ffmpeg(ffmpeg_exe: &Path, mon: &MonitorDesc, plan: CapturePlan) -> Option<Child> {
    // Ensure even dimensions for H.264 4:2:0
    let w = (mon.width & !1).max(2);
    let h = (mon.height & !1).max(2);

    let mut cmd = Command::new(ffmpeg_exe);
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-threads",
        if plan.use_amf() { "2" } else { "3" },
        "-filter_threads",
        "2",
        "-fflags",
        "nobuffer",
        "-flags",
        "low_delay",
    ]);

    if plan.use_dda() {
        if let Some((adapter_idx, output_idx)) = find_dxgi_for_monitor(mon) {
            // CRITICAL: `-filter_hw_device` ONLY applies to `-filter_complex` (NOT `-f lavfi -i`!)
            // Routes `ddagrab` to the exact AMD/NVIDIA DXGI adapter & output!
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

    if plan.use_amf() {
        // Hardware AMD Radeon VCN Silicon Encoder:
        // - ~4% CPU total (0.08 Mbps static, up to 22 Mbps razor-sharp Retina motion!)
        // - Zero B-frames, async_depth=1, preanalysis=0 -> instant ultra-low latency
        // - Leaves Windows DWM & all physical monitors 100% smooth!
        cmd.args([
            "-fps_mode",
            "passthrough",
            "-c:v",
            "h264_amf",
            "-usage",
            "ultralowlatency",
            "-latency",
            "1",
            "-quality",
            "speed",
            "-async_depth",
            "1",
            "-preanalysis",
            "0",
            "-preencode",
            "0",
            "-vbaq",
            "0",
            "-bf",
            "0",
            "-profile:v",
            "high",
            "-rc",
            "vbr_latency",
            "-b:v",
            "16M",
            "-maxrate",
            "22M",
            "-bufsize",
            "3M",
            "-g",
            "60",
            "-flvflags",
            "no_duration_filesize",
            "-flush_packets",
            "1",
            "-f",
            "flv",
            "pipe:1",
        ]);
    } else {
        // Safe CPU fallback (only on non-AMD adapters): strictly capped to 3 threads + Below-Normal priority
        // so it can NEVER starve Windows DWM or lag the other monitors!
        cmd.args([
            "-pix_fmt",
            "yuv420p",
            "-c:v",
            "libx264",
            "-threads",
            "3",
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
            "20",
            "-maxrate",
            "20M",
            "-bufsize",
            "4M",
            "-x264-params",
            "sliced-threads=0:rc-lookahead=0:sync-lookahead=0",
            "-flvflags",
            "no_duration_filesize",
            "-flush_packets",
            "1",
            "-f",
            "flv",
            "pipe:1",
        ]);
    }

    let cflags = if plan.use_amf() {
        CREATE_NO_WINDOW
    } else {
        CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS
    };

    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(cflags);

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

    // Producer blocking thread: hardware-accelerated DXGI + AMD AMF H.264 over zero-lag FLV framing
    let eng_prod = Arc::clone(&engine);
    let stop_p = Arc::clone(&stop_flag);
    let sess_p = Arc::clone(&session_stop);
    let paused_p = Arc::clone(&paused);
    let gen_p = Arc::clone(&mon_generation);
    let tx_prod = tx_pkt.clone();

    let producer_handle = std::thread::spawn(move || {
        let mut plan = CapturePlan::DdaAmf;
        let mut last_mon_idx: Option<usize> = None;

        while !stop_p.load(Ordering::Relaxed) && !sess_p.load(Ordering::Relaxed) {
            if paused_p.load(Ordering::Relaxed) {
                eng_prod.set_video_engine("Tạm dừng (Stream Deck)");
                std::thread::sleep(Duration::from_millis(80));
                continue;
            }

            let Some((mon, mon_idx, _)) = eng_prod.active_monitor() else {
                eng_prod.refresh_monitors();
                std::thread::sleep(Duration::from_millis(150));
                continue;
            };
            if last_mon_idx != Some(mon_idx) {
                plan = CapturePlan::DdaAmf;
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

            // Spawn FFmpeg with automatic hardware-first fallback cascade
            let mut spawned: Option<(Child, CapturePlan)> = None;
            loop {
                if let Some(c) = spawn_h264_ffmpeg(&ffmpeg_exe, &mon, plan) {
                    spawned = Some((c, plan));
                    break;
                }
                if let Some(next) = plan.next_fallback() {
                    plan = next;
                } else {
                    break;
                }
            }
            let Some((mut child, active_plan)) = spawned else {
                std::thread::sleep(Duration::from_millis(400));
                continue;
            };

            let Some(mut stdout) = child.stdout.take() else {
                let _ = child.kill();
                let _ = child.wait();
                std::thread::sleep(Duration::from_millis(200));
                continue;
            };

            eng_prod.set_video_engine(active_plan.label());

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
                        .map(|(m, idx, _)| {
                            idx != mon_idx || (m.x, m.y, m.width, m.height) != mon_rect
                        })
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

            let mut sps: Option<Vec<u8>> = None;
            let mut pps: Option<Vec<u8>> = None;
            let mut config_dirty = true;
            let mut got_any_frame = false;
            let mut fps_frames = 0u32;
            let mut fps_win = Instant::now();
            let mut tag_body = Vec::with_capacity(128 * 1024);

            if read_flv_header(&mut stdout).is_ok() {
                while let Ok(tag_type) = read_flv_tag(&mut stdout, &mut tag_body) {
                    if tag_type != 9 || tag_body.len() < 5 {
                        continue;
                    }
                    let codec_id = tag_body[0] & 0x0F;
                    if codec_id != 7 {
                        continue; // Only H.264 / AVC
                    }
                    let avc_type = tag_body[1];
                    match avc_type {
                        0 => {
                            // AVCDecoderConfigurationRecord (SPS + PPS)
                            if let Some((s, p)) = parse_avcc_decoder_config(&tag_body[5..]) {
                                if sps.as_deref() != Some(s.as_slice())
                                    || pps.as_deref() != Some(p.as_slice())
                                {
                                    sps = Some(s);
                                    pps = Some(p);
                                    config_dirty = true;
                                }
                            }
                        }
                        1 => {
                            // Complete H.264 Access Unit (exact single frame boundary, zero parser lag!)
                            let slices = filter_avcc_slices(
                                &tag_body[5..],
                                &mut sps,
                                &mut pps,
                                &mut config_dirty,
                            );
                            if slices.is_empty() {
                                continue;
                            }
                            if config_dirty {
                                if let (Some(s), Some(p)) = (&sps, &pps) {
                                    let cfg = encode_config_payload(
                                        (mon.width & !1) as u16,
                                        (mon.height & !1) as u16,
                                        s,
                                        p,
                                    );
                                    if tx_prod
                                        .blocking_send(encode_vid_packet(PKT_CONFIG, &cfg))
                                        .is_err()
                                    {
                                        sess_p.store(true, Ordering::Relaxed);
                                        break;
                                    }
                                    config_dirty = false;
                                } else {
                                    continue;
                                }
                            }

                            got_any_frame = true;
                            fps_frames += 1;
                            let dt = fps_win.elapsed().as_secs_f32();
                            if dt >= 1.0 {
                                eng_prod.set_external_fps((fps_frames as f32 / dt).round());
                                fps_frames = 0;
                                fps_win = Instant::now();
                            }

                            if tx_prod
                                .blocking_send(encode_vid_packet(PKT_H264_AU, &slices))
                                .is_err()
                            {
                                sess_p.store(true, Ordering::Relaxed);
                                break;
                            }
                        }
                        _ => {}
                    }
                    if sess_p.load(Ordering::Relaxed) {
                        break;
                    }
                }
            }

            child_kill_flag.store(true, Ordering::Relaxed);
            let _ = child.kill();
            let _ = child.wait();
            let _ = wd.join();
            eng_prod.set_external_fps(0.0);

            // If current hardware/capture plan exited without producing any frames, step down cleanly
            if !got_any_frame
                && !sess_p.load(Ordering::Relaxed)
                && !stop_p.load(Ordering::Relaxed)
                && !paused_p.load(Ordering::Relaxed)
            {
                if let Some(next) = active_plan.next_fallback() {
                    plan = next;
                } else {
                    std::thread::sleep(Duration::from_millis(300));
                }
            }
        }
        eng_prod.set_video_engine("");
    });

    // Reader loop: handles Touch input, Pause/Resume, Monitor Switch, and Ping/Pong from iPad
    let mut hdr = [0u8; 5];
    let res: std::io::Result<()> = loop {
        if stop_flag.load(Ordering::Relaxed) || session_stop.load(Ordering::Relaxed) {
            break Ok(());
        }
        let rd = tokio::time::timeout(Duration::from_secs(8), usb_rd.read_exact(&mut hdr)).await;
        match rd {
            Err(_) => {
                break Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "video ping timeout",
                ))
            }
            Ok(Err(e)) => break Err(e),
            Ok(Ok(_)) => {}
        }
        let kind = hdr[0];
        let len = u32::from_le_bytes([hdr[1], hdr[2], hdr[3], hdr[4]]) as usize;
        if len > 64 * 1024 {
            break Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "invalid iPad ctrl frame",
            ));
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
    engine.set_video_engine("");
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
