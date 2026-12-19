use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::mpsc::{self, Sender, SyncSender};
use std::sync::OnceLock;
use std::time::Duration;
use windows::core::{Interface, PWSTR};
use windows::Win32::Foundation::{CloseHandle, S_OK};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCapture, eCommunications, eConsole, eRender, AudioSessionStateActive,
    AudioSessionStateExpired, IAudioSessionControl2, IAudioSessionManager2, IMMDevice,
    IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AudioQuickState {
    pub master_vol: u8,
    pub master_muted: bool,
    pub mic_muted: bool,
    pub mic_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppAudioSession {
    pub pid: u32,
    pub name: String,
    pub volume: u8,
    pub muted: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AudioMixerSnapshot {
    pub master_vol: u8,
    pub master_muted: bool,
    pub mic_muted: bool,
    pub mic_available: bool,
    pub sessions: Vec<AppAudioSession>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AudioControlReq {
    pub target: String, // "master" | "mic" | "app"
    #[serde(default)]
    pub pid: Option<u32>,
    #[serde(default)]
    pub volume: Option<u8>,
    #[serde(default)]
    pub mute: Option<bool>,
    #[serde(default)]
    pub toggle_mute: Option<bool>,
}

enum AudioWorkerCmd {
    Quick(SyncSender<AudioQuickState>),
    List(SyncSender<AudioMixerSnapshot>),
    Control(AudioControlReq, SyncSender<AudioMixerSnapshot>),
    ToggleMic(SyncSender<AudioQuickState>),
}

static AUDIO_WORKER: OnceLock<Sender<AudioWorkerCmd>> = OnceLock::new();

fn worker_tx() -> &'static Sender<AudioWorkerCmd> {
    AUDIO_WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<AudioWorkerCmd>();
        let _ = std::thread::Builder::new()
            .name("sd-wasapi-audio".to_string())
            .spawn(move || {
                // Dedicated COM MTA apartment: zero collision with STA GUI or WinRT threads!
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        AudioWorkerCmd::Quick(reply) => {
                            let _ = reply.send(unsafe { read_quick_mta() });
                        }
                        AudioWorkerCmd::List(reply) => {
                            let _ = reply.send(unsafe { list_mixer_mta() });
                        }
                        AudioWorkerCmd::Control(req, reply) => {
                            let _ = reply.send(unsafe { apply_control_mta(&req) });
                        }
                        AudioWorkerCmd::ToggleMic(reply) => {
                            let _ = reply.send(unsafe { toggle_mic_mta() });
                        }
                    }
                }
            });
        tx
    })
}

pub fn read_quick_audio() -> AudioQuickState {
    let (reply_tx, reply_rx) = mpsc::sync_channel(1);
    if worker_tx().send(AudioWorkerCmd::Quick(reply_tx)).is_err() {
        return AudioQuickState::default();
    }
    reply_rx
        .recv_timeout(Duration::from_millis(600))
        .unwrap_or_default()
}

pub fn list_audio_mixer() -> AudioMixerSnapshot {
    let (reply_tx, reply_rx) = mpsc::sync_channel(1);
    if worker_tx().send(AudioWorkerCmd::List(reply_tx)).is_err() {
        return AudioMixerSnapshot::default();
    }
    reply_rx
        .recv_timeout(Duration::from_millis(1200))
        .unwrap_or_default()
}

pub fn apply_audio_control(req: AudioControlReq) -> AudioMixerSnapshot {
    let (reply_tx, reply_rx) = mpsc::sync_channel(1);
    if worker_tx()
        .send(AudioWorkerCmd::Control(req, reply_tx))
        .is_err()
    {
        return AudioMixerSnapshot::default();
    }
    reply_rx
        .recv_timeout(Duration::from_millis(1200))
        .unwrap_or_default()
}

