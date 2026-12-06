use std::os::windows::process::CommandExt;
use std::ptr;
use windows_sys::Win32::Foundation::{POINTL, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    ChangeDisplaySettingsExW, EnumDisplayDevicesW, EnumDisplaySettingsW, CDS_NORESET,
    CDS_UPDATEREGISTRY, DEVMODEW, DISPLAY_DEVICEW, DISP_CHANGE_SUCCESSFUL, DM_BITSPERPEL,
    DM_DISPLAYFREQUENCY, DM_PELSHEIGHT, DM_PELSWIDTH, DM_POSITION, ENUM_CURRENT_SETTINGS,
    ENUM_REGISTRY_SETTINGS,
};

use super::capture::list_monitors;
use super::input::shell_execute_hidden;
use super::{MonitorDesc, VddDisplayState, VddHealth};

/// Inspect Windows Display adapters via built-in `pnputil.exe` (no admin required, ~20ms).
pub fn check_vdd_health() -> VddHealth {
    use std::process::{Command, Stdio};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let Ok(out) = Command::new("pnputil.exe")
        .args(["/enum-devices", "/class", "Display"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return VddHealth::default();
    };

    let text = String::from_utf8_lossy(&out.stdout);
    let mut integrated_gpu: Option<String> = None;
    let mut vdd_found = false;
    let mut vdd_id = String::new();
    let mut vdd_status = String::new();
    let mut vdd_problem = String::new();

    // Parse blocks separated by blank lines
    let mut cur_id = String::new();
    let mut cur_desc = String::new();
    let mut cur_mfg = String::new();
    let mut cur_status = String::new();
    let mut cur_prob = String::new();

    let flush_block = |id: &str,
                       desc: &str,
                       mfg: &str,
                       status: &str,
                       prob: &str,
                       igpu: &mut Option<String>,
                       found: &mut bool,
                       vid: &mut String,
                       vst: &mut String,
                       vpr: &mut String| {
        if id.is_empty() {
            return;
        }
        let d_low = desc.to_lowercase();
        let m_low = mfg.to_lowercase();
        if (d_low.contains("amd radeon") || d_low.contains("intel(r)"))
            && !d_low.contains("virtual")
            && igpu.is_none()
        {
            *igpu = Some(desc.to_string());
        }
        if d_low.contains("virtual display driver") || m_low.contains("mikethetech") {
            *found = true;
            *vid = id.to_string();
            *vst = status.to_string();
            *vpr = prob.to_string();
        }
    };

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            flush_block(
                &cur_id,
                &cur_desc,
                &cur_mfg,
                &cur_status,
                &cur_prob,
                &mut integrated_gpu,
                &mut vdd_found,
                &mut vdd_id,
                &mut vdd_status,
                &mut vdd_problem,
            );
            cur_id.clear();
            cur_desc.clear();
            cur_mfg.clear();
            cur_status.clear();
            cur_prob.clear();
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_lowercase();
            let val = v.trim().to_string();
            match key.as_str() {
                "instance id" => cur_id = val,
                "device description" => cur_desc = val,
                "manufacturer name" => cur_mfg = val,
                "status" => cur_status = val,
                "problem code" => cur_prob = val,
                _ => {}
            }
        }
    }
    flush_block(
        &cur_id,
        &cur_desc,
        &cur_mfg,
        &cur_status,
        &cur_prob,
        &mut integrated_gpu,
        &mut vdd_found,
        &mut vdd_id,
        &mut vdd_status,
        &mut vdd_problem,
    );

    if !vdd_found {
        return VddHealth {
            installed: false,
            healthy: false,
            instance_id: String::new(),
            status_label: "Chưa cài Virtual Display Driver (Màn 3 ảo)".to_string(),
            integrated_gpu,
        };
    }

    let healthy = vdd_status.eq_ignore_ascii_case("Started");
    let status_label = if healthy {
        "Hoạt động ổn định ✓".to_string()
    } else if !vdd_problem.is_empty() {
        format!("Đang lỗi ({}) — cần khởi động lại", vdd_problem)
    } else if vdd_status.eq_ignore_ascii_case("Disabled") {
        "Đang bị tắt (Disabled)".to_string()
    } else {
        format!("Đang dừng ({})", vdd_status)
    };

    VddHealth {
        installed: true,
        healthy,
        instance_id: vdd_id,
        status_label,
        integrated_gpu,
    }
}

