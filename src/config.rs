use serde::{Deserialize, Serialize};
use std::net::UdpSocket;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NetMode {
    UsbLightning,
    #[default]
    CloudflareQuick,
    LanMdns,
    CloudflareToken,
    NgrokStatic,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeckButton {
    pub label: String,
    pub sub: String,
    pub icon: String,
    pub accent: String,
    pub action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeckPage {
    pub name: String,
    pub buttons: Vec<DeckButton>,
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
    pub deck_pages: Vec<DeckPage>,
    #[serde(default)]
    pub dashboard: DashboardConfig,
}

pub fn default_theme() -> String {
    "paper".to_string()
}

pub fn default_desktop_theme() -> String {
    "paper".to_string()
}

pub fn default_true() -> bool {
    true
}

pub fn default_false() -> bool {
    false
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

pub fn default_macro_page_buttons() -> Vec<DeckButton> {
    vec![
        DeckButton { label: "Tắt Micro".into(), sub: "Mic Mute".into(), icon: "mic_mute".into(), accent: "rose".into(), action: "mic_mute".into() },
        DeckButton { label: "Màn 3 ảo".into(), sub: "VDD ON/OFF".into(), icon: "monitor".into(), accent: "sys".into(), action: "vdd:toggle".into() },
        DeckButton { label: "Khóa PC".into(), sub: "Win+L".into(), icon: "lock".into(), accent: "rose".into(), action: "lock_pc".into() },
        DeckButton { label: "Task Mgr".into(), sub: "Ctrl+Shift+Esc".into(), icon: "terminal".into(), accent: "sys".into(), action: "open_taskmgr".into() },

        DeckButton { label: "Explorer".into(), sub: "Tệp tin".into(), icon: "folder".into(), accent: "edit".into(), action: "open:explorer.exe".into() },
        DeckButton { label: "Terminal".into(), sub: "wt.exe".into(), icon: "terminal".into(), accent: "neutral".into(), action: "open:wt.exe".into() },
        DeckButton { label: "Máy tính".into(), sub: "Calc".into(), icon: "grid".into(), accent: "neutral".into(), action: "open:calc.exe".into() },
        DeckButton { label: "Ghi chú".into(), sub: "Notepad".into(), icon: "book".into(), accent: "edit".into(), action: "open:notepad.exe".into() },

        DeckButton { label: "Lưu tệp".into(), sub: "Ctrl+S".into(), icon: "save".into(), accent: "audio".into(), action: "save".into() },
        DeckButton { label: "Làm lại".into(), sub: "Ctrl+Y".into(), icon: "redo".into(), accent: "edit".into(), action: "redo".into() },
        DeckButton { label: "Chọn hết".into(), sub: "Ctrl+A".into(), icon: "grid".into(), accent: "edit".into(), action: "select_all".into() },
        DeckButton { label: "Mở lại Tab".into(), sub: "Ctrl+Shift+T".into(), icon: "browser".into(), accent: "media".into(), action: "hotkey:CTRL+SHIFT+T".into() },

        DeckButton { label: "Đóng App".into(), sub: "Alt+F4".into(), icon: "lock".into(), accent: "rose".into(), action: "hotkey:ALT+F4".into() },
        DeckButton { label: "Chào nhanh".into(), sub: "Text Macro".into(), icon: "chat".into(), accent: "audio".into(), action: "text:Xin chào! ".into() },
        DeckButton { label: "Chép & Dán".into(), sub: "Macro chuỗi".into(), icon: "sparkle".into(), accent: "sys".into(), action: "macro:copy;wait:120;alt_tab;wait:180;paste".into() },
        DeckButton { label: "Về màn phụ".into(), sub: "Monitor".into(), icon: "monitor".into(), accent: "media".into(), action: "switch_monitor_tab".into() },
    ]
}

pub fn default_deck_pages() -> Vec<DeckPage> {
    vec![
        DeckPage {
            name: "Trang chính".into(),
            buttons: default_deck_buttons(),
        },
        DeckPage {
            name: "Công cụ & Macro".into(),
            buttons: default_macro_page_buttons(),
        },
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
    #[serde(default)]
    pub auth_salt: String,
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
    #[serde(default = "default_desktop_theme")]
    pub desktop_theme: String,
    #[serde(default = "default_false")]
    pub sync_desktop_theme: bool,
    #[serde(default = "default_deck_buttons")]
    pub deck_buttons: Vec<DeckButton>,
    #[serde(default)]
    pub deck_pages: Vec<DeckPage>,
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

pub fn sanitize_deck_accent(raw: &str) -> String {
    let clean = raw.trim().to_ascii_lowercase();
    match clean.as_str() {
        "audio" | "media" | "sys" | "edit" | "rose" | "neutral" => clean,
        _ => "sys".to_string(),
    }
}

pub fn sanitize_deck_icon(raw: &str) -> String {
    let clean: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_')
        .take(32)
        .collect();
    if clean.is_empty() {
        "star".to_string()
    } else {
        clean
    }
}

fn sanitize_deck_button(btn: &mut DeckButton) {
    btn.label = btn.label.trim().chars().take(48).collect();
    btn.sub = btn.sub.trim().chars().take(48).collect();
    btn.icon = sanitize_deck_icon(&btn.icon);
    btn.accent = sanitize_deck_accent(&btn.accent);
    btn.action = btn.action.trim().chars().take(1024).collect();
}

impl AppConfig {
    pub fn normalize_deck_pages(&mut self) {
        let base_defaults = default_deck_buttons();
        if self.deck_buttons.len() != 16 {
            while self.deck_buttons.len() < 16 {
                self.deck_buttons.push(base_defaults[self.deck_buttons.len()].clone());
            }
            self.deck_buttons.truncate(16);
        }
        for btn in &mut self.deck_buttons {
            sanitize_deck_button(btn);
        }

        if self.deck_pages.is_empty() {
            self.deck_pages = vec![
                DeckPage {
                    name: "Trang chính".into(),
                    buttons: self.deck_buttons.clone(),
                },
                DeckPage {
                    name: "Công cụ & Macro".into(),
                    buttons: default_macro_page_buttons(),
                },
            ];
        } else {
            if self.deck_pages.len() > 8 {
                self.deck_pages.truncate(8);
            }
            let macro_defaults = default_macro_page_buttons();
            for (pi, page) in self.deck_pages.iter_mut().enumerate() {
                let trimmed = page.name.trim().to_string();
                page.name = if trimmed.is_empty() {
                    format!("Trang {}", pi + 1)
                } else {
                    trimmed.chars().take(32).collect()
                };
                let fallback = if pi == 1 { &macro_defaults } else { &base_defaults };
                while page.buttons.len() < 16 {
                    page.buttons.push(fallback[page.buttons.len()].clone());
                }
                page.buttons.truncate(16);
                for btn in &mut page.buttons {
                    sanitize_deck_button(btn);
                }
            }
            self.deck_buttons = self.deck_pages[0].buttons.clone();
        }
    }

    pub fn mobile_ui_config(&self) -> MobileUiConfig {
        let pages = if self.deck_pages.is_empty() {
            vec![DeckPage {
                name: "Trang chính".into(),
                buttons: self.deck_buttons.clone(),
            }]
        } else {
            self.deck_pages.clone()
        };
        let primary_buttons = pages
            .first()
            .map(|p| p.buttons.clone())
            .unwrap_or_else(|| self.deck_buttons.clone());
        MobileUiConfig {
            theme: self.theme.clone(),
            buttons: primary_buttons,
            deck_pages: pages,
            dashboard: self.dashboard.clone(),
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            pin: generate_pin(),
            auth_salt: generate_auth_salt(),
            mode: NetMode::CloudflareQuick,
            monitor_index: 2,
            quality: "hd".to_string(),
            port: 8585,
            cf_token: String::new(),
            cf_domain: String::new(),
            ngrok_domain: String::new(),
            theme: default_theme(),
            desktop_theme: default_desktop_theme(),
            sync_desktop_theme: false,
            deck_buttons: default_deck_buttons(),
            deck_pages: default_deck_pages(),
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

/// Pure-Rust FIPS 180-4 SHA-256 digest returned as 64 lowercase hex characters (zero extra crates).
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity((data.len() + 9).div_ceil(64) * 64);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in msg.as_chunks::<64>().0 {
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut out, "{:08x}", word);
    }
    out
}

/// Generate a 32-hex-char (128-bit) random authentication salt seeded from OS CSPRNG via `RandomState`.
pub fn generate_auth_salt() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(1);

    let mut entropy = Vec::with_capacity(64);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    entropy.extend_from_slice(&nanos.to_le_bytes());
    entropy.extend_from_slice(&std::process::id().to_le_bytes());
    entropy.extend_from_slice(&COUNTER.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    for i in 0..4u64 {
        let rs = RandomState::new();
        let mut h = rs.build_hasher();
        h.write_u64(i);
        entropy.extend_from_slice(&h.finish().to_le_bytes());
    }
    sha256_hex(&entropy)[..32].to_string()
}

/// Derive an opaque 64-hex-char session cookie token from the persisted per-host salt and active PIN.
pub fn compute_session_token(salt: &str, pin: &str) -> String {
    let input = format!("streamdesk-v1:{}:{}", salt, pin);
    sha256_hex(input.as_bytes())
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
            let mut dirty = false;
            if cfg.pin.len() != 6 {
                cfg.pin = generate_pin();
                dirty = true;
            }
            if cfg.auth_salt.len() < 16 {
                cfg.auth_salt = generate_auth_salt();
                dirty = true;
            }
            if cfg.port == 0 {
                cfg.port = 8585;
            }
            if cfg.theme.trim().is_empty() {
                cfg.theme = default_theme();
            }
            cfg.normalize_deck_pages();
            if dirty {
                save_config(root, &cfg);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn compute_session_token_is_deterministic_and_sensitive() {
        let t1 = compute_session_token("0123456789abcdef0123456789abcdef", "654321");
        let t2 = compute_session_token("0123456789abcdef0123456789abcdef", "654321");
        let t_pin = compute_session_token("0123456789abcdef0123456789abcdef", "654322");
        let t_salt = compute_session_token("fedcba9876543210fedcba9876543210", "654321");
        assert_eq!(t1.len(), 64);
        assert_eq!(t1, t2);
        assert_ne!(t1, t_pin);
        assert_ne!(t1, t_salt);
        assert!(!t1.contains("654321"));
    }

    #[test]
    fn generate_auth_salt_is_32_hex_chars_and_unique() {
        let s1 = generate_auth_salt();
        let s2 = generate_auth_salt();
        assert_eq!(s1.len(), 32);
        assert_eq!(s2.len(), 32);
        assert!(s1.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(s1, s2);
    }

    #[test]
    fn normalize_deck_pages_sanitizes_accent_and_icon_against_xss() {
        let mut cfg = AppConfig::default();
        cfg.deck_pages[0].buttons[0].accent = "\" onclick=\"alert(1)".to_string();
        cfg.deck_pages[0].buttons[0].icon = "<script>evil</script>".to_string();
        cfg.deck_pages[0].buttons[1].accent = "  MEDIA ".to_string();
        cfg.deck_pages[0].buttons[1].icon = "vol_up".to_string();
        cfg.normalize_deck_pages();
        assert_eq!(cfg.deck_pages[0].buttons[0].accent, "sys");
        assert_eq!(cfg.deck_pages[0].buttons[0].icon, "scriptevilscript");
        assert_eq!(cfg.deck_pages[0].buttons[1].accent, "media");
        assert_eq!(cfg.deck_pages[0].buttons[1].icon, "vol_up");
        assert_eq!(cfg.deck_buttons[0].accent, "sys");
    }
}
