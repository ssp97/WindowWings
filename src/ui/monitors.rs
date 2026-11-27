use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

use crate::model::layout::PixelRect;
use crate::model::state::MonitorInfo;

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

        let name_len = info
            .szDevice
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(info.szDevice.len());
        let device_name = String::from_utf16_lossy(&info.szDevice[..name_len]);
        let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;

        let r = info.monitorInfo.rcMonitor;
        let w = info.monitorInfo.rcWork;

        ctx.items.push(MonitorInfo {
            id: device_name.clone(),
            device_name,
            friendly_name: String::new(),
            is_primary,
            dpi: dpi_x.max(96),
            full_rect: PixelRect::new(r.left, r.top, r.right, r.bottom),
            work_rect: PixelRect::new(w.left, w.top, w.right, w.bottom),
            enabled: true,
            cover_taskbar: false,
            layout_id: "preset-100".to_string(),
        });
    }

    BOOL(1)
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

    for (idx, m) in ctx.items.iter_mut().enumerate() {
        m.friendly_name = format!("显示器 {}", idx + 1);
    }

    ctx.items
}
