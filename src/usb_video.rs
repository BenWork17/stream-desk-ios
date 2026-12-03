use crate::server::SharedEngine;
use crate::usb_mux::{connect_usbmux_raw, IPAD_VIDEO_PORT};
use crate::wgc_capture::{
    is_wgc_supported, preferred_d3d12_encode_adapter, run_wgc_nv12_pump,
};
use crate::win_capture::{find_dxgi_for_monitor, MonitorDesc};
use std::io::Read;
use std::net::SocketAddr;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;

const VID_MAGIC_HOST: &[u8; 8] = b"SDVID01\n";
const VID_MAGIC_V2: &[u8; 8] = b"SDVID02\n";
const VID_MAGIC_IPAD: &[u8; 8] = b"SDVIDOK\n";
const VID_MAGIC_DENY: &[u8; 8] = b"SDVIDNO\n";

pub const DISCOVERY_UDP_PORT: u16 = 8588;
pub const DISCOVERY_MAGIC: &[u8] = b"STREAMDESK_DISCOVER";

// Binary wire protocol on dedicated raw USB/Wi-Fi port 8587:
// [u8 kind][u32_le payload_len][payload...]
const PKT_CONFIG: u8 = 1;      // Host -> Client: [u16 w][u16 h][u16 sps_len][sps][u16 pps_len][pps]
const PKT_H264_AU: u8 = 2;     // Host -> Client: AVCC 4-byte-BE length-prefixed slice NAL unit(s)
const PKT_TOUCH: u8 = 3;       // Client -> Host: UTF-8 JSON touch/trackpad/keyboard input payload
const PKT_PING: u8 = 4;        // Bidirectional heartbeat
const PKT_PONG: u8 = 5;
const PKT_PAUSE: u8 = 6;       // Client -> Host: pause H.264 stream (user opened Stream Deck)
const PKT_RESUME: u8 = 7;      // Client -> Host: resume H.264 stream (user returned to Monitor)
const PKT_SET_MON: u8 = 8;     // Client -> Host: [u8 mon_idx] switch monitor directly
const PKT_MON_INFO: u8 = 9;    // Host -> Client: UTF-8 JSON {"count":3,"monitor":2,"w":2048,"h":1536}
const PKT_REQ_IDR: u8 = 10;    // Client -> Host: request immediate SPS/PPS + IDR recovery frame
const PKT_CLIENT_CAPS: u8 = 11; // Client -> Host: UTF-8 JSON device resolution/Hz/platform/profile

#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct ClientCaps {
    #[serde(default)]
    pub w: u32,
    #[serde(default)]
    pub h: u32,
    #[serde(default)]
    pub hz: u32,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub transport: String,
    #[serde(default)]
    pub profile: String,
    #[serde(default)]
    pub name: String,
}

