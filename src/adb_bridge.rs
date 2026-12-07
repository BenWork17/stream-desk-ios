use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::net::{SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const ADB_SERVER_HOST: [u8; 4] = [127, 0, 0, 1];
pub const ADB_SERVER_PORT: u16 = 5037;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_ADB_PAYLOAD: usize = 256 * 1024;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AdbDevice {
    pub serial: String,
    pub state: String,
    pub model: String,
    pub reversed: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AdbStatus {
    pub adb_available: bool,
    pub devices: Vec<AdbDevice>,
    pub active_serial: Option<String>,
    pub last_error: Option<String>,
    pub status_text: String,
}

impl Default for AdbStatus {
    fn default() -> Self {
        Self {
            adb_available: false,
            devices: Vec::new(),
            active_serial: None,
            last_error: None,
            status_text: "Đang kiểm tra ADB Server (Android USB)...".to_string(),
        }
    }
}

/// Encode an ADB client-server request: 4 lowercase ASCII hex digits for byte length + payload.
pub fn encode_adb_cmd(cmd: &str) -> Vec<u8> {
    let bytes = cmd.as_bytes();
    let header = format!("{:04x}", bytes.len());
    let mut out = Vec::with_capacity(4 + bytes.len());
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(bytes);
    out
}

/// Parse the 4-hex-digit ADB length prefix into a byte count.
pub fn parse_adb_hex_len(hdr: &[u8; 4]) -> Result<usize> {
    let s = std::str::from_utf8(hdr)
        .map_err(|_| Error::new(ErrorKind::InvalidData, "invalid UTF-8 in ADB length header"))?;
    usize::from_str_radix(s, 16)
        .map_err(|_| Error::new(ErrorKind::InvalidData, format!("invalid ADB hex length: {}", s)))
}

/// Parse the payload returned by `host:track-devices` into `(serial, state)` pairs.
pub fn parse_track_devices_payload(payload: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for raw in payload.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        if let (Some(serial), Some(state)) = (parts.next(), parts.next()) {
            out.push((serial.to_string(), state.to_string()));
        }
    }
    out
}

fn send_adb_cmd(stream: &mut TcpStream, cmd: &str) -> Result<()> {
    let frame = encode_adb_cmd(cmd);
    stream.write_all(&frame)?;
    stream.flush()
}

fn read_adb_length_prefixed(stream: &mut TcpStream) -> Result<String> {
    let mut len_hdr = [0u8; 4];
    stream.read_exact(&mut len_hdr)?;
    let len = parse_adb_hex_len(&len_hdr)?;
    if len > MAX_ADB_PAYLOAD {
        return Err(Error::new(
            ErrorKind::InvalidData,
            format!("ADB payload too large: {}", len),
        ));
    }
    if len == 0 {
        return Ok(String::new());
    }
    let mut buf = vec![0u8; len];
    stream.read_exact(&mut buf)?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

/// Read an ADB 4-byte status ("OKAY" or "FAIL" + length-prefixed reason).
fn read_adb_status(stream: &mut TcpStream) -> Result<()> {
    let mut st = [0u8; 4];
    stream.read_exact(&mut st)?;
    match &st {
        b"OKAY" => Ok(()),
        b"FAIL" => {
            let reason = read_adb_length_prefixed(stream).unwrap_or_else(|_| "ADB FAIL".to_string());
            Err(Error::other(reason))
        }
        _ => Err(Error::new(
            ErrorKind::InvalidData,
            format!("unexpected ADB status: {:?}", String::from_utf8_lossy(&st)),
        )),
    }
}

fn connect_adb_addr(addr: SocketAddr, io_timeout: Duration) -> Result<TcpStream> {
    let stream = TcpStream::connect_timeout(&addr, Duration::from_millis(800))?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(io_timeout));
    let _ = stream.set_write_timeout(Some(io_timeout));
    Ok(stream)
}

/// Request `reverse:forward:tcp:<remote_port>;tcp:<local_port>` on a specific Android serial.
/// ADB reverse sends TWO status responses: 1st OKAY (host routed to adbd), 2nd OKAY (adbd bound listener).
pub fn adb_reverse_port_on_addr(
    addr: SocketAddr,
    serial: &str,
    remote_port: u16,
    local_port: u16,
) -> Result<()> {
    let mut stream = connect_adb_addr(addr, Duration::from_millis(2500))?;
    send_adb_cmd(&mut stream, &format!("host:transport:{}", serial))?;
    read_adb_status(&mut stream)?;

    let cmd = format!("reverse:forward:tcp:{};tcp:{}", remote_port, local_port);
    send_adb_cmd(&mut stream, &cmd)?;
    // Stage 1: ADB server accepted reverse command
    read_adb_status(&mut stream)?;
    // Stage 2: adbd installed reverse listener on device
    read_adb_status(&mut stream)?;
    Ok(())
}

/// Query friendly device model via `shell:getprop ro.product.model` over ADB protocol.
pub fn adb_query_model_on_addr(addr: SocketAddr, serial: &str) -> Option<String> {
    let mut stream = connect_adb_addr(addr, Duration::from_millis(1800)).ok()?;
    send_adb_cmd(&mut stream, &format!("host:transport:{}", serial)).ok()?;
    read_adb_status(&mut stream).ok()?;
    send_adb_cmd(&mut stream, "shell:getprop ro.product.model").ok()?;
    read_adb_status(&mut stream).ok()?;

    let mut buf = [0u8; 256];
    let mut out = Vec::new();
    loop {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                out.extend_from_slice(&buf[..n]);
                if out.len() >= 256 {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let model = String::from_utf8_lossy(&out).trim().to_string();
    if model.is_empty() {
        None
    } else {
        Some(model)
    }
}

/// Locate an existing `adb.exe` on Windows (bundled `bin/platform-tools`, PATH, or Android SDK)
/// without spawning anything.
pub fn find_adb_exe(root_dir: Option<&Path>) -> Option<PathBuf> {
    if let Some(root) = root_dir {
        for rel in [
            Path::new("bin").join("platform-tools").join("adb.exe"),
            Path::new("bin").join("adb.exe"),
        ] {
            let cand = root.join(rel);
            if cand.exists() {
                return Some(cand);
            }
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let cand = dir.join("adb.exe");
            if cand.exists() {
                return Some(cand);
            }
        }
    }

    let mut sdk_candidates: Vec<PathBuf> = Vec::new();
    for env_key in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Ok(val) = std::env::var(env_key) {
            if !val.trim().is_empty() {
                sdk_candidates.push(PathBuf::from(val).join("platform-tools").join("adb.exe"));
            }
        }
    }
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        sdk_candidates.push(
            PathBuf::from(local_app)
                .join("Android")
                .join("Sdk")
                .join("platform-tools")
                .join("adb.exe"),
        );
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        sdk_candidates.push(
            PathBuf::from(profile)
                .join("AppData")
                .join("Local")
                .join("Android")
                .join("Sdk")
                .join("platform-tools")
                .join("adb.exe"),
        );
    }
    sdk_candidates.push(PathBuf::from(r"C:\platform-tools\adb.exe"));

    sdk_candidates.into_iter().find(|p| p.exists())
}

fn try_start_adb_server_quiet(adb_exe: &Path) -> bool {
    Command::new(adb_exe)
        .arg("start-server")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn sleep_interruptible(stop: &AtomicBool, total: Duration) {
    let start = Instant::now();
    while start.elapsed() < total {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let rem = total.saturating_sub(start.elapsed());
        std::thread::sleep(rem.min(Duration::from_millis(200)));
    }
}

/// Start the background ADB bridge thread watching `127.0.0.1:5037` via `host:track-devices`
/// and automatically applying `adb reverse` for `http_port` (8585) and `vid_port` (8587).
#[allow(dead_code)]
pub fn start_adb_bridge(
    http_port: u16,
    vid_port: u16,
    status: Arc<RwLock<AdbStatus>>,
    stop: Arc<AtomicBool>,
) -> Option<JoinHandle<()>> {
    start_adb_bridge_with_root(None, http_port, vid_port, status, stop)
}

/// Same as `start_adb_bridge`, also checking `<root_dir>\bin\platform-tools\adb.exe`.
pub fn start_adb_bridge_with_root(
    root_dir: Option<PathBuf>,
    http_port: u16,
    vid_port: u16,
    status: Arc<RwLock<AdbStatus>>,
    stop: Arc<AtomicBool>,
) -> Option<JoinHandle<()>> {
    let status_err = Arc::clone(&status);
    match std::thread::Builder::new()
        .name("sd-adb-bridge".to_string())
        .spawn(move || {
            run_adb_supervisor(root_dir, http_port, vid_port, status, stop);
        }) {
        Ok(handle) => Some(handle),
        Err(e) => {
            if let Ok(mut st) = status_err.write() {
                st.last_error = Some(format!("Không thể khởi tạo luồng ADB bridge: {}", e));
                st.status_text = "ADB bridge tạm dừng (lỗi khởi tạo luồng).".to_string();
            }
            None
        }
    }
}

fn run_adb_supervisor(
    root_dir: Option<PathBuf>,
    http_port: u16,
    vid_port: u16,
    status: Arc<RwLock<AdbStatus>>,
    stop: Arc<AtomicBool>,
) {
    let addr = SocketAddr::from((ADB_SERVER_HOST, ADB_SERVER_PORT));
    let mut last_start_attempt: Option<Instant> = None;
    let mut backoff = Duration::from_secs(2);

    while !stop.load(Ordering::Relaxed) {
        match connect_adb_addr(addr, Duration::from_millis(1200)) {
            Ok(mut track_stream) => {
                backoff = Duration::from_secs(2);
                if send_adb_cmd(&mut track_stream, "host:track-devices").is_err()
                    || read_adb_status(&mut track_stream).is_err()
                {
                    sleep_interruptible(&stop, Duration::from_secs(2));
                    continue;
                }

                update_adb_idle_ready(&status);

                let mut reversed_serials: HashSet<String> = HashSet::new();
                let mut model_cache: HashMap<String, String> = HashMap::new();

                // Persistent push loop: zero polling while waiting for device plug/unplug!
                while !stop.load(Ordering::Relaxed) {
                    let mut len_hdr = [0u8; 4];
                    match track_stream.read_exact(&mut len_hdr) {
                        Ok(()) => {
                            let len = match parse_adb_hex_len(&len_hdr) {
                                Ok(n) if n <= MAX_ADB_PAYLOAD => n,
                                _ => break,
                            };
                            let mut body = vec![0u8; len];
                            if len > 0 && track_stream.read_exact(&mut body).is_err() {
                                break;
                            }
                            let text = String::from_utf8_lossy(&body);
                            let raw_devs = parse_track_devices_payload(&text);
                            handle_device_snapshot(
                                addr,
                                http_port,
                                vid_port,
                                &raw_devs,
                                &mut reversed_serials,
                                &mut model_cache,
                                &status,
                            );
                        }
                        Err(ref e)
                            if e.kind() == ErrorKind::WouldBlock
                                || e.kind() == ErrorKind::TimedOut =>
                        {
                            // Normal idle tick to check stop flag without spinning CPU
                            continue;
                        }
                        Err(_) => {
                            // ADB server disconnected or restarted
                            break;
                        }
                    }
                }
            }
            Err(_) => {
                // ADB daemon not listening on 127.0.0.1:5037.
                // Lazily attempt `adb start-server` at most once per 60s if `adb.exe` exists.
                let can_try_start = last_start_attempt
                    .map(|t| t.elapsed() >= Duration::from_secs(60))
                    .unwrap_or(true);

                if can_try_start {
                    if let Some(adb_exe) = find_adb_exe(root_dir.as_deref()) {
                        last_start_attempt = Some(Instant::now());
                        if try_start_adb_server_quiet(&adb_exe) {
                            sleep_interruptible(&stop, Duration::from_millis(400));
                            continue;
                        }
                    } else {
                        last_start_attempt = Some(Instant::now());
                    }
                }

                if let Ok(mut st) = status.write() {
                    st.adb_available = false;
                    st.devices.clear();
                    st.active_serial = None;
                    st.last_error = Some("ADB Server chưa chạy (127.0.0.1:5037)".to_string());
                    st.status_text =
                        "Chưa có ADB — cài Android Platform-Tools hoặc dùng chế độ Wi-Fi 60 FPS."
                            .to_string();
                }

                sleep_interruptible(&stop, backoff);
                backoff = (backoff * 2).min(Duration::from_secs(8));
            }
        }
    }
}

fn update_adb_idle_ready(status: &Arc<RwLock<AdbStatus>>) {
    if let Ok(mut st) = status.write() {
        st.adb_available = true;
        st.last_error = None;
        if st.devices.is_empty() {
            st.status_text =
                "ADB USB sẵn sàng — cắm cáp Android (đã bật USB Debugging).".to_string();
        }
    }
}

fn handle_device_snapshot(
    addr: SocketAddr,
    http_port: u16,
    vid_port: u16,
    raw_devs: &[(String, String)],
    reversed_serials: &mut HashSet<String>,
    model_cache: &mut HashMap<String, String>,
    status: &Arc<RwLock<AdbStatus>>,
) {
    let online_set: HashSet<&str> = raw_devs
        .iter()
        .filter(|(_, state)| state == "device")
        .map(|(ser, _)| ser.as_str())
        .collect();

    // Remove unplugged/offline serials from caches so re-plugging always re-applies `adb reverse`
    reversed_serials.retain(|s| online_set.contains(s.as_str()));
    model_cache.retain(|s, _| raw_devs.iter().any(|(ser, _)| ser == s));

    let mut devices = Vec::with_capacity(raw_devs.len());
    let mut last_err: Option<String> = None;
    let mut active_serial: Option<String> = None;
    let mut has_unauthorized = false;

    for (serial, state) in raw_devs {
        let mut is_reversed = reversed_serials.contains(serial);
        let model = if state == "device" {
            if !is_reversed {
                let r1 = adb_reverse_port_on_addr(addr, serial, http_port, http_port);
                let r2 = adb_reverse_port_on_addr(addr, serial, vid_port, vid_port);
                match (r1, r2) {
                    (Ok(()), Ok(())) => {
                        reversed_serials.insert(serial.clone());
                        is_reversed = true;
                    }
                    (Err(e), _) | (_, Err(e)) => {
                        last_err = Some(format!("ADB reverse lỗi ({}): {}", serial, e));
                    }
                }
            }
            if active_serial.is_none() && is_reversed {
                active_serial = Some(serial.clone());
            }
            model_cache
                .entry(serial.clone())
                .or_insert_with(|| {
                    adb_query_model_on_addr(addr, serial).unwrap_or_else(|| serial.clone())
                })
                .clone()
        } else {
            if state == "unauthorized" {
                has_unauthorized = true;
            }
            model_cache
                .get(serial)
                .cloned()
                .unwrap_or_else(|| serial.clone())
        };

        devices.push(AdbDevice {
            serial: serial.clone(),
            state: state.clone(),
            model,
            reversed: is_reversed,
        });
    }

    let status_text = if let Some(ref act) = active_serial {
        let model = devices
            .iter()
            .find(|d| &d.serial == act)
            .map(|d| d.model.as_str())
            .unwrap_or(act.as_str());
        format!(
            "Android USB sẵn sàng ({}) — đã mở cầu ADB :{} & :{} (< 2 ms)!",
            model, http_port, vid_port
        )
    } else if has_unauthorized {
        "Đã thấy Android USB — hãy bấm 'Cho phép gỡ lỗi USB' trên điện thoại!".to_string()
    } else if let Some(ref e) = last_err {
        e.clone()
    } else if devices.is_empty() {
        "ADB USB sẵn sàng — cắm cáp Android (đã bật USB Debugging).".to_string()
    } else {
        format!("Thiết bị Android đang ở trạng thái '{}'.", devices[0].state)
    };

    if let Ok(mut st) = status.write() {
        st.adb_available = true;
        st.devices = devices;
        st.active_serial = active_serial;
        st.last_error = last_err;
        st.status_text = status_text;
    }
}

/// Self-test helper verifying ADB wire framing, device snapshot parsing, and loopback mock handshake.
pub fn self_test_adb_framing() -> bool {
    if encode_adb_cmd("host:track-devices") != b"0012host:track-devices" {
        return false;
    }
    if parse_adb_hex_len(b"001a").ok() != Some(26) {
        return false;
    }
    let parsed = parse_track_devices_payload("RF8M123456A\tdevice\nemulator-5554\tunauthorized\n");
    if parsed.len() != 2
        || parsed[0] != ("RF8M123456A".to_string(), "device".to_string())
        || parsed[1] != ("emulator-5554".to_string(), "unauthorized".to_string())
    {
        return false;
    }

    // End-to-end loopback test of `adb_reverse_port_on_addr` (double OKAY) & `adb_query_model_on_addr`
    let Ok(listener) = std::net::TcpListener::bind("127.0.0.1:0") else {
        return false;
    };
    let Ok(addr) = listener.local_addr() else {
        return false;
    };
    let mock = std::thread::spawn(move || {
        for _ in 0..2 {
            let Ok((mut s, _)) = listener.accept() else {
                return;
            };
            let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
            // 1. Read host:transport:<serial>
            let Ok(cmd1) = read_adb_length_prefixed(&mut s) else {
                return;
            };
            if !cmd1.starts_with("host:transport:") {
                let _ = s.write_all(b"FAIL0003bad");
                return;
            }
            let _ = s.write_all(b"OKAY");
            // 2. Read reverse:forward or shell:getprop
            let Ok(cmd2) = read_adb_length_prefixed(&mut s) else {
                return;
            };
            if cmd2.starts_with("reverse:forward:tcp:") {
                // Two OKAY stages matching adbd
                let _ = s.write_all(b"OKAYOKAY");
            } else if cmd2 == "shell:getprop ro.product.model" {
                let _ = s.write_all(b"OKAYPixel 9 Pro\r\n");
            } else {
                let _ = s.write_all(b"FAIL0007unknown");
            }
        }
    });

    let rev_ok = adb_reverse_port_on_addr(addr, "TEST123", 8587, 8587).is_ok();
    let model = adb_query_model_on_addr(addr, "TEST123");
    let _ = mock.join();
    rev_ok && model.as_deref() == Some("Pixel 9 Pro")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_adb_wire_framing_and_mock_daemon() {
        assert!(self_test_adb_framing());
    }

    #[test]
    fn test_parse_empty_and_malformed_hex() {
        assert!(parse_track_devices_payload("").is_empty());
        assert!(parse_adb_hex_len(b"0000").unwrap() == 0);
        assert!(parse_adb_hex_len(b"zzzz").is_err());
    }
}
