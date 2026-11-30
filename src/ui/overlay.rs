use std::collections::HashMap;
use std::sync::Once;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA,
    AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HDC,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassExW, SetWindowDisplayAffinity,
    ShowWindow, UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA,
    WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::model::i18n::Strings;
use crate::model::state::{AppState, MonitorInfo};
use crate::ui::d2d::{
    para_align_center, text_align_center, D2dContext, Painter, RectF,
};
use crate::ui::theme::{rgba, ThemePalette};

const OVERLAY_CLASS: PCWSTR = w!("WindowWingsOverlayWindow");
static REGISTER_OVERLAY: Once = Once::new();

pub struct OverlayManager {
    windows: HashMap<String, HWND>,
}

impl OverlayManager {
    pub fn new() -> Self {
        Self {
            windows: HashMap::new(),
        }
    }

    /// Synchronize desktop overlays across all monitors based on current AppState.
    pub fn sync(
        &mut self,
        state: &AppState,
        d2d: &D2dContext,
        palette: &ThemePalette,
        highlight: Option<&(String, usize)>,
    ) {
        for monitor in &state.monitors {
            let highlighted = highlight
                .filter(|(id, _)| id == &monitor.id)
                .map(|(_, index)| *index);
            let has_live_preview = state
                .live_preview_layout
                .as_ref()
                .map(|(mid, _)| mid == &monitor.id)
                .unwrap_or(false);
            let has_shared = state
                .shared_zones
                .iter()
                .any(|(mid, _)| mid == &monitor.id);
            let show_borders = (state.show_borders && monitor.enabled) || has_live_preview;
            let show_share_badges = has_shared && state.sharing.show_local_badge;

            if !show_borders && !show_share_badges && highlighted.is_none() {
                if let Some(&hwnd) = self.windows.get(&monitor.id) {
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    }
                }
                continue;
            }

            let hwnd = match self.windows.get(&monitor.id).copied() {
                Some(h) => h,
                None => match create_overlay_window() {
                    Some(h) => {
                        self.windows.insert(monitor.id.clone(), h);
                        h
                    }
                    None => continue,
                },
            };

            unsafe {
                let affinity = if state.sharing.exclude_overlay_from_capture {
                    WDA_EXCLUDEFROMCAPTURE
                } else {
                    WDA_NONE
                };
                let _ = SetWindowDisplayAffinity(hwnd, affinity);
            }

            render_monitor_overlay(
                hwnd,
                monitor,
                state,
                d2d,
                palette,
                show_borders,
                has_live_preview,
                highlighted,
            );
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }

        // Destroy overlays for monitors no longer connected
        let existing_keys: Vec<String> = self.windows.keys().cloned().collect();
        for key in existing_keys {
            if !state.monitors.iter().any(|m| m.id == key) {
                if let Some(hwnd) = self.windows.remove(&key) {
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                }
            }
        }
    }

    pub fn destroy_all(&mut self) {
        for (_, hwnd) in self.windows.drain() {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
    }
}

impl Drop for OverlayManager {
    fn drop(&mut self) {
        self.destroy_all();
    }
}

