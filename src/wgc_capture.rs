use crate::win_capture::MonitorDesc;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{
    Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::{E_POINTER, HMODULE, POINT};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_11_0,
    D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Texture2D,
    ID3D11VideoContext, ID3D11VideoContext1, ID3D11VideoDevice, ID3D11VideoProcessor,
    ID3D11VideoProcessorEnumerator, ID3D11VideoProcessorOutputView, D3D11_BIND_RENDER_TARGET,
    D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE,
    D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEX2D_VPIV, D3D11_TEX2D_VPOV, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
    D3D11_VIDEO_PROCESSOR_CONTENT_DESC, D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC,
    D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0, D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC,
    D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0, D3D11_VIDEO_PROCESSOR_STREAM,
    D3D11_VIDEO_USAGE_PLAYBACK_NORMAL, D3D11_VPIV_DIMENSION_TEXTURE2D,
    D3D11_VPOV_DIMENSION_TEXTURE2D,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709,
    DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_NV12, DXGI_RATIONAL, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter, IDXGIAdapter1, IDXGIDevice, IDXGIFactory1,
};
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, HMONITOR, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

struct GpuNv12Converter {
    video_device: ID3D11VideoDevice,
    video_context: ID3D11VideoContext,
    enumerator: ID3D11VideoProcessorEnumerator,
    processor: ID3D11VideoProcessor,
    gpu_nv12: ID3D11Texture2D,
    output_view: ID3D11VideoProcessorOutputView,
    staging_nv12: ID3D11Texture2D,
    src_w: u32,
    src_h: u32,
    out_w: u32,
    out_h: u32,
}

impl GpuNv12Converter {
    unsafe fn new(
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
        src_w: u32,
        src_h: u32,
        out_w: u32,
        out_h: u32,
    ) -> windows::core::Result<Self> {
        let video_device: ID3D11VideoDevice = device.cast()?;
        let video_context: ID3D11VideoContext = context.cast()?;

        let content_desc = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
            InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            InputFrameRate: DXGI_RATIONAL {
                Numerator: 60,
                Denominator: 1,
            },
            InputWidth: src_w,
            InputHeight: src_h,
            OutputFrameRate: DXGI_RATIONAL {
                Numerator: 60,
                Denominator: 1,
            },
            OutputWidth: out_w,
            OutputHeight: out_h,
            Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
        };

        let enumerator = video_device.CreateVideoProcessorEnumerator(&content_desc)?;
        let processor = video_device.CreateVideoProcessor(&enumerator, 0)?;

        // Disable automatic TV video filtering/de-noising (critical on AMD Vega so desktop text stays razor-sharp!)
        video_context.VideoProcessorSetStreamFrameFormat(
            &processor,
            0,
            D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
        );
        video_context.VideoProcessorSetStreamAutoProcessingMode(&processor, 0, false);

        // Crisp full-range RGB desktop -> studio BT.709 NV12
        if let Ok(vc1) = video_context.cast::<ID3D11VideoContext1>() {
            vc1.VideoProcessorSetStreamColorSpace1(
                &processor,
                0,
                DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
            );
            vc1.VideoProcessorSetOutputColorSpace1(
                &processor,
                DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709,
            );
        }

        let gpu_desc = D3D11_TEXTURE2D_DESC {
            Width: out_w,
            Height: out_h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_NV12,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let mut gpu_nv12 = None;
        device.CreateTexture2D(&gpu_desc, None, Some(&mut gpu_nv12))?;
        let gpu_nv12 = gpu_nv12.ok_or_else(|| windows::core::Error::from(E_POINTER))?;

        let out_view_desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
            ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 {
                Texture2D: D3D11_TEX2D_VPOV { MipSlice: 0 },
            },
        };
        let mut output_view = None;
        video_device.CreateVideoProcessorOutputView(
            &gpu_nv12,
            &enumerator,
            &out_view_desc,
            Some(&mut output_view),
        )?;
        let output_view = output_view.ok_or_else(|| windows::core::Error::from(E_POINTER))?;

