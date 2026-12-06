use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;

pub const USBMUXD_ADDR: &str = "127.0.0.1:27015";
pub const IPAD_USB_PORT: u16 = 8586;
pub const IPAD_VIDEO_PORT: u16 = 8587;

const HANDSHAKE_HOST: &[u8; 8] = b"SDUSB01\n";
const HANDSHAKE_IPAD: &[u8; 8] = b"SDUSBOK\n";

const FRAME_OPEN: u8 = 1;
const FRAME_DATA: u8 = 2;
const FRAME_CLOSE: u8 = 3;
const FRAME_PING: u8 = 4;
const FRAME_PONG: u8 = 5;

const MAX_FRAME_PAYLOAD: usize = 256 * 1024;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct UsbDeviceInfo {
    pub device_id: u32,
    pub serial: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UsbStatus {
    pub service_available: bool,
    pub devices: Vec<UsbDeviceInfo>,
    pub connected: bool,
    pub active_device_serial: String,
    pub active_streams: usize,
    pub tether_ip: Option<String>,
    pub status_text: String,
}

impl Default for UsbStatus {
    fn default() -> Self {
        Self {
            service_available: false,
            devices: Vec::new(),
            connected: false,
            active_device_serial: String::new(),
            active_streams: 0,
            tether_ip: None,
            status_text: "Đang kiểm tra Apple Mobile Device Service...".to_string(),
        }
    }
}

pub struct UsbBridgeManager {
    pub status: Arc<RwLock<UsbStatus>>,
    stop_flag: Arc<AtomicBool>,
    usb_mode_active: Arc<AtomicBool>,
    tether_notify: Arc<tokio::sync::Notify>,
}

impl UsbBridgeManager {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            status: Arc::new(RwLock::new(UsbStatus::default())),
            stop_flag: Arc::new(AtomicBool::new(false)),
            usb_mode_active: Arc::new(AtomicBool::new(false)),
            tether_notify: Arc::new(tokio::sync::Notify::new()),
        })
    }

    pub fn set_usb_mode(&self, active: bool) {
        let prev = self.usb_mode_active.swap(active, Ordering::Relaxed);
        if prev != active {
            if !active {
                if let Ok(mut st) = self.status.write() {
                    st.tether_ip = None;
                }
            }
            self.tether_notify.notify_waiters();
        }
    }

    pub fn get_status(&self) -> UsbStatus {
        self.status.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        self.tether_notify.notify_waiters();
    }

    pub fn start(
        self: &Arc<Self>,
        rt: &tokio::runtime::Runtime,
        local_http_port: u16,
        root_dir: std::path::PathBuf,
        engine: Arc<crate::server::SharedEngine>,
    ) {
        self.stop_flag.store(false, Ordering::Relaxed);
        let mgr = Arc::clone(self);
        rt.spawn(async move {
            mgr.run_supervisor(local_http_port, root_dir, engine).await;
        });
    }

    async fn run_supervisor(
        self: Arc<Self>,
        local_http_port: u16,
        root_dir: std::path::PathBuf,
        engine: Arc<crate::server::SharedEngine>,
    ) {
        let mut tag_counter: u32 = 1;
        let active_workers: Arc<tokio::sync::Mutex<HashSet<u32>>> =
            Arc::new(tokio::sync::Mutex::new(HashSet::new()));

        // Background USB tether IP scanner (only runs when USB mode is selected — 0 idle wakeups otherwise!)
        let tether_mgr = Arc::clone(&self);
        tokio::spawn(async move {
            while !tether_mgr.stop_flag.load(Ordering::Relaxed) {
                if !tether_mgr.usb_mode_active.load(Ordering::Relaxed) {
                    tether_mgr.tether_notify.notified().await;
                    continue;
                }
                let ip = tokio::task::spawn_blocking(detect_usb_tether_ip)
                    .await
                    .ok()
                    .flatten();
                if let Ok(mut st) = tether_mgr.status.write() {
                    st.tether_ip = ip;
                }
                let _ = tokio::time::timeout(
                    Duration::from_secs(3),
                    tether_mgr.tether_notify.notified(),
                )
                .await;
            }
        });

        while !self.stop_flag.load(Ordering::Relaxed) {
            match TcpStream::connect(USBMUXD_ADDR).await {
                Ok(mut stream) => {
                    let _ = stream.set_nodelay(true);
                    let tag = tag_counter;
                    tag_counter = tag_counter.wrapping_add(1).max(1);

                    let listen_xml = build_listen_plist();
                    if send_usbmux_plist(&mut stream, tag, &listen_xml).await.is_err() {
                        self.set_service_down();
                        tokio::time::sleep(Duration::from_secs(2)).await;
                        continue;
                    }

                    // Read initial Result plist
                    match read_usbmux_plist(&mut stream).await {
                        Ok(resp) if extract_plist_int(&resp, "Number") == Some(0) => {
                            if let Ok(mut st) = self.status.write() {
                                st.service_available = true;
                                st.devices.clear();
                                if !st.connected {
                                    st.status_text =
                                        "Apple USB sẵn sàng — cắm cáp Type-C to Lightning vào iPad.".to_string();
                                }
                            }
                        }
                        _ => {
                            self.set_service_down();
                            tokio::time::sleep(Duration::from_secs(2)).await;
                            continue;
                        }
                    }

                    // Event loop receiving Attached / Detached notifications
                    let mut known_usb: HashMap<u32, String> = HashMap::new();
                    loop {
                        if self.stop_flag.load(Ordering::Relaxed) {
                            break;
                        }
                        let read_res =
                            tokio::time::timeout(Duration::from_millis(800), read_usbmux_plist(&mut stream))
                                .await;
                        match read_res {
                            Err(_) => {
                                // Timeout tick to check stop_flag
                                continue;
                            }
                            Ok(Err(_)) => {
                                // usbmuxd disconnected
                                break;
                            }
                            Ok(Ok(xml)) => {
                                let msg_type = extract_plist_string(&xml, "MessageType").unwrap_or_default();
                                if msg_type == "Attached" {
                                    let conn_type = extract_plist_string(&xml, "ConnectionType").unwrap_or_default();
                                    // Only bridge real USB cable connections (skip Wi-Fi Network duplicates)
                                    if !conn_type.is_empty() && !conn_type.eq_ignore_ascii_case("USB") {
                                        continue;
                                    }
                                    if let Some(dev_id) = extract_plist_int(&xml, "DeviceID") {
                                        let dev_id_u32 = dev_id as u32;
                                        let serial = extract_plist_string(&xml, "SerialNumber")
                                            .unwrap_or_else(|| format!("iOS-{}", dev_id_u32));
                                        known_usb.insert(dev_id_u32, serial.clone());
                                        self.sync_device_list(&known_usb);

                                        let mut workers = active_workers.lock().await;
                                        if workers.insert(dev_id_u32) {
                                            let mgr_c = Arc::clone(&self);
                                            let mgr_v = Arc::clone(&self);
                                            let workers_c = Arc::clone(&active_workers);
                                            let root_v = root_dir.clone();
                                            let eng_v = Arc::clone(&engine);
                                            let stop_v = Arc::clone(&self.stop_flag);
                                            tokio::spawn(async move {
                                                let vid_task = tokio::spawn(crate::usb_video::run_device_video_loop(
                                                    dev_id_u32,
                                                    root_v,
                                                    eng_v,
                                                    stop_v,
                                                    Arc::new(move |id| mgr_v.is_device_still_attached(id)),
                                                ));
                                                mgr_c
                                                    .device_bridge_loop(dev_id_u32, serial, local_http_port)
                                                    .await;
                                                let _ = vid_task.await;
                                                workers_c.lock().await.remove(&dev_id_u32);
                                            });
                                        }
                                    }
                                } else if msg_type == "Detached" {
                                    if let Some(dev_id) = extract_plist_int(&xml, "DeviceID") {
                                        known_usb.remove(&(dev_id as u32));
                                        self.sync_device_list(&known_usb);
                                    }
                                }
                            }
                        }
                    }
                }
                Err(_) => {
                    self.set_service_down();
                }
            }

            if !self.stop_flag.load(Ordering::Relaxed) {
                let backoff = if self.status.read().map(|s| s.service_available).unwrap_or(false) {
                    Duration::from_secs(2)
                } else {
                    Duration::from_secs(8)
                };
                let _ = tokio::time::timeout(backoff, self.tether_notify.notified()).await;
            }
        }
    }

    fn set_service_down(&self) {
        if let Ok(mut st) = self.status.write() {
            st.service_available = false;
            st.devices.clear();
            st.connected = false;
            st.active_device_serial.clear();
            st.active_streams = 0;
            st.status_text =
                "Chưa thấy Apple Mobile Device Service (cài iTunes hoặc Apple Devices trên Windows).".to_string();
        }
    }

    fn sync_device_list(&self, known: &HashMap<u32, String>) {
        if let Ok(mut st) = self.status.write() {
            st.devices = known
                .iter()
                .map(|(&id, ser)| UsbDeviceInfo {
                    device_id: id,
                    serial: ser.clone(),
                })
                .collect();
            st.devices.sort_by_key(|d| d.device_id);
            if st.devices.is_empty() {
                st.connected = false;
                st.active_device_serial.clear();
                st.active_streams = 0;
                st.status_text =
                    "Apple USB sẵn sàng — cắm cáp Type-C to Lightning vào iPad.".to_string();
            } else if !st.connected {
                st.status_text =
                    "Đã nhận thiết bị qua cáp USB — hãy mở app StreamDesk trên iPad.".to_string();
            }
        }
    }

    fn is_device_still_attached(&self, device_id: u32) -> bool {
        self.status
            .read()
            .map(|st| st.devices.iter().any(|d| d.device_id == device_id))
            .unwrap_or(false)
    }

    async fn device_bridge_loop(
        self: Arc<Self>,
        device_id: u32,
        serial: String,
        local_http_port: u16,
    ) {
        while !self.stop_flag.load(Ordering::Relaxed) && self.is_device_still_attached(device_id) {
            match connect_usbmux_port(device_id, IPAD_USB_PORT).await {
                Ok(usb_stream) => {
                    if let Ok(mut st) = self.status.write() {
                        st.connected = true;
                        st.active_device_serial = serial.clone();
                        st.status_text =
                            "Đang truyền trực tiếp qua cáp Type-C to Lightning (< 2 ms)!".to_string();
                    }

                    let stream_counter = Arc::new(AtomicUsize::new(0));
                    let _ = run_mux_session(
                        usb_stream,
                        local_http_port,
                        Arc::clone(&self.stop_flag),
                        Arc::clone(&self.status),
                        Arc::clone(&stream_counter),
                    )
                    .await;

                    if let Ok(mut st) = self.status.write() {
                        st.connected = false;
                        st.active_device_serial.clear();
                        st.active_streams = 0;
                        if st.devices.is_empty() {
                            st.status_text =
                                "Đã rút cáp USB — cắm lại để kết nối tức thì.".to_string();
                        } else {
                            st.status_text =
                                "Đã nhận thiết bị qua cáp USB — hãy mở app StreamDesk trên iPad.".to_string();
                        }
                    }
                }
                Err(_) => {
                    // Device plugged in, waiting for user to open StreamDesk app on iPad
                }
            }

            for _ in 0..12 {
                if self.stop_flag.load(Ordering::Relaxed) || !self.is_device_still_attached(device_id)
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
    }
}

/// Connect to any TCP port on an attached iOS device through Windows `usbmuxd` with magic handshake.
pub async fn connect_usbmux_raw(
    device_id: u32,
    device_port: u16,
    magic_host: &[u8; 8],
    magic_ipad: &[u8; 8],
) -> std::io::Result<TcpStream> {
    let mut stream = TcpStream::connect(USBMUXD_ADDR).await?;
    let _ = stream.set_nodelay(true);

    let port_be = device_port.swap_bytes();
    let xml = format!(
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">",
            "<plist version=\"1.0\"><dict>",
            "<key>MessageType</key><string>Connect</string>",
            "<key>DeviceID</key><integer>{}</integer>",
            "<key>PortNumber</key><integer>{}</integer>",
            "<key>ClientVersionString</key><string>",
            concat!("StreamDeskIOS-", env!("CARGO_PKG_VERSION")),
            "</string>",
            "<key>ProgName</key><string>StreamDeskIOS</string>",
            "</dict></plist>"
        ),
        device_id, port_be
    );

    send_usbmux_plist(&mut stream, 2, &xml).await?;
    let resp = tokio::time::timeout(Duration::from_secs(3), read_usbmux_plist(&mut stream))
        .await
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "usbmux connect timeout"))??;

    if extract_plist_int(&resp, "Number") != Some(0) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::ConnectionRefused,
            "iPad app not listening on target USB port",
        ));
    }

    stream.write_all(magic_host).await?;
    let mut ack = [0u8; 8];
    tokio::time::timeout(Duration::from_secs(3), stream.read_exact(&mut ack))
        .await
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "handshake timeout"))??;
    if &ack != magic_ipad {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "invalid StreamDesk USB handshake",
        ));
    }

    Ok(stream)
}