pub fn toggle_mic_mute() -> AudioQuickState {
    let (reply_tx, reply_rx) = mpsc::sync_channel(1);
    if worker_tx()
        .send(AudioWorkerCmd::ToggleMic(reply_tx))
        .is_err()
    {
        return AudioQuickState::default();
    }
    reply_rx
        .recv_timeout(Duration::from_millis(800))
        .unwrap_or_default()
}

unsafe fn create_enumerator() -> Option<IMMDeviceEnumerator> {
    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()
}

unsafe fn default_render_device(en: &IMMDeviceEnumerator) -> Option<IMMDevice> {
    en.GetDefaultAudioEndpoint(eRender, eConsole).ok()
}

unsafe fn default_mic_device(en: &IMMDeviceEnumerator) -> Option<IMMDevice> {
    en.GetDefaultAudioEndpoint(eCapture, eCommunications)
        .ok()
        .or_else(|| en.GetDefaultAudioEndpoint(eCapture, eConsole).ok())
}

unsafe fn read_endpoint_state(en: &IMMDeviceEnumerator) -> AudioQuickState {
    let (master_vol, master_muted) = default_render_device(en)
        .and_then(|dev| dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok())
        .map(|ep| {
            let v = ep
                .GetMasterVolumeLevelScalar()
                .map(|s| (s * 100.0).round().clamp(0.0, 100.0) as u8)
                .unwrap_or(0);
            let m = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            (v, m)
        })
        .unwrap_or((0, false));

    let (mic_available, mic_muted) = default_mic_device(en)
        .and_then(|dev| dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok())
        .map(|ep| {
            let m = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            (true, m)
        })
        .unwrap_or((false, false));

    AudioQuickState {
        master_vol,
        master_muted,
        mic_muted,
        mic_available,
    }
}

unsafe fn read_quick_mta() -> AudioQuickState {
    let Some(en) = create_enumerator() else {
        return AudioQuickState::default();
    };
    read_endpoint_state(&en)
}

unsafe fn toggle_mic_mta() -> AudioQuickState {
    let Some(en) = create_enumerator() else {
        return AudioQuickState::default();
    };
    if let Some(dev) = default_mic_device(&en) {
        if let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
            let cur = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            let _ = ep.SetMute(!cur, std::ptr::null());
        }
    }
    read_endpoint_state(&en)
}

fn friendly_process_name(raw_stem: &str) -> String {
    let lower = raw_stem.trim().to_lowercase();
    match lower.as_str() {
        "chrome" => "Google Chrome".to_string(),
        "msedge" => "Microsoft Edge".to_string(),
        "firefox" => "Firefox".to_string(),
        "brave" => "Brave".to_string(),
        "opera" => "Opera".to_string(),
        "coccoc" | "browser" => "Cốc Cốc".to_string(),
        "spotify" => "Spotify".to_string(),
        "discord" => "Discord".to_string(),
        "vlc" => "VLC Media".to_string(),
        "zalo" => "Zalo".to_string(),
        "telegram" => "Telegram".to_string(),
        "teams" | "ms-teams" => "Microsoft Teams".to_string(),
        "zoom" => "Zoom".to_string(),
        "code" => "VS Code".to_string(),
        "obs64" | "obs32" => "OBS Studio".to_string(),
        "steam" | "steamwebhelper" => "Steam".to_string(),
        "itunes" => "iTunes".to_string(),
        "applemusic" => "Apple Music".to_string(),
        "potplayermini64" | "potplayermini" => "PotPlayer".to_string(),
        "mpv" => "mpv".to_string(),
        "microsoft.media.player" | "mediaplayer" => "Media Player".to_string(),
        _ => {
            let mut chars = raw_stem.trim().chars();
            match chars.next() {
                None => "Ứng dụng".to_string(),
                Some(first) => {
                    let mut out = String::new();
                    for c in first.to_uppercase() {
                        out.push(c);
                    }
                    out.push_str(chars.as_str());
                    out
                }
            }
        }
    }
}