        let staging_desc = D3D11_TEXTURE2D_DESC {
            Width: out_w,
            Height: out_h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_NV12,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut staging_nv12 = None;
        device.CreateTexture2D(&staging_desc, None, Some(&mut staging_nv12))?;
        let staging_nv12 = staging_nv12.ok_or_else(|| windows::core::Error::from(E_POINTER))?;

        Ok(Self {
            video_device,
            video_context,
            enumerator,
            processor,
            gpu_nv12,
            output_view,
            staging_nv12,
            src_w,
            src_h,
            out_w,
            out_h,
        })
    }

    /// Stage 1: GPU-only BGRA -> NV12 (with optional GPU scaling) + CopyResource to staging.
    /// Caller MUST call `frame.Close()` immediately after this returns (~0.2ms)!
    unsafe fn blit_to_staging(
        &self,
        context: &ID3D11DeviceContext,
        src_bgra: &ID3D11Texture2D,
    ) -> windows::core::Result<()> {
        let in_view_desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
            FourCC: 0,
            ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 {
                Texture2D: D3D11_TEX2D_VPIV {
                    MipSlice: 0,
                    ArraySlice: 0,
                },
            },
        };
        let mut input_view = None;
        self.video_device.CreateVideoProcessorInputView(
            src_bgra,
            &self.enumerator,
            &in_view_desc,
            Some(&mut input_view),
        )?;

        let stream = D3D11_VIDEO_PROCESSOR_STREAM {
            Enable: true.into(),
            OutputIndex: 0,
            InputFrameOrField: 0,
            PastFrames: 0,
            FutureFrames: 0,
            ppPastSurfaces: std::ptr::null_mut(),
            pInputSurface: std::mem::ManuallyDrop::new(input_view),
            ppFutureSurfaces: std::ptr::null_mut(),
            ppPastSurfacesRight: std::ptr::null_mut(),
            pInputSurfaceRight: std::mem::ManuallyDrop::new(None),
            ppFutureSurfacesRight: std::ptr::null_mut(),
        };

        let mut streams = [stream];
        let blt_res = self
            .video_context
            .VideoProcessorBlt(&self.processor, &self.output_view, 0, &streams);
        std::mem::ManuallyDrop::drop(&mut streams[0].pInputSurface);
        blt_res?;

        context.CopyResource(&self.staging_nv12, &self.gpu_nv12);
        Ok(())
    }

    /// Stage 2: Readback from staging NV12 AFTER WGC frame has already been released!
    unsafe fn read_staging_to_buf(
        &self,
        context: &ID3D11DeviceContext,
        dst_nv12: &mut [u8],
    ) -> windows::core::Result<()> {
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        context.Map(&self.staging_nv12, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;

        let pitch = mapped.RowPitch as usize;
        let w = self.out_w as usize;
        let h = self.out_h as usize;
        let uv_h = h / 2;
        let src_base = mapped.pData as *const u8;

        if pitch == w {
            let total = w * (h + uv_h);
            std::ptr::copy_nonoverlapping(src_base, dst_nv12.as_mut_ptr(), total);
        } else {
            for row in 0..h {
                std::ptr::copy_nonoverlapping(
                    src_base.add(row * pitch),
                    dst_nv12.as_mut_ptr().add(row * w),
                    w,
                );
            }
            let uv_src_base = src_base.add(h * pitch);
            let uv_dst_base = dst_nv12.as_mut_ptr().add(h * w);
            for row in 0..uv_h {
                std::ptr::copy_nonoverlapping(
                    uv_src_base.add(row * pitch),
                    uv_dst_base.add(row * w),
                    w,
                );
            }
        }

        context.Unmap(&self.staging_nv12, 0);
        Ok(())
    }
}

struct CpuFallbackStaging {
    staging_bgra: ID3D11Texture2D,
    w: u32,
    h: u32,
}

