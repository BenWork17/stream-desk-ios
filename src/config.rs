use serde::{Deserialize, Serialize};
use std::net::UdpSocket;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NetMode {
    CloudflareQuick,
    LanMdns,
    CloudflareToken,
    NgrokStatic,
}

impl Default for NetMode {
    fn default() -> Self {
        Self::CloudflareQuick
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub pin: String,
    pub mode: NetMode,
    pub monitor_index: usize,
    pub quality: String,
    pub port: u16,
    #[serde(default)]
    pub cf_token: String,
    #[serde(default)]
    pub cf_domain: String,
    #[serde(default)]
    pub ngrok_domain: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            pin: generate_pin(),
            mode: NetMode::CloudflareQuick,
            monitor_index: 2,
            quality: "hd".to_string(),
            port: 8585,
            cf_token: String::new(),
            cf_domain: String::new(),
            ngrok_domain: String::new(),
        }
    }
}

pub fn generate_pin() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(123456);
    let mixed = (nanos ^ (nanos >> 17) ^ 0x9E37_79B9_7F4A_7C15u128) as u64;
    format!("{:06}", 100_000 + (mixed % 900_000))
}

pub fn app_root_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("bin").exists() || dir.join("Cargo.toml").exists() {
                return dir.to_path_buf();
            }
            if let Some(grand) = dir.parent().and_then(|p| p.parent()) {
                if grand.join("bin").exists() || grand.join("Cargo.toml").exists() {
                    return grand.to_path_buf();
                }
            }
            return dir.to_path_buf();
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn config_path(root: &Path) -> PathBuf {
    root.join("config.json")
}

pub fn load_or_create_config(root: &Path) -> AppConfig {
    let path = config_path(root);
    if let Ok(txt) = std::fs::read_to_string(&path) {
        if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&txt) {
            if cfg.pin.len() != 6 {
                cfg.pin = generate_pin();
            }
            if cfg.port == 0 {
                cfg.port = 8585;
            }
            return cfg;
        }
    }
    let cfg = AppConfig::default();
    save_config(root, &cfg);
    cfg
}

pub fn save_config(root: &Path, cfg: &AppConfig) {
    let path = config_path(root);
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = std::fs::write(path, json);
    }
}

pub fn get_lan_ip() -> String {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                return addr.ip().to_string();
            }
        }
    }
    "127.0.0.1".to_string()
}

pub fn get_hostname() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "localhost".to_string())
}
