use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HBITMAP, HDC,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    SetForegroundWindow, TrackPopupMenuEx, HICON, ICONINFO, MF_CHECKED, MF_POPUP, MF_SEPARATOR,
    MF_STRING, TPM_BOTTOMALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTALIGN, WM_APP,
};

use crate::model::i18n::Strings;
use crate::model::state::{AppState, HotkeyAction};

pub const WM_TRAY_ICON: u32 = WM_APP + 1;
const TRAY_UID: u32 = 1001;

// Context menu command IDs
pub const CMD_TOGGLE_ACTIVE: u32 = 2001;
pub const CMD_TOGGLE_BORDERS: u32 = 2002;
pub const CMD_OPEN_FLYOUT: u32 = 2003;
pub const CMD_OPEN_EDITOR: u32 = 2004;
pub const CMD_OPEN_SETTINGS: u32 = 2005;
pub const CMD_STOP_ALL_SHARING: u32 = 2006;
pub const CMD_RESTART_ADMIN: u32 = 2007;
pub const CMD_EXIT: u32 = 2009;
pub const CMD_LAYOUT_BASE: u32 = 2100;
pub const CMD_SHARE_ZONE_BASE: u32 = 0x10000;
pub const SHARE_ZONES_PER_MONITOR: u32 = 256;

pub struct TrayController {
    hwnd: HWND,
    icon: Option<HICON>,
    installed: bool,
    elevated: bool,
}

impl TrayController {
    pub fn new(hwnd: HWND, elevated: bool) -> Self {
        Self {
            hwnd,
            icon: None,
            installed: false,
            elevated,
        }
    }

    pub fn install(&mut self, state: &AppState, accent_rgb: u32) {
        let icon = create_dynamic_tray_icon(state.active, !state.shared_zones.is_empty(), accent_rgb);
        let tip = build_tooltip(state, self.elevated);
        let mut nid = make_nid(self.hwnd, icon, &tip);
        unsafe {
            if Shell_NotifyIconW(NIM_ADD, &mut nid).as_bool() {
                self.installed = true;
            }
        }
        if let Some(old) = self.icon.replace(icon) {
            unsafe {
                let _ = DestroyIcon(old);
            }
        }
    }

