use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::SystemInformation::{
    GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows_sys::Win32::System::Threading::GetSystemTimes;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MediaInfo {
    pub title: String,
    pub artist: String,
    pub app: String,
    pub status: String, // "playing" | "paused" | "stopped" | "none"
}

impl Default for MediaInfo {
    fn default() -> Self {
        Self {
            title: String::new(),
            artist: String::new(),
            app: String::new(),
            status: "none".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SystemTelemetry {
    pub hostname: String,
    pub cpu_percent: u8,
    pub ram_percent: u8,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub battery_percent: Option<u8>,
    pub battery_charging: bool,
    pub ac_plugged: bool,
    pub uptime_mins: u64,
    pub media: MediaInfo,
}

impl Default for SystemTelemetry {
    fn default() -> Self {
        Self {
            hostname: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".to_string()),
            cpu_percent: 0,
            ram_percent: 0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            battery_percent: None,
            battery_charging: false,
            ac_plugged: true,
            uptime_mins: 0,
            media: MediaInfo::default(),
        }
    }
}

fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

pub struct CpuSampler {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    initialized: bool,
}

impl CpuSampler {
    pub fn new() -> Self {
        let mut s = Self {
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            initialized: false,
        };
        let _ = s.sample();
        s
    }

    pub fn sample(&mut self) -> u8 {
        unsafe {
            let mut idle: FILETIME = std::mem::zeroed();
            let mut kernel: FILETIME = std::mem::zeroed();
            let mut user: FILETIME = std::mem::zeroed();
            if GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0 {
                return 0;
            }
            let i = filetime_to_u64(idle);
            let k = filetime_to_u64(kernel);
            let u = filetime_to_u64(user);

            if !self.initialized {
                self.prev_idle = i;
                self.prev_kernel = k;
                self.prev_user = u;
                self.initialized = true;
                return 0;
            }

            let di = i.saturating_sub(self.prev_idle);
            let dk = k.saturating_sub(self.prev_kernel);
            let du = u.saturating_sub(self.prev_user);
            self.prev_idle = i;
            self.prev_kernel = k;
            self.prev_user = u;

            let total = dk.saturating_add(du);
            if total == 0 {
                return 0;
            }
            let busy = total.saturating_sub(di);
            ((busy as f64 / total as f64) * 100.0).round().clamp(0.0, 100.0) as u8
        }
    }
}

pub fn read_system_snapshot(cpu: &mut CpuSampler, media: MediaInfo) -> SystemTelemetry {
    let cpu_percent = cpu.sample();

    let (ram_percent, ram_used_gb, ram_total_gb) = unsafe {
        let mut mem: MEMORYSTATUSEX = std::mem::zeroed();
        mem.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut mem) != 0 && mem.ullTotalPhys > 0 {
            let total_gb = mem.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0);
            let avail_gb = mem.ullAvailPhys as f64 / (1024.0 * 1024.0 * 1024.0);
            let used_gb = (total_gb - avail_gb).max(0.0);
            (
                mem.dwMemoryLoad.min(100) as u8,
                (used_gb * 10.0).round() as f32 / 10.0,
                (total_gb * 10.0).round() as f32 / 10.0,
            )
        } else {
            (0, 0.0, 0.0)
        }
    };

    let (battery_percent, battery_charging, ac_plugged) = unsafe {
        let mut pwr: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut pwr) != 0 {
            let has_bat = pwr.BatteryLifePercent <= 100 && (pwr.BatteryFlag & 128) == 0;
            let pct = if has_bat {
                Some(pwr.BatteryLifePercent)
            } else {
                None
            };
            let charging = (pwr.BatteryFlag & 8) != 0;
            let ac = pwr.ACLineStatus == 1;
            (pct, charging, ac)
        } else {
            (None, false, true)
        }
    };

    let uptime_mins = unsafe { GetTickCount64() / 60_000 };

    SystemTelemetry {
        hostname: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".to_string()),
        cpu_percent,
        ram_percent,
        ram_used_gb,
        ram_total_gb,
        battery_percent,
        battery_charging,
        ac_plugged,
        uptime_mins,
        media,
    }
}

fn friendly_app_name(raw: &str) -> String {
    let lower = raw.to_lowercase();
    if lower.contains("spotify") {
        "Spotify".to_string()
    } else if lower.contains("msedge") || lower.contains("edge") {
        "Microsoft Edge".to_string()
    } else if lower.contains("chrome") {
        "Google Chrome".to_string()
    } else if lower.contains("firefox") {
        "Firefox".to_string()
    } else if lower.contains("brave") {
        "Brave".to_string()
    } else if lower.contains("applemusic") || lower.contains("itunes") {
        "Apple Music".to_string()
    } else if lower.contains("vlc") {
        "VLC Media".to_string()
    } else if lower.contains("music.ui")
        || lower.contains("zunemusic")
        || lower.contains("zunevideo")
        || lower.contains("mediaplayer")
    {
        "Media Player".to_string()
    } else if lower.contains("photos") {
        "Photos".to_string()
    } else if lower.contains("coccoc") {
        "Cốc Cốc".to_string()
    } else if lower.contains("discord") {
        "Discord".to_string()
    } else if raw.is_empty() {
        String::new()
    } else {
        raw.split(['!', '.', '\\', '/'])
            .find(|s| !s.is_empty())
            .unwrap_or("Media")
            .to_string()
    }
}

#[derive(Deserialize)]
struct RawMediaLine {
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: String,
    #[serde(default)]
    app: String,
    #[serde(default)]
    status: String,
}

const GSMTC_PS_SCRIPT: &str = r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$ErrorActionPreference = 'SilentlyContinue'
$parentPid = [int]$env:STREAMDESK_PARENT_PID
Add-Type -AssemblyName System.Runtime.WindowsRuntime
[void][Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType=WindowsRuntime]
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
function AwaitWinRT($WinRtTask, $ResultType) {
    $asTask = $asTaskGeneric.MakeGenericMethod($ResultType)
    $netTask = $asTask.Invoke($null, @($WinRtTask))
    if ($netTask.Wait(1500)) { return $netTask.Result }
    return $null
}
$mgr = AwaitWinRT ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
$lastLine = ''
while ($true) {
    if ($parentPid -gt 0 -and -not (Get-Process -Id $parentPid -ErrorAction SilentlyContinue)) { break }
    $obj = @{ title = ''; artist = ''; app = ''; status = 'none' }
    if ($mgr -ne $null) {
        $sess = $mgr.GetCurrentSession()
        if ($sess -ne $null) {
            $props = AwaitWinRT ($sess.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
            $pb = $sess.GetPlaybackInfo()
            $st = if ($pb -ne $null) { $pb.PlaybackStatus.ToString().ToLower() } else { 'stopped' }
            $t = if ($props -ne $null -and $props.Title) { [string]$props.Title } else { '' }
            $a = if ($props -ne $null -and $props.Artist) { [string]$props.Artist } else { '' }
            $app = if ($sess.SourceAppUserModelId) { [string]$sess.SourceAppUserModelId } else { '' }
            $obj = @{ title = $t; artist = $a; app = $app; status = $st }
        }
    }
    $line = ($obj | ConvertTo-Json -Compress)
    if ($line -ne $lastLine) {
        [Console]::Out.WriteLine($line)
        [Console]::Out.Flush()
        $lastLine = $line
    }
    Start-Sleep -Milliseconds 1500
}
"#;

pub struct MediaWatcher {
    stop_flag: Arc<AtomicBool>,
    child: Arc<Mutex<Option<Child>>>,
}

impl MediaWatcher {
    pub fn spawn(media_slot: Arc<RwLock<MediaInfo>>) -> Self {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let child_slot: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(None));

        let stop_c = Arc::clone(&stop_flag);
        let child_c = Arc::clone(&child_slot);
        let my_pid = std::process::id().to_string();

        std::thread::spawn(move || {
            while !stop_c.load(Ordering::Relaxed) {
                let mut cmd = Command::new("powershell.exe");
                cmd.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", GSMTC_PS_SCRIPT])
                    .env("STREAMDESK_PARENT_PID", &my_pid)
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .creation_flags(CREATE_NO_WINDOW);

                let Ok(mut child) = cmd.spawn() else {
                    std::thread::sleep(Duration::from_secs(5));
                    continue;
                };

                let stdout = child.stdout.take();
                if let Ok(mut guard) = child_c.lock() {
                    *guard = Some(child);
                }

                if let Some(out) = stdout {
                    let reader = BufReader::new(out);
                    for line in reader.lines().map_while(Result::ok) {
                        if stop_c.load(Ordering::Relaxed) {
                            break;
                        }
                        let trimmed = line.trim();
                        if !trimmed.starts_with('{') {
                            continue;
                        }
                        if let Ok(parsed) = serde_json::from_str::<RawMediaLine>(trimmed) {
                            let status_norm = match parsed.status.as_str() {
                                "playing" => "playing",
                                "paused" => "paused",
                                "stopped" => "stopped",
                                _ => {
                                    if parsed.title.is_empty() {
                                        "none"
                                    } else {
                                        "paused"
                                    }
                                }
                            };
                            let info = MediaInfo {
                                title: parsed.title,
                                artist: parsed.artist,
                                app: friendly_app_name(&parsed.app),
                                status: status_norm.to_string(),
                            };
                            if let Ok(mut slot) = media_slot.write() {
                                *slot = info;
                            }
                        }
                    }
                }

                if let Ok(mut guard) = child_c.lock() {
                    if let Some(mut c) = guard.take() {
                        let _ = c.kill();
                        let _ = c.wait();
                    }
                }

                if !stop_c.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_secs(3));
                }
            }
        });

        Self {
            stop_flag,
            child: child_slot,
        }
    }

    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Ok(mut guard) = self.child.lock() {
            if let Some(mut c) = guard.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
    }
}

impl Drop for MediaWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}
