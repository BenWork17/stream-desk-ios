use serde::{Deserialize, Serialize};
use std::net::UdpSocket;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NetMode {
    UsbLightning,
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeckButton {
    pub label: String,
    pub sub: String,
    pub icon: String,
    pub accent: String,
    pub action: String,
}

pub fn default_dash_layout() -> String {
    "studio".to_string()
}

pub fn default_clock_style() -> String {
    "24h_sec".to_string()
}

pub fn default_pinned_indices() -> Vec<usize> {
    vec![6, 7, 8, 9] // Screenshot, Task View, Desktop, Alt+Tab
}

pub fn default_usb_video_profile() -> String {
    "ultra_60".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DashboardConfig {
    #[serde(default = "default_dash_layout")]
    pub layout: String, // "studio" | "media_focus" | "command"
    #[serde(default = "default_clock_style")]
    pub clock_style: String, // "24h_sec" | "24h" | "12h"
    #[serde(default = "default_true")]
    pub show_media_backdrop: bool,
    #[serde(default = "default_true")]
    pub show_media_timeline: bool,
    #[serde(default = "default_true")]
    pub show_quick_dock: bool,
    #[serde(default = "default_pinned_indices")]
    pub pinned_indices: Vec<usize>,
}

impl Default for DashboardConfig {
    fn default() -> Self {
        Self {
            layout: default_dash_layout(),
            clock_style: default_clock_style(),
            show_media_backdrop: true,
            show_media_timeline: true,
            show_quick_dock: true,
            pinned_indices: default_pinned_indices(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MobileUiConfig {
    pub theme: String,
    pub buttons: Vec<DeckButton>,
    #[serde(default)]
    pub dashboard: DashboardConfig,
}

pub fn default_theme() -> String {
    "obsidian".to_string()
}

pub fn default_true() -> bool {
    true
}

pub fn default_deck_buttons() -> Vec<DeckButton> {
    vec![
        DeckButton { label: "Tắt tiếng".into(), sub: "Mute".into(), icon: "mute".into(), accent: "audio".into(), action: "vol_mute".into() },
        DeckButton { label: "Giảm âm".into(), sub: "Vol -".into(), icon: "vol_down".into(), accent: "audio".into(), action: "vol_down".into() },
        DeckButton { label: "Tăng âm".into(), sub: "Vol +".into(), icon: "vol_up".into(), accent: "audio".into(), action: "vol_up".into() },
        DeckButton { label: "Phát / Dừng".into(), sub: "Media".into(), icon: "play".into(), accent: "media".into(), action: "play_pause".into() },

        DeckButton { label: "Bài trước".into(), sub: "Prev".into(), icon: "prev".into(), accent: "media".into(), action: "prev_track".into() },
        DeckButton { label: "Bài tiếp".into(), sub: "Next".into(), icon: "next".into(), accent: "media".into(), action: "next_track".into() },
        DeckButton { label: "Chụp màn".into(), sub: "Win+Shift+S".into(), icon: "camera".into(), accent: "sys".into(), action: "screenshot".into() },
        DeckButton { label: "Đa nhiệm".into(), sub: "Win+Tab".into(), icon: "grid".into(), accent: "sys".into(), action: "task_view".into() },

        DeckButton { label: "Desktop".into(), sub: "Win+D".into(), icon: "monitor".into(), accent: "sys".into(), action: "show_desktop".into() },
        DeckButton { label: "Đổi cửa sổ".into(), sub: "Alt+Tab".into(), icon: "switch".into(), accent: "sys".into(), action: "alt_tab".into() },
        DeckButton { label: "Màn trái".into(), sub: "Space ←".into(), icon: "arrow_left".into(), accent: "sys".into(), action: "desk_left".into() },
        DeckButton { label: "Màn phải".into(), sub: "Space →".into(), icon: "arrow_right".into(), accent: "sys".into(), action: "desk_right".into() },

        DeckButton { label: "Sao chép".into(), sub: "Ctrl+C".into(), icon: "copy".into(), accent: "edit".into(), action: "copy".into() },
        DeckButton { label: "Dán".into(), sub: "Ctrl+V".into(), icon: "paste".into(), accent: "edit".into(), action: "paste".into() },
        DeckButton { label: "Hoàn tác".into(), sub: "Ctrl+Z".into(), icon: "undo".into(), accent: "edit".into(), action: "undo".into() },
        DeckButton { label: "Về màn phụ".into(), sub: "Monitor".into(), icon: "monitor".into(), accent: "media".into(), action: "switch_monitor_tab".into() },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedWebsite {
    pub name: String,
    pub url: String,
    pub icon: String,
    pub accent: String,
}

pub fn default_saved_websites() -> Vec<SavedWebsite> {
    vec![
        SavedWebsite { name: "YouTube".into(), url: "https://youtube.com".into(), icon: "youtube".into(), accent: "rose".into() },
        SavedWebsite { name: "Facebook".into(), url: "https://facebook.com".into(), icon: "browser".into(), accent: "media".into() },
        SavedWebsite { name: "ChatGPT".into(), url: "https://chatgpt.com".into(), icon: "sparkle".into(), accent: "audio".into() },
        SavedWebsite { name: "Gemini".into(), url: "https://gemini.google.com".into(), icon: "sparkle".into(), accent: "sys".into() },
        SavedWebsite { name: "GitHub".into(), url: "https://github.com".into(), icon: "code".into(), accent: "neutral".into() },
        SavedWebsite { name: "Gmail".into(), url: "https://mail.google.com".into(), icon: "mail".into(), accent: "rose".into() },
        SavedWebsite { name: "Zalo Web".into(), url: "https://chat.zalo.me".into(), icon: "chat".into(), accent: "media".into() },
        SavedWebsite { name: "Spotify".into(), url: "https://open.spotify.com".into(), icon: "music".into(), accent: "audio".into() },
        SavedWebsite { name: "Google Drive".into(), url: "https://drive.google.com".into(), icon: "folder".into(), accent: "edit".into() },
        SavedWebsite { name: "Notion".into(), url: "https://notion.so".into(), icon: "book".into(), accent: "neutral".into() },
    ]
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
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_true")]
    pub sync_desktop_theme: bool,
    #[serde(default = "default_deck_buttons")]
    pub deck_buttons: Vec<DeckButton>,
    #[serde(default = "default_saved_websites")]
    pub saved_websites: Vec<SavedWebsite>,
    #[serde(default)]
    pub dashboard: DashboardConfig,
    #[serde(default = "default_usb_video_profile")]
    pub usb_video_profile: String,
    #[serde(default = "default_true")]
    pub auto_toggle_vdd_with_app: bool,
    #[serde(default)]
    pub vdd_saved_x: i32,
    #[serde(default)]
    pub vdd_saved_y: i32,
    #[serde(default)]
    pub vdd_saved_w: u32,
    #[serde(default)]
    pub vdd_saved_h: u32,
}

impl AppConfig {
    pub fn mobile_ui_config(&self) -> MobileUiConfig {
        MobileUiConfig {
            theme: self.theme.clone(),
            buttons: self.deck_buttons.clone(),
            dashboard: self.dashboard.clone(),
        }
    }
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
            theme: default_theme(),
            sync_desktop_theme: true,
            deck_buttons: default_deck_buttons(),
            saved_websites: default_saved_websites(),
            dashboard: DashboardConfig::default(),
            usb_video_profile: default_usb_video_profile(),
            auto_toggle_vdd_with_app: true,
            vdd_saved_x: 0,
            vdd_saved_y: 1080,
            vdd_saved_w: 2048,
            vdd_saved_h: 1536,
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
        let clean = txt.trim_start_matches('\u{FEFF}');
        if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(clean) {
            if cfg.pin.len() != 6 {
                cfg.pin = generate_pin();
            }
            if cfg.port == 0 {
                cfg.port = 8585;
            }
            if cfg.theme.trim().is_empty() {
                cfg.theme = default_theme();
            }
            if cfg.deck_buttons.len() != 16 {
                let defaults = default_deck_buttons();
                while cfg.deck_buttons.len() < 16 {
                    cfg.deck_buttons.push(defaults[cfg.deck_buttons.len()].clone());
                }
                cfg.deck_buttons.truncate(16);
            }
            return cfg;
        }
    }
    let cfg = AppConfig::default();
    save_config(root, &cfg);
    cfg
}

pub fn save_config(root: &Path, cfg: &AppConfig) {
    use std::io::Write;
    let path = config_path(root);
    let tmp_path = root.join("config.json.tmp");
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let wrote_tmp = std::fs::File::create(&tmp_path).and_then(|mut f| {
            f.write_all(json.as_bytes())?;
            f.sync_all()
        });
        if wrote_tmp.is_ok() {
            if std::fs::rename(&tmp_path, &path).is_ok() {
                return;
            }
            // Brief retry in case Windows AV/indexer briefly holds config.json
            std::thread::sleep(std::time::Duration::from_millis(20));
            if std::fs::rename(&tmp_path, &path).is_ok() {
                return;
            }
            let _ = std::fs::remove_file(&tmp_path);
        }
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