fn create_overlay_window() -> Option<HWND> {
    REGISTER_OVERLAY.call_once(|| unsafe {
        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(overlay_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: OVERLAY_CLASS,
            ..Default::default()
        };
        RegisterClassExW(&wc);
    });

    unsafe {
        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        let ex_style = WS_EX_LAYERED
            | WS_EX_TRANSPARENT
            | WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE
            | WS_EX_TOPMOST;
        CreateWindowExW(
            ex_style,
            OVERLAY_CLASS,
            w!("WindowWings Overlay"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            hinstance,
            None,
        )
        .ok()
    }
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn render_monitor_overlay(
    hwnd: HWND,
    monitor: &MonitorInfo,
    state: &AppState,
    d2d: &D2dContext,
    palette: &ThemePalette,
    show_borders: bool,
    is_live_preview: bool,
    highlight: Option<usize>,
) {
    let bounds = monitor.active_bounds();
    let width = bounds.width().max(1);
    let height = bounds.height().max(1);
    let scale = monitor.dpi as f32 / 96.0;
    let s = Strings::new(state.appearance.language);
    let layout = if highlight.is_some() {
        state.layout_by_id(&monitor.layout_id)
    } else {
        state.effective_layout_for_monitor(monitor)
    };

    unsafe {
        let mem_dc = CreateCompatibleDC(HDC::default());
        if mem_dc.is_invalid() {
            return;
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(dib) = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(mem_dc);
            return;
        };
        let old_obj = SelectObject(mem_dc, dib);

        if let Ok(dc_rt) = d2d.create_dc_target(monitor.dpi) {
            let bind_rect = RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            };
            if dc_rt.BindDC(mem_dc, &bind_rect).is_ok() {
                dc_rt.BeginDraw();
                let clear = D2D1_COLOR_F {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                };
                dc_rt.Clear(Some(&clear));

                let rt: windows::Win32::Graphics::Direct2D::ID2D1RenderTarget = dc_rt.clone().into();
                let p = Painter {
                    rt: &rt,
                    d2d,
                    palette,
                };

                let opacity = (state.appearance.border_opacity_pct as f32 / 100.0).clamp(0.15, 1.0);
                let stroke_w = state.appearance.border_width_px.clamp(1, 6) as f32;

                for (idx, zone) in layout.zones.iter().enumerate() {
                    let px = zone.project(bounds);
                    let rx = (px.left - bounds.left) as f32 / scale;
                    let ry = (px.top - bounds.top) as f32 / scale;
                    let rw = px.width() as f32 / scale;
                    let rh = px.height() as f32 / scale;
                    let zrect = RectF::new(rx + 4.0, ry + 4.0, (rw - 8.0).max(4.0), (rh - 8.0).max(4.0));
                    let is_shared = state.is_zone_shared(&monitor.id, idx);
                    if highlight == Some(idx) {
                        p.fill_round_rect(zrect, 10.0, rgba(palette.accent_rgb, 0.32));
                        p.stroke_round_rect(
                            zrect,
                            10.0,
                            rgba(palette.accent_rgb, 1.0),
                            stroke_w + 2.0,
                        );
                    }

                    if show_borders {
                        let fill_alpha = if is_live_preview { 0.14 } else { 0.07 } * opacity;
                        let border_col = if is_shared {
                            rgba(0xEF4444, opacity)
                        } else {
                            rgba(palette.accent_rgb, opacity)
                        };
                        let fill_col = if is_shared {
                            rgba(0xEF4444, fill_alpha)
                        } else {
                            rgba(palette.accent_rgb, fill_alpha)
                        };

                        p.fill_round_rect(zrect, 10.0, fill_col);
                        p.stroke_round_rect(zrect, 10.0, border_col, stroke_w);

                        if state.appearance.show_zone_numbers {
                            let badge_w = 112.0f32.min(zrect.w - 16.0).max(52.0);
                            let badge_h = 46.0;
                            let badge = RectF::new(
                                zrect.x + (zrect.w - badge_w) / 2.0,
                                zrect.y + (zrect.h - badge_h) / 2.0,
                                badge_w,
                                badge_h,
                            );
                            p.fill_round_rect(badge, 10.0, rgba(0x111622, 0.72 * opacity));
                            p.stroke_round_rect(badge, 10.0, border_col, 1.2);
                            p.draw_text(
                                &format!("{}", idx + 1),
                                RectF::new(badge.x, badge.y + 2.0, badge.w, 24.0),
                                &d2d.fonts.badge_lg,
                                rgba(0xFFFFFF, opacity),
                                text_align_center(),
                                para_align_center(),
                            );
                            p.draw_text(
                                &format!("{}×{}", px.width(), px.height()),
                                RectF::new(badge.x, badge.y + 25.0, badge.w, 18.0),
                                &d2d.fonts.caption,
                                rgba(0xCBD5E1, opacity),
                                text_align_center(),
                                para_align_center(),
                            );
                        }
                    }

                    // Local sharing indicator badge (always visible when sharing, excluded from capture)
                    if is_shared && state.sharing.show_local_badge {
                        if !show_borders {
                            p.stroke_round_rect(zrect, 10.0, rgba(0xEF4444, 0.72), 2.0);
                        }
                        let tag = RectF::new(zrect.x + 12.0, zrect.y + 12.0, 124.0, 26.0);
                        p.fill_round_rect(tag, 13.0, rgba(0xDC2626, 0.92));
                        p.fill_circle(tag.x + 14.0, tag.y + 13.0, 4.0, rgba(0xFFFFFF, 1.0));
                        p.draw_text(
                            &format!("{} · {} {}", s.sharing_badge(), s.pick("区域", "Z"), idx + 1),
                            RectF::new(tag.x + 22.0, tag.y, tag.w - 28.0, tag.h),
                            &d2d.fonts.micro,
                            rgba(0xFFFFFF, 1.0),
                            text_align_center(),
                            para_align_center(),
                        );
                    }
                }

                let _ = dc_rt.EndDraw(None, None);
            }
        }

        let dst_pt = POINT {
            x: bounds.left,
            y: bounds.top,
        };
        let src_pt = POINT { x: 0, y: 0 };
        let size = SIZE {
            cx: width,
            cy: height,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };

        let _ = UpdateLayeredWindow(
            hwnd,
            HDC::default(),
            Some(&dst_pt),
            Some(&size),
            mem_dc,
            Some(&src_pt),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );

        SelectObject(mem_dc, old_obj);
        let _ = DeleteObject(dib);
        let _ = DeleteDC(mem_dc);
    }
}