unsafe fn query_process_exe_stem(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buf = [0u16; 520];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(
        handle,
        PROCESS_NAME_WIN32,
        PWSTR(buf.as_mut_ptr()),
        &mut len,
    )
    .is_ok();
    let _ = CloseHandle(handle);
    if !ok || len == 0 {
        return None;
    }
    let full = String::from_utf16_lossy(&buf[..len as usize]);
    let fname = full.rsplit(['\\', '/']).next().unwrap_or(&full);
    let stem = fname
        .strip_suffix(".exe")
        .or_else(|| fname.strip_suffix(".EXE"))
        .unwrap_or(fname);
    if stem.is_empty() {
        None
    } else {
        Some(stem.to_string())
    }
}

unsafe fn resolve_session_name(ctrl2: &IAudioSessionControl2, pid: u32, is_system: bool) -> String {
    if is_system || pid == 0 {
        return "Âm thanh hệ thống".to_string();
    }
    if let Some(stem) = query_process_exe_stem(pid) {
        return friendly_process_name(&stem);
    }
    if let Ok(disp) = ctrl2.GetDisplayName() {
        let s = disp.to_string().unwrap_or_default();
        CoTaskMemFree(Some(disp.0 as *const std::ffi::c_void));
        let trimmed = s.trim();
        if !trimmed.is_empty() && !trimmed.starts_with('@') {
            return trimmed.to_string();
        }
    }
    format!("App #{}", pid)
}

unsafe fn enumerate_raw_sessions(
    en: &IMMDeviceEnumerator,
) -> Vec<(u32, String, bool, bool, ISimpleAudioVolume)> {
    let mut out = Vec::new();
    let Some(dev) = default_render_device(en) else {
        return out;
    };
    let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
        return out;
    };
    let Ok(enumerator) = mgr.GetSessionEnumerator() else {
        return out;
    };
    let count = enumerator.GetCount().unwrap_or(0);
    for i in 0..count {
        let Ok(ctrl) = enumerator.GetSession(i) else {
            continue;
        };
        let state = ctrl.GetState().unwrap_or(AudioSessionStateExpired);
        if state == AudioSessionStateExpired {
            continue;
        }
        let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
            continue;
        };
        let Ok(simple_vol) = ctrl.cast::<ISimpleAudioVolume>() else {
            continue;
        };
        let is_system = ctrl2.IsSystemSoundsSession() == S_OK;
        let raw_pid = ctrl2.GetProcessId().unwrap_or(0);
        let pid = if is_system { 0 } else { raw_pid };
        let name = resolve_session_name(&ctrl2, pid, is_system);
        let is_active = state == AudioSessionStateActive;
        out.push((pid, name, is_system, is_active, simple_vol));
    }
    out
}

unsafe fn list_mixer_mta() -> AudioMixerSnapshot {
    let Some(en) = create_enumerator() else {
        return AudioMixerSnapshot::default();
    };
    let quick = read_endpoint_state(&en);
    let raw = enumerate_raw_sessions(&en);

    // Dedupe multi-process apps (e.g. Chrome/Edge/Discord renderer tabs) by normalized name,
    // preferring an active session's PID & volume.
    let mut grouped: HashMap<String, (AppAudioSession, bool, bool)> = HashMap::new();
    for (pid, name, is_system, is_active, simple_vol) in raw {
        let vol = simple_vol
            .GetMasterVolume()
            .map(|v| (v * 100.0).round().clamp(0.0, 100.0) as u8)
            .unwrap_or(100);
        let muted = simple_vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
        let key = if is_system {
            "__system__".to_string()
        } else {
            name.to_lowercase()
        };
        let cand = AppAudioSession {
            pid,
            name,
            volume: vol,
            muted,
        };
        match grouped.get_mut(&key) {
            Some((existing, was_active, _)) => {
                if is_active && !*was_active {
                    *existing = cand;
                    *was_active = true;
                }
            }
            None => {
                grouped.insert(key, (cand, is_active, is_system));
            }
        }
    }

    let mut items: Vec<(AppAudioSession, bool, bool)> = grouped.into_values().collect();
    items.sort_by(|a, b| {
        // Non-system apps first, active apps before inactive, then alphabetical
        a.2.cmp(&b.2)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.0.name.to_lowercase().cmp(&b.0.name.to_lowercase()))
    });

    AudioMixerSnapshot {
        master_vol: quick.master_vol,
        master_muted: quick.master_muted,
        mic_muted: quick.mic_muted,
        mic_available: quick.mic_available,
        sessions: items.into_iter().map(|(s, _, _)| s).collect(),
    }
}