pub fn parse_client_caps(payload: &[u8]) -> Option<ClientCaps> {
    let mut caps: ClientCaps = serde_json::from_slice(payload).ok()?;
    caps.w = caps.w.min(7680);
    caps.h = caps.h.min(4320);
    caps.hz = caps.hz.min(240);
    Some(caps)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CapturePlan {
    /// Tier 1 (Best): Native Windows.Graphics.Capture (OBS-grade async, zero DWM lock!)
    ///                + GPU VideoProcessor NV12 + DirectX 12 Video Encode (NVIDIA/Primary GPU, 60 FPS!)
    WgcD3d12Gpu,
    /// Tier 2: Native WGC async capture + AMD VCN hardware H.264
    WgcAmfGpu,
    /// Tier 3: Native WGC async capture + Windows Media Foundation hardware H.264
    WgcMfGpu,
    /// Tier 4: Native WGC async capture + safe 3-thread Below-Normal x264
    WgcX264,
    /// Tier 5: Legacy DXGI ddagrab + AMD VCN NV12 (fallback if WGC unavailable)
    DdaAmfNv12,
    /// Tier 6: Legacy DXGI ddagrab + safe 3-thread x264
    DdaX264,
    /// Tier 7: Universal GDI fallback + safe 3-thread x264
    GdiX264,
}

impl CapturePlan {
    fn label(self) -> &'static str {
        match self {
            CapturePlan::WgcD3d12Gpu => "WGC + D3D12 GPU",
            CapturePlan::WgcAmfGpu => "WGC + AMD GPU",
            CapturePlan::WgcMfGpu => "WGC + WinMF GPU",
            CapturePlan::WgcX264 => "WGC + x264 (3T)",
            CapturePlan::DdaAmfNv12 => "DXGI + AMD GPU",
            CapturePlan::DdaX264 => "DXGI + x264 (3T)",
            CapturePlan::GdiX264 => "GDI + x264 (3T)",
        }
    }

    fn uses_wgc(self) -> bool {
        matches!(
            self,
            CapturePlan::WgcD3d12Gpu
                | CapturePlan::WgcAmfGpu
                | CapturePlan::WgcMfGpu
                | CapturePlan::WgcX264
        )
    }

    fn next_fallback(self) -> Option<CapturePlan> {
        match self {
            CapturePlan::WgcD3d12Gpu => Some(CapturePlan::WgcAmfGpu),
            CapturePlan::WgcAmfGpu => Some(CapturePlan::WgcMfGpu),
            CapturePlan::WgcMfGpu => Some(CapturePlan::WgcX264),
            CapturePlan::WgcX264 => Some(CapturePlan::DdaAmfNv12),
            CapturePlan::DdaAmfNv12 => Some(CapturePlan::DdaX264),
            CapturePlan::DdaX264 => Some(CapturePlan::GdiX264),
            CapturePlan::GdiX264 => None,
        }
    }
}

struct SpawnedPipeline {
    encode_child: Child,
    wgc_stop: Option<Arc<AtomicBool>>,
    wgc_thread: Option<std::thread::JoinHandle<()>>,
    wgc_err: Arc<Mutex<String>>,
}

impl SpawnedPipeline {
    fn pid(&self) -> u32 {
        self.encode_child.id()
    }

