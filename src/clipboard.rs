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

unsafe fn open_clipboard_with_retry() -> bool {
    for attempt in 0..5 {
        if OpenClipboard(ptr::null_mut()) != 0 {
            return true;
        }
        if attempt < 4 {
            std::thread::sleep(Duration::from_millis(15));
        }
    }
    false
}

fn read_windows_clipboard_text() -> Option<String> {
    unsafe {
        if !open_clipboard_with_retry() {
            return None;
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        if handle.is_null() {
            CloseClipboard();
            return Some(String::new());
        }
        let byte_size = GlobalSize(handle);
        let ptr_raw = GlobalLock(handle) as *const u16;
        let result = if !ptr_raw.is_null() {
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
        } else {
            None
        };
        CloseClipboard();
        result
    }
}

fn write_windows_clipboard_text(text: &str) -> Result<(), String> {
    let capped = truncate_utf8_cap(text, MAX_CLIP_BYTES);
    let mut wide: Vec<u16> = capped.encode_utf16().collect();
    wide.push(0);
    let byte_len = wide.len() * std::mem::size_of::<u16>();

    unsafe {
        if !open_clipboard_with_retry() {
            return Err("Không thể mở Windows Clipboard (đang bị ứng dụng khác khóa).".to_string());
        }
        if EmptyClipboard() == 0 {
            CloseClipboard();
            return Err("Không thể xóa nội dung cũ của Clipboard.".to_string());
        }
        let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len);
        if hmem.is_null() {
            CloseClipboard();
            return Err("Không thể cấp phát bộ nhớ Clipboard.".to_string());
        }
        let dst = GlobalLock(hmem) as *mut u16;
        if dst.is_null() {
            GlobalFree(hmem);
            CloseClipboard();
            return Err("Không thể khóa bộ nhớ Clipboard.".to_string());
        }
        ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
        GlobalUnlock(hmem);

        if SetClipboardData(CF_UNICODETEXT, hmem).is_null() {
            // Only free on failure; on success Windows takes ownership of hmem!
            GlobalFree(hmem);
            CloseClipboard();
            return Err("Windows từ chối ghi dữ liệu Clipboard.".to_string());
        }
        CloseClipboard();
    }
    Ok(())
}

/// O(1) sequence-number gated Windows clipboard read + 8-item distinct history ring buffer.
pub fn get_clipboard_snapshot() -> ClipboardSnapshot {
    let seq = unsafe { GetClipboardSequenceNumber() };
    {
        let guard = store().lock().unwrap();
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

    let mut guard = store().lock().unwrap();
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

    let mut guard = store().lock().unwrap();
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
