use windows::core::{w, Result, HSTRING};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_IGNORE, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_END_CLOSED, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1RenderTarget,
    ID2D1SolidColorBrush, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_NONE,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_REGULAR, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

use crate::model::i18n::Locale;
use crate::model::layout::{Layout, BPS_MAX};
use crate::ui::theme::{rgba, ThemePalette};

#[derive(Debug, Clone, Copy)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub const fn right(&self) -> f32 {
        self.x + self.w
    }

    pub const fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    pub const fn inset(&self, pad: f32) -> Self {
        Self {
            x: self.x + pad,
            y: self.y + pad,
            w: if self.w > pad * 2.0 {
                self.w - pad * 2.0
            } else {
                0.0
            },
            h: if self.h > pad * 2.0 {
                self.h - pad * 2.0
            } else {
                0.0
            },
        }
    }

    pub const fn to_d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.x,
            top: self.y,
            right: self.x + self.w,
            bottom: self.y + self.h,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorKind {
    Arrow,
    Hand,
    SizeWE,
    SizeNS,
    IBeam,
}

#[derive(Debug, Clone)]
pub struct HitRegion<A> {
    pub rect: RectF,
    pub action: A,
    pub cursor: CursorKind,
}

pub struct TextStyles {
    pub title: IDWriteTextFormat,
    pub heading: IDWriteTextFormat,
    pub body: IDWriteTextFormat,
    pub body_bold: IDWriteTextFormat,
    pub caption: IDWriteTextFormat,
    pub micro: IDWriteTextFormat,
    pub badge_lg: IDWriteTextFormat,
}

impl TextStyles {
    fn new(dwrite: &IDWriteFactory, locale: Locale) -> Result<Self> {
        let language_tag = HSTRING::from(locale.tag());
        let font_family = match locale {
            Locale::EnUs => w!("Segoe UI"),
            Locale::ZhCn => w!("Microsoft YaHei UI"),
        };
        unsafe {
            let make_fmt = |size: f32, weight: DWRITE_FONT_WEIGHT| -> Result<IDWriteTextFormat> {
                let fmt = dwrite.CreateTextFormat(
                    font_family,
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    &language_tag,
                )?;
                fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                if let Ok(sign) = dwrite.CreateEllipsisTrimmingSign(&fmt) {
                    let trim = DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        delimiter: 0,
                        delimiterCount: 0,
                    };
                    let _ = fmt.SetTrimming(&trim, Some(&sign));
                }
                Ok(fmt)
            };

            Ok(Self {
                title: make_fmt(17.0, DWRITE_FONT_WEIGHT_BOLD)?,
                heading: make_fmt(14.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
                body: make_fmt(12.5, DWRITE_FONT_WEIGHT_REGULAR)?,
                body_bold: make_fmt(12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
                caption: make_fmt(11.0, DWRITE_FONT_WEIGHT_REGULAR)?,
                micro: make_fmt(10.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
                badge_lg: make_fmt(20.0, DWRITE_FONT_WEIGHT_BOLD)?,
            })
        }
    }
}

pub struct D2dContext {
    pub factory: ID2D1Factory,
    dwrite: IDWriteFactory,
    locale: Locale,
    pub fonts: TextStyles,
}

impl D2dContext {
    pub fn new(locale: Locale) -> Result<Self> {
        let factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let dwrite = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let fonts = TextStyles::new(&dwrite, locale)?;
        Ok(Self {
            factory,
            dwrite,
            locale,
            fonts,
        })
    }

    pub fn set_locale(&mut self, locale: Locale) -> Result<()> {
        if self.locale != locale {
            self.fonts = TextStyles::new(&self.dwrite, locale)?;
            self.locale = locale;
        }
        Ok(())
    }

    pub fn create_hwnd_target(&self, hwnd: HWND, dpi: u32) -> Result<ID2D1HwndRenderTarget> {
        unsafe {
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let width = (rc.right - rc.left).max(1) as u32;
            let height = (rc.bottom - rc.top).max(1) as u32;

            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: dpi as f32,
                dpiY: dpi as f32,
                ..Default::default()
            };
            let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd,
                pixelSize: D2D_SIZE_U { width, height },
                presentOptions: D2D1_PRESENT_OPTIONS_NONE,
            };
            self.factory.CreateHwndRenderTarget(&rt_props, &hwnd_props)
        }
    }

    pub fn create_dc_target(&self, dpi: u32) -> Result<ID2D1DCRenderTarget> {
        unsafe {
            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: dpi as f32,
                dpiY: dpi as f32,
                ..Default::default()
            };
            self.factory.CreateDCRenderTarget(&rt_props)
        }
    }
}