/// Standard multi-device Virtual Display Driver presets covering iPad Air/Mini/Pro,
/// modern Android 16:10 tablets, 20:9 phones, and 16:9 / 4:3 displays.
pub const MULTI_DEVICE_VDD_RES: &[(u32, u32, &str)] = &[
    (2048, 1536, "iPad Air / Mini (4:3)"),
    (2388, 1668, "iPad Pro 11\" / Air 11\""),
    (2732, 2048, "iPad Pro 12.9\" / 13\""),
    (2560, 1600, "Android Tablet 16:10 (2.5K)"),
    (1920, 1200, "Android Tablet 16:10 (FHD+)"),
    (2400, 1080, "Phone 20:9 (FHD+)"),
    (1920, 1080, "Standard 16:9 (1080p)"),
    (1280, 960, "Compact 4:3 (960p)"),
];

/// Ensure `vdd_settings.xml` includes all multi-device resolutions (idempotent, preserves existing GPU & Hz).
pub fn ensure_vdd_multi_device_resolutions(root_dir: &std::path::Path) -> bool {
    let paths = [
        std::path::PathBuf::from(r"C:\VirtualDisplayDriver\vdd_settings.xml"),
        root_dir
            .join("bin")
            .join("VDD-Control")
            .join("Dependencies")
            .join("vdd_settings.xml"),
    ];
    let mut updated = false;
    for p in paths {
        let Ok(txt) = std::fs::read_to_string(&p) else {
            continue;
        };
        let Some(end_idx) = txt.find("</resolutions>") else {
            continue;
        };
        let mut additions = String::new();
        for &(w, h, _) in MULTI_DEVICE_VDD_RES {
            let needle_w = format!("<width>{}</width>", w);
            let needle_h = format!("<height>{}</height>", h);
            // Check whether this exact (w, h) pair already exists inside a <resolution> block
            let mut exists = false;
            for block in txt.split("<resolution>").skip(1) {
                let seg = block.split("</resolution>").next().unwrap_or("");
                if seg.contains(&needle_w) && seg.contains(&needle_h) {
                    exists = true;
                    break;
                }
            }
            if !exists {
                additions.push_str(&format!(
                    "        <resolution>\r\n            <width>{}</width>\r\n            <height>{}</height>\r\n            <refresh_rate>60</refresh_rate>\r\n        </resolution>\r\n",
                    w, h
                ));
            }
        }
        if !additions.is_empty() {
            let mut new_txt = String::with_capacity(txt.len() + additions.len());
            new_txt.push_str(&txt[..end_idx]);
            new_txt.push_str(&additions);
            new_txt.push_str(&txt[end_idx..]);
            if std::fs::write(&p, new_txt).is_ok() {
                updated = true;
            }
        }
    }
    updated
}

/// Pin `vdd_settings.xml` from `default` to the always-on integrated GPU to stop dual-GPU Sleep Code 43 crashes.
pub fn pin_vdd_xml_to_igpu(root_dir: &std::path::Path, igpu: &str) -> bool {
    if igpu.trim().is_empty() {
        return false;
    }
    let paths = [
        std::path::PathBuf::from(r"C:\VirtualDisplayDriver\vdd_settings.xml"),
        root_dir
            .join("bin")
            .join("VDD-Control")
            .join("Dependencies")
            .join("vdd_settings.xml"),
    ];
    let mut updated = false;
    let replacement = format!("<friendlyname>{}</friendlyname>", igpu.trim());
    for p in paths {
        if let Ok(txt) = std::fs::read_to_string(&p) {
            if txt.contains("<friendlyname>default</friendlyname>") {
                let new_txt = txt.replace("<friendlyname>default</friendlyname>", &replacement);
                if std::fs::write(&p, new_txt).is_ok() {
                    updated = true;
                }
            }
        }
    }
    updated
}

