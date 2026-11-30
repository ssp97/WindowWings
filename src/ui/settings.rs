use crate::model::i18n::{Language, Strings};
use crate::model::state::{AccentPreset, AppState, CaptureBackend, HotkeyAction, ThemeMode};
use crate::ui::d2d::{
    para_align_center, text_align_center, text_align_left, CursorKind, D2dContext, HitRegion,
    Painter, RectF,
};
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
        let s = Strings::new(state.appearance.language);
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
            s.app_name(),
            RectF::new(52.0, 16.0, 136.0, 28.0),
            &p.d2d.fonts.heading,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );

        let nav_items = [
            (SettingsTab::General, s.nav_general()),
            (SettingsTab::Monitors, s.nav_monitors()),
            (SettingsTab::Hotkeys, s.nav_hotkeys()),
            (SettingsTab::Sharing, s.nav_sharing()),
            (SettingsTab::Appearance, s.nav_appearance()),
            (SettingsTab::About, s.nav_about()),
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
            &format!("v{} · Win32 + D2D", env!("CARGO_PKG_VERSION")),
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
        let s = Strings::new(state.appearance.language);
        self.render_page_title(
            p,
            x,
            y,
            w,
            s.nav_general(),
            s.pick(
                "启动行为、窗口限制策略与配置文件位置",
                "Startup behavior, enforcement rules, and settings location",
            ),
        );

        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            s.pick("关闭窗口时收起到系统托盘", "Minimize to tray on close"),
            s.pick("保持后台运行，可随时通过托盘或快捷键唤醒", "Keep running in tray for quick access"),
            state.general.minimize_to_tray_on_close,
            SettingsAction::ToggleMinimizeOnClose,
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            s.pick("启动时最小化到托盘", "Start minimized to tray"),
            s.pick("程序启动时不主动弹出控制卡片", "Launch silently without opening flyout"),
            state.general.start_minimized,
            SettingsAction::ToggleStartMinimized,
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            s.pick("随 Windows 登录自动启动", "Launch at Windows sign-in"),
            s.pick("写入当前用户启动项 HKCU\\...\\Run（与自动启用限制独立）", "Register in HKCU\\...\\Run (independent of auto-enable)"),
            state.general.launch_on_login,
            SettingsAction::ToggleLaunchOnLogin,
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            s.pick("启动时以管理员身份运行", "Run as administrator on startup"),
            s.pick(
                "下次启动时请求 Windows 权限，用于管理任务管理器等窗口",
                "Request Windows permission to manage elevated windows on launch",
            ),
            state.general.run_as_administrator,
            SettingsAction::ToggleRunAsAdministrator,
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            s.pick("启动后自动启用窗口限制", "Enable zone enforcement on startup"),
            s.pick(
                "WindowWings 启动完成即开始接管已启用的显示器",
                "Automatically activate zones when WindowWings starts",
            ),
            state.general.enable_on_startup,
            SettingsAction::ToggleEnableOnStartup,
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            s.pick("最大化优先使用进入前窗口所在区域", "Maximize uses pre-maximize zone"),
            s.pick("确保普通窗口最大化与还原时留在原区域", "Keep maximized windows anchored to their previous zone"),
            state.general.maximize_uses_pre_position,
            SettingsAction::ToggleMaximizePrePos,
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            s.pick("F11 全屏使用鼠标指针所在区域", "F11 fullscreen uses cursor zone"),
            s.pick("适用于 Chrome / Edge / Firefox 与无边框全屏应用", "Applies to Chromium/Firefox F11 and borderless fullscreen"),
            state.general.f11_uses_cursor_zone,
            SettingsAction::ToggleF11CursorZone,
        );

        // Settings storage card
        *y += 4.0;
        let cfg_card = RectF::new(x, *y, w, 64.0);
        p.draw_card(cfg_card);
        p.draw_text(
            s.pick("配置文件路径（版本化原子保存）", "Settings File (Versioned Atomic Save)"),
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
        let s = Strings::new(state.appearance.language);
        self.render_page_title(
            p,
            x,
            y,
            w,
            s.nav_monitors(),
            s.pick(
                "按物理拓扑可视化选择显示器，并独立配置布局与任务栏覆盖",
                "Select displays in physical topology and configure each independently",
            ),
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
            &format!(
                "{}  ({})",
                mon.friendly_name,
                mon.device_name
            ),
            RectF::new(x + 14.0, *y + 9.0, w - 160.0, 20.0),
            &p.d2d.fonts.body_bold,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );
        p.draw_text(
            &format!(
                "{} · {} ({}, {})",
                mon.resolution_label(),
                s.pick("坐标", "Position"),
                mon.full_rect.left,
                mon.full_rect.top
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
            s.edit_layout(),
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
            s.pick(
                "在此显示器上启用 WindowWings",
                "Enable WindowWings on this monitor",
            ),
            s.pick("停用后此显示器窗口不受区域限制影响", "Disable zone enforcement on this display"),
            mon.enabled,
            SettingsAction::ToggleMonitorEnabled(idx),
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            s.pick("区域覆盖任务栏", "Zones cover taskbar"),
            s.pick("开启后区域延伸至完整屏幕高度（含任务栏）", "Extend zones across full monitor bounds including taskbar"),
            mon.cover_taskbar,
            SettingsAction::ToggleMonitorCoverTaskbar(idx),
        );

        // Layout picker card for this monitor
        let lay_card = RectF::new(x, *y, w, 92.0);
        p.draw_card(lay_card);
        p.draw_text(
            s.pick("绑定布局", "Assigned Layout"),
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
            p.draw_pill(pr, &lay.name, active, self.hovered.as_ref() == Some(&act));
            self.hits.push(HitRegion {
                rect: pr,
                action: act,
                cursor: CursorKind::Hand,
            });
        }
        *y += 104.0;
    }

    fn render_hotkeys(&mut self, p: &Painter, state: &AppState, x: f32, y: &mut f32, w: f32) {
        let s = Strings::new(state.appearance.language);
        let title_y = *y;
        self.render_page_title(
            p,
            x,
            y,
            w - 130.0,
            s.nav_hotkeys(),
            s.pick(
                "点击任意快捷键槽位并按下新组合键，按 Esc 取消录制",
                "Click a shortcut slot and press a new key combo (Esc to cancel)",
            ),
        );

        let reset_btn = RectF::new(x + w - 118.0, title_y + 8.0, 118.0, 30.0);
        p.draw_button(
            reset_btn,
            s.pick("恢复默认快捷键", "Reset Defaults"),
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
            s.pick("窗口移动与跨屏", "Window Movement"),
            s.pick("全局控制", "Global Controls"),
            s.pick("区域共享（当前前台窗口所在屏）", "Region Sharing (Active Monitor)"),
        ];

        for (g_idx, g_title) in group_titles.iter().enumerate() {
            p.draw_section_label(g_title, x, *y, w);
            *y += 22.0;

            for entry in state
                .hotkeys
                .iter()
                .filter(|e| e.action.group_index() == g_idx)
            {
                let has_conflict = entry.conflict_msg.is_some();
                let row_h = if has_conflict { 62.0 } else { 46.0 };
                let card = RectF::new(x, *y, w, row_h);
                p.draw_card(card);

                p.draw_text(
                    entry.action.label(state.appearance.language),
                    RectF::new(x + 14.0, *y + 11.0, w - 250.0, 22.0),
                    &p.d2d.fonts.body_bold,
                    p.palette.text_primary,
                    text_align_left(),
                    para_align_center(),
                );

                if let Some(ref msg) = entry.conflict_msg {
                    p.draw_text(
                        msg,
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
                    s.pick("请按下组合键…", "Press keys…").to_string()
                } else if let Some(c) = entry.combo {
                    c.display()
                } else {
                    s.pick("未绑定", "Unbound").to_string()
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
                    s.pick("清除", "Clear"),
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
        let s = Strings::new(state.appearance.language);
        self.render_page_title(
            p,
            x,
            y,
            w,
            s.nav_sharing(),
            s.pick(
                "把单个区域作为独立镜像窗口共享给会议与直播软件（Zoom / Teams / Meet / OBS）",
                "Share individual zones as dedicated mirror windows for Zoom, Teams, Meet, and OBS",
            ),
        );

        // Capture backend card
        let cap_card = RectF::new(x, *y, w, 90.0);
        p.draw_card(cap_card);
        p.draw_text(
            s.pick("图形采集后端", "Capture Backend"),
            RectF::new(x + 14.0, *y + 10.0, 260.0, 20.0),
            &p.d2d.fonts.body_bold,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );
        let backends = [
            (CaptureBackend::Auto, s.pick("自动优先 (推荐)", "Auto (Recommended)")),
            (CaptureBackend::WindowsGraphicsCapture, "Windows Graphics Capture"),
            (CaptureBackend::DxgiDuplication, "DXGI Desktop Duplication"),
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
            s.pick("在被共享区域显示本地指示徽章", "Show local LIVE badge on shared zones"),
            s.pick("仅在本地屏幕提醒当前共享状态，不干扰视线", "Remind you locally which zones are live"),
            state.sharing.show_local_badge,
            SettingsAction::ToggleShowLocalBadge,
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            s.pick("从屏幕采集中排除本地浮层与边框", "Exclude local overlays from capture"),
            s.pick("启用 WDA_EXCLUDEFROMCAPTURE，防止区域边框和 LIVE 标记泄入画面", "Uses WDA_EXCLUDEFROMCAPTURE so local overlays never leak into streams"),
            state.sharing.exclude_overlay_from_capture,
            SettingsAction::ToggleExcludeFromCapture,
        );

        let title = RectF::new(x, *y, w, 58.0);
        p.draw_card(title);
        p.draw_text(
            s.pick("镜像窗口标题前缀", "Mirror window title prefix"),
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
            if editing {
                s.pick("回车保存 · Esc 取消", "Enter to save · Esc to cancel")
            } else {
                s.pick("点击编辑", "Click to edit")
            },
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
                s.pick(
                    "区域共享失败。详情见关于页的诊断日志。",
                    "Region sharing failed. See diagnostics in About.",
                ),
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
            &format!(
                "{} ({})",
                s.pick("当前活跃共享会话", "Active Sharing Sessions"),
                state.shared_zones.len()
            ),
            x,
            *y,
            w - 100.0,
        );
        if !state.shared_zones.is_empty() {
            let stop_all = RectF::new(x + w - 86.0, *y - 4.0, 86.0, 24.0);
            p.draw_button(
                stop_all,
                s.stop_all(),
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
                s.pick(
                    "当前无活跃共享。可在托盘卡片中开启一个区域。",
                    "No active shares. Start a zone from the tray flyout.",
                ),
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
                    .map(|m| m.friendly_name.as_str())
                    .unwrap_or(&mid);
                p.fill_circle(x + 18.0, *y + 26.0, 4.5, p.palette.status_danger);
                p.draw_text(
                    &format!(
                        "{} · {} · {} {}",
                        state.sharing.mirror_title_prefix,
                        mon_name,
                        s.pick("区域", "Zone"),
                        zi + 1
                    ),
                    RectF::new(x + 32.0, *y + 8.0, w - 130.0, 20.0),
                    &p.d2d.fonts.body_bold,
                    p.palette.text_primary,
                    text_align_left(),
                    para_align_center(),
                );
                p.draw_text(
                    s.pick("镜像窗口就绪 · 可被会议/直播软件选取", "Mirror window ready for meeting/streaming apps"),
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
                    s.pick("停止", "Stop"),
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
        let s = Strings::new(state.appearance.language);
        self.render_page_title(
            p,
            x,
            y,
            w,
            s.nav_appearance(),
            s.pick(
                "自定义深浅主题、强调色、桌面区域边框与界面语言",
                "Customize theme, accent color, desktop zone overlay style, and language",
            ),
        );

        // Theme Mode
        let theme_card = RectF::new(x, *y, w, 86.0);
        p.draw_card(theme_card);
        p.draw_text(
            s.pick("主题模式", "Theme Mode"),
            RectF::new(x + 14.0, *y + 10.0, 200.0, 20.0),
            &p.d2d.fonts.body_bold,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );
        let themes = [
            (ThemeMode::System, s.pick("跟随系统", "Follow System")),
            (ThemeMode::Light, s.pick("浅色", "Light")),
            (ThemeMode::Dark, s.pick("深色", "Dark")),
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
            s.pick("强调色", "Accent Color"),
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
            s.pick("桌面区域边框样式", "Desktop Zone Border Style"),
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
                s.pick("边框线宽", "Border Width"),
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
                s.pick("不透明度", "Opacity"),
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
            s.pick("在桌面边框浮层中显示区域编号与像素尺寸", "Show zone numbers & pixel size on overlay"),
            s.pick("便于核对各区域快捷键编号与精确分辨率", "Displays zone index and pixel dimensions on desktop borders"),
            state.appearance.show_zone_numbers,
            SettingsAction::ToggleShowZoneNumbers,
        );

        // Language selector
        let lang_card = RectF::new(x, *y, w, 82.0);
        p.draw_card(lang_card);
        p.draw_text(
            s.pick("界面语言", "Interface Language"),
            RectF::new(x + 14.0, *y + 10.0, 200.0, 20.0),
            &p.d2d.fonts.body_bold,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );
        let langs = [Language::ZhCn, Language::EnUs];
        let lw = (w - 36.0) / 2.0;
        for (li, lang) in langs.into_iter().enumerate() {
            let lr = RectF::new(x + 14.0 + li as f32 * (lw + 8.0), *y + 38.0, lw, 32.0);
            let act = SettingsAction::SetLanguage(lang);
            p.draw_pill(
                lr,
                lang.label(),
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
        let s = Strings::new(state.appearance.language);
        self.render_page_title(
            p,
            x,
            y,
            w,
            s.nav_about(),
            s.pick(
                "版本信息、仅本机保存的使用统计与更新检查",
                "Version details, local-only usage stats, and update preferences",
            ),
        );

        // Hero app info card
        let hero = RectF::new(x, *y, w, 92.0);
        p.draw_card(hero);
        p.draw_brand_mark(RectF::new(x + 16.0, *y + 18.0, 54.0, 54.0), true);
        p.draw_text(
            &format!("WindowWings v{}", env!("CARGO_PKG_VERSION")),
            RectF::new(x + 84.0, *y + 18.0, w - 100.0, 24.0),
            &p.d2d.fonts.title,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );
        p.draw_text(
            s.pick(
                "原生 Rust + Win32 + Direct2D 便携桌面分区与区域共享工具",
                "Native Rust + Win32 + Direct2D display zone & region sharing utility",
            ),
            RectF::new(x + 84.0, *y + 44.0, w - 100.0, 20.0),
            &p.d2d.fonts.body,
            p.palette.text_secondary,
            text_align_left(),
            para_align_center(),
        );
        p.draw_text(
            "Windows 10 / 11 x64 · Zero External Runtime",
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
            s.pick("累计窗口摆放次数（仅本机）", "Windows Snapped (Local Only)"),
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
            s.pick("累计区域共享次数（仅本机）", "Regions Shared (Local Only)"),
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
            s.pick("自动检查更新", "Automatically check for updates"),
            s.pick(
                "配置更新源后生效",
                "Applies once an update source is configured",
            ),
            state.updates.auto_check,
            SettingsAction::ToggleAutoCheckUpdate,
        );
        *y += self.draw_toggle_row(
            p,
            x,
            *y,
            w,
            s.pick(
                "发现新版本时自动后台下载",
                "Auto-download updates in background",
            ),
            s.pick(
                "配置更新源后生效",
                "Applies once an update source is configured",
            ),
            state.updates.auto_download,
            SettingsAction::ToggleAutoDownloadUpdate,
        );

        // Check now card
        let upd_card = RectF::new(x, *y, w, 58.0);
        p.draw_card(upd_card);
        p.draw_text(
            if state.updates.last_check_status.is_empty() {
                s.pick(
                    "当前构建没有配置更新源。",
                    "This build has no update source configured.",
                )
            } else {
                &state.updates.last_check_status
            },
            RectF::new(x + 14.0, *y + 18.0, w - 148.0, 22.0),
            &p.d2d.fonts.body,
            p.palette.text_secondary,
            text_align_left(),
            para_align_center(),
        );
        let chk_btn = RectF::new(x + w - 126.0, *y + 14.0, 112.0, 30.0);
        p.draw_button(
            chk_btn,
            s.pick("立即检查更新", "Check Now"),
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
            s.pick("打开诊断日志", "Open Diagnostics Log"),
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