impl CpuFallbackStaging {
    unsafe fn new(device: &ID3D11Device, w: u32, h: u32) -> windows::core::Result<Self> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut tex = None;
        device.CreateTexture2D(&desc, None, Some(&mut tex))?;
        Ok(Self {
            staging_bgra: tex.ok_or_else(|| windows::core::Error::from(E_POINTER))?,
            w,
            h,
        })
    }

    unsafe fn copy_from_gpu(&self, context: &ID3D11DeviceContext, src_bgra: &ID3D11Texture2D) {
        context.CopyResource(&self.staging_bgra, src_bgra);
    }

    unsafe fn convert_staging_nv12(
        &self,
        context: &ID3D11DeviceContext,
        out_w: usize,
        out_h: usize,
        dst_nv12: &mut [u8],
    ) -> windows::core::Result<()> {
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        context.Map(&self.staging_bgra, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
        let pitch = mapped.RowPitch as usize;
        let src_ptr = mapped.pData as *const u8;
        let src_w = self.w as usize;
        let src_h = self.h as usize;
        let y_plane_len = out_w * out_h;
        let (y_plane, uv_plane) = dst_nv12.split_at_mut(y_plane_len);

        // Supports nearest scaling cleanly if GPU VideoProcessor unavailable
        for y in (0..out_h).step_by(2) {
            let sy0 = (y * src_h / out_h).min(src_h.saturating_sub(1));
            let sy1 = ((y + 1) * src_h / out_h).min(src_h.saturating_sub(1));
            let row0 = std::slice::from_raw_parts(src_ptr.add(sy0 * pitch), src_w * 4);
            let row1 = std::slice::from_raw_parts(src_ptr.add(sy1 * pitch), src_w * 4);
            let (y_out0, y_out1) = y_plane[y * out_w..(y + 2) * out_w].split_at_mut(out_w);
            let uv_out = &mut uv_plane[(y / 2) * out_w..(y / 2) * out_w + out_w];
            for x in (0..out_w).step_by(2) {
                let sx0 = (x * src_w / out_w).min(src_w.saturating_sub(1)) * 4;
                let sx1 = ((x + 1) * src_w / out_w).min(src_w.saturating_sub(1)) * 4;
                let b00 = row0[sx0] as i32;
                let g00 = row0[sx0 + 1] as i32;
                let r00 = row0[sx0 + 2] as i32;
                let b01 = row0[sx1] as i32;
                let g01 = row0[sx1 + 1] as i32;
                let r01 = row0[sx1 + 2] as i32;
                let b10 = row1[sx0] as i32;
                let g10 = row1[sx0 + 1] as i32;
                let r10 = row1[sx0 + 2] as i32;
                let b11 = row1[sx1] as i32;
                let g11 = row1[sx1 + 1] as i32;
                let r11 = row1[sx1 + 2] as i32;

                y_out0[x] = (((47 * r00 + 157 * g00 + 16 * b00 + 128) >> 8) + 16) as u8;
                y_out0[x + 1] = (((47 * r01 + 157 * g01 + 16 * b01 + 128) >> 8) + 16) as u8;
                y_out1[x] = (((47 * r10 + 157 * g10 + 16 * b10 + 128) >> 8) + 16) as u8;
                y_out1[x + 1] = (((47 * r11 + 157 * g11 + 16 * b11 + 128) >> 8) + 16) as u8;

                let r = (r00 + r01 + r10 + r11 + 2) >> 2;
                let g = (g00 + g01 + g10 + g11 + 2) >> 2;
                let b = (b00 + b01 + b10 + b11 + 2) >> 2;
                uv_out[x] = (((-26 * r - 87 * g + 112 * b + 128) >> 8) + 128).clamp(16, 240) as u8;
                uv_out[x + 1] =
                    (((112 * r - 102 * g - 10 * b + 128) >> 8) + 128).clamp(16, 240) as u8;
            }
        }
        context.Unmap(&self.staging_bgra, 0);
        Ok(())
    }
}

