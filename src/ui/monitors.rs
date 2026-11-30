use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, DISPLAY_DEVICEW, HDC, HMONITOR,
    MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    EDD_GET_DEVICE_INTERFACE_NAME, MONITORINFOF_PRIMARY,
};

use crate::model::layout::PixelRect;
use crate::model::state::{MonitorInfo, MonitorName};

struct EnumCtx {
    items: Vec<MonitorInfo>,
}

unsafe extern "system" fn enum_monitor_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _lprc: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut EnumCtx);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;

    if GetMonitorInfoW(hmonitor, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool() {
        let mut dpi_x = 96u32;
        let mut dpi_y = 96u32;
        let _ = GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);

        let device_name = wide_name(&info.szDevice);
        let (id, friendly_name) = monitor_identity(&info.szDevice, &device_name);
        let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;

        let r = info.monitorInfo.rcMonitor;
        let w = info.monitorInfo.rcWork;

        ctx.items.push(MonitorInfo {
            id,
            device_name,
            name: MonitorName::Device(friendly_name),
            is_primary,
            dpi: if dpi_x == 0 { 96 } else { dpi_x },
            full_rect: PixelRect::new(r.left, r.top, r.right, r.bottom),
            work_rect: PixelRect::new(w.left, w.top, w.right, w.bottom),
            enabled: true,
            cover_taskbar: false,
            layout_id: "preset-100".to_string(),
        });
    }

    BOOL(1)
}

fn wide_name(buffer: &[u16]) -> String {
    let len = buffer
        .iter()
        .position(|&ch| ch == 0)
        .unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..len])
}

fn monitor_identity(device: &[u16], fallback: &str) -> (String, String) {
    let mut display = DISPLAY_DEVICEW {
        cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
        ..Default::default()
    };
    let found = unsafe {
        EnumDisplayDevicesW(
            PCWSTR(device.as_ptr()),
            0,
            &mut display,
            EDD_GET_DEVICE_INTERFACE_NAME,
        )
    };
    let mut id = if found.as_bool() {
        wide_name(&display.DeviceID)
    } else {
        String::new()
    };
    if id.is_empty() {
        id = fallback.into();
    }
    (id, wide_name(&display.DeviceString))
}

/// Enumerate all active Windows displays sorted left-to-right (then top-to-bottom).
pub fn enumerate_monitors() -> Vec<MonitorInfo> {
    let mut ctx = EnumCtx { items: Vec::new() };
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(enum_monitor_proc),
            LPARAM(&mut ctx as *mut EnumCtx as isize),
        );
    }

    ctx.items
        .sort_by_key(|m| (m.full_rect.left, m.full_rect.top));

    let mut used = std::collections::HashSet::new();
    for (idx, m) in ctx.items.iter_mut().enumerate() {
        if matches!(&m.name, MonitorName::Device(name) if name.is_empty() || name == "Generic PnP Monitor")
        {
            m.name = MonitorName::Number(idx + 1);
        }
        if !used.insert(m.id.clone()) {
            m.id.clone_from(&m.device_name);
        }
    }

    ctx.items
}
