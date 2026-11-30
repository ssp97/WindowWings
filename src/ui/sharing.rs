use std::borrow::Cow;
use std::collections::HashMap;
use std::mem::size_of;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use windows::core::{factory, w, Error, Interface, Result, HSTRING};
use windows::Foundation::{Numerics::Matrix3x2, TypedEventHandler};
use windows::Graphics::Capture::{
    Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::{E_FAIL, E_POINTER, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_IGNORE, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateDevice, ID2D1Bitmap1, ID2D1DeviceContext, D2D1_BITMAP_OPTIONS_NONE,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, HMONITOR, MONITOR_DEFAULTTONULL};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::model::layout::PixelRect;
use crate::model::state::{AppState, CaptureBackend, MonitorInfo};

use super::preferences::log_error;

pub const CAPTURE_TIMER: usize = 2;

pub struct SharingManager {
    host: HWND,
    monitors: HashMap<String, Output>,
}

impl SharingManager {
    pub fn new(host: HWND) -> Self {
        Self {
            host,
            monitors: HashMap::new(),
        }
    }

    pub fn toggle(&mut self, state: &mut AppState, monitor_index: usize, zone: usize) {
        let monitor = &state.monitors[monitor_index];
        let key = (monitor.id.clone(), zone);
        if state.shared_zones.remove(&key) {
            state.sharing_error = false;
            return;
        }
        let Some(crop) = crop_for(state, monitor, zone) else {
            return;
        };
        let origin = mirror_origin(state);
        let title = mirror_title(state, &monitor.display_name(state.strings()), zone).into_owned();
        match self.start(monitor, state.sharing.backend, zone, crop, origin, &title) {
            Ok(()) => {
                if unsafe { SetTimer(self.host, CAPTURE_TIMER, 33, None) } == 0 {
                    self.reconcile(state);
                    state.sharing_error = true;
                    log_error("Starting capture timer", &Error::from_win32());
                    return;
                }
                state.shared_zones.insert(key);
                state.sharing_error = false;
            }
            Err(err) => {
                state.sharing_error = true;
                log_error("Starting region capture", &err);
            }
        }
    }

    fn start(
        &mut self,
        monitor: &MonitorInfo,
        backend: CaptureBackend,
        zone: usize,
        crop: PixelRect,
        origin: (i32, i32),
        title: &str,
    ) -> Result<()> {
        if let Some(output) = self.monitors.get_mut(&monitor.id) {
            let mirror = Mirror::new(&output.gpu, crop, origin, title)?;
            output.mirrors.insert(zone, mirror);
        } else {
            let mut output = Output::new(monitor, backend)?;
            let mirror = Mirror::new(&output.gpu, crop, origin, title)?;
            output.mirrors.insert(zone, mirror);
            self.monitors.insert(monitor.id.clone(), output);
        }
        Ok(())
    }

    pub fn reconcile(&mut self, state: &mut AppState) {
        let origin = mirror_origin(state);
        self.monitors.retain(|monitor_id, output| {
            let Some(monitor) = state.monitors.iter().find(|m| &m.id == monitor_id) else {
                return false;
            };
            if monitor.full_rect != output.bounds || state.sharing.backend != output.requested {
                return false;
            }
            output.mirrors.retain(|&zone, mirror| {
                state.is_zone_shared(monitor_id, zone)
                    && crop_for(state, monitor, zone) == Some(mirror.crop)
                    && mirror.park(origin)
                    && mirror.rename(
                        mirror_title(state, &monitor.display_name(state.strings()), zone)
                            .into_owned(),
                    )
            });
            !output.mirrors.is_empty()
        });
        self.publish(state);
    }

    pub fn capture(&mut self, state: &mut AppState) -> bool {
        let count = state.shared_zones.len();
        let shared_before = state.stats.regions_shared;
        self.monitors.retain(|_, output| {
            output
                .mirrors
                .retain(|_, mirror| unsafe { IsWindow(mirror.hwnd).as_bool() });
            if output.mirrors.is_empty() {
                return false;
            }
            match output.capture() {
                Ok(started) => {
                    state.stats.regions_shared = state.stats.regions_shared.saturating_add(started);
                    true
                }
                Err(err) => {
                    log_error("Capturing region frame", &err);
                    state.sharing_error = true;
                    false
                }
            }
        });
        self.publish(state);
        count != state.shared_zones.len() || shared_before != state.stats.regions_shared
    }

    fn publish(&self, state: &mut AppState) {
        state.shared_zones.retain(|(id, zone)| {
            self.monitors
                .get(id)
                .is_some_and(|output| output.mirrors.contains_key(zone))
        });
        if self.monitors.is_empty() {
            let _ = unsafe { KillTimer(self.host, CAPTURE_TIMER) };
        }
    }
}

impl Drop for SharingManager {
    fn drop(&mut self) {
        self.monitors.clear();
        let _ = unsafe { KillTimer(self.host, CAPTURE_TIMER) };
    }
}

fn crop_for(state: &AppState, monitor: &MonitorInfo, zone: usize) -> Option<PixelRect> {
    let rect = state
        .layout_by_id(&monitor.layout_id)
        .zones
        .get(zone)?
        .project(monitor.active_bounds());
    let full = monitor.full_rect;
    let crop = PixelRect::new(
        rect.left - full.left,
        rect.top - full.top,
        rect.right - full.left,
        rect.bottom - full.top,
    );
    (crop.width() > 0
        && crop.height() > 0
        && crop.left >= 0
        && crop.top >= 0
        && crop.right <= full.width()
        && crop.bottom <= full.height())
    .then_some(crop)
}

fn mirror_origin(state: &AppState) -> (i32, i32) {
    // Keep the top-level output discoverable as a window and outside every
    // monitor capture to avoid both occlusion and recursive capture.
    let right = state
        .monitors
        .iter()
        .map(|m| m.full_rect.right)
        .max()
        .unwrap_or(0);
    let top = state
        .monitors
        .iter()
        .map(|m| m.full_rect.top)
        .min()
        .unwrap_or(0);
    (right + 32, top)
}

pub(super) fn mirror_title(state: &AppState, monitor_name: &str, zone: usize) -> Cow<'static, str> {
    state.strings().format(
        "mirror-title",
        [
            ("prefix", state.sharing.mirror_title_prefix.as_str().into()),
            ("monitor", monitor_name.into()),
            ("number", (zone + 1).into()),
        ],
    )
}