    pub fn update(&mut self, state: &AppState, accent_rgb: u32) {
        if !self.installed {
            self.install(state, accent_rgb);
            return;
        }
        let icon = create_dynamic_tray_icon(state.active, !state.shared_zones.is_empty(), accent_rgb);
        let tip = build_tooltip(state, self.elevated);
        let mut nid = make_nid(self.hwnd, icon, &tip);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &mut nid);
        }
        if let Some(old) = self.icon.replace(icon) {
            unsafe {
                let _ = DestroyIcon(old);
            }
        }
    }

    pub fn remove(&mut self) {
        if self.installed {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: TRAY_UID,
                ..Default::default()
            };
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &mut nid);
            }
            self.installed = false;
        }
        if let Some(icon) = self.icon.take() {
            unsafe {
                let _ = DestroyIcon(icon);
            }
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn elevated(&self) -> bool {
        self.elevated
    }

    /// Show native Win32 tray context menu and return selected command ID (0 if dismissed).
    pub fn show_context_menu(hwnd: HWND, state: &AppState, elevated: bool) -> u32 {
        let s = Strings::new(state.appearance.language);
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return 0;
            };

            let add_item = |m, id: u32, label: &str, checked: bool| {
                let mut flags = MF_STRING;
                if checked {
                    flags |= MF_CHECKED;
                }
                let wide = HSTRING::from(label);
                let _ = AppendMenuW(m, flags, id as usize, PCWSTR(wide.as_ptr()));
            };

            let open_label = s.pick("打开快捷控制面板", "Open Quick Flyout");
            add_item(menu, CMD_OPEN_FLYOUT, open_label, false);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

            let active_label = if state.active {
                s.pick("窗口限制：运行中", "Zone Enforcement: Active")
            } else {
                s.pick("窗口限制：已暂停", "Zone Enforcement: Paused")
            };
            let hotkey_label = |title: &str, action| {
                state
                    .hotkey_label(action)
                    .map_or_else(|| title.to_owned(), |key| format!("{title}\t{key}"))
            };
            add_item(
                menu,
                CMD_TOGGLE_ACTIVE,
                &hotkey_label(active_label, HotkeyAction::ToggleActive),
                state.active,
            );
            let border_label = s.pick("显示区域边框", "Show Zone Borders");
            add_item(
                menu,
                CMD_TOGGLE_BORDERS,
                &hotkey_label(border_label, HotkeyAction::ToggleBorders),
                state.show_borders,
            );

            // Layout submenu for currently selected monitor
            if let Ok(layout_menu) = CreatePopupMenu() {
                let cur_mon = state.selected_monitor();
                for (idx, layout) in state.layouts.iter().enumerate() {
                    let checked = cur_mon.layout_id == layout.id;
                    let text = format!("{} ({})", layout.name, layout.zones.len());
                    add_item(layout_menu, CMD_LAYOUT_BASE + idx as u32, &text, checked);
                }
                let sub_label = format!(
                    "{} ({})",
                    s.pick("切换布局", "Switch Layout"),
                    cur_mon.friendly_name
                );
                let wide = HSTRING::from(sub_label);
                let _ = AppendMenuW(
                    menu,
                    MF_POPUP,
                    layout_menu.0 as usize,
                    PCWSTR(wide.as_ptr()),
                );
            }

            // Region sharing submenu
            if let Ok(share_menu) = CreatePopupMenu() {
                for (index, monitor) in state.monitors.iter().enumerate() {
                    let submenu = if state.monitors.len() == 1 {
                        share_menu
                    } else {
                        let Ok(submenu) = CreatePopupMenu() else {
                            continue;
                        };
                        let title = HSTRING::from(&monitor.friendly_name);
                        let _ = AppendMenuW(share_menu, MF_POPUP, submenu.0 as usize, &title);
                        submenu
                    };
                    let layout = state.layout_by_id(&monitor.layout_id);
                    for (zone, _) in layout.zones.iter().enumerate() {
                        let mut label = format!("{} {}", s.pick("区域", "Zone"), zone + 1);
                        if let Some(action) = HotkeyAction::SHARE.get(zone) {
                            label = hotkey_label(&label, *action);
                        }
                        let command = CMD_SHARE_ZONE_BASE
                            + index as u32 * SHARE_ZONES_PER_MONITOR
                            + zone as u32;
                        add_item(
                            submenu,
                            command,
                            &label,
                            state.is_zone_shared(&monitor.id, zone),
                        );
                    }
                }
                if !state.shared_zones.is_empty() {
                    let _ = AppendMenuW(share_menu, MF_SEPARATOR, 0, PCWSTR::null());
                    add_item(
                        share_menu,
                        CMD_STOP_ALL_SHARING,
                        s.pick("停止全部区域共享", "Stop All Sharing"),
                        false,
                    );
                }
                let share_title = if state.shared_zones.is_empty() {
                    s.pick("区域共享", "Region Sharing").to_string()
                } else {
                    format!(
                        "{} ({})",
                        s.pick("区域共享", "Region Sharing"),
                        state.shared_zones.len()
                    )
                };
                let wide = HSTRING::from(share_title);
                let _ = AppendMenuW(
                    menu,
                    MF_POPUP,
                    share_menu.0 as usize,
                    PCWSTR(wide.as_ptr()),
                );
            }

            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            add_item(menu, CMD_OPEN_EDITOR, s.edit_layout(), false);
            add_item(menu, CMD_OPEN_SETTINGS, s.settings(), false);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            if !elevated {
                add_item(
                    menu,
                    CMD_RESTART_ADMIN,
                    s.pick("以管理员身份重启…", "Restart as administrator…"),
                    false,
                );
            }
            add_item(
                menu,
                CMD_EXIT,
                s.pick("退出 WindowWings", "Exit WindowWings"),
                false,
            );

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);

            let cmd = TrackPopupMenuEx(
                menu,
                (TPM_RIGHTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY).0,
                pt.x,
                pt.y,
                hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            cmd.0 as u32
        }
    }
}

impl Drop for TrayController {
    fn drop(&mut self) {
        self.remove();
    }
}

