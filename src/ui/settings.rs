use std::borrow::Cow;

use crate::model::i18n::Language;
use crate::model::state::{AccentPreset, AppState, CaptureBackend, HotkeyAction, ThemeMode};
use crate::ui::d2d::{
    para_align_center, text_align_center, text_align_left, CursorKind, D2dContext, HitRegion,
    Painter, RectF,
};
use crate::ui::sharing::mirror_title;
use crate::ui::theme::{rgba, ThemePalette};

pub const SETTINGS_DEFAULT_W: f32 = 860.0;
pub const SETTINGS_DEFAULT_H: f32 = 600.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Monitors,
    Hotkeys,
    Sharing,
    Appearance,
    About,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsAction {
    SelectTab(SettingsTab),
    // General
    ToggleMinimizeOnClose,
    ToggleStartMinimized,
    ToggleLaunchOnLogin,
    ToggleRunAsAdministrator,
    ToggleEnableOnStartup,
    ToggleMaximizePrePos,
    ToggleF11CursorZone,
    // Monitors
    SelectMonitor(usize),
    ToggleMonitorEnabled(usize),
    ToggleMonitorCoverTaskbar(usize),
    SetMonitorLayout(usize, String),
    OpenEditorFromSettings,
    // Hotkeys
    StartRecordHotkey(HotkeyAction),
    UnbindHotkey(HotkeyAction),
    ResetHotkeys,
    // Sharing
    SetCaptureBackend(CaptureBackend),
    ToggleShowLocalBadge,
    ToggleExcludeFromCapture,
    EditMirrorTitle,
    StopShareSession(String, usize),
    StopAllSharing,
    // Appearance
    SetThemeMode(ThemeMode),
    SetAccent(AccentPreset),
    StepBorderWidth(i32),
    StepBorderOpacity(i32),
    ToggleShowZoneNumbers,
    SetLanguage(Language),
    // About & Updates
    ToggleAutoCheckUpdate,
    ToggleAutoDownloadUpdate,
    CheckUpdateNow,
    OpenDiagnostics,
}

pub struct SettingsView {
    pub tab: SettingsTab,
    pub scroll_y: f32,
    pub max_scroll: f32,
    pub recording_hotkey: Option<HotkeyAction>,
    pub mirror_title_draft: Option<String>,
    pub hits: Vec<HitRegion<SettingsAction>>,
    pub hovered: Option<SettingsAction>,
}