/// Find the exact `IDXGIAdapter` owning `mon` so WGC runs on the SAME GPU as the target monitor!
/// Eliminates Windows DWM cross-adapter copy stalls (AMD VRAM -> System RAM -> NVIDIA VRAM).
fn find_adapter_for_monitor(mon: &MonitorDesc) -> Option<IDXGIAdapter> {
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1().ok()? };
    let mut fallback_origin: Option<IDXGIAdapter> = None;

    for a_idx in 0..8u32 {
        let Ok(adapter1): Result<IDXGIAdapter1, _> = (unsafe { factory.EnumAdapters1(a_idx) }) else {
            break;
        };
        for o_idx in 0..16u32 {
            let Ok(output) = (unsafe { adapter1.EnumOutputs(o_idx) }) else {
                break;
            };
            if let Ok(desc) = unsafe { output.GetDesc() } {
                if desc.AttachedToDesktop.as_bool() {
                    let r = desc.DesktopCoordinates;
                    let w = r.right - r.left;
                    let h = r.bottom - r.top;
                    if r.left == mon.x && r.top == mon.y && w == mon.width && h == mon.height {
                        return adapter1.cast::<IDXGIAdapter>().ok();
                    }
                    if r.left == mon.x && r.top == mon.y && fallback_origin.is_none() {
                        fallback_origin = adapter1.cast::<IDXGIAdapter>().ok();
                    }
                }
            }
        }
    }
    fallback_origin
}

/// Pick the best DXGI adapter index for `d3d12va` H.264 hardware encoding:
/// prefers discrete NVIDIA (`0x10DE`) regardless of HDMI plug/unplug ordering, falling back to `(0, false)`.
/// Returns `(adapter_idx, is_nvidia)` so `usb_video.rs` only enables `QVBR` on NVIDIA (AMD D3D12VA QVBR emits QP=0).
pub fn preferred_d3d12_encode_adapter() -> (u32, bool) {
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return (0, false);
    };
    for idx in 0..8u32 {
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(idx) }) else {
            break;
        };
        if let Ok(desc) = unsafe { adapter.GetDesc1() } {
            if desc.VendorId == 0x10DE {
                return (idx, true);
            }
        }
    }
    (0, false)
}

/// Quick check whether Windows.Graphics.Capture is supported on this OS build (Windows 10 1903+ / Windows 11).
pub fn is_wgc_supported() -> bool {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    GraphicsCaptureSession::IsSupported().unwrap_or(false)
}

fn hmonitor_for_desc(mon: &MonitorDesc) -> HMONITOR {
    let pt = POINT {
        x: mon.x + mon.width / 2,
        y: mon.y + mon.height / 2,
    };
    unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) }
}

/// Non-blocking double-buffered pipe handoff so WGC NEVER waits on FFmpeg pipe writes!
struct AsyncPipeSlot {
    pending: Option<Vec<u8>>,
    recycled: Option<Vec<u8>>,
    closed: bool,
    broken: bool,
}