/// 1-click self-healing for Virtual Display Driver Code 43 / Disabled:
/// Pins to iGPU, disables + re-enables the PnP display adapter via `pnputil`, then ensures Windows Extend mode.
pub fn repair_vdd_driver(root_dir: &std::path::Path, instance_id: &str, igpu: Option<&str>) {
    if let Some(gpu) = igpu {
        let _ = pin_vdd_xml_to_igpu(root_dir, gpu);
    }

    let safe_id: String = instance_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '\\' | '_' | '-' | '&'))
        .collect();

    let params = if !safe_id.is_empty() {
        format!(
            "/c pnputil /disable-device \"{0}\" >nul 2>&1 & timeout /t 2 /nobreak >nul & pnputil /enable-device \"{0}\" >nul 2>&1 & timeout /t 2 /nobreak >nul & DisplaySwitch.exe /extend",
            safe_id
        )
    } else {
        "/c powershell -NoProfile -WindowStyle Hidden -Command \"Get-PnpDevice -FriendlyName 'Virtual Display Driver' -ErrorAction SilentlyContinue | ForEach-Object { Disable-PnpDevice -InstanceId $_.InstanceId -Confirm:$false; Start-Sleep 2; Enable-PnpDevice -InstanceId $_.InstanceId -Confirm:$false }\" & timeout /t 2 /nobreak >nul & DisplaySwitch.exe /extend".to_string()
    };

    shell_execute_hidden("runas", "cmd.exe", &params, "");
}

// --- Native DXGI Adapter/Output Enumeration (Exact mapping for FFmpeg `ddagrab` 60 FPS capture) ---

#[derive(Debug, Clone)]
pub struct DxgiOutputMatch {
    pub adapter_idx: u32,
    pub output_idx: u32,
    pub rect: (i32, i32, i32, i32), // (x, y, width, height)
}

/// Enumerate all active Windows DXGI outputs via `CreateDXGIFactory1` COM ABI (zero extra crates).
pub fn list_dxgi_outputs() -> Vec<DxgiOutputMatch> {
    use core::ffi::c_void;

    #[repr(C)]
    struct RawGuid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct RawDxgiOutputDesc {
        device_name: [u16; 32],
        desktop_coordinates: RECT,
        attached_to_desktop: i32,
        rotation: i32,
        monitor: *mut c_void,
    }

    #[link(name = "dxgi")]
    extern "system" {
        fn CreateDXGIFactory1(riid: *const RawGuid, pp_factory: *mut *mut c_void) -> i32;
    }

    const IID_IDXGIFACTORY1: RawGuid = RawGuid {
        data1: 0x770aae78,
        data2: 0xf26f,
        data3: 0x4dba,
        data4: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87],
    };

    let mut results = Vec::new();
    unsafe {
        let mut factory: *mut c_void = ptr::null_mut();
        if CreateDXGIFactory1(&IID_IDXGIFACTORY1, &mut factory) < 0 || factory.is_null() {
            return results;
        }

        let factory_vtbl = *(factory as *const *const *const c_void);
        let enum_adapters1: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
            std::mem::transmute(*factory_vtbl.add(12));
        let release_fn = |obj: *mut c_void| {
            let vt = *(obj as *const *const *const c_void);
            let rel: unsafe extern "system" fn(*mut c_void) -> u32 =
                std::mem::transmute(*vt.add(2));
            rel(obj);
        };

        for a_idx in 0..8u32 {
            let mut adapter: *mut c_void = ptr::null_mut();
            if enum_adapters1(factory, a_idx, &mut adapter) < 0 || adapter.is_null() {
                break;
            }
            let adapter_vtbl = *(adapter as *const *const *const c_void);
            let enum_outputs: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
                std::mem::transmute(*adapter_vtbl.add(7));

            for o_idx in 0..16u32 {
                let mut output: *mut c_void = ptr::null_mut();
                if enum_outputs(adapter, o_idx, &mut output) < 0 || output.is_null() {
                    break;
                }
                let output_vtbl = *(output as *const *const *const c_void);
                let get_desc: unsafe extern "system" fn(*mut c_void, *mut RawDxgiOutputDesc) -> i32 =
                    std::mem::transmute(*output_vtbl.add(7));

                let mut desc: RawDxgiOutputDesc = std::mem::zeroed();
                if get_desc(output, &mut desc) >= 0 && desc.attached_to_desktop != 0 {
                    let r = desc.desktop_coordinates;
                    results.push(DxgiOutputMatch {
                        adapter_idx: a_idx,
                        output_idx: o_idx,
                        rect: (r.left, r.top, r.right - r.left, r.bottom - r.top),
                    });
                }
                release_fn(output);
            }
            release_fn(adapter);
        }
        release_fn(factory);
    }
    results
}