impl SettingsView {
    pub fn new() -> Self {
        Self {
            tab: SettingsTab::General,
            scroll_y: 0.0,
            max_scroll: 0.0,
            recording_hotkey: None,
            mirror_title_draft: None,
            hits: Vec::new(),
            hovered: None,
        }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<(SettingsAction, CursorKind)> {
        for h in self.hits.iter().rev() {
            if h.rect.contains(x, y) {
                return Some((h.action.clone(), h.cursor));
            }
        }
        None
    }

    pub fn scroll(&mut self, delta_dip: f32) {
        self.scroll_y = (self.scroll_y - delta_dip).clamp(0.0, self.max_scroll.max(0.0));
    }

    pub fn render(&mut self, p: &Painter, state: &AppState, width: f32, height: f32) {
        self.hits.clear();
        let s = state.strings();
        let is_hovered = |act: &SettingsAction| self.hovered.as_ref() == Some(act);

        p.fill_rect(RectF::new(0.0, 0.0, width, height), p.palette.bg_canvas);

        // ============================================================
        // Left Navigation Rail
        // ============================================================
        let nav_w = 204.0;
        p.fill_rect(RectF::new(0.0, 0.0, nav_w, height), p.palette.bg_surface);
        p.draw_line(nav_w, 0.0, nav_w, height, p.palette.border_subtle, 1.0);

        p.draw_brand_mark(RectF::new(16.0, 16.0, 28.0, 28.0), state.active);
        p.draw_text(
            crate::APP_NAME,
            RectF::new(52.0, 16.0, 136.0, 28.0),
            &p.d2d.fonts.heading,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );

        let nav_items = [
            (SettingsTab::General, &s.text("nav-general")),
            (SettingsTab::Monitors, &s.text("nav-monitors")),
            (SettingsTab::Hotkeys, &s.text("nav-hotkeys")),
            (SettingsTab::Sharing, &s.text("nav-sharing")),
            (SettingsTab::Appearance, &s.text("nav-appearance")),
            (SettingsTab::About, &s.text("nav-about")),
        ];

        let mut ny = 64.0;
        for (tab, label) in nav_items {
            let nr = RectF::new(10.0, ny, nav_w - 20.0, 38.0);
            let active = self.tab == tab;
            let hovered = is_hovered(&SettingsAction::SelectTab(tab));

            if active {
                p.fill_round_rect(nr, 8.0, p.palette.accent_soft);
                p.fill_round_rect(
                    RectF::new(nr.x + 2.0, nr.y + 9.0, 3.5, nr.h - 18.0),
                    2.0,
                    p.palette.accent,
                );
            } else if hovered {
                p.fill_round_rect(nr, 8.0, p.palette.bg_hover);
            }

            p.draw_text(
                label,
                RectF::new(nr.x + 16.0, nr.y, nr.w - 24.0, nr.h),
                if active {
                    &p.d2d.fonts.body_bold
                } else {
                    &p.d2d.fonts.body
                },
                if active {
                    p.palette.accent
                } else {
                    p.palette.text_primary
                },
                text_align_left(),
                para_align_center(),
            );

            self.hits.push(HitRegion {
                rect: nr,
                action: SettingsAction::SelectTab(tab),
                cursor: CursorKind::Hand,
            });
            ny += 42.0;
        }

        // Bottom version watermark in nav
        p.draw_text(
            &s.format(
                "settings-version",
                [("version", env!("CARGO_PKG_VERSION").into())],
            ),
            RectF::new(16.0, height - 30.0, nav_w - 32.0, 20.0),
            &p.d2d.fonts.micro,
            p.palette.text_secondary,
            text_align_left(),
            para_align_center(),
        );

        // ============================================================
        // Right Content Area (Scrollable)
        // ============================================================
        let cx = nav_w + 24.0;
        let cw = (width - nav_w - 48.0).max(320.0);
        let mut cy = 20.0 - self.scroll_y;
        let start_y = cy;

        match self.tab {
            SettingsTab::General => self.render_general(p, state, cx, &mut cy, cw),
            SettingsTab::Monitors => self.render_monitors(p, state, cx, &mut cy, cw),
            SettingsTab::Hotkeys => self.render_hotkeys(p, state, cx, &mut cy, cw),
            SettingsTab::Sharing => self.render_sharing(p, state, cx, &mut cy, cw),
            SettingsTab::Appearance => self.render_appearance(p, state, cx, &mut cy, cw),
            SettingsTab::About => self.render_about(p, state, cx, &mut cy, cw),
        }

        let content_h = (cy - start_y) + 32.0;
        self.max_scroll = (content_h - height).max(0.0);
        if self.scroll_y > self.max_scroll {
            self.scroll_y = self.max_scroll;
        }

        // Scrollbar thumb if scrollable
        if self.max_scroll > 1.0 {
            let track_h = height - 20.0;
            let thumb_h = (track_h * (height / content_h)).clamp(28.0, track_h);
            let thumb_y = 10.0 + (track_h - thumb_h) * (self.scroll_y / self.max_scroll);
            p.fill_round_rect(
                RectF::new(width - 8.0, thumb_y, 4.0, thumb_h),
                2.0,
                p.palette.border_strong,
            );
        }
    }

    fn draw_toggle_row(
        &mut self,
        p: &Painter,
        x: f32,
        y: f32,
        w: f32,
        title: &str,
        desc: &str,
        checked: bool,
        action: SettingsAction,
    ) -> f32 {
        let row_h = 56.0;
        let card = RectF::new(x, y, w, row_h);
        p.draw_card(card);

        p.draw_text(
            title,
            RectF::new(x + 14.0, y + 9.0, w - 84.0, 20.0),
            &p.d2d.fonts.body_bold,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );
        p.draw_text(
            desc,
            RectF::new(x + 14.0, y + 29.0, w - 84.0, 18.0),
            &p.d2d.fonts.caption,
            p.palette.text_secondary,
            text_align_left(),
            para_align_center(),
        );

        let sw = RectF::new(x + w - 58.0, y + 17.0, 42.0, 22.0);
        let hovered = self.hovered.as_ref() == Some(&action);
        p.draw_switch(sw, checked, hovered);
        self.hits.push(HitRegion {
            rect: card,
            action,
            cursor: CursorKind::Hand,
        });
        row_h + 8.0
    }

    fn render_page_title(&self, p: &Painter, x: f32, y: &mut f32, w: f32, title: &str, sub: &str) {
        p.draw_text(
            title,
            RectF::new(x, *y, w, 26.0),
            &p.d2d.fonts.title,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );
        p.draw_text(
            sub,
            RectF::new(x, *y + 26.0, w, 18.0),
            &p.d2d.fonts.caption,
            p.palette.text_secondary,
            text_align_left(),
            para_align_center(),
        );
        *y += 56.0;
    }

    fn render_general(&mut self, p: &Painter, state: &AppState, x: f32, y: &mut f32, w: f32) {
        let s = state.strings();
        self.render_page_title(
            p,
            x,
            y,
            w,
            &s.text("nav-general"),
            &s.text("general-description"),
        );

        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            &s.text("minimize-on-close"),
            &s.text("minimize-on-close-description"),
            state.general.minimize_to_tray_on_close,
            SettingsAction::ToggleMinimizeOnClose,
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            &s.text("start-minimized"),
            &s.text("start-minimized-description"),
            state.general.start_minimized,
            SettingsAction::ToggleStartMinimized,
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            &s.text("launch-on-login"),
            &s.text("launch-on-login-description"),
            state.general.launch_on_login,
            SettingsAction::ToggleLaunchOnLogin,
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            &s.text("run-as-administrator"),
            &s.text("run-as-administrator-description"),
            state.general.run_as_administrator,
            SettingsAction::ToggleRunAsAdministrator,
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            &s.text("enable-on-startup"),
            &s.text("enable-on-startup-description"),
            state.general.enable_on_startup,
            SettingsAction::ToggleEnableOnStartup,
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            &s.text("maximize-previous-zone"),
            &s.text("maximize-previous-zone-description"),
            state.general.maximize_uses_pre_position,
            SettingsAction::ToggleMaximizePrePos,
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            &s.text("fullscreen-cursor-zone"),
            &s.text("fullscreen-cursor-zone-description"),
            state.general.f11_uses_cursor_zone,
            SettingsAction::ToggleF11CursorZone,
        );

        // Settings storage card
        *y += 4.0;
        let cfg_card = RectF::new(x, *y, w, 64.0);
        p.draw_card(cfg_card);
        p.draw_text(
            &s.text("settings-file"),
            RectF::new(x + 14.0, *y + 10.0, w - 28.0, 20.0),
            &p.d2d.fonts.body_bold,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );
        p.draw_text(
            r"%APPDATA%\WindowWings\settings.json",
            RectF::new(x + 14.0, *y + 34.0, w - 28.0, 20.0),
            &p.d2d.fonts.caption,
            p.palette.accent,
            text_align_left(),
            para_align_center(),
        );
        *y += 76.0;
    }