/// Native Rust Windows.Graphics.Capture (WGC) v5.0 zero-DWM-stall pump:
/// 1. Same-adapter D3D11 device (eliminates cross-GPU AMD->RAM->NVIDIA DWM stall!)
/// 2. Lowest WDDM GPU priority (`SetGPUThreadPriority(-7)`) so 240Hz/144Hz monitors & DWM always preempt!
/// 3. 3-frame WGC pool + immediate `frame.Close()` right after `VideoProcessorBlt` (< 0.3ms hold!)
/// 4. Dedicated double-buffered drop-oldest pipe writer thread (WGC never blocks on FFmpeg/USB!)
pub fn run_wgc_nv12_pump<W: Write + Send + 'static>(
    mon: &MonitorDesc,
    out_w: u32,
    out_h: u32,
    target_fps: u32,
    stop_flag: Arc<AtomicBool>,
    mut writer: W,
) -> Result<(), String> {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }

    if !GraphicsCaptureSession::IsSupported().unwrap_or(false) {
        return Err("WGC not supported on this Windows build".to_string());
    }

    // 1. Bind WGC D3D11 device to the SAME adapter owning `mon` -> 0 cross-adapter DWM stalls!
    let feature_levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
    let mut device_opt = None;
    let mut context_opt = None;
    let matched_adapter = find_adapter_for_monitor(mon);
    let create_res = if let Some(adapter) = &matched_adapter {
        unsafe {
            D3D11CreateDevice(
                adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut device_opt),
                None,
                Some(&mut context_opt),
            )
        }
    } else {
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut device_opt),
                None,
                Some(&mut context_opt),
            )
        }
    };
    create_res.map_err(|e| format!("D3D11CreateDevice failed: {}", e))?;

    let device = device_opt.ok_or_else(|| "D3D11 device missing".to_string())?;
    let context = context_opt.ok_or_else(|| "D3D11 context missing".to_string())?;

    if let Ok(mt) = context.cast::<ID3D11Multithread>() {
        unsafe {
            let _ = mt.SetMultithreadProtected(true);
        }
    }

    let dxgi_device: IDXGIDevice = device
        .cast()
        .map_err(|e| format!("IDXGIDevice cast failed: {}", e))?;
    // Lowest WDDM GPU priority (-7) -> DWM & foreground apps on 240Hz/144Hz monitors ALWAYS win GPU time!
    unsafe {
        let _ = dxgi_device.SetGPUThreadPriority(-7);
    }

    let inspectable = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi_device) }
        .map_err(|e| format!("CreateDirect3D11DeviceFromDXGIDevice failed: {}", e))?;
    let winrt_device: IDirect3DDevice = inspectable
        .cast()
        .map_err(|e| format!("IDirect3DDevice cast failed: {}", e))?;

    // 2. Bind WGC Capture Item directly to Monitor `HMONITOR`
    let hmon = hmonitor_for_desc(mon);
    let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
        .map_err(|e| format!("WGC interop factory failed: {}", e))?;
    let item: GraphicsCaptureItem = unsafe { interop.CreateForMonitor(hmon) }
        .map_err(|e| format!("WGC CreateForMonitor failed: {}", e))?;
    let item_size = item
        .Size()
        .map_err(|e| format!("WGC item.Size failed: {}", e))?;
    if item_size.Width <= 0 || item_size.Height <= 0 {
        return Err("WGC returned empty monitor size".to_string());
    }

    // 3. 3-Frame Free-Threaded Pool (prevents DWM compositor pool starvation during 60fps video!)
    let frame_pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
        &winrt_device,
        DirectXPixelFormat::B8G8R8A8UIntNormalized,
        3,
        item_size,
    )
    .map_err(|e| format!("WGC CreateFreeThreaded failed: {}", e))?;

    let signal = Arc::new((Mutex::new(false), Condvar::new()));
    let sig_cb = Arc::clone(&signal);
    let token = frame_pool
        .FrameArrived(&TypedEventHandler::new(move |_, _| {
            let (lock, cv) = &*sig_cb;
            if let Ok(mut ready) = lock.lock() {
                *ready = true;
                cv.notify_one();
            }
            Ok(())
        }))
        .map_err(|e| format!("WGC FrameArrived register failed: {}", e))?;

    let session = frame_pool
        .CreateCaptureSession(&item)
        .map_err(|e| format!("WGC CreateCaptureSession failed: {}", e))?;

    let _ = session.SetIsBorderRequired(false);
    let _ = session.SetIsCursorCaptureEnabled(true);
    session
        .StartCapture()
        .map_err(|e| format!("WGC StartCapture failed: {}", e))?;

    // 4. Dedicated Non-Blocking Async Pipe Writer Thread (Double-Buffered Drop-Oldest + 5-Frame Tail Flush!)
    let nv12_len = (out_w as usize) * (out_h as usize) * 3 / 2;
    let pipe_shared = Arc::new((
        Mutex::new(AsyncPipeSlot {
            pending: None,
            recycled: Some(vec![0u8; nv12_len]),
            closed: false,
            broken: false,
        }),
        Condvar::new(),
    ));
    let pipe_wr_shared = Arc::clone(&pipe_shared);
    let stop_wr = Arc::clone(&stop_flag);
    let fps_clamped = target_fps.clamp(15, 60);
    let min_interval = Duration::from_micros((1_000_000u64 / fps_clamped as u64).saturating_sub(400));

    let writer_thread = std::thread::spawn(move || {
        let mut last_sent: Option<Vec<u8>> = None;
        let mut tail_flushes: u8 = 0;

        loop {
            let maybe_buf: Option<Vec<u8>> = {
                let (lock, cv) = &*pipe_wr_shared;
                let mut slot = lock.lock().unwrap_or_else(|e| e.into_inner());
                if slot.pending.is_none() && !slot.closed && !stop_wr.load(Ordering::Relaxed) {
                    let wait = if tail_flushes > 0 {
                        Duration::from_millis(16)
                    } else {
                        Duration::from_millis(120)
                    };
                    let (guard, _) = cv
                        .wait_timeout(slot, wait)
                        .unwrap_or_else(|e| e.into_inner());
                    slot = guard;
                }
                if slot.closed || stop_wr.load(Ordering::Relaxed) {
                    break;
                }
                slot.pending.take()
            };

            if let Some(buf) = maybe_buf {
                if writer.write_all(&buf).is_err() || writer.flush().is_err() {
                    let (lock, _) = &*pipe_wr_shared;
                    if let Ok(mut slot) = lock.lock() {
                        slot.broken = true;
                    }
                    break;
                }
                // Recycle previous last_sent buffer back to WGC thread (zero alloc!)
                if let Some(prev) = last_sent.replace(buf) {
                    let (lock, _) = &*pipe_wr_shared;
                    if let Ok(mut slot) = lock.lock() {
                        slot.recycled = Some(prev);
                    }
                }
                // Flush 5 static refinement P-frames (~80ms @ 16ms) so QVBR/VBR converges to QP 13-15 (54+ dB)
                tail_flushes = 5;
            } else if tail_flushes > 0 {
                if let Some(ref cached) = last_sent {
                    if writer.write_all(cached).is_err() || writer.flush().is_err() {
                        let (lock, _) = &*pipe_wr_shared;
                        if let Ok(mut slot) = lock.lock() {
                            slot.broken = true;
                        }
                        break;
                    }
                }
                tail_flushes -= 1;
            }
        }
    });

    // 5. WGC Main Loop: Immediate frame.Close() (< 0.3ms!) -> Read staging -> Non-blocking swap to writer!
    let mut work_buf = vec![0u8; nv12_len];
    let mut gpu_conv: Option<GpuNv12Converter> = None;
    let mut gpu_conv_disabled = false;
    let mut cpu_fallback: Option<CpuFallbackStaging> = None;
    let mut last_emit = Instant::now() - Duration::from_millis(40);

    while !stop_flag.load(Ordering::Relaxed) {
        {
            let (lock, _) = &*pipe_shared;
            if lock.lock().map(|s| s.broken).unwrap_or(true) {
                break;
            }
        }

        {
            let (lock, cv) = &*signal;
            let mut ready = lock.lock().unwrap_or_else(|e| e.into_inner());
            if !*ready {
                let (guard, _) = cv
                    .wait_timeout(ready, Duration::from_millis(80))
                    .unwrap_or_else(|e| e.into_inner());
                ready = guard;
            }
            *ready = false;
        }

        if stop_flag.load(Ordering::Relaxed) {
            break;
        }

        // Drain all queued frames, keeping ONLY the newest and closing older frames immediately
        let mut latest_frame = None;
        while let Ok(f) = frame_pool.TryGetNextFrame() {
            if let Some(old) = latest_frame.replace(f) {
                let _ = old.Close();
            }
        }

        let Some(frame) = latest_frame else {
            continue;
        };

        // Respect target FPS cap (e.g. 60 / 45 / 30 FPS) — drop excess frames cleanly before GPU work!
        let elapsed = last_emit.elapsed();
        if elapsed < min_interval {
            let _ = frame.Close();
            continue;
        }

        // Step A: Fast GPU blit (< 0.3ms), then IMMEDIATELY Close() WGC frame BEFORE Map/pipe!
        let mut used_gpu_blit = false;
        let mut used_cpu_copy = false;
        if let Ok(surface) = frame.Surface() {
            if let Ok(access) = surface.cast::<IDirect3DDxgiInterfaceAccess>() {
                if let Ok(src_tex) = unsafe { access.GetInterface::<ID3D11Texture2D>() } {
                    let mut src_desc = D3D11_TEXTURE2D_DESC::default();
                    unsafe { src_tex.GetDesc(&mut src_desc) };

                    if !gpu_conv_disabled {
                        let need_recreate = gpu_conv
                            .as_ref()
                            .map(|c| {
                                c.src_w != src_desc.Width
                                    || c.src_h != src_desc.Height
                                    || c.out_w != out_w
                                    || c.out_h != out_h
                            })
                            .unwrap_or(true);
                        if need_recreate {
                            match unsafe {
                                GpuNv12Converter::new(
                                    &device,
                                    &context,
                                    src_desc.Width,
                                    src_desc.Height,
                                    out_w,
                                    out_h,
                                )
                            } {
                                Ok(c) => gpu_conv = Some(c),
                                Err(_) => {
                                    gpu_conv = None;
                                    gpu_conv_disabled = true;
                                }
                            }
                        }
                        if let Some(conv) = &gpu_conv {
                            if unsafe { conv.blit_to_staging(&context, &src_tex) }.is_ok() {
                                used_gpu_blit = true;
                            } else {
                                gpu_conv = None;
                                gpu_conv_disabled = true;
                            }
                        }
                    }

                    if !used_gpu_blit {
                        let need_cpu = cpu_fallback
                            .as_ref()
                            .map(|c| c.w != src_desc.Width || c.h != src_desc.Height)
                            .unwrap_or(true);
                        if need_cpu {
                            cpu_fallback = unsafe {
                                CpuFallbackStaging::new(&device, src_desc.Width, src_desc.Height)
                            }
                            .ok();
                        }
                        if let Some(cf) = &cpu_fallback {
                            unsafe { cf.copy_from_gpu(&context, &src_tex) };
                            used_cpu_copy = true;
                        }
                    }
                }
            }
        }
        // CRITICAL: Release WGC compositor frame IMMEDIATELY so DWM never stalls!
        let _ = frame.Close();

        // Step B: Readback staging texture into work_buf (outside WGC frame lock!)
        let read_ok = if used_gpu_blit {
            gpu_conv
                .as_ref()
                .map(|c| unsafe { c.read_staging_to_buf(&context, &mut work_buf) }.is_ok())
                .unwrap_or(false)
        } else if used_cpu_copy {
            cpu_fallback
                .as_ref()
                .map(|cf| {
                    unsafe {
                        cf.convert_staging_nv12(&context, out_w as usize, out_h as usize, &mut work_buf)
                    }
                    .is_ok()
                })
                .unwrap_or(false)
        } else {
            false
        };

        if read_ok {
            last_emit = Instant::now();
            // Non-blocking swap to writer thread (drop-oldest if writer is momentarily busy!)
            let (lock, cv) = &*pipe_shared;
            if let Ok(mut slot) = lock.lock() {
                if slot.broken {
                    break;
                }
                let next_buf = slot
                    .recycled
                    .take()
                    .or_else(|| slot.pending.take())
                    .unwrap_or_else(|| vec![0u8; nv12_len]);
                let to_send = std::mem::replace(&mut work_buf, next_buf);
                slot.pending = Some(to_send);
                cv.notify_one();
            }
        }
    }

    // Clean teardown
    {
        let (lock, cv) = &*pipe_shared;
        if let Ok(mut slot) = lock.lock() {
            slot.closed = true;
            cv.notify_one();
        }
    }
    let _ = frame_pool.RemoveFrameArrived(token);
    let _ = session.Close();
    let _ = frame_pool.Close();
    let _ = writer_thread.join();

    Ok(())
}