struct Gpu {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    factory: IDXGIFactory2,
}

impl Gpu {
    fn new(adapter: Option<&IDXGIAdapter1>) -> Result<Self> {
        let mut device = None;
        let mut context = None;
        let driver = if adapter.is_some() {
            D3D_DRIVER_TYPE_UNKNOWN
        } else {
            D3D_DRIVER_TYPE_HARDWARE
        };
        unsafe {
            D3D11CreateDevice(
                adapter.map(|a| &**a),
                driver,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
            let device = device.ok_or(Error::from(E_POINTER))?;
            let context = context.ok_or(Error::from(E_POINTER))?;
            let factory = device.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
            Ok(Self {
                device,
                context,
                factory,
            })
        }
    }
}

struct Output {
    requested: CaptureBackend,
    bounds: PixelRect,
    source: Source,
    gpu: Gpu,
    mirrors: HashMap<usize, Mirror>,
    last_frame: Option<ID3D11Texture2D>,
    started: Instant,
}

impl Output {
    fn new(monitor: &MonitorInfo, requested: CaptureBackend) -> Result<Self> {
        let bounds = monitor.full_rect;
        let (x, y) = bounds.center();
        let handle = unsafe {
            MonitorFromPoint(
                windows::Win32::Foundation::POINT { x, y },
                MONITOR_DEFAULTTONULL,
            )
        };
        if handle.is_invalid() {
            return Err(Error::new(E_FAIL, "The monitor is disconnected"));
        }
        let (gpu, source) = match requested {
            CaptureBackend::WindowsGraphicsCapture => Source::wgc(handle)?,
            CaptureBackend::DxgiDuplication => Source::duplication(handle)?,
            CaptureBackend::Auto => match Source::wgc(handle) {
                Ok(wgc) => wgc,
                Err(err) => {
                    log_error("Windows Graphics Capture unavailable, trying DXGI", &err);
                    Source::duplication(handle)?
                }
            },
        };
        Ok(Self {
            requested,
            bounds,
            source,
            gpu,
            mirrors: HashMap::new(),
            last_frame: None,
            started: Instant::now(),
        })
    }