    fn render_monitors(&mut self, p: &Painter, state: &AppState, x: f32, y: &mut f32, w: f32) {
        let s = state.strings();
        self.render_page_title(
            p,
            x,
            y,
            w,
            &s.text("nav-monitors"),
            &s.text("monitors-description"),
        );

        // Multi-monitor virtual desktop topology diagram
        let topo_card = RectF::new(x, *y, w, 176.0);
        p.draw_card(topo_card);

        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut max_x = i32::MIN;
        let mut max_y = i32::MIN;
        for m in &state.monitors {
            min_x = min_x.min(m.full_rect.left);
            min_y = min_y.min(m.full_rect.top);
            max_x = max_x.max(m.full_rect.right);
            max_y = max_y.max(m.full_rect.bottom);
        }
        let span_w = (max_x - min_x).max(1) as f32;
        let span_h = (max_y - min_y).max(1) as f32;
        let area = topo_card.inset(20.0);
        let scale = (area.w / span_w).min(area.h / span_h);
        let draw_w = span_w * scale;
        let draw_h = span_h * scale;
        let ox = area.x + (area.w - draw_w) / 2.0;
        let oy = area.y + (area.h - draw_h) / 2.0;

        for (idx, m) in state.monitors.iter().enumerate() {
            let mx = ox + (m.full_rect.left - min_x) as f32 * scale;
            let my = oy + (m.full_rect.top - min_y) as f32 * scale;
            let mw = (m.full_rect.width() as f32 * scale).max(48.0);
            let mh = (m.full_rect.height() as f32 * scale).max(36.0);
            let mr = RectF::new(mx + 3.0, my + 3.0, (mw - 6.0).max(40.0), (mh - 6.0).max(30.0));
            let selected = idx == state.selected_monitor_idx;
            let hovered = self.hovered.as_ref() == Some(&SettingsAction::SelectMonitor(idx));

            p.fill_round_rect(
                mr,
                8.0,
                if selected {
                    p.palette.accent_soft
                } else if hovered {
                    p.palette.bg_hover
                } else {
                    p.palette.bg_elevated
                },
            );
            p.stroke_round_rect(
                mr,
                8.0,
                if selected {
                    p.palette.accent
                } else {
                    p.palette.border_strong
                },
                if selected { 2.0 } else { 1.1 },
            );

            p.draw_text(
                &format!("{}{}", idx + 1, if m.is_primary { " ★" } else { "" }),
                RectF::new(mr.x, mr.y + mr.h / 2.0 - 18.0, mr.w, 20.0),
                &p.d2d.fonts.heading,
                if selected {
                    p.palette.accent
                } else {
                    p.palette.text_primary
                },
                text_align_center(),
                para_align_center(),
            );
            p.draw_text(
                &format!("{}×{}", m.full_rect.width(), m.full_rect.height()),
                RectF::new(mr.x, mr.y + mr.h / 2.0 + 2.0, mr.w, 16.0),
                &p.d2d.fonts.micro,
                p.palette.text_secondary,
                text_align_center(),
                para_align_center(),
            );

            self.hits.push(HitRegion {
                rect: mr,
                action: SettingsAction::SelectMonitor(idx),
                cursor: CursorKind::Hand,
            });
        }
        *y += 188.0;

        let idx = state.selected_monitor_idx;
        let mon = state.selected_monitor();

        // Info header
        let info_card = RectF::new(x, *y, w, 58.0);
        p.draw_card(info_card);
        p.draw_text(
            &s.format(
                "display-device-info",
                [
                    ("name", mon.display_name(s).into()),
                    ("device", mon.device_name.as_str().into()),
                ],
            ),
            RectF::new(x + 14.0, *y + 9.0, w - 160.0, 20.0),
            &p.d2d.fonts.body_bold,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );
        p.draw_text(
            &s.format(
                "monitor-position",
                [
                    ("resolution", mon.resolution_label(s).into()),
                    ("x", mon.full_rect.left.into()),
                    ("y", mon.full_rect.top.into()),
                ],
            ),
            RectF::new(x + 14.0, *y + 31.0, w - 160.0, 18.0),
            &p.d2d.fonts.caption,
            p.palette.text_secondary,
            text_align_left(),
            para_align_center(),
        );
        let edit_btn = RectF::new(x + w - 122.0, *y + 14.0, 108.0, 30.0);
        p.draw_button(
            edit_btn,
            &s.text("edit-layout"),
            true,
            false,
            self.hovered.as_ref() == Some(&SettingsAction::OpenEditorFromSettings),
            false,
        );
        self.hits.push(HitRegion {
            rect: edit_btn,
            action: SettingsAction::OpenEditorFromSettings,
            cursor: CursorKind::Hand,
        });
        *y += 68.0;

        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            &s.text("enable-monitor"),
            &s.text("enable-monitor-description"),
            mon.enabled,
            SettingsAction::ToggleMonitorEnabled(idx),
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            &s.text("monitor-cover-taskbar"),
            &s.text("monitor-cover-taskbar-description"),
            mon.cover_taskbar,
            SettingsAction::ToggleMonitorCoverTaskbar(idx),
        );

