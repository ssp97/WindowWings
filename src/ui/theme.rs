use windows::core::w;
use windows::Win32::Foundation::{BOOL, COLORREF, HWND};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::System::Registry::{
    RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD,
};

use crate::model::state::{AccentPreset, ThemeMode};

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub bg_canvas: D2D1_COLOR_F,
    pub bg_surface: D2D1_COLOR_F,
    pub bg_elevated: D2D1_COLOR_F,
    pub bg_hover: D2D1_COLOR_F,
    pub border_subtle: D2D1_COLOR_F,
    pub border_strong: D2D1_COLOR_F,
    pub text_primary: D2D1_COLOR_F,
    pub text_secondary: D2D1_COLOR_F,
    pub text_on_accent: D2D1_COLOR_F,
    pub accent: D2D1_COLOR_F,
    pub accent_soft: D2D1_COLOR_F,
    pub accent_hover: D2D1_COLOR_F,
    pub status_success: D2D1_COLOR_F,
    pub status_danger: D2D1_COLOR_F,
    pub status_danger_soft: D2D1_COLOR_F,
    pub border_colorref: COLORREF,
    pub accent_rgb: u32,
}

pub const fn rgba(hex: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((hex >> 16) & 0xFF) as f32 / 255.0,
        g: ((hex >> 8) & 0xFF) as f32 / 255.0,
        b: (hex & 0xFF) as f32 / 255.0,
        a,
    }
}

pub fn rgb_to_colorref(hex: u32) -> COLORREF {
    let r = (hex >> 16) & 0xFF;
    let g = (hex >> 8) & 0xFF;
    let b = hex & 0xFF;
    COLORREF((b << 16) | (g << 8) | r)
}

pub fn system_prefers_dark() -> bool {
    let mut val: u32 = 1;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let res = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut val as *mut u32).cast()),
            Some(&mut size),
        )
    };
    if res.is_ok() {
        val == 0
    } else {
        false
    }
}

pub fn resolve_palette(mode: ThemeMode, accent: AccentPreset) -> ThemePalette {
    let is_dark = match mode {
        ThemeMode::System => system_prefers_dark(),
        ThemeMode::Light => false,
        ThemeMode::Dark => true,
    };
    let accent_rgb = if is_dark {
        accent.rgb_dark()
    } else {
        accent.rgb_light()
    };

    if is_dark {
        ThemePalette {
            is_dark: true,
            bg_canvas: rgba(0x16181D, 1.0),
            bg_surface: rgba(0x1F232B, 1.0),
            bg_elevated: rgba(0x282D38, 1.0),
            bg_hover: rgba(0x313746, 1.0),
            border_subtle: rgba(0x323846, 1.0),
            border_strong: rgba(0x475066, 1.0),
            text_primary: rgba(0xF2F4F8, 1.0),
            text_secondary: rgba(0x9CA6B8, 1.0),
            text_on_accent: rgba(0xFFFFFF, 1.0),
            accent: rgba(accent_rgb, 1.0),
            accent_soft: rgba(accent_rgb, 0.20),
            accent_hover: rgba(accent_rgb, 0.85),
            status_success: rgba(0x22C55E, 1.0),
            status_danger: rgba(0xEF4444, 1.0),
            status_danger_soft: rgba(0xEF4444, 0.18),
            border_colorref: rgb_to_colorref(0x363D4D),
            accent_rgb,
        }
    } else {
        ThemePalette {
            is_dark: false,
            bg_canvas: rgba(0xF3F5F9, 1.0),
            bg_surface: rgba(0xFFFFFF, 1.0),
            bg_elevated: rgba(0xE9EDF5, 1.0),
            bg_hover: rgba(0xDFE6F2, 1.0),
            border_subtle: rgba(0xDCE2EC, 1.0),
            border_strong: rgba(0xBCC6D8, 1.0),
            text_primary: rgba(0x111622, 1.0),
            text_secondary: rgba(0x5B6475, 1.0),
            text_on_accent: rgba(0xFFFFFF, 1.0),
            accent: rgba(accent_rgb, 1.0),
            accent_soft: rgba(accent_rgb, 0.14),
            accent_hover: rgba(accent_rgb, 0.88),
            status_success: rgba(0x16A34A, 1.0),
            status_danger: rgba(0xDC2626, 1.0),
            status_danger_soft: rgba(0xDC2626, 0.14),
            border_colorref: rgb_to_colorref(0xCBD3E1),
            accent_rgb,
        }
    }
}

/// Apply Windows 11 DWM rounded corners, dark/light titlebar, and subtle border color.
pub fn apply_window_dwm_theme(hwnd: HWND, palette: &ThemePalette, force_rounded: bool) {
    unsafe {
        let dark = BOOL::from(palette.is_dark);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const BOOL).cast(),
            std::mem::size_of::<BOOL>() as u32,
        );

        if force_rounded {
            let pref: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&pref as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
                std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
            );
            let border = palette.border_colorref;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                (&border as *const COLORREF).cast(),
                std::mem::size_of::<COLORREF>() as u32,
            );
        }
    }
}