async fn connect_usbmux_port(device_id: u32, device_port: u16) -> std::io::Result<TcpStream> {
    connect_usbmux_raw(device_id, device_port, HANDSHAKE_HOST, HANDSHAKE_IPAD).await
}

/// Core bidirectional stream multiplexer between a single USB pipe and local HTTP/WS server `127.0.0.1:<local_http_port>`.
pub async fn run_mux_session(
    usb_stream: TcpStream,
    local_http_port: u16,
    stop_flag: Arc<AtomicBool>,
    status_slot: Arc<RwLock<UsbStatus>>,
    stream_counter: Arc<AtomicUsize>,
) -> std::io::Result<()> {
    let _ = usb_stream.set_nodelay(true);
    let (mut usb_rd, mut usb_wr) = usb_stream.into_split();

    // Tight channel prevents multi-megabyte USB bufferbloat while keeping pipe saturated
    let (tx_usb, mut rx_usb) = mpsc::channel::<Vec<u8>>(24);
    // Reusable frame buffer pool (eliminates per-chunk 64KB allocations + payload copies!)
    let (free_tx, free_rx) = mpsc::channel::<Vec<u8>>(24);
    let free_rx = Arc::new(tokio::sync::Mutex::new(free_rx));

    let stop_wr = Arc::clone(&stop_flag);
    let free_tx_wr = free_tx.clone();
    let writer_task = tokio::spawn(async move {
        let mut ping_interval = tokio::time::interval(Duration::from_secs(2));
        loop {
            tokio::select! {
                maybe_frame = rx_usb.recv() => {
                    match maybe_frame {
                        Some(frame) => {
                            let err = usb_wr.write_all(&frame).await.is_err();
                            if frame.capacity() >= 4096 {
                                let _ = free_tx_wr.try_send(frame);
                            }
                            if err {
                                break;
                            }
                        }
                        None => break,
                    }
                }
                _ = ping_interval.tick() => {
                    if stop_wr.load(Ordering::Relaxed) {
                        break;
                    }
                    let ping = encode_mux_frame(FRAME_PING, 0, &[]);
                    if usb_wr.write_all(&ping).await.is_err() {
                        break;
                    }
                }
            }
        }
    });

    // Map stream_id -> channel sending payload bytes into that local TCP connection
    let streams: Arc<tokio::sync::Mutex<HashMap<u32, mpsc::Sender<Vec<u8>>>>> =
        Arc::new(tokio::sync::Mutex::new(HashMap::new()));

    let mut hdr = [0u8; 9];
    let res: std::io::Result<()> = loop {
        if stop_flag.load(Ordering::Relaxed) {
            break Ok(());
        }

        let read_hdr = tokio::time::timeout(Duration::from_secs(8), usb_rd.read_exact(&mut hdr)).await;
        match read_hdr {
            Err(_) => {
                // No data or PONG for 8s -> assume cable unplugged / app suspended
                break Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "USB heartbeat timeout",
                ));
            }
            Ok(Err(e)) => break Err(e),
            Ok(Ok(_)) => {}
        }

        let kind = hdr[0];
        let stream_id = u32::from_le_bytes([hdr[1], hdr[2], hdr[3], hdr[4]]);
        let payload_len = u32::from_le_bytes([hdr[5], hdr[6], hdr[7], hdr[8]]) as usize;

        if payload_len > MAX_FRAME_PAYLOAD {
            break Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "USB mux frame too large",
            ));
        }

        let mut payload = vec![0u8; payload_len];
        if payload_len > 0 {
            if let Err(e) = usb_rd.read_exact(&mut payload).await {
                break Err(e);
            }
        }

        match kind {
            FRAME_OPEN => {
                let (s_tx, mut s_rx) = mpsc::channel::<Vec<u8>>(16);
                {
                    let mut map = streams.lock().await;
                    map.insert(stream_id, s_tx);
                    let cnt = map.len();
                    stream_counter.store(cnt, Ordering::Relaxed);
                    if let Ok(mut st) = status_slot.write() {
                        st.active_streams = cnt;
                    }
                }

                let tx_usb_c = tx_usb.clone();
                let free_rx_c = Arc::clone(&free_rx);
                let streams_c = Arc::clone(&streams);
                let status_c = Arc::clone(&status_slot);
                let cnt_c = Arc::clone(&stream_counter);

                tokio::spawn(async move {
                    let target = format!("127.0.0.1:{}", local_http_port);
                    match TcpStream::connect(&target).await {
                        Ok(local_sock) => {
                            let _ = local_sock.set_nodelay(true);
                            let (mut l_rd, mut l_wr) = local_sock.into_split();

                            let wr_local = tokio::spawn(async move {
                                while let Some(chunk) = s_rx.recv().await {
                                    if l_wr.write_all(&chunk).await.is_err() {
                                        break;
                                    }
                                }
                                let _ = l_wr.shutdown().await;
                            });

                            let tx_usb_rd = tx_usb_c.clone();
                            let rd_local = tokio::spawn(async move {
                                const CHUNK_CAP: usize = 64 * 1024;
                                loop {
                                    let mut frame = {
                                        let mut rx = free_rx_c.lock().await;
                                        rx.try_recv().unwrap_or_else(|_| Vec::with_capacity(9 + CHUNK_CAP))
                                    };
                                    frame.resize(9 + CHUNK_CAP, 0);
                                    match l_rd.read(&mut frame[9..]).await {
                                        Ok(0) | Err(_) => break,
                                        Ok(n) => {
                                            frame[0] = FRAME_DATA;
                                            frame[1..5].copy_from_slice(&stream_id.to_le_bytes());
                                            frame[5..9].copy_from_slice(&(n as u32).to_le_bytes());
                                            frame.truncate(9 + n);
                                            if tx_usb_rd.send(frame).await.is_err() {
                                                break;
                                            }
                                        }
                                    }
                                }
                            });

                            let _ = tokio::select! {
                                _ = wr_local => {},
                                _ = rd_local => {},
                            };
                        }
                        Err(_) => {}
                    }

                    let _ = tx_usb_c.send(encode_mux_frame(FRAME_CLOSE, stream_id, &[])).await;
                    let mut map = streams_c.lock().await;
                    map.remove(&stream_id);
                    let cnt = map.len();
                    cnt_c.store(cnt, Ordering::Relaxed);
                    if let Ok(mut st) = status_c.write() {
                        st.active_streams = cnt;
                    }
                });
            }
            FRAME_DATA => {
                let maybe_tx = streams.lock().await.get(&stream_id).cloned();
                if let Some(s_tx) = maybe_tx {
                    if s_tx.send(payload).await.is_err() {
                        streams.lock().await.remove(&stream_id);
                    }
                }
            }
            FRAME_CLOSE => {
                let mut map = streams.lock().await;
                map.remove(&stream_id);
                let cnt = map.len();
                stream_counter.store(cnt, Ordering::Relaxed);
                if let Ok(mut st) = status_slot.write() {
                    st.active_streams = cnt;
                }
            }
            FRAME_PING => {
                let _ = tx_usb.send(encode_mux_frame(FRAME_PONG, 0, &[])).await;
            }
            FRAME_PONG => {}
            _ => {}
        }
    };

    // Tear down all child local connections
    streams.lock().await.clear();
    drop(tx_usb);
    let _ = writer_task.await;
    res
}

