use serde::{Deserialize, Serialize};
use std::ptr;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::GlobalFree;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
    SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};

const CF_UNICODETEXT: u32 = 13;
const MAX_CLIP_BYTES: usize = 64 * 1024;
const MAX_HISTORY_ITEMS: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClipboardItem {
    pub text: String,
    pub ts: u64,
    pub is_url: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClipboardSnapshot {
    pub seq: u32,
    pub current: String,
    pub history: Vec<ClipboardItem>,
}

struct ClipboardStore {
    initialized: bool,
    last_seq: u32,
    current: String,
    history: Vec<ClipboardItem>,
}

impl Default for ClipboardStore {
    fn default() -> Self {
        Self {
            initialized: false,
            last_seq: 0,
            current: String::new(),
            history: Vec::new(),
        }
    }
}

static CLIP_STORE: OnceLock<Mutex<ClipboardStore>> = OnceLock::new();

fn store() -> &'static Mutex<ClipboardStore> {
    CLIP_STORE.get_or_init(|| Mutex::new(ClipboardStore::default()))
}

fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn is_valid_http_url(raw: &str) -> bool {
    let t = raw.trim();
    if t.len() < 10 || t.len() > 4096 {
        return false;
    }
    let lower = t.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return false;
    }
    !t.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn truncate_utf8_cap(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

fn push_history_entry(history: &mut Vec<ClipboardItem>, text: &str) {
    if text.is_empty() {
        return;
    }
    let capped = truncate_utf8_cap(text, MAX_CLIP_BYTES);
    let url = is_valid_http_url(&capped);
    let ts = unix_now_secs();
    history.retain(|item| item.text != capped);
    history.insert(
        0,
        ClipboardItem {
            text: capped,
            ts,
            is_url: url,
        },
    );
    if history.len() > MAX_HISTORY_ITEMS {
        history.truncate(MAX_HISTORY_ITEMS);
    }
}

/// RAII guard for Windows clipboard ownership (`OpenClipboard` -> `CloseClipboard`).
/// Guarantees `CloseClipboard` is always called on every scope exit or early return.
struct ScopedClipboard;

impl ScopedClipboard {
    fn open_with_retry() -> Option<Self> {
        for attempt in 0..5 {
            if unsafe { OpenClipboard(ptr::null_mut()) } != 0 {
                return Some(Self);
            }
            if attempt < 4 {
                std::thread::sleep(Duration::from_millis(15));
            }
        }
        None
    }
}

impl Drop for ScopedClipboard {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}

fn read_windows_clipboard_text() -> Option<String> {
    let _clip = ScopedClipboard::open_with_retry()?;
    unsafe {
        let handle = GetClipboardData(CF_UNICODETEXT);
        if handle.is_null() {
            return Some(String::new());
        }
        let byte_size = GlobalSize(handle);
        let ptr_raw = GlobalLock(handle) as *const u16;
        if ptr_raw.is_null() {
            return None;
        }
        let max_units = if byte_size >= 2 {
            (byte_size / 2).min(MAX_CLIP_BYTES)
        } else {
            MAX_CLIP_BYTES
        };
        let slice = std::slice::from_raw_parts(ptr_raw, max_units);
        let nul_pos = slice.iter().position(|&u| u == 0).unwrap_or(slice.len());
        let decoded = String::from_utf16_lossy(&slice[..nul_pos]);
        let _ = GlobalUnlock(handle);
        Some(truncate_utf8_cap(&decoded, MAX_CLIP_BYTES))
    }
}

fn write_windows_clipboard_text(text: &str) -> Result<(), String> {
    let capped = truncate_utf8_cap(text, MAX_CLIP_BYTES);
    let mut wide: Vec<u16> = capped.encode_utf16().collect();
    wide.push(0);
    let byte_len = wide.len() * std::mem::size_of::<u16>();

    let _clip = ScopedClipboard::open_with_retry().ok_or_else(|| {
        "Không thể mở Windows Clipboard (đang bị ứng dụng khác khóa).".to_string()
    })?;

    unsafe {
        if EmptyClipboard() == 0 {
            return Err("Không thể xóa nội dung cũ của Clipboard.".to_string());
        }
        let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len);
        if hmem.is_null() {
            return Err("Không thể cấp phát bộ nhớ Clipboard.".to_string());
        }
        let dst = GlobalLock(hmem) as *mut u16;
        if dst.is_null() {
            GlobalFree(hmem);
            return Err("Không thể khóa bộ nhớ Clipboard.".to_string());
        }
        ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
        GlobalUnlock(hmem);

        if SetClipboardData(CF_UNICODETEXT, hmem).is_null() {
            // Only free on failure; on success Windows takes ownership of hmem!
            GlobalFree(hmem);
            return Err("Windows từ chối ghi dữ liệu Clipboard.".to_string());
        }
    }
    Ok(())
}