pub fn find_dxgi_for_monitor(mon: &MonitorDesc) -> Option<(u32, u32)> {
    let outputs = list_dxgi_outputs();
    for o in &outputs {
        if o.rect == (mon.x, mon.y, mon.width, mon.height) {
            return Some((o.adapter_idx, o.output_idx));
        }
    }
    // Fallback by origin match (in case DPI scaling slightly differs)
    for o in &outputs {
        if o.rect.0 == mon.x && o.rect.1 == mon.y {
            return Some((o.adapter_idx, o.output_idx));
        }
    }
    None
}

/// Strictly match ONLY MikeTheTech's Virtual Display Driver (`Root\MttVDD` / `"Virtual Display Driver"`),
/// ignoring physical GPUs and third-party adapters (MuMuPlayer, SudoMaker, etc.).
fn is_mtt_vdd_device(dd: &DISPLAY_DEVICEW) -> bool {
    let id_end = dd
        .DeviceID
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(dd.DeviceID.len());
    let id = String::from_utf16_lossy(&dd.DeviceID[..id_end]).to_lowercase();
    if id.contains("mttvdd") {
        return true;
    }
    let desc_end = dd
        .DeviceString
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(dd.DeviceString.len());
    let desc = String::from_utf16_lossy(&dd.DeviceString[..desc_end])
        .trim()
        .to_lowercase();
    desc == "virtual display driver"
}

fn find_mtt_vdd_device() -> Option<DISPLAY_DEVICEW> {
    let mut dev_idx = 0u32;
    loop {
        let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
        if unsafe { EnumDisplayDevicesW(ptr::null(), dev_idx, &mut dd, 0) } == 0 {
            break;
        }
        dev_idx += 1;
        if is_mtt_vdd_device(&dd) {
            return Some(dd);
        }
    }
    None
}

/// Inspect current Windows desktop attachment status, resolution, Hz and position of Virtual Display Driver (Màn 3).
pub fn get_vdd_display_state() -> Option<VddDisplayState> {
    let dd = find_mtt_vdd_device()?;
    let attached = (dd.StateFlags & 1) != 0;
    if !attached {
        return Some(VddDisplayState {
            attached: false,
            width: 0,
            height: 0,
            hz: 0,
            pos_x: 0,
            pos_y: 0,
        });
    }
    let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
    dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    if unsafe { EnumDisplaySettingsW(dd.DeviceName.as_ptr(), ENUM_CURRENT_SETTINGS, &mut dm) } != 0
    {
        let pos = unsafe { dm.Anonymous1.Anonymous2.dmPosition };
        Some(VddDisplayState {
            attached: true,
            width: dm.dmPelsWidth,
            height: dm.dmPelsHeight,
            hz: dm.dmDisplayFrequency,
            pos_x: pos.x,
            pos_y: pos.y,
        })
    } else {
        Some(VddDisplayState {
            attached: true,
            width: 2048,
            height: 1536,
            hz: 60,
            pos_x: 0,
            pos_y: 1080,
        })
    }
}

/// Disconnect ONLY the Virtual Display Driver (Màn 3) from Windows desktop without UAC/Admin prompt!
/// Returns its previous `(pos, res, hz)` so it can be restored at the exact same spot later.
pub fn detach_vdd_display() -> Result<VddDisplayState, String> {
    if list_monitors().len() < 2 {
        return Err("Chỉ còn 1 màn hình đang hoạt động — không thể tắt thêm.".to_string());
    }
    let Some(dd) = find_mtt_vdd_device() else {
        return Err("Không tìm thấy Virtual Display Driver trên Windows.".to_string());
    };
    let prev = get_vdd_display_state().unwrap_or(VddDisplayState {
        attached: false,
        width: 2048,
        height: 1536,
        hz: 60,
        pos_x: 0,
        pos_y: 1080,
    });
    if !prev.attached {
        return Ok(prev);
    }

    let mut dm_off: DEVMODEW = unsafe { std::mem::zeroed() };
    dm_off.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    dm_off.dmFields = DM_POSITION | DM_PELSWIDTH | DM_PELSHEIGHT;
    dm_off.dmPelsWidth = 0;
    dm_off.dmPelsHeight = 0;
    dm_off.Anonymous1.Anonymous2.dmPosition = POINTL { x: 0, y: 0 };

    let rc1 = unsafe {
        ChangeDisplaySettingsExW(
            dd.DeviceName.as_ptr(),
            &dm_off,
            ptr::null_mut(),
            CDS_UPDATEREGISTRY | CDS_NORESET,
            ptr::null(),
        )
    };
    let rc2 = unsafe {
        ChangeDisplaySettingsExW(ptr::null(), ptr::null(), ptr::null_mut(), 0, ptr::null())
    };
    if rc1 == DISP_CHANGE_SUCCESSFUL && rc2 == DISP_CHANGE_SUCCESSFUL {
        Ok(prev)
    } else {
        Err(format!(
            "Windows từ chối ngắt Màn 3 (mã {}, {}).",
            rc1, rc2
        ))
    }
}