pub fn encode_mux_frame(kind: u8, stream_id: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(9 + payload.len());
    out.push(kind);
    out.extend_from_slice(&stream_id.to_le_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    out
}

fn build_listen_plist() -> String {
    concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">",
        "<plist version=\"1.0\"><dict>",
        "<key>MessageType</key><string>Listen</string>",
        "<key>ClientVersionString</key><string>",
        concat!("StreamDeskIOS-", env!("CARGO_PKG_VERSION")),
        "</string>",
        "<key>ProgName</key><string>StreamDeskIOS</string>",
        "</dict></plist>"
    )
    .to_string()
}

async fn send_usbmux_plist(stream: &mut TcpStream, tag: u32, xml: &str) -> std::io::Result<()> {
    let body = xml.as_bytes();
    let total_len = (16 + body.len()) as u32;
    let mut hdr = [0u8; 16];
    hdr[0..4].copy_from_slice(&total_len.to_le_bytes());
    hdr[4..8].copy_from_slice(&1u32.to_le_bytes()); // version = 1 (plist)
    hdr[8..12].copy_from_slice(&8u32.to_le_bytes()); // message = 8 (PLIST)
    hdr[12..16].copy_from_slice(&tag.to_le_bytes());
    stream.write_all(&hdr).await?;
    stream.write_all(body).await?;
    Ok(())
}