    fn cleanup(mut self) -> String {
        if let Some(st) = &self.wgc_stop {
            st.store(true, Ordering::Relaxed);
        }
        let _ = self.encode_child.kill();
        let _ = self.encode_child.wait();

        let mut err_text = String::new();
        if let Some(mut se) = self.encode_child.stderr.take() {
            let mut buf = [0u8; 1024];
            if let Ok(n) = se.read(&mut buf) {
                err_text.push_str(&String::from_utf8_lossy(&buf[..n]));
            }
        }
        if let Some(th) = self.wgc_thread.take() {
            let _ = th.join();
        }
        let wgc_msg = self
            .wgc_err
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        if !wgc_msg.is_empty() {
            return wgc_msg;
        }
        err_text
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim()
            .to_string()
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
/// Rejects empty placeholder records (`profile_idc == 0`) emitted by some HW encoders before frame 0.
pub fn parse_avcc_decoder_config(data: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if data.len() < 11 || data[0] != 1 || data[1] == 0 {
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
/// - Updates inline SPS (7) / PPS (8) emitted by hardware encoders (D3D12VA / AMD AMF)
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
        let len =
            u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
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
            _ => {}
        }
    }
    slices
}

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

/// Resolve USB/Wi-Fi H.264 output resolution, FPS cap, and bitrate budget for the chosen performance profile.
pub fn resolve_video_profile_ex(
    profile: &str,
    mon: &MonitorDesc,
    is_wifi: bool,
    client_hz: u32,
) -> (u32, u32, u32, &'static str, &'static str) {
    let raw_w = (mon.width & !1).max(2) as u32;
    let raw_h = (mon.height & !1).max(2) as u32;
    let scale_cap = |max_w: u32| -> (u32, u32) {
        if raw_w <= max_w {
            (raw_w, raw_h)
        } else {
            let w = (max_w & !1).max(2);
            let h = (((raw_h as f64) * (w as f64) / (raw_w as f64)).round() as u32 & !1).max(2);
            (w, h)
        }
    };
    match profile {
        "pro_120" => {
            let fps = if client_hz == 0 || client_hz >= 100 {
                120
            } else {
                60
            };
            if is_wifi {
                (raw_w, raw_h, fps, "18M", "26M")
            } else {
                (raw_w, raw_h, fps, "32M", "44M")
            }
        }
        "balanced_60" => {
            let (w, h) = scale_cap(1600);
            if is_wifi {
                (w, h, 60, "12M", "18M")
            } else {
                (w, h, 60, "18M", "26M")
            }
        }
        "eco_30" => {
            let (w, h) = scale_cap(1600);
            if is_wifi {
                (w, h, 30, "8M", "12M")
            } else {
                (w, h, 30, "12M", "18M")
            }
        }
        _ => {
            if is_wifi {
                (raw_w, raw_h, 60, "14M", "20M")
            } else {
                (raw_w, raw_h, 60, "26M", "36M")
            }
        }
    }
}

/// Resolve USB H.264 output resolution, FPS cap, and bitrate budget for the chosen performance profile.
pub fn resolve_video_profile(
    profile: &str,
    mon: &MonitorDesc,
) -> (u32, u32, u32, &'static str, &'static str) {
    resolve_video_profile_ex(profile, mon, false, 60)
}

fn spawn_h264_pipeline(
    ffmpeg_exe: &Path,
    mon: &MonitorDesc,
    plan: CapturePlan,
    profile: &str,
    is_wifi: bool,
    client_hz: u32,
) -> Option<SpawnedPipeline> {
    let (w, h, target_fps, bitrate, maxrate) =
        resolve_video_profile_ex(profile, mon, is_wifi, client_hz);
    let fps_str = target_fps.to_string();
    // Long GOP over reliable TCP (0% packet loss): eliminates periodic 2-6s forced-IDR QP pumping!
    // Client decoder error/resume recovery uses on-demand PKT_REQ_IDR instead of short 1s keyframe intervals.
    let gop_frames: u32 = if target_fps <= 30 {
        300
    } else if target_fps >= 100 {
        1200
    } else {
        600
    };
    let gop_str = gop_frames.to_string();
    let wgc_err = Arc::new(Mutex::new(String::new()));

    if plan.uses_wgc() {
        if !is_wgc_supported() {
            return None;
        }
        let is_sw = plan == CapturePlan::WgcX264;
        let mut cmd = Command::new(ffmpeg_exe);
        cmd.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-threads",
            if is_sw { "3" } else { "2" },
            "-probesize",
            "32",
            "-analyzeduration",
            "0",
            "-fflags",
            "nobuffer",
            "-flags",
            "low_delay",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "nv12",
            "-s",
            &format!("{}x{}", w, h),
            "-framerate",
            &fps_str,
            "-i",
            "pipe:0",
        ]);