/// Immediate-mode Direct2D drawing helper for crisp custom widgets.
pub struct Painter<'a> {
    pub rt: &'a ID2D1RenderTarget,
    pub d2d: &'a D2dContext,
    pub palette: &'a ThemePalette,
}

impl<'a> Painter<'a> {
    pub fn brush(&self, color: D2D1_COLOR_F) -> Result<ID2D1SolidColorBrush> {
        unsafe { self.rt.CreateSolidColorBrush(&color, None) }
    }

    pub fn fill_round_rect(&self, rect: RectF, radius: f32, color: D2D1_COLOR_F) {
        if let Ok(b) = self.brush(color) {
            unsafe {
                let rr = D2D1_ROUNDED_RECT {
                    rect: rect.to_d2d(),
                    radiusX: radius,
                    radiusY: radius,
                };
                self.rt.FillRoundedRectangle(&rr, &b);
            }
        }
    }

    pub fn stroke_round_rect(&self, rect: RectF, radius: f32, color: D2D1_COLOR_F, width: f32) {
        if let Ok(b) = self.brush(color) {
            unsafe {
                let rr = D2D1_ROUNDED_RECT {
                    rect: rect.to_d2d(),
                    radiusX: radius,
                    radiusY: radius,
                };
                self.rt.DrawRoundedRectangle(&rr, &b, width, None);
            }
        }
    }

    pub fn fill_rect(&self, rect: RectF, color: D2D1_COLOR_F) {
        if let Ok(b) = self.brush(color) {
            unsafe {
                self.rt.FillRectangle(&rect.to_d2d(), &b);
            }
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, color: D2D1_COLOR_F) {
        if let Ok(b) = self.brush(color) {
            unsafe {
                let e = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: r,
                    radiusY: r,
                };
                self.rt.FillEllipse(&e, &b);
            }
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, r: f32, color: D2D1_COLOR_F, width: f32) {
        if let Ok(b) = self.brush(color) {
            unsafe {
                let e = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: r,
                    radiusY: r,
                };
                self.rt.DrawEllipse(&e, &b, width, None);
            }
        }
    }