/// O(1) sequence-number gated Windows clipboard read + 8-item distinct history ring buffer.
pub fn get_clipboard_snapshot() -> ClipboardSnapshot {
    let seq = unsafe { GetClipboardSequenceNumber() };
    {
        let guard = store().lock().unwrap_or_else(|e| e.into_inner());
        if guard.initialized && guard.last_seq == seq {
            return ClipboardSnapshot {
                seq: guard.last_seq,
                current: guard.current.clone(),
                history: guard.history.clone(),
            };
        }
    }

    let fresh = read_windows_clipboard_text();
    let seq_after = unsafe { GetClipboardSequenceNumber() };

    let mut guard = store().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(txt) = fresh {
        guard.initialized = true;
        guard.last_seq = seq_after;
        guard.current = txt.clone();
        push_history_entry(&mut guard.history, &txt);
    } else if !guard.initialized {
        guard.initialized = true;
        guard.last_seq = seq;
    }

    ClipboardSnapshot {
        seq: guard.last_seq,
        current: guard.current.clone(),
        history: guard.history.clone(),
    }
}

/// Write UTF-16 text to Windows clipboard and update in-memory 8-item ring buffer.
pub fn set_clipboard_text(text: &str) -> Result<ClipboardSnapshot, String> {
    let capped = truncate_utf8_cap(text, MAX_CLIP_BYTES);
    write_windows_clipboard_text(&capped)?;
    let seq = unsafe { GetClipboardSequenceNumber() };

    let mut guard = store().lock().unwrap_or_else(|e| e.into_inner());
    guard.initialized = true;
    guard.last_seq = seq;
    guard.current = capped.clone();
    push_history_entry(&mut guard.history, &capped);

    Ok(ClipboardSnapshot {
        seq: guard.last_seq,
        current: guard.current.clone(),
        history: guard.history.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_valid_http_url_accepts_http_and_rejects_bad_strings() {
        assert!(is_valid_http_url("https://example.com/path?x=1"));
        assert!(is_valid_http_url("http://192.168.1.5:8585"));
        assert!(!is_valid_http_url("ftp://example.com/file"));
        assert!(!is_valid_http_url("javascript:alert(1)"));
        assert!(!is_valid_http_url("https://bad url.com"));
        assert!(!is_valid_http_url("short"));
    }

    #[test]
    fn truncate_utf8_cap_never_splits_multibyte_vietnamese() {
        let s = "Tiếng Việt có dấu rất đẹp";
        let out = truncate_utf8_cap(s, 7);
        assert!(out.len() <= 7);
        assert!(s.starts_with(&out));
    }

    #[test]
    fn push_history_entry_dedups_and_caps_at_max() {
        let mut hist = Vec::new();
        for i in 0..12 {
            push_history_entry(&mut hist, &format!("item-{}", i));
        }
        assert_eq!(hist.len(), MAX_HISTORY_ITEMS);
        assert_eq!(hist[0].text, "item-11");
        push_history_entry(&mut hist, "item-6");
        assert_eq!(hist.len(), MAX_HISTORY_ITEMS);
        assert_eq!(hist[0].text, "item-6");
        assert_eq!(hist.iter().filter(|x| x.text == "item-6").count(), 1);
    }
}