    fn capture(&mut self) -> Result<u64> {
        let fresh = self.source.with_frame(|frame| {
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            unsafe { frame.GetDesc(&mut desc) };
            if (desc.Width, desc.Height)
                != (self.bounds.width() as u32, self.bounds.height() as u32)
                || desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM
            {
                return Err(Error::new(E_FAIL, "The capture output geometry changed"));
            }
            if self.last_frame.is_none() {
                desc.BindFlags = 0;
                desc.MiscFlags = 0;
                desc.CPUAccessFlags = 0;
                desc.Usage = D3D11_USAGE_DEFAULT;
                unsafe {
                    self.gpu
                        .device
                        .CreateTexture2D(&desc, None, Some(&mut self.last_frame))?
                };
            }
            let texture = self.last_frame.as_ref().ok_or(Error::from(E_POINTER))?;
            unsafe { self.gpu.context.CopyResource(texture, frame) };
            Ok(())
        })?;
        let mut started = 0;
        if let Some(texture) = &self.last_frame {
            for mirror in self.mirrors.values_mut() {
                if fresh || !mirror.presented {
                    started += u64::from(mirror.present(&self.gpu, texture)?);
                }
            }
        } else if self.started.elapsed() > Duration::from_secs(5) {
            return Err(Error::new(
                E_FAIL,
                "The monitor did not supply any capture frames",
            ));
        }
        Ok(started)
    }
}

enum Source {
    Wgc(Wgc),
    Dxgi {
        duplication: IDXGIOutputDuplication,
        rotation: Option<Rotation>,
    },
}

impl Source {
    fn wgc(handle: HMONITOR) -> Result<(Gpu, Self)> {
        if !GraphicsCaptureSession::IsSupported()? {
            return Err(Error::new(
                E_FAIL,
                "Windows Graphics Capture is unavailable",
            ));
        }
        let gpu = Gpu::new(None)?;
        let dxgi = gpu.device.cast::<IDXGIDevice>()?;
        let device: IDirect3DDevice =
            unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi)? }.cast()?;
        let factory = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = unsafe { factory.CreateForMonitor(handle)? };
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &device,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            item.Size()?,
        )?;
        let session = pool.CreateCaptureSession(&item)?;
        // This property was added after initial support for monitor capture.
        let _ = session.SetIsCursorCaptureEnabled(false);
        let closed = Arc::new(AtomicBool::new(false));
        let flag = closed.clone();
        let token = item.Closed(&TypedEventHandler::new(move |_, _| {
            flag.store(true, Ordering::Relaxed);
            Ok(())
        }))?;
        let wgc = Wgc {
            item,
            token,
            closed,
            pool,
            session,
        };
        wgc.session.StartCapture()?;
        Ok((gpu, Self::Wgc(wgc)))
    }

    fn duplication(handle: HMONITOR) -> Result<(Gpu, Self)> {
        let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1()? };
        for adapter_index in 0.. {
            let adapter = match unsafe { factory.EnumAdapters1(adapter_index) } {
                Ok(adapter) => adapter,
                Err(err) if err.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(err) => return Err(err),
            };
            for output_index in 0.. {
                let output = match unsafe { adapter.EnumOutputs(output_index) } {
                    Ok(output) => output,
                    Err(err) if err.code() == DXGI_ERROR_NOT_FOUND => break,
                    Err(err) => return Err(err),
                };
                let descriptor = unsafe { output.GetDesc()? };
                if descriptor.Monitor != handle || !descriptor.AttachedToDesktop.as_bool() {
                    continue;
                }
                let gpu = Gpu::new(Some(&adapter))?;
                let duplication = unsafe {
                    output
                        .cast::<IDXGIOutput1>()?
                        .DuplicateOutput(&gpu.device)?
                };
                let rotation = match descriptor.Rotation {
                    DXGI_MODE_ROTATION_ROTATE90
                    | DXGI_MODE_ROTATION_ROTATE180
                    | DXGI_MODE_ROTATION_ROTATE270 => Some(Rotation::new(
                        &gpu,
                        descriptor.Rotation,
                        descriptor.DesktopCoordinates,
                    )?),
                    _ => None,
                };
                return Ok((
                    gpu,
                    Self::Dxgi {
                        duplication,
                        rotation,
                    },
                ));
            }
        }
        Err(Error::new(E_FAIL, "No DXGI output matches this monitor"))
    }

    fn with_frame(&self, use_frame: impl FnOnce(&ID3D11Texture2D) -> Result<()>) -> Result<bool> {
        match self {
            Self::Wgc(wgc) => {
                if wgc.closed.load(Ordering::Relaxed) {
                    return Err(Error::new(E_FAIL, "Windows closed the capture source"));
                }
                let frame = match wgc.pool.TryGetNextFrame() {
                    Ok(frame) => frame,
                    Err(err) if err.code() == Error::empty().code() => return Ok(false),
                    Err(err) => return Err(err),
                };
                let surface = frame.Surface()?;
                let texture = unsafe {
                    surface
                        .cast::<IDirect3DDxgiInterfaceAccess>()?
                        .GetInterface()?
                };
                let result = use_frame(&texture);
                let _ = frame.Close();
                result?;
            }
            Self::Dxgi {
                duplication,
                rotation,
            } => {
                let mut details = DXGI_OUTDUPL_FRAME_INFO::default();
                let mut resource = None;
                match unsafe { duplication.AcquireNextFrame(0, &mut details, &mut resource) } {
                    Ok(()) => {}
                    Err(err) if err.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(false),
                    Err(err) => return Err(err),
                }
                let result = (|| {
                    let texture = resource
                        .ok_or(Error::from(E_POINTER))?
                        .cast::<ID3D11Texture2D>()?;
                    if let Some(rotation) = rotation {
                        rotation.draw(&texture)?;
                        use_frame(&rotation.output)
                    } else {
                        use_frame(&texture)
                    }
                })();
                let release = unsafe { duplication.ReleaseFrame() };
                result?;
                release?;
            }
        }
        Ok(true)
    }
}