/// Re-attach Virtual Display Driver (Màn 3) to Windows desktop without UAC/Admin prompt,
/// restoring its saved `(x, y)` position and `2048×1536 @ 60Hz` resolution!
pub fn attach_vdd_display(
    saved_x: i32,
    saved_y: i32,
    saved_w: u32,
    saved_h: u32,
) -> Result<String, String> {
    let Some(dd) = find_mtt_vdd_device() else {
        return Err("Chưa cài hoặc driver Virtual Display Driver đang tắt.".to_string());
    };
    if (dd.StateFlags & 1) != 0 {
        let msg = ensure_vdd_display_60hz();
        return Ok(msg.unwrap_or_else(|| "Màn 3 ảo đang bật sẵn.".to_string()));
    }

    // Never re-attach at Windows's tiny 800x600 fallback — default to Retina 2048x1536!
    let target_w = if saved_w >= 1280 && saved_h >= 900 {
        saved_w
    } else {
        2048
    };
    let target_h = if saved_w >= 1280 && saved_h >= 900 {
        saved_h
    } else {
        1536
    };

    // Prefer exact target resolution @ 60Hz (32bpp), then any Hz at target res
    let mut chosen: Option<DEVMODEW> = None;
    let mut fallback_res: Option<DEVMODEW> = None;
    let mut mode_idx = 0u32;
    loop {
        let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
        dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if unsafe { EnumDisplaySettingsW(dd.DeviceName.as_ptr(), mode_idx, &mut dm) } == 0 {
            break;
        }
        mode_idx += 1;
        if dm.dmPelsWidth == target_w && dm.dmPelsHeight == target_h && dm.dmBitsPerPel == 32 {
            if dm.dmDisplayFrequency == 60 {
                chosen = Some(dm);
                break;
            }
            if fallback_res.is_none() {
                fallback_res = Some(dm);
            }
        }
    }

    let mut dm = if let Some(m) = chosen.or(fallback_res) {
        m
    } else {
        let mut reg_dm: DEVMODEW = unsafe { std::mem::zeroed() };
        reg_dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if unsafe { EnumDisplaySettingsW(dd.DeviceName.as_ptr(), ENUM_REGISTRY_SETTINGS, &mut reg_dm) }
            != 0
            && reg_dm.dmPelsWidth >= 1280
            && reg_dm.dmPelsHeight >= 900
        {
            reg_dm
        } else {
            let mut d: DEVMODEW = unsafe { std::mem::zeroed() };
            d.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
            d.dmPelsWidth = target_w;
            d.dmPelsHeight = target_h;
            d.dmBitsPerPel = 32;
            d.dmDisplayFrequency = 60;
            d
        }
    };

    let primary_h = list_monitors()
        .into_iter()
        .find(|m| m.primary)
        .map(|m| m.height)
        .unwrap_or(1080);

    let candidates: [(i32, i32); 2] = if saved_w >= 1280 && saved_h >= 900 {
        [(saved_x, saved_y), (0, primary_h)]
    } else {
        [(0, primary_h), (0, primary_h)]
    };

    let mut last_rc1 = -1;
    let mut last_rc2 = -1;
    for (pos_x, pos_y) in candidates {
        dm.dmBitsPerPel = 32;
        dm.Anonymous1.Anonymous2.dmPosition = POINTL { x: pos_x, y: pos_y };
        dm.dmFields =
            DM_POSITION | DM_PELSWIDTH | DM_PELSHEIGHT | DM_BITSPERPEL | DM_DISPLAYFREQUENCY;

        let rc1 = unsafe {
            ChangeDisplaySettingsExW(
                dd.DeviceName.as_ptr(),
                &dm,
                ptr::null_mut(),
                CDS_UPDATEREGISTRY | CDS_NORESET,
                ptr::null(),
            )
        };
        let rc2 = unsafe {
            ChangeDisplaySettingsExW(ptr::null(), ptr::null(), ptr::null_mut(), 0, ptr::null())
        };
        last_rc1 = rc1;
        last_rc2 = rc2;
        if rc1 == DISP_CHANGE_SUCCESSFUL && rc2 == DISP_CHANGE_SUCCESSFUL {
            return Ok(format!(
                "Đã bật lại Màn 3 ảo ({}×{} @ {}Hz).",
                dm.dmPelsWidth, dm.dmPelsHeight, dm.dmDisplayFrequency
            ));
        }
    }

    // Fallback: ask Windows DisplaySwitch to extend desktop cleanly, then IMMEDIATELY upgrade off 800x600!
    let _ = std::process::Command::new("DisplaySwitch.exe")
        .arg("/extend")
        .creation_flags(0x0800_0000)
        .status();
    std::thread::sleep(std::time::Duration::from_millis(650));
    let _ = set_vdd_resolution(target_w, target_h, 60);
    if get_vdd_display_state().map(|s| s.attached).unwrap_or(false) {
        Ok(format!(
            "Đã bật lại Màn 3 ảo ({}×{} @ 60Hz).",
            target_w, target_h
        ))
    } else {
        Err(format!(
            "Không bật lại được Màn 3 ảo (mã {}, {}).",
            last_rc1, last_rc2
        ))
    }
}