async fn read_usbmux_plist(stream: &mut TcpStream) -> std::io::Result<String> {
    let mut hdr = [0u8; 16];
    stream.read_exact(&mut hdr).await?;
    let total_len = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]) as usize;
    if total_len < 16 || total_len > 256 * 1024 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Invalid usbmux packet length",
        ));
    }
    let mut body = vec![0u8; total_len - 16];
    stream.read_exact(&mut body).await?;
    Ok(String::from_utf8_lossy(&body).into_owned())
}

fn extract_plist_tag<'a>(xml: &'a str, key: &str, open: &str, close: &str) -> Option<&'a str> {
    let needle = format!("<key>{}</key>", key);
    let pos = xml.find(&needle)?;
    let rest = &xml[pos + needle.len()..];
    let o = rest.find(open)?;
    let after_open = &rest[o + open.len()..];
    let c = after_open.find(close)?;
    Some(after_open[..c].trim())
}

fn extract_plist_string(xml: &str, key: &str) -> Option<String> {
    extract_plist_tag(xml, key, "<string>", "</string>").map(|s| s.to_string())
}

fn extract_plist_int(xml: &str, key: &str) -> Option<i64> {
    extract_plist_tag(xml, key, "<integer>", "</integer>")?.parse::<i64>().ok()
}

/// Detect Apple USB Personal Hotspot interface IP (172.20.10.x) for iPhone / Cellular iPad Safari USB mode.
pub fn detect_usb_tether_ip() -> Option<String> {
    // Fast probe: UDP connect to Apple's USB hotspot gateway 172.20.10.1 reveals local USB NIC IP with 0 network packets!
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("172.20.10.1:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                if let std::net::IpAddr::V4(v4) = addr.ip() {
                    let oct = v4.octets();
                    if oct[0] == 172 && oct[1] == 20 && oct[2] == 10 && oct[3] != 1 {
                        return Some(Ipv4Addr::from(oct).to_string());
                    }
                }
            }
        }
    }
    None
}
