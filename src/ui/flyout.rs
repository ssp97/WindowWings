use crate::model::layout::BPS_MAX;
use crate::model::state::{AppState, HotkeyAction};
use crate::ui::d2d::{
    para_align_center, text_align_center, text_align_left, text_align_right, CursorKind,
    D2dContext, HitRegion, Painter, RectF,
};
use crate::ui::theme::{rgba, ThemePalette};

pub const FLYOUT_WIDTH_DIP: f32 = 396.0;
pub const FLYOUT_HEIGHT_DIP: f32 = 576.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlyoutAction {
    ToggleMasterActive,
    TogglePin,
    OpenSettings,
    OpenEditor,
    SelectMonitor(usize),
    SelectLayout(String),
    ToggleMonitorEnabled,
    ToggleBorders,
    ToggleCoverTaskbar,
    ToggleShareZone(usize),
    StopAllSharing,
    ExitApp,
}

pub struct FlyoutView {
    pub hits: Vec<HitRegion<FlyoutAction>>,
    pub hovered: Option<FlyoutAction>,
}

impl FlyoutView {
    pub fn new() -> Self {
        Self {
            hits: Vec::new(),
            hovered: None,
        }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<(FlyoutAction, CursorKind)> {
        // Iterate in reverse so top-most elements win
        for h in self.hits.iter().rev() {
            if h.rect.contains(x, y) {
                return Some((h.action.clone(), h.cursor));
            }
        }
        None
    }

    pub fn render(
        &mut self,
        p: &Painter,
        state: &AppState,
        width: f32,
        height: f32,
    ) {
        self.hits.clear();
        let s = state.strings();
        let pad = 14.0;
        let inner_w = width - pad * 2.0;

        // Background
        p.fill_rect(RectF::new(0.0, 0.0, width, height), p.palette.bg_canvas);

        let is_hovered = |act: &FlyoutAction| self.hovered.as_ref() == Some(act);

        // ============================================================
        // 1. Header & Master Toggle
        // ============================================================
        let mut y = 14.0;
        p.draw_brand_mark(RectF::new(pad, y + 1.0, 32.0, 32.0), state.active);

        p.draw_text(
            crate::APP_NAME,
            RectF::new(pad + 42.0, y - 1.0, 140.0, 20.0),
            &p.d2d.fonts.heading,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );

        // Status subtitle with colored dot
        let status_col = if !state.shared_zones.is_empty() {
            p.palette.status_danger
        } else if state.active {
            p.palette.status_success
        } else {
            p.palette.text_secondary
        };
        let status_text = if !state.shared_zones.is_empty() {
            s.format(
                "flyout-sharing-status",
                [("count", state.shared_zones.len().into())],
            )
        } else if state.active {
            let zcount = state
                .layout_by_id(&state.selected_monitor().layout_id)
                .zones
                .len();
            s.format("flyout-active-status", [("count", zcount.into())])
        } else {
            s.text("status-paused")
        };
        p.fill_circle(pad + 46.0, y + 26.0, 3.5, status_col);
        p.draw_text(
            &status_text,
            RectF::new(pad + 54.0, y + 18.0, 150.0, 16.0),
            &p.d2d.fonts.caption,
            p.palette.text_secondary,
            text_align_left(),
            para_align_center(),
        );

        // Right-side header controls: Master Switch + Pin + Settings
        let settings_rect = RectF::new(width - pad - 30.0, y + 2.0, 30.0, 30.0);
        let pin_rect = RectF::new(settings_rect.x - 36.0, settings_rect.y, 30.0, 30.0);
        let switch_rect = RectF::new(pin_rect.x - 50.0, y + 6.0, 42.0, 22.0);

        p.draw_switch(
            switch_rect,
            state.active,
            is_hovered(&FlyoutAction::ToggleMasterActive),
        );
        self.hits.push(HitRegion {
            rect: switch_rect,
            action: FlyoutAction::ToggleMasterActive,
            cursor: CursorKind::Hand,
        });

        p.draw_pin_button(
            pin_rect,
            state.flyout_pinned,
            is_hovered(&FlyoutAction::TogglePin),
        );
        self.hits.push(HitRegion {
            rect: pin_rect,
            action: FlyoutAction::TogglePin,
            cursor: CursorKind::Hand,
        });

        p.draw_settings_button(settings_rect, is_hovered(&FlyoutAction::OpenSettings));
        self.hits.push(HitRegion {
            rect: settings_rect,
            action: FlyoutAction::OpenSettings,
            cursor: CursorKind::Hand,
        });

        y += 44.0;

        // ============================================================
        // 2. Monitor Selector Strip
        // ============================================================
        let mon_card = RectF::new(pad, y, inner_w, 42.0);
        p.draw_card(mon_card);

        let mon_count = state.monitors.len().max(1);
        let chip_gap = 6.0;
        let chip_w = (mon_card.w - 12.0 - chip_gap * (mon_count - 1) as f32) / mon_count as f32;
        for (idx, mon) in state.monitors.iter().enumerate() {
            let cx = mon_card.x + 6.0 + idx as f32 * (chip_w + chip_gap);
            let cr = RectF::new(cx, mon_card.y + 5.0, chip_w, 32.0);
            let selected = idx == state.selected_monitor_idx;
            let hovered = is_hovered(&FlyoutAction::SelectMonitor(idx));

            let bg = if selected {
                p.palette.accent_soft
            } else if hovered {
                p.palette.bg_hover
            } else {
                p.palette.bg_surface
            };
            p.fill_round_rect(cr, 7.0, bg);
            if selected {
                p.stroke_round_rect(cr, 7.0, p.palette.accent, 1.2);
            }

            let dot_col = if mon.enabled {
                p.palette.status_success
            } else {
                p.palette.text_secondary
            };
            p.fill_circle(cr.x + 11.0, cr.y + 16.0, 3.5, dot_col);

            let name = mon.display_name(s);
            let label = if mon_count == 1 {
                let name = if mon.is_primary {
                    s.format("display-primary", [("name", name.into())])
                } else {
                    name
                };
                s.format(
                    "display-summary",
                    [
                        ("name", name.into()),
                        ("resolution", mon.resolution_label(s).into()),
                    ],
                )
            } else if mon.is_primary {
                s.format("display-primary-short", [("name", name.into())])
            } else {
                name
            };
            p.draw_text(
                &label,
                RectF::new(cr.x + 20.0, cr.y, (cr.w - 24.0).max(0.0), cr.h),
                if selected {
                    &p.d2d.fonts.body_bold
                } else {
                    &p.d2d.fonts.body
                },
                if selected {
                    p.palette.accent
                } else {
                    p.palette.text_primary
                },
                text_align_left(),
                para_align_center(),
            );

            self.hits.push(HitRegion {
                rect: cr,
                action: FlyoutAction::SelectMonitor(idx),
                cursor: CursorKind::Hand,
            });
        }

        y += 52.0;

        // ============================================================
        // 3. Interactive Layout Preview Card
        // ============================================================
        let monitor = state.selected_monitor();
        let layout = state.layout_by_id(&monitor.layout_id);
        let bounds = monitor.active_bounds();

        let preview_card = RectF::new(pad, y, inner_w, 174.0);
        p.draw_card(preview_card);

        // Card header row
        p.draw_text(
            &s.format("flyout-layout", [("name", layout.display_name(s).into())]),
            RectF::new(preview_card.x + 12.0, preview_card.y + 8.0, 220.0, 20.0),
            &p.d2d.fonts.body_bold,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );
        p.draw_text(
            &s.pixel_size(bounds.width(), bounds.height()),
            RectF::new(
                preview_card.right() - 120.0,
                preview_card.y + 8.0,
                108.0,
                20.0,
            ),
            &p.d2d.fonts.caption,
            p.palette.text_secondary,
            text_align_right(),
            para_align_center(),
        );

        // Aspect-fit monitor canvas inside preview card
        let max_canvas = RectF::new(
            preview_card.x + 14.0,
            preview_card.y + 34.0,
            preview_card.w - 28.0,
            126.0,
        );
        let aspect = (bounds.width().max(1) as f32) / (bounds.height().max(1) as f32);
        let (cw, ch) = if max_canvas.w / max_canvas.h > aspect {
            (max_canvas.h * aspect, max_canvas.h)
        } else {
            (max_canvas.w, max_canvas.w / aspect)
        };
        let canvas = RectF::new(
            max_canvas.x + (max_canvas.w - cw) / 2.0,
            max_canvas.y + (max_canvas.h - ch) / 2.0,
            cw,
            ch,
        );

        p.fill_round_rect(canvas, 6.0, p.palette.bg_canvas);
        p.stroke_round_rect(canvas, 6.0, p.palette.border_strong, 1.2);

        let inner_c = canvas.inset(3.0);
        for (zi, zone) in layout.zones.iter().enumerate() {
            let zx = inner_c.x + inner_c.w * (zone.left as f32 / BPS_MAX as f32);
            let zy = inner_c.y + inner_c.h * (zone.top as f32 / BPS_MAX as f32);
            let zw = inner_c.w * (zone.width_bps() as f32 / BPS_MAX as f32);
            let zh = inner_c.h * (zone.height_bps() as f32 / BPS_MAX as f32);
            let zr = RectF::new(zx + 2.0, zy + 2.0, (zw - 4.0).max(4.0), (zh - 4.0).max(4.0));

            let shared = state.is_zone_shared(&monitor.id, zi);
            let hovered = is_hovered(&FlyoutAction::ToggleShareZone(zi));

            let (fill, stroke) = if shared {
                (p.palette.status_danger_soft, p.palette.status_danger)
            } else if hovered {
                (rgba(p.palette.accent_rgb, 0.28), p.palette.accent)
            } else if monitor.enabled && state.active {
                (p.palette.accent_soft, rgba(p.palette.accent_rgb, 0.7))
            } else {
                (p.palette.bg_elevated, p.palette.border_subtle)
            };

            p.fill_round_rect(zr, 5.0, fill);
            p.stroke_round_rect(zr, 5.0, stroke, if shared || hovered { 1.6 } else { 1.0 });

            // Zone number & percentage
            let pct_w = (zone.width_bps() as f32 / 100.0).round() as i32;
            let pct_h = (zone.height_bps() as f32 / 100.0).round() as i32;
            p.draw_text(
                &format!("{}", zi + 1),
                RectF::new(zr.x, zr.y + (zr.h / 2.0) - 16.0, zr.w, 20.0),
                &p.d2d.fonts.heading,
                if shared {
                    p.palette.status_danger
                } else {
                    p.palette.text_primary
                },
                text_align_center(),
                para_align_center(),
            );
            if zr.w > 34.0 && zr.h > 40.0 {
                let dim = if pct_h == 100 {
                    s.format("percentage", [("value", pct_w.into())])
                } else {
                    s.format(
                        "relative-size-compact",
                        [("width", pct_w.into()), ("height", pct_h.into())],
                    )
                };
                p.draw_text(
                    &dim,
                    RectF::new(zr.x, zr.y + (zr.h / 2.0) + 2.0, zr.w, 16.0),
                    &p.d2d.fonts.micro,
                    p.palette.text_secondary,
                    text_align_center(),
                    para_align_center(),
                );
            }

            if shared && zr.w > 38.0 {
                let live = RectF::new(zr.x + 4.0, zr.y + 4.0, 34.0, 14.0);
                p.fill_round_rect(live, 7.0, p.palette.status_danger);
                p.draw_text(
                    &s.text("sharing-badge"),
                    live,
                    &p.d2d.fonts.micro,
                    p.palette.text_on_accent,
                    text_align_center(),
                    para_align_center(),
                );
            }

            self.hits.push(HitRegion {
                rect: zr,
                action: FlyoutAction::ToggleShareZone(zi),
                cursor: CursorKind::Hand,
            });
        }

        y += 184.0;

        // ============================================================
        // 4. Layout Switcher Pills (up to 4 per row, max 2 rows shown)
        // ============================================================
        let cols = 4usize;
        let pill_gap = 6.0;
        let pill_w = (inner_w - pill_gap * (cols - 1) as f32) / cols as f32;
        let pill_h = 30.0;
        let visible_layouts = state.layouts.len().min(8);
        let rows = (visible_layouts + cols - 1) / cols;

        for (i, lay) in state.layouts.iter().take(8).enumerate() {
            let r = i / cols;
            let c = i % cols;
            let pr = RectF::new(
                pad + c as f32 * (pill_w + pill_gap),
                y + r as f32 * (pill_h + 6.0),
                pill_w,
                pill_h,
            );
            let active = monitor.layout_id == lay.id;
            let act = FlyoutAction::SelectLayout(lay.id.clone());
            p.draw_pill(pr, &lay.display_name(s), active, is_hovered(&act));
            self.hits.push(HitRegion {
                rect: pr,
                action: act,
                cursor: CursorKind::Hand,
            });
        }

        y += rows as f32 * (pill_h + 6.0) + 4.0;

        // ============================================================
        // 5. Quick Toggles Row (3 compact toggle cards)
        // ============================================================
        let t_gap = 8.0;
        let t_w = (inner_w - t_gap * 2.0) / 3.0;
        let t_h = 52.0;

        let toggles = [
            (
                &s.text("monitor-enabled"),
                monitor.enabled,
                FlyoutAction::ToggleMonitorEnabled,
            ),
            (
                &s.text("show-borders"),
                state.show_borders,
                FlyoutAction::ToggleBorders,
            ),
            (
                &s.text("cover-taskbar"),
                monitor.cover_taskbar,
                FlyoutAction::ToggleCoverTaskbar,
            ),
        ];

        for (idx, (label, checked, act)) in toggles.into_iter().enumerate() {
            let tr = RectF::new(pad + idx as f32 * (t_w + t_gap), y, t_w, t_h);
            let hovered = is_hovered(&act);
            let bg = if checked {
                p.palette.accent_soft
            } else if hovered {
                p.palette.bg_hover
            } else {
                p.palette.bg_surface
            };
            let border = if checked {
                p.palette.accent
            } else {
                p.palette.border_subtle
            };
            p.fill_round_rect(tr, 9.0, bg);
            p.stroke_round_rect(tr, 9.0, border, if checked { 1.3 } else { 1.0 });

            // Status indicator dot + state text
            p.fill_circle(
                tr.x + 12.0,
                tr.y + 15.0,
                3.5,
                if checked {
                    p.palette.accent
                } else {
                    p.palette.border_strong
                },
            );
            p.draw_text(
                &s.text(if checked { "toggle-on" } else { "toggle-off" }),
                RectF::new(tr.x + 20.0, tr.y + 6.0, tr.w - 28.0, 18.0),
                &p.d2d.fonts.micro,
                if checked {
                    p.palette.accent
                } else {
                    p.palette.text_secondary
                },
                text_align_left(),
                para_align_center(),
            );
            p.draw_text(
                label,
                RectF::new(tr.x + 8.0, tr.y + 26.0, tr.w - 16.0, 20.0),
                &p.d2d.fonts.body_bold,
                p.palette.text_primary,
                text_align_left(),
                para_align_center(),
            );

            self.hits.push(HitRegion {
                rect: tr,
                action: act,
                cursor: CursorKind::Hand,
            });
        }

        y += t_h + 12.0;

        // ============================================================
        // 6. Region Sharing Quick Strip
        // ============================================================
        let share_card = RectF::new(pad, y, inner_w, 74.0);
        p.draw_card(share_card);

        p.draw_text(
            &s.text(if state.sharing_error {
                "flyout-sharing-failed"
            } else {
                "sharing-section"
            }),
            RectF::new(share_card.x + 12.0, share_card.y + 7.0, 260.0, 18.0),
            &p.d2d.fonts.caption,
            if state.sharing_error {
                p.palette.status_danger
            } else {
                p.palette.text_secondary
            },
            text_align_left(),
            para_align_center(),
        );

        if !state.shared_zones.is_empty() {
            let stop_rect = RectF::new(share_card.right() - 78.0, share_card.y + 5.0, 68.0, 22.0);
            p.draw_button(
                stop_rect,
                &s.text("stop-all"),
                false,
                true,
                is_hovered(&FlyoutAction::StopAllSharing),
                false,
            );
            self.hits.push(HitRegion {
                rect: stop_rect,
                action: FlyoutAction::StopAllSharing,
                cursor: CursorKind::Hand,
            });
        }

        let quick_zones = layout.zones.len().min(3);
        let zgap = 8.0;
        let zw = (share_card.w - 24.0 - zgap * (quick_zones.saturating_sub(1)) as f32)
            / quick_zones.max(1) as f32;
        for zi in 0..quick_zones {
            let zr = RectF::new(
                share_card.x + 12.0 + zi as f32 * (zw + zgap),
                share_card.y + 32.0,
                zw,
                32.0,
            );
            let shared = state.is_zone_shared(&monitor.id, zi);
            let act = FlyoutAction::ToggleShareZone(zi);
            let hovered = is_hovered(&act);

            let (bg, border, fg) = if shared {
                (
                    p.palette.status_danger,
                    p.palette.status_danger,
                    p.palette.text_on_accent,
                )
            } else if hovered {
                (
                    p.palette.bg_hover,
                    p.palette.border_strong,
                    p.palette.text_primary,
                )
            } else {
                (
                    p.palette.bg_elevated,
                    p.palette.border_subtle,
                    p.palette.text_primary,
                )
            };
            p.fill_round_rect(zr, 7.0, bg);
            p.stroke_round_rect(zr, 7.0, border, 1.0);

            let label = if shared {
                s.format("flyout-shared-zone", [("number", (zi + 1).into())])
            } else {
                s.format("zone-number", [("number", (zi + 1).into())])
            };
            let shortcut = (!shared)
                .then(|| state.hotkey_label(HotkeyAction::SHARE[zi]))
                .flatten();
            p.draw_text(
                &label,
                if shortcut.is_some() {
                    RectF::new(zr.x, zr.y + 1.0, zr.w, 16.0)
                } else {
                    zr.inset(3.0)
                },
                &p.d2d.fonts.caption,
                fg,
                text_align_center(),
                para_align_center(),
            );
            if let Some(shortcut) = shortcut {
                p.draw_text(
                    &shortcut,
                    RectF::new(zr.x, zr.y + 17.0, zr.w, 12.0),
                    &p.d2d.fonts.micro,
                    fg,
                    text_align_center(),
                    para_align_center(),
                );
            }

            self.hits.push(HitRegion {
                rect: zr,
                action: act,
                cursor: CursorKind::Hand,
            });
        }

        // ============================================================
        // 7. Footer Action Bar (pinned near bottom)
        // ============================================================
        let footer_y = height - 46.0;
        p.draw_line(
            pad,
            footer_y - 8.0,
            width - pad,
            footer_y - 8.0,
            p.palette.border_subtle,
            1.0,
        );

        let edit_btn = RectF::new(pad, footer_y, 118.0, 32.0);
        let set_btn = RectF::new(edit_btn.right() + 8.0, footer_y, 82.0, 32.0);
        let exit_btn = RectF::new(width - pad - 66.0, footer_y, 66.0, 32.0);

        p.draw_button(
            edit_btn,
            &s.text("edit-layout"),
            true,
            false,
            is_hovered(&FlyoutAction::OpenEditor),
            false,
        );
        self.hits.push(HitRegion {
            rect: edit_btn,
            action: FlyoutAction::OpenEditor,
            cursor: CursorKind::Hand,
        });

        p.draw_button(
            set_btn,
            &s.text("settings"),
            false,
            false,
            is_hovered(&FlyoutAction::OpenSettings),
            false,
        );
        self.hits.push(HitRegion {
            rect: set_btn,
            action: FlyoutAction::OpenSettings,
            cursor: CursorKind::Hand,
        });

        p.draw_button(
            exit_btn,
            &s.text("exit"),
            false,
            true,
            is_hovered(&FlyoutAction::ExitApp),
            false,
        );
        self.hits.push(HitRegion {
            rect: exit_btn,
            action: FlyoutAction::ExitApp,
            cursor: CursorKind::Hand,
        });

        // Hint text in remaining space if wide enough
        let hint_x = set_btn.right() + 6.0;
        let hint_w = exit_btn.x - hint_x - 6.0;
        if hint_w > 60.0 {
            p.draw_text(
                &s.text("shift-drag-hint"),
                RectF::new(hint_x, footer_y, hint_w, 32.0),
                &p.d2d.fonts.micro,
                p.palette.text_secondary,
                text_align_center(),
                para_align_center(),
            );
        }
    }
}

pub fn render_flyout_frame(
    view: &mut FlyoutView,
    rt: &windows::Win32::Graphics::Direct2D::ID2D1HwndRenderTarget,
    d2d: &D2dContext,
    palette: &ThemePalette,
    state: &AppState,
    dip_w: f32,
    dip_h: f32,
) {
    unsafe {
        rt.BeginDraw();
        let base_rt: windows::Win32::Graphics::Direct2D::ID2D1RenderTarget = rt.clone().into();
        let painter = Painter {
            rt: &base_rt,
            d2d,
            palette,
        };
        view.render(&painter, state, dip_w, dip_h);
        let _ = rt.EndDraw(None, None);
    }
}