        // Layout picker card for this monitor
        let lay_card = RectF::new(x, *y, w, 92.0);
        p.draw_card(lay_card);
        p.draw_text(
            &s.text("assigned-layout"),
            RectF::new(x + 14.0, *y + 10.0, 200.0, 20.0),
            &p.d2d.fonts.body_bold,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );

        let cols = 4usize;
        let gap = 8.0;
        let pw = (w - 28.0 - gap * (cols - 1) as f32) / cols as f32;
        for (li, lay) in state.layouts.iter().take(4).enumerate() {
            let pr = RectF::new(x + 14.0 + li as f32 * (pw + gap), *y + 42.0, pw, 34.0);
            let active = mon.layout_id == lay.id;
            let act = SettingsAction::SetMonitorLayout(idx, lay.id.clone());
            p.draw_pill(
                pr,
                &lay.display_name(s),
                active,
                self.hovered.as_ref() == Some(&act),
            );
            self.hits.push(HitRegion {
                rect: pr,
                action: act,
                cursor: CursorKind::Hand,
            });
        }
        *y += 104.0;
    }

    fn render_hotkeys(&mut self, p: &Painter, state: &AppState, x: f32, y: &mut f32, w: f32) {
        let s = state.strings();
        let title_y = *y;
        self.render_page_title(
            p,
            x,
            y,
            w - 130.0,
            &s.text("nav-hotkeys"),
            &s.text("hotkeys-description"),
        );

        let reset_btn = RectF::new(x + w - 118.0, title_y + 8.0, 118.0, 30.0);
        p.draw_button(
            reset_btn,
            &s.text("reset-hotkeys"),
            false,
            false,
            self.hovered.as_ref() == Some(&SettingsAction::ResetHotkeys),
            false,
        );
        self.hits.push(HitRegion {
            rect: reset_btn,
            action: SettingsAction::ResetHotkeys,
            cursor: CursorKind::Hand,
        });

        let group_titles = [
            &s.text("hotkey-group-movement"),
            &s.text("hotkey-group-global"),
            &s.text("hotkey-group-sharing"),
        ];

        for (g_idx, g_title) in group_titles.iter().enumerate() {
            p.draw_section_label(g_title, x, *y, w);
            *y += 22.0;

            for entry in state
                .hotkeys
                .iter()
                .filter(|e| e.action.group_index() == g_idx)
            {
                let has_conflict = entry.conflict.is_some();
                let row_h = if has_conflict { 62.0 } else { 46.0 };
                let card = RectF::new(x, *y, w, row_h);
                p.draw_card(card);

                p.draw_text(
                    &entry.action.label(s),
                    RectF::new(x + 14.0, *y + 11.0, w - 250.0, 22.0),
                    &p.d2d.fonts.body_bold,
                    p.palette.text_primary,
                    text_align_left(),
                    para_align_center(),
                );

                if let Some(conflict) = entry.conflict {
                    p.draw_text(
                        &conflict.label(s),
                        RectF::new(x + 14.0, *y + 35.0, w - 250.0, 18.0),
                        &p.d2d.fonts.caption,
                        p.palette.status_danger,
                        text_align_left(),
                        para_align_center(),
                    );
                }

                let recording = self.recording_hotkey == Some(entry.action);
                let slot_r = RectF::new(x + w - 224.0, *y + 8.0, 148.0, 30.0);
                let slot_text = if recording {
                    s.text("record-hotkey").into_owned()
                } else if let Some(c) = entry.combo {
                    c.display(s)
                } else {
                    s.text("unbound-hotkey").into_owned()
                };
                let rec_act = SettingsAction::StartRecordHotkey(entry.action);
                p.draw_pill(
                    slot_r,
                    &slot_text,
                    recording,
                    self.hovered.as_ref() == Some(&rec_act),
                );
                self.hits.push(HitRegion {
                    rect: slot_r,
                    action: rec_act,
                    cursor: CursorKind::Hand,
                });

                let clr_r = RectF::new(x + w - 68.0, *y + 8.0, 56.0, 30.0);
                let clr_act = SettingsAction::UnbindHotkey(entry.action);
                p.draw_button(
                    clr_r,
                    &s.text("clear-hotkey"),
                    false,
                    false,
                    self.hovered.as_ref() == Some(&clr_act),
                    entry.combo.is_none(),
                );
                if entry.combo.is_some() {
                    self.hits.push(HitRegion {
                        rect: clr_r,
                        action: clr_act,
                        cursor: CursorKind::Hand,
                    });
                }

                *y += row_h + 6.0;
            }
            *y += 8.0;
        }
    }

    fn render_sharing(&mut self, p: &Painter, state: &AppState, x: f32, y: &mut f32, w: f32) {
        let s = state.strings();
        self.render_page_title(
            p,
            x,
            y,
            w,
            &s.text("nav-sharing"),
            &s.text("sharing-description"),
        );

        // Capture backend card
        let cap_card = RectF::new(x, *y, w, 90.0);
        p.draw_card(cap_card);
        p.draw_text(
            &s.text("capture-backend"),
            RectF::new(x + 14.0, *y + 10.0, 260.0, 20.0),
            &p.d2d.fonts.body_bold,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );
        let backends = [
            (CaptureBackend::Auto, &s.text("capture-auto")),
            (
                CaptureBackend::WindowsGraphicsCapture,
                &s.text("capture-wgc"),
            ),
            (CaptureBackend::DxgiDuplication, &s.text("capture-dxgi")),
        ];
        let bw = (w - 44.0) / 3.0;
        for (bi, (b, label)) in backends.into_iter().enumerate() {
            let br = RectF::new(x + 14.0 + bi as f32 * (bw + 8.0), *y + 42.0, bw, 34.0);
            let act = SettingsAction::SetCaptureBackend(b);
            p.draw_pill(
                br,
                label,
                state.sharing.backend == b,
                self.hovered.as_ref() == Some(&act),
            );
            self.hits.push(HitRegion {
                rect: br,
                action: act,
                cursor: CursorKind::Hand,
            });
        }
        *y += 100.0;

        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            &s.text("show-sharing-badge"),
            &s.text("show-sharing-badge-description"),
            state.sharing.show_local_badge,
            SettingsAction::ToggleShowLocalBadge,
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            &s.text("exclude-overlay"),
            &s.text("exclude-overlay-description"),
            state.sharing.exclude_overlay_from_capture,
            SettingsAction::ToggleExcludeFromCapture,
        );

        let title = RectF::new(x, *y, w, 58.0);
        p.draw_card(title);
        p.draw_text(
            &s.text("mirror-title-prefix"),
            RectF::new(x + 14.0, *y + 8.0, w - 28.0, 18.0),
            &p.d2d.fonts.caption,
            p.palette.text_secondary,
            text_align_left(),
            para_align_center(),
        );
        let editing = self.mirror_title_draft.is_some();
        let mut prefix = self
            .mirror_title_draft
            .as_ref()
            .unwrap_or(&state.sharing.mirror_title_prefix)
            .clone();
        if editing {
            prefix.push('▏');
        }
        p.draw_text(
            &prefix,
            RectF::new(x + 14.0, *y + 27.0, w - 168.0, 22.0),
            &p.d2d.fonts.body,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );
        p.draw_text(
            &s.text(if editing {
                "save-edit-hint"
            } else {
                "edit-hint"
            }),
            RectF::new(x + w - 162.0, *y + 27.0, 148.0, 22.0),
            &p.d2d.fonts.caption,
            p.palette.text_secondary,
            text_align_left(),
            para_align_center(),
        );
        self.hits.push(HitRegion {
            rect: title,
            action: SettingsAction::EditMirrorTitle,
            cursor: CursorKind::IBeam,
        });
        *y += 68.0;

        if state.sharing_error {
            p.draw_text(
                &s.text("sharing-failed-detail"),
                RectF::new(x, *y, w, 24.0),
                &p.d2d.fonts.body,
                p.palette.status_danger,
                text_align_left(),
                para_align_center(),
            );
            *y += 30.0;
        }

        // Active sessions list
        *y += 6.0;
        p.draw_section_label(
            &s.format(
                "active-sharing-sessions",
                [("count", state.shared_zones.len().into())],
            ),
            x,
            *y,
            w - 100.0,
        );
        if !state.shared_zones.is_empty() {
            let stop_all = RectF::new(x + w - 86.0, *y - 4.0, 86.0, 24.0);
            p.draw_button(
                stop_all,
                &s.text("stop-all"),
                false,
                true,
                self.hovered.as_ref() == Some(&SettingsAction::StopAllSharing),
                false,
            );
            self.hits.push(HitRegion {
                rect: stop_all,
                action: SettingsAction::StopAllSharing,
                cursor: CursorKind::Hand,
            });
        }
        *y += 26.0;

        if state.shared_zones.is_empty() {
            let empty_c = RectF::new(x, *y, w, 68.0);
            p.draw_card(empty_c);
            p.draw_text(
                &s.text("no-sharing-sessions"),
                empty_c,
                &p.d2d.fonts.body,
                p.palette.text_secondary,
                text_align_center(),
                para_align_center(),
            );
            *y += 78.0;
        } else {
            let mut items: Vec<(String, usize)> = state.shared_zones.iter().cloned().collect();
            items.sort();
            for (mid, zi) in items {
                let row = RectF::new(x, *y, w, 52.0);
                p.draw_card(row);
                let mon_name = state
                    .monitors
                    .iter()
                    .find(|m| m.id == mid)
                    .map_or_else(|| Cow::Borrowed(mid.as_str()), |m| m.display_name(s));
                p.fill_circle(x + 18.0, *y + 26.0, 4.5, p.palette.status_danger);
                p.draw_text(
                    &mirror_title(state, &mon_name, zi),
                    RectF::new(x + 32.0, *y + 8.0, w - 130.0, 20.0),
                    &p.d2d.fonts.body_bold,
                    p.palette.text_primary,
                    text_align_left(),
                    para_align_center(),
                );
                p.draw_text(
                    &s.text("mirror-ready"),
                    RectF::new(x + 32.0, *y + 28.0, w - 130.0, 16.0),
                    &p.d2d.fonts.caption,
                    p.palette.text_secondary,
                    text_align_left(),
                    para_align_center(),
                );

                let stop_r = RectF::new(x + w - 82.0, *y + 11.0, 68.0, 30.0);
                let act = SettingsAction::StopShareSession(mid, zi);
                p.draw_button(
                    stop_r,
                    &s.text("stop-sharing"),
                    false,
                    true,
                    self.hovered.as_ref() == Some(&act),
                    false,
                );
                self.hits.push(HitRegion {
                    rect: stop_r,
                    action: act,
                    cursor: CursorKind::Hand,
                });
                *y += 60.0;
            }
        }
    }

    fn render_appearance(&mut self, p: &Painter, state: &AppState, x: f32, y: &mut f32, w: f32) {
        let s = state.strings();
        self.render_page_title(
            p,
            x,
            y,
            w,
            &s.text("nav-appearance"),
            &s.text("appearance-description"),
        );

        // Theme Mode
        let theme_card = RectF::new(x, *y, w, 86.0);
        p.draw_card(theme_card);
        p.draw_text(
            &s.text("theme-mode"),
            RectF::new(x + 14.0, *y + 10.0, 200.0, 20.0),
            &p.d2d.fonts.body_bold,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );
        let themes = [
            (ThemeMode::System, &s.text("follow-system")),
            (ThemeMode::Light, &s.text("theme-light")),
            (ThemeMode::Dark, &s.text("theme-dark")),
        ];
        let tw = (w - 44.0) / 3.0;
        for (ti, (tm, label)) in themes.into_iter().enumerate() {
            let tr = RectF::new(x + 14.0 + ti as f32 * (tw + 8.0), *y + 40.0, tw, 32.0);
            let act = SettingsAction::SetThemeMode(tm);
            p.draw_pill(
                tr,
                label,
                state.appearance.theme_mode == tm,
                self.hovered.as_ref() == Some(&act),
            );
            self.hits.push(HitRegion {
                rect: tr,
                action: act,
                cursor: CursorKind::Hand,
            });
        }
        *y += 96.0;

        // Accent Swatches
        let acc_card = RectF::new(x, *y, w, 78.0);
        p.draw_card(acc_card);
        p.draw_text(
            &s.text("accent-color"),
            RectF::new(x + 14.0, *y + 10.0, 200.0, 20.0),
            &p.d2d.fonts.body_bold,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );
        for (ai, preset) in AccentPreset::ALL.iter().enumerate() {
            let cx = x + 32.0 + ai as f32 * 46.0;
            let cy = *y + 52.0;
            let selected = state.appearance.accent == *preset;
            let hex = if p.palette.is_dark {
                preset.rgb_dark()
            } else {
                preset.rgb_light()
            };
            if selected {
                p.stroke_circle(cx, cy, 15.0, p.palette.text_primary, 2.0);
            }
            p.fill_circle(cx, cy, 11.0, rgba(hex, 1.0));
            self.hits.push(HitRegion {
                rect: RectF::new(cx - 16.0, cy - 16.0, 32.0, 32.0),
                action: SettingsAction::SetAccent(*preset),
                cursor: CursorKind::Hand,
            });
        }
        *y += 88.0;

        // Overlay border width & opacity
        let ov_card = RectF::new(x, *y, w, 98.0);
        p.draw_card(ov_card);
        p.draw_text(
            &s.text("zone-border-style"),
            RectF::new(x + 14.0, *y + 10.0, 240.0, 20.0),
            &p.d2d.fonts.body_bold,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );

        // Width stepper
        let row1_y = *y + 38.0;
        p.draw_text(
            &format!(
                "{}: {} px",
                &s.text("border-width"),
                state.appearance.border_width_px
            ),
            RectF::new(x + 14.0, row1_y, 170.0, 24.0),
            &p.d2d.fonts.body,
            p.palette.text_secondary,
            text_align_left(),
            para_align_center(),
        );
        let wm = RectF::new(x + 190.0, row1_y, 30.0, 24.0);
        let wp = RectF::new(x + 226.0, row1_y, 30.0, 24.0);
        p.draw_button(wm, "-", false, false, self.hovered.as_ref() == Some(&SettingsAction::StepBorderWidth(-1)), false);
        p.draw_button(wp, "+", false, false, self.hovered.as_ref() == Some(&SettingsAction::StepBorderWidth(1)), false);
        self.hits.push(HitRegion { rect: wm, action: SettingsAction::StepBorderWidth(-1), cursor: CursorKind::Hand });
        self.hits.push(HitRegion { rect: wp, action: SettingsAction::StepBorderWidth(1), cursor: CursorKind::Hand });

        // Opacity stepper
        let row2_y = *y + 66.0;
        p.draw_text(
            &format!(
                "{}: {}%",
                &s.text("border-opacity"),
                state.appearance.border_opacity_pct
            ),
            RectF::new(x + 14.0, row2_y, 170.0, 24.0),
            &p.d2d.fonts.body,
            p.palette.text_secondary,
            text_align_left(),
            para_align_center(),
        );
        let om = RectF::new(x + 190.0, row2_y, 30.0, 24.0);
        let op = RectF::new(x + 226.0, row2_y, 30.0, 24.0);
        p.draw_button(om, "-", false, false, self.hovered.as_ref() == Some(&SettingsAction::StepBorderOpacity(-10)), false);
        p.draw_button(op, "+", false, false, self.hovered.as_ref() == Some(&SettingsAction::StepBorderOpacity(10)), false);
        self.hits.push(HitRegion { rect: om, action: SettingsAction::StepBorderOpacity(-10), cursor: CursorKind::Hand });
        self.hits.push(HitRegion { rect: op, action: SettingsAction::StepBorderOpacity(10), cursor: CursorKind::Hand });
        *y += 108.0;

        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            &s.text("show-zone-numbers"),
            &s.text("show-zone-numbers-description"),
            state.appearance.show_zone_numbers,
            SettingsAction::ToggleShowZoneNumbers,
        );

        // Language selector
        let lang_card = RectF::new(x, *y, w, 82.0);
        p.draw_card(lang_card);
        p.draw_text(
            &s.text("interface-language"),
            RectF::new(x + 14.0, *y + 10.0, 200.0, 20.0),
            &p.d2d.fonts.body_bold,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );
        let langs = Language::ALL;
        let lw = (w - 28.0 - 8.0 * (langs.len() - 1) as f32) / langs.len() as f32;
        for (li, lang) in langs.into_iter().enumerate() {
            let lr = RectF::new(x + 14.0 + li as f32 * (lw + 8.0), *y + 38.0, lw, 32.0);
            let act = SettingsAction::SetLanguage(lang);
            p.draw_pill(
                lr,
                &lang.label(s),
                state.appearance.language == lang,
                self.hovered.as_ref() == Some(&act),
            );
            self.hits.push(HitRegion {
                rect: lr,
                action: act,
                cursor: CursorKind::Hand,
            });
        }
        *y += 94.0;
    }

    fn render_about(&mut self, p: &Painter, state: &AppState, x: f32, y: &mut f32, w: f32) {
        let s = state.strings();
        self.render_page_title(
            p,
            x,
            y,
            w,
            &s.text("nav-about"),
            &s.text("about-description"),
        );

        // Hero app info card
        let hero = RectF::new(x, *y, w, 92.0);
        p.draw_card(hero);
        p.draw_brand_mark(RectF::new(x + 16.0, *y + 18.0, 54.0, 54.0), true);
        p.draw_text(
            &s.format(
                "about-version",
                [("version", env!("CARGO_PKG_VERSION").into())],
            ),
            RectF::new(x + 84.0, *y + 18.0, w - 100.0, 24.0),
            &p.d2d.fonts.title,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );
        p.draw_text(
            &s.text("about-tagline"),
            RectF::new(x + 84.0, *y + 44.0, w - 100.0, 20.0),
            &p.d2d.fonts.body,
            p.palette.text_secondary,
            text_align_left(),
            para_align_center(),
        );
        p.draw_text(
            &s.text("about-platform"),
            RectF::new(x + 84.0, *y + 64.0, w - 100.0, 18.0),
            &p.d2d.fonts.micro,
            p.palette.accent,
            text_align_left(),
            para_align_center(),
        );
        *y += 104.0;

        // Local-only usage stats cards
        let sw = (w - 10.0) / 2.0;
        let st1 = RectF::new(x, *y, sw, 76.0);
        let st2 = RectF::new(x + sw + 10.0, *y, sw, 76.0);
        p.draw_card(st1);
        p.draw_card(st2);

        p.draw_text(
            &format!("{}", state.stats.windows_snapped),
            RectF::new(st1.x + 16.0, st1.y + 12.0, st1.w - 32.0, 30.0),
            &p.d2d.fonts.badge_lg,
            p.palette.accent,
            text_align_left(),
            para_align_center(),
        );
        p.draw_text(
            &s.text("windows-snapped"),
            RectF::new(st1.x + 16.0, st1.y + 44.0, st1.w - 32.0, 18.0),
            &p.d2d.fonts.caption,
            p.palette.text_secondary,
            text_align_left(),
            para_align_center(),
        );

        p.draw_text(
            &format!("{}", state.stats.regions_shared),
            RectF::new(st2.x + 16.0, st2.y + 12.0, st2.w - 32.0, 30.0),
            &p.d2d.fonts.badge_lg,
            p.palette.accent,
            text_align_left(),
            para_align_center(),
        );
        p.draw_text(
            &s.text("regions-shared"),
            RectF::new(st2.x + 16.0, st2.y + 44.0, st2.w - 32.0, 18.0),
            &p.d2d.fonts.caption,
            p.palette.text_secondary,
            text_align_left(),
            para_align_center(),
        );
        *y += 88.0;

        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            &s.text("auto-check-updates"),
            &s.text("update-source-required"),
            state.updates.auto_check,
            SettingsAction::ToggleAutoCheckUpdate,
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            &s.text("auto-download-updates"),
            &s.text("update-source-required"),
            state.updates.auto_download,
            SettingsAction::ToggleAutoDownloadUpdate,
        );

        // Check now card
        let upd_card = RectF::new(x, *y, w, 58.0);
        p.draw_card(upd_card);
        p.draw_text(
            &s.text("update-source-unavailable"),
            RectF::new(x + 14.0, *y + 18.0, w - 148.0, 22.0),
            &p.d2d.fonts.body,
            p.palette.text_secondary,
            text_align_left(),
            para_align_center(),
        );
        let chk_btn = RectF::new(x + w - 126.0, *y + 14.0, 112.0, 30.0);
        p.draw_button(
            chk_btn,
            &s.text("check-now"),
            true,
            false,
            self.hovered.as_ref() == Some(&SettingsAction::CheckUpdateNow),
            false,
        );
        self.hits.push(HitRegion {
            rect: chk_btn,
            action: SettingsAction::CheckUpdateNow,
            cursor: CursorKind::Hand,
        });
        *y += 70.0;
        let diagnostics = RectF::new(x, *y, 164.0, 32.0);
        p.draw_button(
            diagnostics,
            &s.text("open-diagnostics"),
            false,
            false,
            self.hovered.as_ref() == Some(&SettingsAction::OpenDiagnostics),
            false,
        );
        self.hits.push(HitRegion {
            rect: diagnostics,
            action: SettingsAction::OpenDiagnostics,
            cursor: CursorKind::Hand,
        });
        *y += 44.0;
    }
}

pub fn render_settings_frame(
    view: &mut SettingsView,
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