struct Wgc {
    item: GraphicsCaptureItem,
    token: windows::Foundation::EventRegistrationToken,
    closed: Arc<AtomicBool>,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
}

impl Drop for Wgc {
    fn drop(&mut self) {
        let _ = self.item.RemoveClosed(self.token);
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

struct Rotation {
    d2d: ID2D1DeviceContext,
    d3d: ID3D11DeviceContext,
    input: ID3D11Texture2D,
    input_bitmap: ID2D1Bitmap1,
    output: ID3D11Texture2D,
    output_bitmap: ID2D1Bitmap1,
    transform: Matrix3x2,
}

impl Rotation {
    fn new(
        gpu: &Gpu,
        rotation: DXGI_MODE_ROTATION,
        bounds: windows::Win32::Foundation::RECT,
    ) -> Result<Self> {
        let width = (bounds.right - bounds.left) as u32;
        let height = (bounds.bottom - bounds.top) as u32;
        let (input_width, input_height, transform) = match rotation {
            DXGI_MODE_ROTATION_ROTATE90 => (
                height,
                width,
                Matrix3x2 {
                    M12: 1.0,
                    M21: -1.0,
                    M31: width as f32,
                    ..Default::default()
                },
            ),
            DXGI_MODE_ROTATION_ROTATE180 => (
                width,
                height,
                Matrix3x2 {
                    M11: -1.0,
                    M22: -1.0,
                    M31: width as f32,
                    M32: height as f32,
                    ..Default::default()
                },
            ),
            _ => (
                height,
                width,
                Matrix3x2 {
                    M12: -1.0,
                    M21: 1.0,
                    M32: height as f32,
                    ..Default::default()
                },
            ),
        };
        unsafe {
            let d2d = D2D1CreateDevice(&gpu.device.cast::<IDXGIDevice>()?, None)?
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            d2d.SetDpi(96.0, 96.0);
            let make_bitmap = |width, height, target| -> Result<(ID3D11Texture2D, ID2D1Bitmap1)> {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: width,
                    Height: height,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    BindFlags: (D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_RENDER_TARGET).0 as u32,
                    ..Default::default()
                };
                let mut texture = None;
                gpu.device
                    .CreateTexture2D(&desc, None, Some(&mut texture))?;
                let texture = texture.ok_or(Error::from(E_POINTER))?;
                let props = D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: desc.Format,
                        alphaMode: D2D1_ALPHA_MODE_IGNORE,
                    },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    bitmapOptions: if target {
                        D2D1_BITMAP_OPTIONS_TARGET
                    } else {
                        D2D1_BITMAP_OPTIONS_NONE
                    },
                    ..Default::default()
                };
                let bitmap = d2d
                    .CreateBitmapFromDxgiSurface(&texture.cast::<IDXGISurface>()?, Some(&props))?;
                Ok((texture, bitmap))
            };
            let (input, input_bitmap) = make_bitmap(input_width, input_height, false)?;
            let (output, output_bitmap) = make_bitmap(width, height, true)?;
            Ok(Self {
                d2d,
                d3d: gpu.context.clone(),
                input,
                input_bitmap,
                output,
                output_bitmap,
                transform,
            })
        }
    }

    fn draw(&self, source: &ID3D11Texture2D) -> Result<()> {
        unsafe {
            self.d3d.CopyResource(&self.input, source);
            self.d2d.SetTarget(&self.output_bitmap);
            self.d2d.BeginDraw();
            self.d2d.SetTransform(&self.transform);
            self.d2d.DrawBitmap(
                &self.input_bitmap,
                None,
                1.0,
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                None,
                None,
            );
            let result = self.d2d.EndDraw(None, None);
            self.d2d.SetTarget(None);
            result
        }
    }
}