/// Switch Virtual Display Driver (Root\MttVDD) to an exact Retina resolution & refresh rate (zero UAC!),
/// automatically adjusting `dmPosition` so growing from 800×600 -> 2048×1536 NEVER overlaps Primary!
pub fn set_vdd_resolution(target_w: u32, target_h: u32, target_hz: u32) -> Result<String, String> {
    let Some(dd) = find_mtt_vdd_device() else {
        return Err("Không tìm thấy Virtual Display Driver.".to_string());
    };
    if (dd.StateFlags & 1) == 0 {
        return Err("Màn 3 ảo đang tắt — hãy bật lại trước.".to_string());
    }

    let mut cur_dm: DEVMODEW = unsafe { std::mem::zeroed() };
    cur_dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    let has_cur = unsafe {
        EnumDisplaySettingsW(dd.DeviceName.as_ptr(), ENUM_CURRENT_SETTINGS, &mut cur_dm)
    } != 0;

    let mut chosen: Option<DEVMODEW> = None;
    let mut fallback: Option<DEVMODEW> = None;
    let mut mode_idx = 0u32;
    loop {
        let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
        dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if unsafe { EnumDisplaySettingsW(dd.DeviceName.as_ptr(), mode_idx, &mut dm) } == 0 {
            break;
        }
        mode_idx += 1;
        if dm.dmPelsWidth == target_w && dm.dmPelsHeight == target_h && dm.dmBitsPerPel == 32 {
            if dm.dmDisplayFrequency == target_hz {
                chosen = Some(dm);
                break;
            }
            if fallback.is_none() {
                fallback = Some(dm);
            }
        }
    }

    let Some(mut dm_new) = chosen.or(fallback) else {
        return Err(format!(
            "Màn 3 ảo không có chế độ {}×{} trong vdd_settings.xml.",
            target_w, target_h
        ));
    };

    // Compute non-overlapping position candidates (e.g. if currently on LEFT at x=-800 with w=800,
    // growing to w=2048 MUST shift x to -2048 so right edge stays flush at x=0 instead of overlapping Primary!).
    let mons = list_monitors();
    let (prim_w, prim_h) = mons
        .iter()
        .find(|m| m.primary)
        .map(|m| (m.width, m.height))
        .unwrap_or((1920, 1080));

    let mut pos_candidates: Vec<(i32, i32)> = Vec::new();
    if has_cur {
        let cur_pos = unsafe { cur_dm.Anonymous1.Anonymous2.dmPosition };
        let cw = cur_dm.dmPelsWidth as i32;
        let ch = cur_dm.dmPelsHeight as i32;
        if cur_pos.x < 0 {
            // Keep right edge flush (e.g. -800 + 800 - 2048 = -2048)
            pos_candidates.push((cur_pos.x + cw - target_w as i32, 0));
        } else if cur_pos.y < 0 {
            // Keep bottom edge flush
            pos_candidates.push((cur_pos.x, cur_pos.y + ch - target_h as i32));
        } else {
            pos_candidates.push((cur_pos.x, cur_pos.y));
        }
    }
    pos_candidates.push((0, prim_h));
    pos_candidates.push((prim_w, 0));
    pos_candidates.push((-(target_w as i32), 0));

    let mut last_rc = -1;
    for (px, py) in pos_candidates {
        dm_new.Anonymous1.Anonymous2.dmPosition = POINTL { x: px, y: py };
        dm_new.dmFields =
            DM_POSITION | DM_PELSWIDTH | DM_PELSHEIGHT | DM_BITSPERPEL | DM_DISPLAYFREQUENCY;
        let rc1 = unsafe {
            ChangeDisplaySettingsExW(
                dd.DeviceName.as_ptr(),
                &dm_new,
                ptr::null_mut(),
                CDS_UPDATEREGISTRY | CDS_NORESET,
                ptr::null(),
            )
        };
        let rc2 = unsafe {
            ChangeDisplaySettingsExW(ptr::null(), ptr::null(), ptr::null_mut(), 0, ptr::null())
        };
        if rc1 == DISP_CHANGE_SUCCESSFUL && rc2 == DISP_CHANGE_SUCCESSFUL {
            return Ok(format!(
                "Đã đặt Màn 3 ảo về chuẩn Retina {}×{} @ {}Hz!",
                dm_new.dmPelsWidth, dm_new.dmPelsHeight, dm_new.dmDisplayFrequency
            ));
        }
        last_rc = if rc1 != DISP_CHANGE_SUCCESSFUL {
            rc1
        } else {
            rc2
        };
    }

    Err(format!(
        "Windows từ chối đặt Màn 3 về {}×{} (mã {}).",
        target_w, target_h, last_rc
    ))
}