        match plan {
            CapturePlan::WgcD3d12Gpu => {
                // CRITICAL hardware constraints verified on GTX 1650 + AMD Vega (FFmpeg 9.0.2):
                // 1. Always use `-profile:v main` (NOT `high`, which emits corrupt intra MBs on GTX 1650).
                // 2. NEVER pass `-intra_refresh_mode` (crashes GTX 1650 D3D12VA with -1313558101).
                // 3. Use `-rc_mode QVBR` ONLY on NVIDIA (AMD Vega D3D12VA QVBR emits QP=0 @ 115 Mbps!).
                let (enc_idx, is_nvidia) = preferred_d3d12_encode_adapter();
                let enc_dev = format!("d3d12va=enc:{}", enc_idx);
                let qvbr_q = if is_wifi || profile == "balanced_60" || profile == "eco_30" {
                    "20"
                } else {
                    "18"
                };
                cmd.args([
                    "-init_hw_device",
                    &enc_dev,
                    "-filter_hw_device",
                    "enc",
                    "-vf",
                    "hwupload",
                    "-fps_mode",
                    "passthrough",
                    "-c:v",
                    "h264_d3d12va",
                    "-profile:v",
                    "main",
                    "-bf",
                    "0",
                    "-async_depth",
                    "1",
                ]);
                if is_nvidia {
                    cmd.args([
                        "-rc_mode",
                        "QVBR",
                        "-global_quality",
                        qvbr_q,
                        "-b:v",
                        bitrate,
                        "-maxrate",
                        maxrate,
                        "-bufsize",
                        "24M",
                        "-g",
                        &gop_str,
                    ]);
                } else {
                    cmd.args([
                        "-rc_mode",
                        "VBR",
                        "-b:v",
                        bitrate,
                        "-maxrate",
                        maxrate,
                        "-bufsize",
                        "24M",
                        "-g",
                        &gop_str,
                    ]);
                }
            }
            CapturePlan::WgcAmfGpu => {
                // Use `-usage lowlatency -rc vbr_peak` (NOT `ultralowlatency` + `vbr_latency` which hard-caps
                // AU size at ~55 KB on AMD VCN, causing -36.6 dB periodic IDR blur flashes!).
                cmd.args([
                    "-fps_mode",
                    "passthrough",
                    "-c:v",
                    "h264_amf",
                    "-usage",
                    "lowlatency",
                    "-quality",
                    "balanced",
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
                    "main",
                    "-rc",
                    "vbr_peak",
                    "-b:v",
                    bitrate,
                    "-maxrate",
                    maxrate,
                    "-bufsize",
                    "24M",
                    "-g",
                    &gop_str,
                ]);
            }
            CapturePlan::WgcMfGpu => {
                cmd.args([
                    "-fps_mode",
                    "passthrough",
                    "-c:v",
                    "h264_mf",
                    "-hw_encoding",
                    "1",
                    "-scenario",
                    "display_remoting",
                    "-rate_control",
                    "ld_vbr",
                    "-b:v",
                    bitrate,
                    "-maxrate",
                    maxrate,
                    "-g",
                    &gop_str,
                    "-bf",
                    "0",
                ]);
            }
            CapturePlan::WgcX264 => {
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
                    &gop_str,
                    "-keyint_min",
                    &gop_str,
                    "-crf",
                    "20",
                    "-maxrate",
                    maxrate,
                    "-bufsize",
                    "4M",
                    "-x264-params",
                    "sliced-threads=0:rc-lookahead=0:sync-lookahead=0",
                ]);
            }
            _ => unreachable!(),
        }

        cmd.args([
            "-flvflags",
            "no_duration_filesize",
            "-flush_packets",
            "1",
            "-f",
            "flv",
            "pipe:1",
        ]);

        // Always keep FFmpeg at BELOW_NORMAL priority so DWM & foreground 240Hz/144Hz apps never stutter!
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);

        let mut encode_child = cmd.spawn().ok()?;
        let stdin = encode_child.stdin.take()?;

        let wgc_stop = Arc::new(AtomicBool::new(false));
        let stop_th = Arc::clone(&wgc_stop);
        let err_th = Arc::clone(&wgc_err);
        let mon_clone = mon.clone();
        let wgc_thread = std::thread::spawn(move || {
            if let Err(e) = run_wgc_nv12_pump(&mon_clone, w, h, target_fps, stop_th, stdin) {
                if let Ok(mut g) = err_th.lock() {
                    *g = e;
                }
            }
        });

        return Some(SpawnedPipeline {
            encode_child,
            wgc_stop: Some(wgc_stop),
            wgc_thread: Some(wgc_thread),
            wgc_err,
        });
    }

    // Legacy fallback tiers (DdaAmfNv12, DdaX264, GdiX264) if WGC is unavailable
    let mut cmd = Command::new(ffmpeg_exe);
    let is_sw = matches!(plan, CapturePlan::DdaX264 | CapturePlan::GdiX264);
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-threads",
        if is_sw { "3" } else { "2" },
        "-filter_threads",
        "2",
        "-fflags",
        "nobuffer",
        "-flags",
        "low_delay",
    ]);

    if plan == CapturePlan::GdiX264 {
        cmd.args([
            "-f",
            "gdigrab",
            "-framerate",
            &fps_str,
            "-draw_mouse",
            "1",
            "-offset_x",
            &mon.x.to_string(),
            "-offset_y",
            &mon.y.to_string(),
            "-video_size",
            &format!("{}x{}", (mon.width & !1).max(2), (mon.height & !1).max(2)),
            "-i",
            "desktop",
        ]);
    } else {
        let (adapter_idx, output_idx) = find_dxgi_for_monitor(mon)?;
        let filter_chain = if plan == CapturePlan::DdaAmfNv12 {
            format!(
                "ddagrab=output_idx={}:framerate={}:draw_mouse=1:dup_frames=1,hwdownload,format=bgra,format=nv12",
                output_idx, target_fps
            )
        } else {
            format!(
                "ddagrab=output_idx={}:framerate={}:draw_mouse=1:dup_frames=1,hwdownload,format=bgra",
                output_idx, target_fps
            )
        };
        cmd.args([
            "-init_hw_device",
            &format!("d3d11va=dda:{}", adapter_idx),
            "-filter_hw_device",
            "dda",
            "-filter_complex",
            &filter_chain,
        ]);
    }

    if plan == CapturePlan::DdaAmfNv12 {
        cmd.args([
            "-fps_mode",
            "passthrough",
            "-c:v",
            "h264_amf",
            "-usage",
            "lowlatency",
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
            "main",
            "-rc",
            "vbr_peak",
            "-b:v",
            bitrate,
            "-maxrate",
            maxrate,
            "-bufsize",
            "24M",
            "-g",
            &gop_str,
        ]);
    } else {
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
            &gop_str,
            "-keyint_min",
            &gop_str,
            "-crf",
            "20",
            "-maxrate",
            maxrate,
            "-bufsize",
            "4M",
            "-x264-params",
            "sliced-threads=0:rc-lookahead=0:sync-lookahead=0",
        ]);
    }

    cmd.args([
        "-flvflags",
        "no_duration_filesize",
        "-flush_packets",
        "1",
        "-f",
        "flv",
        "pipe:1",
    ]);

    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);

    let encode_child = cmd.spawn().ok()?;
    Some(SpawnedPipeline {
        encode_child,
        wgc_stop: None,
        wgc_thread: None,
        wgc_err,
    })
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
                    false,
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