struct Mirror {
    hwnd: HWND,
    crop: PixelRect,
    chain: Option<IDXGISwapChain1>,
    presented: bool,
    started: bool,
    origin: (i32, i32),
    title: String,
}

impl Mirror {
    fn new(gpu: &Gpu, crop: PixelRect, origin: (i32, i32), title: &str) -> Result<Self> {
        const CLASS: windows::core::PCWSTR = w!("WindowWingsRegionMirror");
        static REGISTER: std::sync::Once = std::sync::Once::new();
        unsafe {
            let instance = GetModuleHandleW(None)?;
            REGISTER.call_once(|| {
                let class = WNDCLASSEXW {
                    cbSize: size_of::<WNDCLASSEXW>() as u32,
                    hInstance: instance.into(),
                    lpfnWndProc: Some(mirror_proc),
                    lpszClassName: CLASS,
                    ..Default::default()
                };
                RegisterClassExW(&class);
            });
            let hwnd = CreateWindowExW(
                WS_EX_APPWINDOW | WS_EX_NOACTIVATE,
                CLASS,
                &HSTRING::from(title),
                WS_POPUP,
                origin.0,
                origin.1,
                crop.width(),
                crop.height(),
                None,
                None,
                instance,
                None,
            )?;
            let mut mirror = Self {
                hwnd,
                crop,
                origin,
                chain: None,
                presented: false,
                started: false,
                title: title.into(),
            };
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: crop.width() as u32,
                Height: crop.height() as u32,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                ..Default::default()
            };
            mirror.chain =
                Some(
                    gpu.factory
                        .CreateSwapChainForHwnd(&gpu.device, hwnd, &desc, None, None)?,
                );
            gpu.factory
                .MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER)?;
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Ok(mirror)
        }
    }

    fn park(&mut self, origin: (i32, i32)) -> bool {
        if self.origin == origin {
            return true;
        }
        self.origin = origin;
        unsafe {
            SetWindowPos(
                self.hwnd,
                None,
                origin.0,
                origin.1,
                0,
                0,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE,
            )
        }
        .is_ok()
    }

    fn rename(&mut self, title: String) -> bool {
        if self.title == title {
            return true;
        }
        if unsafe { SetWindowTextW(self.hwnd, &HSTRING::from(&title)) }.is_err() {
            return false;
        }
        self.title = title;
        true
    }

    fn present(&mut self, gpu: &Gpu, frame: &ID3D11Texture2D) -> Result<bool> {
        let chain = self.chain.as_ref().ok_or(Error::from(E_POINTER))?;
        let crop = self.crop;
        unsafe {
            let back: ID3D11Texture2D = chain.GetBuffer(0)?;
            let area = D3D11_BOX {
                left: crop.left as u32,
                top: crop.top as u32,
                right: crop.right as u32,
                bottom: crop.bottom as u32,
                front: 0,
                back: 1,
            };
            gpu.context
                .CopySubresourceRegion(&back, 0, 0, 0, 0, frame, 0, Some(&area));
            let result = chain.Present(0, DXGI_PRESENT_DO_NOT_WAIT);
            if result == DXGI_ERROR_WAS_STILL_DRAWING {
                self.presented = false;
                return Ok(false);
            }
            result.ok()?;
            self.presented = true;
        }
        let first = !self.started;
        self.started = true;
        Ok(first)
    }
}

impl Drop for Mirror {
    fn drop(&mut self) {
        self.chain.take();
        if unsafe { IsWindow(self.hwnd).as_bool() } {
            let _ = unsafe { DestroyWindow(self.hwnd) };
        }
    }
}

unsafe extern "system" fn mirror_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_SYSCOMMAND && (wp.0 as u32 & 0xfff0) != SC_CLOSE {
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, message, wp, lp)
}