unsafe fn apply_control_mta(req: &AudioControlReq) -> AudioMixerSnapshot {
    let Some(en) = create_enumerator() else {
        return AudioMixerSnapshot::default();
    };

    match req.target.as_str() {
        "master" => {
            if let Some(dev) = default_render_device(&en) {
                if let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    if let Some(vol) = req.volume {
                        let scalar = (vol.min(100) as f32) / 100.0;
                        let _ = ep.SetMasterVolumeLevelScalar(scalar, std::ptr::null());
                        if vol > 0 && req.mute.is_none() && req.toggle_mute != Some(true) {
                            // Unmute automatically when raising master volume manually
                            if ep.GetMute().map(|b| b.as_bool()).unwrap_or(false) {
                                let _ = ep.SetMute(false, std::ptr::null());
                            }
                        }
                    }
                    if req.toggle_mute == Some(true) {
                        let cur = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                        let _ = ep.SetMute(!cur, std::ptr::null());
                    } else if let Some(m) = req.mute {
                        let _ = ep.SetMute(m, std::ptr::null());
                    }
                }
            }
        }
        "mic" => {
            if let Some(dev) = default_mic_device(&en) {
                if let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    if let Some(vol) = req.volume {
                        let scalar = (vol.min(100) as f32) / 100.0;
                        let _ = ep.SetMasterVolumeLevelScalar(scalar, std::ptr::null());
                    }
                    if req.toggle_mute == Some(true) {
                        let cur = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                        let _ = ep.SetMute(!cur, std::ptr::null());
                    } else if let Some(m) = req.mute {
                        let _ = ep.SetMute(m, std::ptr::null());
                    }
                }
            }
        }
        "app" => {
            if let Some(target_pid) = req.pid {
                let raw = enumerate_raw_sessions(&en);
                // Resolve app name for target_pid so multi-process apps (Chrome/Edge/Discord) update together
                let target_name = raw
                    .iter()
                    .find(|(pid, _, is_sys, _, _)| {
                        if target_pid == 0 {
                            *is_sys
                        } else {
                            *pid == target_pid
                        }
                    })
                    .map(|(_, name, _, _, _)| name.to_lowercase());

                let mut toggle_target_state: Option<bool> = None;
                for (pid, name, is_sys, _, simple_vol) in &raw {
                    let matched = if target_pid == 0 {
                        *is_sys
                    } else {
                        *pid == target_pid
                            || target_name
                                .as_deref()
                                .map(|tn| !*is_sys && name.to_lowercase() == tn)
                                .unwrap_or(false)
                    };
                    if !matched {
                        continue;
                    }
                    if let Some(vol) = req.volume {
                        let scalar = (vol.min(100) as f32) / 100.0;
                        let _ = simple_vol.SetMasterVolume(scalar, std::ptr::null());
                    }
                    if req.toggle_mute == Some(true) {
                        let next_m = match toggle_target_state {
                            Some(v) => v,
                            None => {
                                let cur = simple_vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                                let next = !cur;
                                toggle_target_state = Some(next);
                                next
                            }
                        };
                        let _ = simple_vol.SetMute(next_m, std::ptr::null());
                    } else if let Some(m) = req.mute {
                        let _ = simple_vol.SetMute(m, std::ptr::null());
                    }
                }
            }
        }
        _ => {}
    }

    list_mixer_mta()
}