/// Set Virtual Display Driver (Root\MttVDD) refresh rate cleanly (e.g. 60 Hz or 120 Hz) without UAC!
pub fn set_vdd_refresh_rate(target_hz: u32) -> Result<String, String> {
    let Some(dd) = find_mtt_vdd_device() else {
        return Err("Không tìm thấy Virtual Display Driver.".to_string());
    };
    if (dd.StateFlags & 1) == 0 {
        return Err("Màn 3 ảo đang tắt — hãy bật lại trước khi đổi tần số quét.".to_string());
    }
    let mut cur_dm: DEVMODEW = unsafe { std::mem::zeroed() };
    cur_dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    if unsafe { EnumDisplaySettingsW(dd.DeviceName.as_ptr(), ENUM_CURRENT_SETTINGS, &mut cur_dm) }
        == 0
    {
        return Err("Không đọc được chế độ hiển thị hiện tại của Màn 3.".to_string());
    }
    if cur_dm.dmDisplayFrequency == target_hz {
        return Ok(format!("Màn 3 ảo đang chạy sẵn ở {} Hz.", target_hz));
    }

    let mut mode_idx = 0u32;
    let mut found: Option<DEVMODEW> = None;
    loop {
        let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
        dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if unsafe { EnumDisplaySettingsW(dd.DeviceName.as_ptr(), mode_idx, &mut dm) } == 0 {
            break;
        }
        mode_idx += 1;
        if dm.dmPelsWidth == cur_dm.dmPelsWidth
            && dm.dmPelsHeight == cur_dm.dmPelsHeight
            && dm.dmDisplayFrequency == target_hz
            && dm.dmBitsPerPel == cur_dm.dmBitsPerPel
        {
            found = Some(dm);
            break;
        }
    }

    let Some(mut dm_new) = found else {
        return Err(format!(
            "Màn 3 ({}×{}) không có sẵn chế độ {} Hz.",
            cur_dm.dmPelsWidth, cur_dm.dmPelsHeight, target_hz
        ));
    };
    dm_new.dmFields = DM_DISPLAYFREQUENCY;
    let rc = unsafe {
        ChangeDisplaySettingsExW(
            dd.DeviceName.as_ptr(),
            &dm_new,
            ptr::null_mut(),
            CDS_UPDATEREGISTRY,
            ptr::null(),
        )
    };
    if rc == DISP_CHANGE_SUCCESSFUL {
        Ok(format!(
            "Đã chuyển Màn 3 ảo ({}×{}) sang {} Hz!",
            dm_new.dmPelsWidth, dm_new.dmPelsHeight, target_hz
        ))
    } else {
        Err(format!(
            "Windows từ chối đổi Màn 3 sang {} Hz (mã {}).",
            target_hz, rc
        ))
    }
}