fn build_tooltip(state: &AppState, elevated: bool) -> String {
    let s = Strings::new(state.appearance.language);
    let title = if elevated {
        s.pick("WindowWings（管理员）", "WindowWings (Administrator)")
    } else {
        s.app_name()
    };
    let status = if state.active {
        s.status_active()
    } else {
        s.status_paused()
    };
    if state.sharing_error {
        format!(
            "{title} · {}",
            s.pick("区域共享失败", "Region sharing failed")
        )
    } else if state.shared_zones.is_empty() {
        format!("{title} · {status}")
    } else {
        format!(
            "{title} · {status} · {} {}",
            s.sharing_badge(),
            state.shared_zones.len()
        )
    }
}

fn make_nid(hwnd: HWND, icon: HICON, tip: &str) -> NOTIFYICONDATAW {
    let mut sz_tip = [0u16; 128];
    for (dst, src) in sz_tip.iter_mut().zip(tip.encode_utf16().take(127)) {
        *dst = src;
    }
    NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_UID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_ICON,
        hIcon: icon,
        szTip: sz_tip,
        ..Default::default()
    }
}

/// Synthesize a crisp 32x32 ARGB vector-like tray icon in memory (zero external `.ico` file).
pub fn create_dynamic_tray_icon(active: bool, sharing: bool, accent_rgb: u32) -> HICON {
    const SIZE: i32 = 32;
    unsafe {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIZE,
                biHeight: -SIZE, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let color_bmp: HBITMAP =
            match CreateDIBSection(HDC::default(), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(b) => b,
                Err(_) => return HICON::default(),
            };

        if !bits.is_null() {
            let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (SIZE * SIZE) as usize);
            pixels.fill(0);

            let (r, g, b) = if active {
                (
                    ((accent_rgb >> 16) & 0xFF) as u32,
                    ((accent_rgb >> 8) & 0xFF) as u32,
                    (accent_rgb & 0xFF) as u32,
                )
            } else {
                (0x88, 0x92, 0xA6)
            };

            let put_rect = |pixels: &mut [u32], x0: i32, y0: i32, x1: i32, y1: i32, argb: u32| {
                for y in y0.max(0)..y1.min(SIZE) {
                    for x in x0.max(0)..x1.min(SIZE) {
                        pixels[(y * SIZE + x) as usize] = argb;
                    }
                }
            };

            let bg = (0xE8u32 << 24) | (0x18 << 16) | (0x1D << 8) | 0x26;
            let solid = (0xFFu32 << 24) | (r << 16) | (g << 8) | b;
            let soft1 = (0xD0u32 << 24) | (r << 16) | (g << 8) | b;
            let soft2 = (0x98u32 << 24) | (r << 16) | (g << 8) | b;

            // Outer rounded-ish square badge
            put_rect(pixels, 2, 3, 30, 29, bg);
            put_rect(pixels, 3, 2, 29, 30, bg);

            // Split grid cells inside (left primary + right stacked)
            put_rect(pixels, 5, 5, 15, 27, solid);
            put_rect(pixels, 17, 5, 27, 15, soft1);
            put_rect(pixels, 17, 17, 27, 27, soft2);

            // Active sharing recording dot at top-right
            if sharing {
                let red = 0xFFEF_4444u32;
                let ring = 0xFFFF_FFFFu32;
                let cx = 25.0f32;
                let cy = 7.0f32;
                for y in 0..SIZE {
                    for x in 0..SIZE {
                        let dx = x as f32 - cx;
                        let dy = y as f32 - cy;
                        let d2 = dx * dx + dy * dy;
                        if d2 <= 22.0 {
                            pixels[(y * SIZE + x) as usize] = ring;
                        }
                        if d2 <= 14.0 {
                            pixels[(y * SIZE + x) as usize] = red;
                        }
                    }
                }
            }
        }

        let mask_bmp = CreateBitmap(SIZE, SIZE, 1, 1, None);
        let icon_info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let icon = CreateIconIndirect(&icon_info).unwrap_or_default();
        let _ = DeleteObject(color_bmp);
        let _ = DeleteObject(mask_bmp);
        icon
    }
}