/// Authenticate an inbound TCP video client on port 8587.
/// - Loopback (`127.0.0.1` / `::1`, e.g. Android `adb reverse`): accepts `SDVID01\n` (zero-PIN) or `SDVID02\n` + PIN.
/// - Non-loopback LAN/Wi-Fi (iOS/Android Wi-Fi H.264): REQUIRES `SDVID02\n` + `[u8 pin_len (0..=64)][pin_utf8]` verified via `SharedEngine::verify_lan_pin`.
/// Returns `Ok(is_wifi)` after sending `SDVIDOK\n`, or `Err` after sending `SDVIDNO\n`.
pub async fn accept_inbound_video_handshake(
    stream: &mut tokio::net::TcpStream,
    peer: SocketAddr,
    engine: &SharedEngine,
) -> std::io::Result<bool> {
    let mut magic = [0u8; 8];
    tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut magic))
        .await
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "video handshake timeout"))??;

    if &magic == VID_MAGIC_HOST {
        if peer.ip().is_loopback() {
            stream.write_all(VID_MAGIC_IPAD).await?;
            return Ok(false);
        }
        let _ = stream.write_all(VID_MAGIC_DENY).await;
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "SDVID01 requires loopback transport",
        ));
    }

    if &magic == VID_MAGIC_V2 {
        let mut len_buf = [0u8; 1];
        tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut len_buf))
            .await
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "pin len timeout"))??;
        let pin_len = len_buf[0] as usize;
        if pin_len > 64 {
            let _ = stream.write_all(VID_MAGIC_DENY).await;
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "invalid PIN length",
            ));
        }
        let mut pin_bytes = vec![0u8; pin_len];
        if pin_len > 0 {
            tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut pin_bytes))
                .await
                .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "pin timeout"))??;
        }
        let pin_str = std::str::from_utf8(&pin_bytes).unwrap_or("");
        if engine.verify_lan_pin(peer.ip(), pin_str) {
            stream.write_all(VID_MAGIC_IPAD).await?;
            return Ok(!peer.ip().is_loopback());
        }
        let _ = stream.write_all(VID_MAGIC_DENY).await;
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "invalid PIN",
        ));
    }

    let _ = stream.write_all(VID_MAGIC_DENY).await;
    Err(std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        "unknown video handshake magic",
    ))
}