/// Check whether Windows Multi-Plane Overlay (MPO) is disabled (`OverlayTestMode == 5`).
pub fn is_mpo_disabled() -> bool {
    let out = std::process::Command::new("reg.exe")
        .args([
            "query",
            r"HKLM\SOFTWARE\Microsoft\Windows\Dwm",
            "/v",
            "OverlayTestMode",
        ])
        .creation_flags(0x0800_0000)
        .output();
    if let Ok(o) = out {
        let s = String::from_utf8_lossy(&o.stdout).to_lowercase();
        return s.contains("0x5") || s.contains(" 5");
    }
    false
}

/// Explicitly toggle Windows MPO (prompts UAC only when user clicks the button in System tab).
pub fn set_mpo_enabled(enable: bool) {
    let params = if enable {
        r#"/c reg delete "HKLM\SOFTWARE\Microsoft\Windows\Dwm" /v OverlayTestMode /f"#
    } else {
        r#"/c reg add "HKLM\SOFTWARE\Microsoft\Windows\Dwm" /v OverlayTestMode /t REG_DWORD /d 5 /f"#
    };
    shell_execute_hidden("runas", "cmd.exe", params, "");
}

/// Automatically rescue Virtual Display Driver from Windows's tiny 800×600 fallback -> 2048×1536 @ 60Hz,
/// and lock high refresh rates (90–244 Hz) to 60 Hz to match iPad's native 60 Hz panel 1:1.
/// Strictly ignores all physical monitors (NVIDIA 240Hz, laptop 144Hz, etc.).
pub fn ensure_vdd_display_60hz() -> Option<String> {
    let dd = find_mtt_vdd_device()?;
    if (dd.StateFlags & 1) == 0 {
        return None;
    }

    let mut cur_dm: DEVMODEW = unsafe { std::mem::zeroed() };
    cur_dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    if unsafe { EnumDisplaySettingsW(dd.DeviceName.as_ptr(), ENUM_CURRENT_SETTINGS, &mut cur_dm) }
        == 0
    {
        return None;
    }

    // Rescue tiny fallback resolution (e.g. 800x600) straight back to crisp Retina 2048x1536 @ 60Hz!
    if cur_dm.dmPelsWidth < 1280 || cur_dm.dmPelsHeight < 900 {
        let old_w = cur_dm.dmPelsWidth;
        let old_h = cur_dm.dmPelsHeight;
        if set_vdd_resolution(2048, 1536, 60).is_ok() {
            return Some(format!(
                "Đã tự khôi phục Màn ảo từ {}×{} lên chuẩn Retina 2048×1536 @ 60Hz!",
                old_w, old_h
            ));
        }
    }

    if cur_dm.dmDisplayFrequency <= 60 {
        return None;
    }
    let orig_hz = cur_dm.dmDisplayFrequency;
    let target_w = cur_dm.dmPelsWidth;
    let target_h = cur_dm.dmPelsHeight;

    // Verify a 60 Hz mode exists at the exact same resolution before switching
    let mut mode_idx = 0u32;
    let mut found_60: Option<DEVMODEW> = None;
    loop {
        let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
        dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if unsafe { EnumDisplaySettingsW(dd.DeviceName.as_ptr(), mode_idx, &mut dm) } == 0 {
            break;
        }
        mode_idx += 1;
        if dm.dmPelsWidth == target_w
            && dm.dmPelsHeight == target_h
            && dm.dmDisplayFrequency == 60
            && dm.dmBitsPerPel == cur_dm.dmBitsPerPel
        {
            found_60 = Some(dm);
            break;
        }
    }

    if let Some(mut dm60) = found_60 {
        dm60.dmFields = DM_DISPLAYFREQUENCY;
        let rc = unsafe {
            ChangeDisplaySettingsExW(
                dd.DeviceName.as_ptr(),
                &dm60,
                ptr::null_mut(),
                CDS_UPDATEREGISTRY,
                ptr::null(),
            )
        };
        if rc == DISP_CHANGE_SUCCESSFUL {
            return Some(format!(
                "Đã tối ưu Màn ảo ({}×{}): {}Hz → 60Hz (khớp 1:1 iPad, giảm tải GPU)",
                target_w, target_h, orig_hz
            ));
        }
    }
    None
}