    pub fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, color: D2D1_COLOR_F, width: f32) {
        if let Ok(b) = self.brush(color) {
            unsafe {
                self.rt.DrawLine(
                    D2D_POINT_2F { x: x1, y: y1 },
                    D2D_POINT_2F { x: x2, y: y2 },
                    &b,
                    width,
                    None,
                );
            }
        }
    }

    pub fn draw_text(
        &self,
        text: &str,
        rect: RectF,
        fmt: &IDWriteTextFormat,
        color: D2D1_COLOR_F,
        h_align: DWRITE_TEXT_ALIGNMENT,
        v_align: DWRITE_PARAGRAPH_ALIGNMENT,
    ) {
        if let Ok(b) = self.brush(color) {
            let wide: Vec<u16> = HSTRING::from(text).as_wide().to_vec();
            unsafe {
                let _ = fmt.SetTextAlignment(h_align);
                let _ = fmt.SetParagraphAlignment(v_align);
                self.rt.DrawText(
                    &wide,
                    fmt,
                    &rect.to_d2d(),
                    &b,
                    windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
                );
            }
        }
    }

    pub fn draw_card(&self, rect: RectF) {
        self.fill_round_rect(rect, 10.0, self.palette.bg_surface);
        self.stroke_round_rect(rect, 10.0, self.palette.border_subtle, 1.0);
    }

    pub fn draw_button(
        &self,
        rect: RectF,
        label: &str,
        primary: bool,
        danger: bool,
        hovered: bool,
        disabled: bool,
    ) {
        let (bg, border, fg) = if disabled {
            (
                self.palette.bg_elevated,
                self.palette.border_subtle,
                self.palette.text_secondary,
            )
        } else if primary {
            let bg = if hovered {
                self.palette.accent_hover
            } else {
                self.palette.accent
            };
            (bg, bg, self.palette.text_on_accent)
        } else if danger {
            let bg = if hovered {
                self.palette.status_danger
            } else {
                self.palette.status_danger_soft
            };
            let fg = if hovered {
                self.palette.text_on_accent
            } else {
                self.palette.status_danger
            };
            (bg, self.palette.status_danger, fg)
        } else {
            let bg = if hovered {
                self.palette.bg_hover
            } else {
                self.palette.bg_elevated
            };
            (bg, self.palette.border_subtle, self.palette.text_primary)
        };

        self.fill_round_rect(rect, 7.0, bg);
        if !primary {
            self.stroke_round_rect(rect, 7.0, border, 1.0);
        }
        self.draw_text(
            label,
            rect.inset(2.0),
            &self.d2d.fonts.body_bold,
            fg,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        );
    }

    pub fn draw_pill(&self, rect: RectF, label: &str, active: bool, hovered: bool) {
        let (bg, border, fg) = if active {
            (
                self.palette.accent_soft,
                self.palette.accent,
                self.palette.accent,
            )
        } else if hovered {
            (
                self.palette.bg_hover,
                self.palette.border_strong,
                self.palette.text_primary,
            )
        } else {
            (
                self.palette.bg_elevated,
                self.palette.border_subtle,
                self.palette.text_secondary,
            )
        };

        self.fill_round_rect(rect, 7.0, bg);
        self.stroke_round_rect(rect, 7.0, border, if active { 1.3 } else { 1.0 });
        self.draw_text(
            label,
            RectF::new(rect.x + 6.0, rect.y, (rect.w - 12.0).max(0.0), rect.h),
            if active {
                &self.d2d.fonts.body_bold
            } else {
                &self.d2d.fonts.body
            },
            fg,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        );
    }

    fn draw_icon_button_frame(&self, rect: RectF, selected: bool, hovered: bool) -> D2D1_COLOR_F {
        let (bg, border, fg) = if selected {
            (
                self.palette.accent_soft,
                self.palette.accent,
                self.palette.accent,
            )
        } else if hovered {
            (
                self.palette.bg_hover,
                self.palette.border_strong,
                self.palette.text_primary,
            )
        } else {
            (
                self.palette.bg_elevated,
                self.palette.border_subtle,
                self.palette.text_secondary,
            )
        };
        self.fill_round_rect(rect, 7.0, bg);
        self.stroke_round_rect(rect, 7.0, border, if selected { 1.3 } else { 1.0 });
        fg
    }

    fn draw_icon_shape(&self, points: &[D2D_POINT_2F], brush: &ID2D1SolidColorBrush, filled: bool) {
        let Some((&first, rest)) = points.split_first() else {
            return;
        };
        unsafe {
            let Ok(shape) = self.d2d.factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = shape.Open() else { return };
            sink.BeginFigure(first, D2D1_FIGURE_BEGIN_FILLED);
            sink.AddLines(rest);
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            if sink.Close().is_err() {
                return;
            }
            if filled {
                self.rt.FillGeometry(&shape, brush, None);
            }
            self.rt.DrawGeometry(&shape, brush, 1.4, None);
        }
    }

    pub fn draw_pin_button(&self, rect: RectF, pinned: bool, hovered: bool) {
        let fg = self.draw_icon_button_frame(rect, pinned, hovered);
        let Ok(brush) = self.brush(fg) else { return };
        let cx = rect.x + rect.w / 2.0;
        let cy = rect.y + rect.h / 2.0;
        let diagonal = std::f32::consts::FRAC_1_SQRT_2;
        let (cos, sin) = if pinned {
            (1.0, 0.0)
        } else {
            (diagonal, diagonal)
        };
        let point = |x: f32, y: f32| D2D_POINT_2F {
            x: cx + x * cos - y * sin,
            y: cy + x * sin + y * cos,
        };

        self.draw_icon_shape(
            &[
                point(-4.5, -7.0),
                point(4.5, -7.0),
                point(2.5, -4.5),
                point(2.5, -1.5),
                point(5.0, 1.0),
                point(5.0, 2.0),
                point(-5.0, 2.0),
                point(-5.0, 1.0),
                point(-2.5, -1.5),
                point(-2.5, -4.5),
            ],
            &brush,
            pinned,
        );
        unsafe {
            self.rt.DrawLine(point(0.0, 2.0), point(0.0, 8.0), &brush, 1.6, None);
        }
    }

    pub fn draw_settings_button(&self, rect: RectF, hovered: bool) {
        const TEETH: usize = 6;
        // Angular offsets as fractions of one tooth's span, paired with radii in DIPs.
        const TOOTH: [(f32, f32); 5] = [
            (-0.5, 5.6),
            (-0.29, 5.6),
            (-0.18, 7.3),
            (0.18, 7.3),
            (0.29, 5.6),
        ];
        let fg = self.draw_icon_button_frame(rect, false, hovered);
        let Ok(brush) = self.brush(fg) else { return };
        let cx = rect.x + rect.w / 2.0;
        let cy = rect.y + rect.h / 2.0;
        let span = std::f32::consts::TAU / TEETH as f32;
        let mut outline = [D2D_POINT_2F::default(); TEETH * TOOTH.len()];
        for (tooth, points) in outline.chunks_exact_mut(TOOTH.len()).enumerate() {
            for (point, (offset, radius)) in points.iter_mut().zip(TOOTH) {
                let angle = (tooth as f32 + offset) * span - std::f32::consts::FRAC_PI_2;
                let (sin, cos) = angle.sin_cos();
                *point = D2D_POINT_2F {
                    x: cx + radius * cos,
                    y: cy + radius * sin,
                };
            }
        }
        self.draw_icon_shape(&outline, &brush, false);
        self.stroke_circle(cx, cy, 2.2, fg, 1.4);
    }

    /// Fluent-style toggle switch (width ~40, height ~22).
    pub fn draw_switch(&self, rect: RectF, checked: bool, hovered: bool) {
        let r = rect.h / 2.0;
        let bg = if checked {
            if hovered {
                self.palette.accent_hover
            } else {
                self.palette.accent
            }
        } else if hovered {
            self.palette.bg_hover
        } else {
            self.palette.bg_elevated
        };
        self.fill_round_rect(rect, r, bg);
        if !checked {
            self.stroke_round_rect(rect, r, self.palette.border_strong, 1.2);
        }
        let knob_r = (rect.h - 6.0) / 2.0;
        let cx = if checked {
            rect.x + rect.w - r
        } else {
            rect.x + r
        };
        let cy = rect.y + r;
        let knob_col = if checked {
            self.palette.text_on_accent
        } else {
            self.palette.text_secondary
        };
        self.fill_circle(cx, cy, knob_r, knob_col);
    }

    /// Draw WindowWings brand mini-grid icon inside `rect`.
    pub fn draw_brand_mark(&self, rect: RectF, active: bool) {
        let col = if active {
            self.palette.accent
        } else {
            self.palette.text_secondary
        };
        let soft = if active {
            self.palette.accent_soft
        } else {
            self.palette.bg_elevated
        };
        self.fill_round_rect(rect, 6.0, soft);
        self.stroke_round_rect(rect, 6.0, col, 1.4);

        let inner = rect.inset(4.0);
        let gap = 2.0;
        let left_w = (inner.w - gap) * 0.44;
        let right_w = inner.w - gap - left_w;
        let top_h = (inner.h - gap) * 0.5;
        let bot_h = inner.h - gap - top_h;

        self.fill_round_rect(RectF::new(inner.x, inner.y, left_w, inner.h), 2.0, col);
        self.fill_round_rect(
            RectF::new(inner.x + left_w + gap, inner.y, right_w, top_h),
            2.0,
            rgba(self.palette.accent_rgb, if active { 0.65 } else { 0.45 }),
        );
        self.fill_round_rect(
            RectF::new(
                inner.x + left_w + gap,
                inner.y + top_h + gap,
                right_w,
                bot_h,
            ),
            2.0,
            rgba(self.palette.accent_rgb, if active { 0.40 } else { 0.30 }),
        );
    }

    /// Render a compact thumbnail of a layout inside `rect`.
    pub fn draw_layout_thumbnail(&self, rect: RectF, layout: &Layout, selected: bool) {
        self.fill_round_rect(rect, 4.0, self.palette.bg_canvas);
        self.stroke_round_rect(
            rect,
            4.0,
            if selected {
                self.palette.accent
            } else {
                self.palette.border_subtle
            },
            1.0,
        );
        let inner = rect.inset(3.0);
        for z in &layout.zones {
            let x = inner.x + inner.w * (z.left as f32 / BPS_MAX as f32);
            let y = inner.y + inner.h * (z.top as f32 / BPS_MAX as f32);
            let w = inner.w * (z.width_bps() as f32 / BPS_MAX as f32);
            let h = inner.h * (z.height_bps() as f32 / BPS_MAX as f32);
            let zr = RectF::new(x + 1.0, y + 1.0, (w - 2.0).max(1.0), (h - 2.0).max(1.0));
            self.fill_round_rect(
                zr,
                2.0,
                if selected {
                    self.palette.accent_soft
                } else {
                    self.palette.bg_elevated
                },
            );
            self.stroke_round_rect(
                zr,
                2.0,
                if selected {
                    self.palette.accent
                } else {
                    self.palette.border_strong
                },
                0.8,
            );
        }
    }

    pub fn draw_section_label(&self, text: &str, x: f32, y: f32, w: f32) {
        self.draw_text(
            text,
            RectF::new(x, y, w, 18.0),
            &self.d2d.fonts.caption,
            self.palette.text_secondary,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
        );
    }
}

pub fn text_align_left() -> DWRITE_TEXT_ALIGNMENT {
    DWRITE_TEXT_ALIGNMENT_LEADING
}
pub fn text_align_center() -> DWRITE_TEXT_ALIGNMENT {
    DWRITE_TEXT_ALIGNMENT_CENTER
}
pub fn text_align_right() -> DWRITE_TEXT_ALIGNMENT {
    DWRITE_TEXT_ALIGNMENT_TRAILING
}
pub fn para_align_center() -> DWRITE_PARAGRAPH_ALIGNMENT {
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER
}