/// Spawn the inbound TCP H.264 video listener on `0.0.0.0:8587` for Android USB (`adb reverse`),
/// Android Wi-Fi H.264, and iOS 12–18+ Wi-Fi H.264 clients.
pub fn spawn_tcp_video_listener(
    rt: &tokio::runtime::Runtime,
    root_dir: PathBuf,
    engine: Arc<SharedEngine>,
    stop_flag: Arc<AtomicBool>,
) {
    rt.spawn(async move {
        let addr = SocketAddr::from(([0, 0, 0, 0], IPAD_VIDEO_PORT));
        let Ok(listener) = tokio::net::TcpListener::bind(addr).await else {
            return;
        };
        while !stop_flag.load(Ordering::Relaxed) {
            match tokio::time::timeout(Duration::from_millis(500), listener.accept()).await {
                Ok(Ok((mut stream, peer))) => {
                    let root = root_dir.clone();
                    let eng = Arc::clone(&engine);
                    let stop = Arc::clone(&stop_flag);
                    tokio::spawn(async move {
                        let _ = stream.set_nodelay(true);
                        let is_wifi = match accept_inbound_video_handshake(&mut stream, peer, &eng).await {
                            Ok(w) => w,
                            Err(_) => return,
                        };
                        let Some(ffmpeg_exe) = find_ffmpeg_exe(&root) else {
                            return;
                        };
                        let _ = run_video_session(stream, ffmpeg_exe, eng, stop, is_wifi).await;
                    });
                }
                Ok(Err(_)) => {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                Err(_) => {}
            }
        }
    });
}

/// Spawn the zero-config UDP LAN discovery responder on `0.0.0.0:8588`.
/// Replies to `"STREAMDESK_DISCOVER"` probes with host metadata JSON.
pub fn spawn_udp_discovery_responder(
    rt: &tokio::runtime::Runtime,
    http_port: u16,
    vid_port: u16,
    stop_flag: Arc<AtomicBool>,
) {
    rt.spawn(async move {
        let addr = SocketAddr::from(([0, 0, 0, 0], DISCOVERY_UDP_PORT));
        let Ok(sock) = tokio::net::UdpSocket::bind(addr).await else {
            return;
        };
        let mut buf = [0u8; 256];
        while !stop_flag.load(Ordering::Relaxed) {
            match tokio::time::timeout(Duration::from_millis(500), sock.recv_from(&mut buf)).await {
                Ok(Ok((n, src))) => {
                    let probe = std::str::from_utf8(&buf[..n]).unwrap_or("").trim();
                    if probe.as_bytes() == DISCOVERY_MAGIC {
                        let reply = serde_json::json!({
                            "hostname": crate::config::get_hostname(),
                            "ip": crate::config::get_lan_ip(),
                            "http_port": http_port,
                            "vid_port": vid_port,
                            "version": env!("CARGO_PKG_VERSION"),
                        })
                        .to_string();
                        let _ = sock.send_to(reply.as_bytes(), src).await;
                    }
                }
                Ok(Err(_)) => {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                Err(_) => {}
            }
        }
    });
}

async fn run_video_session(
    usb_stream: tokio::net::TcpStream,
    ffmpeg_exe: PathBuf,
    engine: Arc<SharedEngine>,
    stop_flag: Arc<AtomicBool>,
    is_wifi: bool,
) -> std::io::Result<()> {
    let _ = usb_stream.set_nodelay(true);
    let (mut usb_rd, mut usb_wr) = usb_stream.into_split();

    let session_stop = Arc::new(AtomicBool::new(false));
    let paused = Arc::new(AtomicBool::new(false));
    let mon_generation = Arc::new(AtomicU64::new(0));
    let idr_requested = Arc::new(AtomicBool::new(false));
    let client_caps = Arc::new(Mutex::new(ClientCaps::default()));
    // Ultra-tight 4-frame channel: zero H.264 queue delay over USB/Wi-Fi TCP!
    let (tx_pkt, mut rx_pkt) = mpsc::channel::<Vec<u8>>(4);
    let _video_guard = engine.acquire_native_video();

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

    // Producer blocking thread: OBS-grade async WGC + NVIDIA D3D12VA GPU H.264 over zero-lag FLV
    let eng_prod = Arc::clone(&engine);
    let stop_p = Arc::clone(&stop_flag);
    let sess_p = Arc::clone(&session_stop);
    let paused_p = Arc::clone(&paused);
    let gen_p = Arc::clone(&mon_generation);
    let idr_p = Arc::clone(&idr_requested);
    let caps_p = Arc::clone(&client_caps);
    let tx_prod = tx_pkt.clone();

    let producer_handle = std::thread::spawn(move || {
        let mut plan = CapturePlan::WgcD3d12Gpu;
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
                plan = CapturePlan::WgcD3d12Gpu;
                last_mon_idx = Some(mon_idx);
            }
            let start_gen = gen_p.load(Ordering::Relaxed);
            let start_prof_gen = eng_prod.video_profile_gen.load(Ordering::Relaxed);
            idr_p.store(false, Ordering::Relaxed);
            let cur_profile = eng_prod.get_usb_video_profile();
            let client_hz = caps_p.lock().map(|g| g.hz).unwrap_or(60);
            let (out_w, out_h, _, _, _) =
                resolve_video_profile_ex(&cur_profile, &mon, is_wifi, client_hz);
            let _ = tx_prod.blocking_send(encode_vid_packet(
                PKT_MON_INFO,
                serde_json::json!({
                    "count": eng_prod.get_status().count,
                    "monitor": mon_idx,
                    "w": out_w,
                    "h": out_h
                })
                .to_string()
                .as_bytes(),
            ));

            let mut spawned: Option<(SpawnedPipeline, CapturePlan)> = None;
            loop {
                if let Some(p) = spawn_h264_pipeline(
                    &ffmpeg_exe,
                    &mon,
                    plan,
                    &cur_profile,
                    is_wifi,
                    client_hz,
                ) {
                    spawned = Some((p, plan));
                    break;
                }
                if let Some(next) = plan.next_fallback() {
                    plan = next;
                } else {
                    break;
                }
            }
            let Some((mut pipe, active_plan)) = spawned else {
                std::thread::sleep(Duration::from_millis(400));
                continue;
            };

            let Some(mut stdout) = pipe.encode_child.stdout.take() else {
                let _ = pipe.cleanup();
                std::thread::sleep(Duration::from_millis(200));
                continue;
            };

            if is_wifi {
                eng_prod.set_video_engine(&format!("{} · Wi-Fi", active_plan.label()));
            } else {
                eng_prod.set_video_engine(active_plan.label());
            }

            // Watchdog stops WGC feeder & kills FFmpeg immediately on monitor change / pause / IDR request / exit
            let child_kill_flag = Arc::new(AtomicBool::new(false));
            let kill_done = Arc::clone(&child_kill_flag);
            let killed_by_ctrl = Arc::new(AtomicBool::new(false));
            let killed_ctrl_wd = Arc::clone(&killed_by_ctrl);
            let stop_wd = Arc::clone(&stop_p);
            let sess_wd = Arc::clone(&sess_p);
            let paused_wd = Arc::clone(&paused_p);
            let eng_wd = Arc::clone(&eng_prod);
            let gen_wd = Arc::clone(&gen_p);
            let idr_wd = Arc::clone(&idr_p);
            let child_pid = pipe.pid();
            let wgc_stop_wd = pipe.wgc_stop.clone();
            let mon_rect = (mon.x, mon.y, mon.width, mon.height);

            let wd = std::thread::spawn(move || {
                while !kill_done.load(Ordering::Relaxed) {
                    let cur_mon = eng_wd.active_monitor();
                    let mon_changed = cur_mon
                        .map(|(m, idx, _)| {
                            idx != mon_idx || (m.x, m.y, m.width, m.height) != mon_rect
                        })
                        .unwrap_or(true);
                    let idr_req = idr_wd.swap(false, Ordering::Relaxed);
                    if stop_wd.load(Ordering::Relaxed)
                        || sess_wd.load(Ordering::Relaxed)
                        || paused_wd.load(Ordering::Relaxed)
                        || gen_wd.load(Ordering::Relaxed) != start_gen
                        || eng_wd.video_profile_gen.load(Ordering::Relaxed) != start_prof_gen
                        || mon_changed
                        || idr_req
                    {
                        killed_ctrl_wd.store(true, Ordering::Relaxed);
                        if let Some(ws) = &wgc_stop_wd {
                            ws.store(true, Ordering::Relaxed);
                        }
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
                        continue;
                    }
                    let avc_type = tag_body[1];
                    match avc_type {
                        0 => {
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
                                        out_w as u16,
                                        out_h as u16,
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
            let last_err = pipe.cleanup();
            let _ = wd.join();
            eng_prod.set_external_fps(0.0);

            if !got_any_frame
                && !killed_by_ctrl.load(Ordering::Relaxed)
                && !sess_p.load(Ordering::Relaxed)
                && !stop_p.load(Ordering::Relaxed)
                && !paused_p.load(Ordering::Relaxed)
            {
                if !last_err.is_empty() {
                    eng_prod
                        .set_last_video_error(&format!("{}: {}", active_plan.label(), last_err));
                }
                if let Some(next) = active_plan.next_fallback() {
                    plan = next;
                } else {
                    std::thread::sleep(Duration::from_millis(300));
                }
            } else if got_any_frame {
                eng_prod.set_last_video_error("");
            }
        }
    });

    // Reader loop: handles Touch input, Pause/Resume, Monitor Switch, IDR Recovery, Client Caps, and Ping/Pong
    let mut hdr = [0u8; 5];
    let mut last_idr_req = Instant::now() - Duration::from_secs(10);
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
                "invalid client ctrl frame",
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
                        engine.enqueue_touch(mon, val);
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
            PKT_REQ_IDR => {
                if last_idr_req.elapsed() >= Duration::from_millis(1500) {
                    last_idr_req = Instant::now();
                    idr_requested.store(true, Ordering::Relaxed);
                }
            }
            PKT_CLIENT_CAPS => {
                if let Some(caps) = parse_client_caps(&payload) {
                    let req_prof = caps.profile.trim().to_string();
                    let prev_hz = client_caps.lock().map(|g| g.hz).unwrap_or(0);
                    let new_hz = caps.hz;
                    if let Ok(mut g) = client_caps.lock() {
                        *g = caps;
                    }
                    if matches!(
                        req_prof.as_str(),
                        "ultra_60" | "balanced_60" | "eco_30" | "pro_120"
                    ) && engine.get_usb_video_profile() != req_prof
                    {
                        engine.set_usb_video_profile(req_prof);
                    }
                    if (prev_hz >= 100) != (new_hz >= 100) {
                        mon_generation.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            _ => {}
        }
    };

    session_stop.store(true, Ordering::Relaxed);
    drop(tx_pkt);
    let _ = writer_task.await;
    let _ = producer_handle.join();
    drop(_video_guard);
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
