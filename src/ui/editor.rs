use crate::model::i18n::Strings;
use crate::model::layout::{DividerOrientation, Layout, SharedDivider, ZoneRect, BPS_MAX};
use crate::model::state::AppState;
use crate::ui::d2d::{
    para_align_center, text_align_center, text_align_left, text_align_right, CursorKind,
    D2dContext, HitRegion, Painter, RectF,
};
use crate::ui::theme::{rgba, ThemePalette};

pub const EDITOR_DEFAULT_W: f32 = 980.0;
pub const EDITOR_DEFAULT_H: f32 = 660.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorAction {
    SelectLayout(usize),
    NewLayout,
    DuplicateLayout,
    DeleteLayout,
    RestoreDefaults,
    SelectZone(usize),
    DragDivider(usize),
    SplitVertical,
    SplitHorizontal,
    MergeSelected,
    Template2Col,
    Template3Col,
    Template2x2,
    TemplateLeftPrimary,
    ToggleLivePreview,
    FocusNameInput,
    CycleRefMonitor,
    NudgeWidth(i32),
    NudgeHeight(i32),
    Cancel,
    SaveAndApply,
}

pub struct EditorView {
    pub draft_layouts: Vec<Layout>,
    pub selected_layout_idx: usize,
    pub selected_zone_idx: usize,
    pub ref_monitor_idx: usize,
    pub live_preview: bool,
    pub dirty: bool,
    pub editing_name: bool,
    pub next_temp_id: u32,

    pub hits: Vec<HitRegion<EditorAction>>,
    pub hovered: Option<EditorAction>,
    pub canvas_rect: RectF,
    pub cached_dividers: Vec<SharedDivider>,
    pub active_drag: Option<SharedDivider>,
}

impl EditorView {
    pub fn new_from_state(state: &AppState) -> Self {
        let cur_mon = state.selected_monitor();
        let selected_layout_idx = state
            .layouts
            .iter()
            .position(|l| l.id == cur_mon.layout_id)
            .unwrap_or(0);

        Self {
            draft_layouts: state.layouts.clone(),
            selected_layout_idx,
            selected_zone_idx: 0,
            ref_monitor_idx: state.selected_monitor_idx,
            live_preview: false,
            dirty: false,
            editing_name: false,
            next_temp_id: state.next_custom_id,
            hits: Vec::new(),
            hovered: None,
            canvas_rect: RectF::new(0.0, 0.0, 1.0, 1.0),
            cached_dividers: Vec::new(),
            active_drag: None,
        }
    }

    pub fn current_layout(&self) -> &Layout {
        let idx = self
            .selected_layout_idx
            .min(self.draft_layouts.len().saturating_sub(1));
        &self.draft_layouts[idx]
    }

    pub fn current_layout_mut(&mut self) -> &mut Layout {
        let idx = self
            .selected_layout_idx
            .min(self.draft_layouts.len().saturating_sub(1));
        &mut self.draft_layouts[idx]
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<(EditorAction, CursorKind)> {
        for h in self.hits.iter().rev() {
            if h.rect.contains(x, y) {
                return Some((h.action.clone(), h.cursor));
            }
        }
        None
    }

    pub fn handle_drag_move(&mut self, dip_x: f32, dip_y: f32) -> bool {
        let Some(div) = self.active_drag.clone() else {
            return false;
        };
        let c = self.canvas_rect;
        if c.w <= 1.0 || c.h <= 1.0 {
            return false;
        }
        let target_bps = match div.orientation {
            DividerOrientation::Vertical => {
                (((dip_x - c.x) / c.w).clamp(0.0, 1.0) * BPS_MAX as f32).round() as i32
            }
            DividerOrientation::Horizontal => {
                (((dip_y - c.y) / c.h).clamp(0.0, 1.0) * BPS_MAX as f32).round() as i32
            }
        };

        let new_pos = self.current_layout_mut().move_divider(&div, target_bps, 100);
        if let Some(ref mut active) = self.active_drag {
            active.pos_bps = new_pos;
        }
        self.dirty = true;
        true
    }

    pub fn handle_char(&mut self, ch: char, strings: Strings) -> bool {
        if !self.editing_name {
            return false;
        }
        if ch == '\r' || ch == '\n' || ch == '\x1b' {
            self.editing_name = false;
            return true;
        }
        if ch.is_control() && ch != '\x08' {
            return false;
        }
        let layout = self.current_layout_mut();
        let mut name = layout.display_name(strings).into_owned();
        if ch == '\x08' {
            name.pop();
        } else if name.chars().count() < 28 {
            name.push(ch);
        } else {
            return true;
        }
        layout.name = name;
        layout.name_is_custom = true;
        self.dirty = true;
        true
    }

    pub fn apply_action(&mut self, action: EditorAction, state: &AppState) -> EditorCommand {
        if action != EditorAction::FocusNameInput {
            self.editing_name = false;
        }
        match action {
            EditorAction::SelectLayout(idx) => {
                if idx < self.draft_layouts.len() {
                    self.selected_layout_idx = idx;
                    self.selected_zone_idx = 0;
                }
            }
            EditorAction::NewLayout => {
                let id = format!("custom-{}", self.next_temp_id);
                let name = state
                    .strings()
                    .format(
                        "editor-new-layout-name",
                        [("number", self.next_temp_id.into())],
                    )
                    .into_owned();
                self.next_temp_id += 1;
                self.draft_layouts.push(Layout {
                    id,
                    name,
                    builtin_key: None,
                    name_is_custom: true,
                    zones: vec![
                        ZoneRect::new(0, 0, 5_000, BPS_MAX),
                        ZoneRect::new(5_000, 0, BPS_MAX, BPS_MAX),
                    ],
                });
                self.selected_layout_idx = self.draft_layouts.len() - 1;
                self.selected_zone_idx = 0;
                self.dirty = true;
            }
            EditorAction::DuplicateLayout => {
                let mut cloned = self.current_layout().clone();
                cloned.id = format!("custom-{}", self.next_temp_id);
                let strings = state.strings();
                cloned.name = strings
                    .format(
                        "editor-copy-layout-name",
                        [("name", cloned.display_name(strings).into())],
                    )
                    .into_owned();
                cloned.name_is_custom = true;
                cloned.builtin_key = None;
                self.next_temp_id += 1;
                self.draft_layouts.push(cloned);
                self.selected_layout_idx = self.draft_layouts.len() - 1;
                self.selected_zone_idx = 0;
                self.dirty = true;
            }
            EditorAction::DeleteLayout => {
                if self.draft_layouts.len() > 1 {
                    self.draft_layouts.remove(self.selected_layout_idx);
                    self.selected_layout_idx = self
                        .selected_layout_idx
                        .min(self.draft_layouts.len().saturating_sub(1));
                    self.selected_zone_idx = 0;
                    self.dirty = true;
                }
            }
            EditorAction::RestoreDefaults => {
                let mut added = 0;
                for preset in Layout::builtin_presets() {
                    let exists = self
                        .draft_layouts
                        .iter()
                        .any(|l| l.builtin_key == preset.builtin_key || l.id == preset.id);
                    if !exists {
                        self.draft_layouts.insert(added, preset);
                        added += 1;
                    }
                }
                if added > 0 {
                    self.dirty = true;
                }
            }
            EditorAction::SelectZone(zi) => {
                self.selected_zone_idx = zi;
            }
            EditorAction::DragDivider(div_idx) => {
                if let Some(div) = self.cached_dividers.get(div_idx).cloned() {
                    self.active_drag = Some(div);
                }
            }
            EditorAction::SplitVertical => {
                let zi = self.selected_zone_idx;
                if let Some(new_idx) = self.current_layout_mut().split_vertical(zi) {
                    self.selected_zone_idx = new_idx;
                    self.dirty = true;
                }
            }
            EditorAction::SplitHorizontal => {
                let zi = self.selected_zone_idx;
                if let Some(new_idx) = self.current_layout_mut().split_horizontal(zi) {
                    self.selected_zone_idx = new_idx;
                    self.dirty = true;
                }
            }
            EditorAction::MergeSelected => {
                let zi = self.selected_zone_idx;
                if let Some(surviving) = self.current_layout_mut().merge_with_neighbor(zi) {
                    self.selected_zone_idx = surviving;
                    self.dirty = true;
                }
            }
            EditorAction::Template2Col => {
                self.current_layout_mut().apply_grid_template(2, 1);
                self.selected_zone_idx = 0;
                self.dirty = true;
            }
            EditorAction::Template3Col => {
                self.current_layout_mut().apply_grid_template(3, 1);
                self.selected_zone_idx = 0;
                self.dirty = true;
            }
            EditorAction::Template2x2 => {
                self.current_layout_mut().apply_grid_template(2, 2);
                self.selected_zone_idx = 0;
                self.dirty = true;
            }
            EditorAction::TemplateLeftPrimary => {
                self.current_layout_mut().apply_left_primary_template();
                self.selected_zone_idx = 0;
                self.dirty = true;
            }
            EditorAction::ToggleLivePreview => {
                self.live_preview = !self.live_preview;
            }
            EditorAction::FocusNameInput => {
                self.editing_name = true;
            }
            EditorAction::CycleRefMonitor => {
                if !state.monitors.is_empty() {
                    self.ref_monitor_idx = (self.ref_monitor_idx + 1) % state.monitors.len();
                }
            }
            EditorAction::NudgeWidth(delta) => {
                let zi = self.selected_zone_idx;
                if self.current_layout_mut().nudge_zone_dimension(zi, true, delta) {
                    self.dirty = true;
                }
            }
            EditorAction::NudgeHeight(delta) => {
                let zi = self.selected_zone_idx;
                if self.current_layout_mut().nudge_zone_dimension(zi, false, delta) {
                    self.dirty = true;
                }
            }
            EditorAction::Cancel => return EditorCommand::CancelAndClose,
            EditorAction::SaveAndApply => return EditorCommand::SaveAndApply,
        }
        EditorCommand::Continue
    }

    pub fn render(&mut self, p: &Painter, state: &AppState, width: f32, height: f32) {
        self.hits.clear();
        let s = state.strings();
        let is_hovered = |act: &EditorAction| self.hovered.as_ref() == Some(act);

        p.fill_rect(RectF::new(0.0, 0.0, width, height), p.palette.bg_canvas);

        let left_w = 228.0;
        let right_w = 246.0;
        let footer_h = 56.0;
        let main_h = (height - footer_h).max(200.0);

        // ============================================================
        // 1. Left Sidebar: Layout Library
        // ============================================================
        let left_pane = RectF::new(0.0, 0.0, left_w, main_h);
        p.fill_rect(left_pane, p.palette.bg_surface);
        p.draw_line(
            left_w,
            0.0,
            left_w,
            main_h,
            p.palette.border_subtle,
            1.0,
        );

        p.draw_text(
            &s.text("editor-layouts"),
            RectF::new(14.0, 14.0, 120.0, 22.0),
            &p.d2d.fonts.heading,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );

        let new_btn = RectF::new(left_w - 78.0, 12.0, 64.0, 26.0);
        p.draw_button(
            new_btn,
            &s.text("new-layout"),
            true,
            false,
            is_hovered(&EditorAction::NewLayout),
            false,
        );
        self.hits.push(HitRegion {
            rect: new_btn,
            action: EditorAction::NewLayout,
            cursor: CursorKind::Hand,
        });

        // Layout list items
        let mut ly = 50.0;
        let list_bottom = main_h - 84.0;
        for (idx, lay) in self.draft_layouts.iter().enumerate() {
            if ly + 52.0 > list_bottom {
                break;
            }
            let item_r = RectF::new(10.0, ly, left_w - 20.0, 50.0);
            let selected = idx == self.selected_layout_idx;
            let hovered = is_hovered(&EditorAction::SelectLayout(idx));

            let bg = if selected {
                p.palette.accent_soft
            } else if hovered {
                p.palette.bg_hover
            } else {
                p.palette.bg_surface
            };
            p.fill_round_rect(item_r, 8.0, bg);
            if selected {
                p.stroke_round_rect(item_r, 8.0, p.palette.accent, 1.3);
            }

            // Mini geometric thumbnail
            let thumb = RectF::new(item_r.x + 8.0, item_r.y + 9.0, 48.0, 32.0);
            p.draw_layout_thumbnail(thumb, lay, selected);

            p.draw_text(
                &lay.display_name(s),
                RectF::new(thumb.right() + 10.0, item_r.y + 7.0, item_r.w - 72.0, 19.0),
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
            let kind = if lay.builtin_key.is_some() {
                "editor-preset"
            } else {
                "editor-custom"
            };
            let sub = s.format(
                "editor-layout-summary",
                [
                    ("count", lay.zones.len().into()),
                    ("kind", s.text(kind).into()),
                ],
            );
            p.draw_text(
                &sub,
                RectF::new(thumb.right() + 10.0, item_r.y + 26.0, item_r.w - 72.0, 16.0),
                &p.d2d.fonts.caption,
                p.palette.text_secondary,
                text_align_left(),
                para_align_center(),
            );

            self.hits.push(HitRegion {
                rect: item_r,
                action: EditorAction::SelectLayout(idx),
                cursor: CursorKind::Hand,
            });
            ly += 56.0;
        }

        // Bottom sidebar actions: Copy / Delete + Restore Defaults
        let dup_btn = RectF::new(12.0, main_h - 76.0, (left_w - 30.0) / 2.0, 28.0);
        let del_btn = RectF::new(dup_btn.right() + 6.0, main_h - 76.0, dup_btn.w, 28.0);
        let can_delete = self.draft_layouts.len() > 1;
        p.draw_button(
            dup_btn,
            &s.text("duplicate"),
            false,
            false,
            is_hovered(&EditorAction::DuplicateLayout),
            false,
        );
        self.hits.push(HitRegion {
            rect: dup_btn,
            action: EditorAction::DuplicateLayout,
            cursor: CursorKind::Hand,
        });

        p.draw_button(
            del_btn,
            &s.text("delete"),
            false,
            true,
            is_hovered(&EditorAction::DeleteLayout),
            !can_delete,
        );
        if can_delete {
            self.hits.push(HitRegion {
                rect: del_btn,
                action: EditorAction::DeleteLayout,
                cursor: CursorKind::Hand,
            });
        }

        let restore_btn = RectF::new(12.0, main_h - 40.0, left_w - 24.0, 28.0);
        p.draw_button(
            restore_btn,
            &s.text("restore-defaults"),
            false,
            false,
            is_hovered(&EditorAction::RestoreDefaults),
            false,
        );
        self.hits.push(HitRegion {
            rect: restore_btn,
            action: EditorAction::RestoreDefaults,
            cursor: CursorKind::Hand,
        });

        // ============================================================
        // 2. Center Interactive 2D Grid Canvas
        // ============================================================
        let center_x = left_w;
        let center_w = (width - left_w - right_w).max(240.0);

        // Top toolbar inside center area
        let tb_y = 12.0;
        let mut tx = center_x + 16.0;
        let cur_layout = self.current_layout().clone();
        let selected_z = self
            .selected_zone_idx
            .min(cur_layout.zones.len().saturating_sub(1));
        let can_merge = cur_layout.find_mergeable_neighbor(selected_z).is_some();

        let split_v_r = RectF::new(tx, tb_y, 82.0, 30.0);
        p.draw_button(
            split_v_r,
            &s.text("split-v"),
            false,
            false,
            is_hovered(&EditorAction::SplitVertical),
            false,
        );
        self.hits.push(HitRegion {
            rect: split_v_r,
            action: EditorAction::SplitVertical,
            cursor: CursorKind::Hand,
        });
        tx = split_v_r.right() + 6.0;

        let split_h_r = RectF::new(tx, tb_y, 82.0, 30.0);
        p.draw_button(
            split_h_r,
            &s.text("split-h"),
            false,
            false,
            is_hovered(&EditorAction::SplitHorizontal),
            false,
        );
        self.hits.push(HitRegion {
            rect: split_h_r,
            action: EditorAction::SplitHorizontal,
            cursor: CursorKind::Hand,
        });
        tx = split_h_r.right() + 6.0;

        let merge_r = RectF::new(tx, tb_y, 76.0, 30.0);
        p.draw_button(
            merge_r,
            &s.text("merge"),
            false,
            false,
            is_hovered(&EditorAction::MergeSelected),
            !can_merge,
        );
        if can_merge {
            self.hits.push(HitRegion {
                rect: merge_r,
                action: EditorAction::MergeSelected,
                cursor: CursorKind::Hand,
            });
        }

        // Live preview toggle aligned right of toolbar
        let live_r = RectF::new(center_x + center_w - 134.0, tb_y, 118.0, 30.0);
        p.draw_pill(
            live_r,
            &s.text("live-preview"),
            self.live_preview,
            is_hovered(&EditorAction::ToggleLivePreview),
        );
        self.hits.push(HitRegion {
            rect: live_r,
            action: EditorAction::ToggleLivePreview,
            cursor: CursorKind::Hand,
        });

        // Monitor reference bounds
        let ref_mon = &state.monitors[self
            .ref_monitor_idx
            .min(state.monitors.len().saturating_sub(1))];
        let bounds = ref_mon.active_bounds();

        // Aspect-fit interactive canvas frame
        let avail = RectF::new(
            center_x + 24.0,
            62.0,
            (center_w - 48.0).max(160.0),
            (main_h - 110.0).max(140.0),
        );
        let aspect = (bounds.width().max(1) as f32) / (bounds.height().max(1) as f32);
        let (cw, ch) = if avail.w / avail.h > aspect {
            (avail.h * aspect, avail.h)
        } else {
            (avail.w, avail.w / aspect)
        };
        let canvas = RectF::new(
            avail.x + (avail.w - cw) / 2.0,
            avail.y + (avail.h - ch) / 2.0,
            cw,
            ch,
        );
        self.canvas_rect = canvas;

        // Monitor bezel shadow/frame
        p.fill_round_rect(
            RectF::new(canvas.x - 8.0, canvas.y - 8.0, canvas.w + 16.0, canvas.h + 16.0),
            12.0,
            p.palette.bg_surface,
        );
        p.stroke_round_rect(
            RectF::new(canvas.x - 8.0, canvas.y - 8.0, canvas.w + 16.0, canvas.h + 16.0),
            12.0,
            p.palette.border_strong,
            1.2,
        );
        p.fill_round_rect(canvas, 6.0, p.palette.bg_canvas);

        // Draw zones
        for (zi, zone) in cur_layout.zones.iter().enumerate() {
            let zx = canvas.x + canvas.w * (zone.left as f32 / BPS_MAX as f32);
            let zy = canvas.y + canvas.h * (zone.top as f32 / BPS_MAX as f32);
            let zw = canvas.w * (zone.width_bps() as f32 / BPS_MAX as f32);
            let zh = canvas.h * (zone.height_bps() as f32 / BPS_MAX as f32);
            let zr = RectF::new(zx + 3.0, zy + 3.0, (zw - 6.0).max(8.0), (zh - 6.0).max(8.0));

            let selected = zi == selected_z;
            let hovered = is_hovered(&EditorAction::SelectZone(zi));

            let (fill, border, bw) = if selected {
                (p.palette.accent_soft, p.palette.accent, 2.2)
            } else if hovered {
                (p.palette.bg_hover, p.palette.border_strong, 1.4)
            } else {
                (p.palette.bg_surface, p.palette.border_subtle, 1.1)
            };

            p.fill_round_rect(zr, 7.0, fill);
            p.stroke_round_rect(zr, 7.0, border, bw);

            let px = zone.project(bounds);
            let mid_y = zr.y + zr.h / 2.0;

            p.draw_text(
                &format!("{}", zi + 1),
                RectF::new(zr.x, mid_y - 26.0, zr.w, 26.0),
                &p.d2d.fonts.badge_lg,
                if selected {
                    p.palette.accent
                } else {
                    p.palette.text_primary
                },
                text_align_center(),
                para_align_center(),
            );
            if zr.w > 56.0 && zr.h > 64.0 {
                p.draw_text(
                    &s.format(
                        "relative-size",
                        [
                            ("width", format!("{:.0}", zone.width_pct()).into()),
                            ("height", format!("{:.0}", zone.height_pct()).into()),
                        ],
                    ),
                    RectF::new(zr.x, mid_y + 2.0, zr.w, 16.0),
                    &p.d2d.fonts.caption,
                    p.palette.text_primary,
                    text_align_center(),
                    para_align_center(),
                );
                p.draw_text(
                    &s.pixel_size(px.width(), px.height()),
                    RectF::new(zr.x, mid_y + 18.0, zr.w, 16.0),
                    &p.d2d.fonts.micro,
                    p.palette.text_secondary,
                    text_align_center(),
                    para_align_center(),
                );
            }

            self.hits.push(HitRegion {
                rect: zr,
                action: EditorAction::SelectZone(zi),
                cursor: CursorKind::Hand,
            });
        }

        // Draw draggable shared divider handles on top of zones
        self.cached_dividers = cur_layout.shared_dividers();
        for (di, div) in self.cached_dividers.iter().enumerate() {
            let hovered = is_hovered(&EditorAction::DragDivider(di));
            let dragging = self
                .active_drag
                .as_ref()
                .map(|a| a.orientation == div.orientation && a.before_zones == div.before_zones)
                .unwrap_or(false);

            let (hit_r, handle_r, cursor) = match div.orientation {
                DividerOrientation::Vertical => {
                    let x = canvas.x + canvas.w * (div.pos_bps as f32 / BPS_MAX as f32);
                    let y0 = canvas.y + canvas.h * (div.start_bps as f32 / BPS_MAX as f32);
                    let y1 = canvas.y + canvas.h * (div.end_bps as f32 / BPS_MAX as f32);
                    let mid = (y0 + y1) / 2.0;
                    (
                        RectF::new(x - 7.0, y0 + 6.0, 14.0, (y1 - y0 - 12.0).max(16.0)),
                        RectF::new(x - 3.0, mid - 18.0, 6.0, 36.0),
                        CursorKind::SizeWE,
                    )
                }
                DividerOrientation::Horizontal => {
                    let y = canvas.y + canvas.h * (div.pos_bps as f32 / BPS_MAX as f32);
                    let x0 = canvas.x + canvas.w * (div.start_bps as f32 / BPS_MAX as f32);
                    let x1 = canvas.x + canvas.w * (div.end_bps as f32 / BPS_MAX as f32);
                    let mid = (x0 + x1) / 2.0;
                    (
                        RectF::new(x0 + 6.0, y - 7.0, (x1 - x0 - 12.0).max(16.0), 14.0),
                        RectF::new(mid - 18.0, y - 3.0, 36.0, 6.0),
                        CursorKind::SizeNS,
                    )
                }
            };

            let col = if dragging || hovered {
                p.palette.accent
            } else {
                rgba(p.palette.accent_rgb, 0.55)
            };
            p.fill_round_rect(handle_r, 3.0, col);

            self.hits.push(HitRegion {
                rect: hit_r,
                action: EditorAction::DragDivider(di),
                cursor,
            });
        }

        // Helper hint below canvas
        p.draw_text(
            &s.text("editor-canvas-hint"),
            RectF::new(center_x + 16.0, main_h - 32.0, center_w - 32.0, 20.0),
            &p.d2d.fonts.caption,
            p.palette.text_secondary,
            text_align_center(),
            para_align_center(),
        );

        // ============================================================
        // 3. Right Inspector Panel
        // ============================================================
        let rx = width - right_w;
        p.fill_rect(RectF::new(rx, 0.0, right_w, main_h), p.palette.bg_surface);
        p.draw_line(rx, 0.0, rx, main_h, p.palette.border_subtle, 1.0);

        let mut iy = 16.0;
        let ix = rx + 14.0;
        let iw = right_w - 28.0;

        // Layout name field
        p.draw_section_label(&s.text("editor-layout-name"), ix, iy, iw);
        iy += 20.0;
        let name_box = RectF::new(ix, iy, iw, 32.0);
        p.fill_round_rect(name_box, 7.0, p.palette.bg_canvas);
        p.stroke_round_rect(
            name_box,
            7.0,
            if self.editing_name {
                p.palette.accent
            } else {
                p.palette.border_strong
            },
            if self.editing_name { 1.6 } else { 1.0 },
        );
        let mut shown_name = cur_layout.display_name(s);
        if self.editing_name {
            shown_name.to_mut().push('|');
        }
        p.draw_text(
            &shown_name,
            RectF::new(name_box.x + 10.0, name_box.y, name_box.w - 20.0, name_box.h),
            &p.d2d.fonts.body_bold,
            p.palette.text_primary,
            text_align_left(),
            para_align_center(),
        );
        self.hits.push(HitRegion {
            rect: name_box,
            action: EditorAction::FocusNameInput,
            cursor: CursorKind::IBeam,
        });
        iy += 46.0;

        // Reference monitor selector
        p.draw_section_label(&s.text("editor-reference-monitor"), ix, iy, iw);
        iy += 20.0;
        let mon_btn = RectF::new(ix, iy, iw, 34.0);
        let mon_label = s.format(
            "display-summary",
            [
                ("name", ref_mon.display_name(s).into()),
                ("resolution", ref_mon.resolution_label(s).into()),
            ],
        );
        p.draw_button(
            mon_btn,
            &mon_label,
            false,
            false,
            is_hovered(&EditorAction::CycleRefMonitor),
            false,
        );
        self.hits.push(HitRegion {
            rect: mon_btn,
            action: EditorAction::CycleRefMonitor,
            cursor: CursorKind::Hand,
        });
        iy += 48.0;

        // Quick Grid Templates
        p.draw_section_label(&s.text("editor-templates"), ix, iy, iw);
        iy += 20.0;
        let tpl_w = (iw - 6.0) / 2.0;
        let tpls = [
            (
                &s.text("editor-template-two-columns"),
                EditorAction::Template2Col,
            ),
            (
                &s.text("editor-template-three-columns"),
                EditorAction::Template3Col,
            ),
            (&s.text("editor-template-grid"), EditorAction::Template2x2),
            (
                &s.text("editor-template-stack"),
                EditorAction::TemplateLeftPrimary,
            ),
        ];
        for (ti, (label, act)) in tpls.into_iter().enumerate() {
            let r = ti / 2;
            let c = ti % 2;
            let tr = RectF::new(ix + c as f32 * (tpl_w + 6.0), iy + r as f32 * 34.0, tpl_w, 28.0);
            p.draw_button(tr, label, false, false, is_hovered(&act), false);
            self.hits.push(HitRegion {
                rect: tr,
                action: act,
                cursor: CursorKind::Hand,
            });
        }
        iy += 82.0;

        // Selected Zone Inspector Card
        if let Some(z) = cur_layout.zones.get(selected_z) {
            let px = z.project(bounds);
            let zcard = RectF::new(ix, iy, iw, 210.0);
            p.fill_round_rect(zcard, 9.0, p.palette.bg_canvas);
            p.stroke_round_rect(zcard, 9.0, p.palette.border_subtle, 1.0);

            p.draw_text(
                &s.format(
                    "editor-selected-zone",
                    [("number", (selected_z + 1).into())],
                ),
                RectF::new(zcard.x + 12.0, zcard.y + 10.0, zcard.w - 24.0, 20.0),
                &p.d2d.fonts.body_bold,
                p.palette.accent,
                text_align_left(),
                para_align_center(),
            );

            let rows_info = [
                (
                    &s.text("editor-zone-position"),
                    s.format(
                        "relative-position",
                        [
                            ("x", format!("{:.0}", z.left as f32 / 100.0).into()),
                            ("y", format!("{:.0}", z.top as f32 / 100.0).into()),
                        ],
                    ),
                ),
                (
                    &s.text("editor-zone-ratio"),
                    s.format(
                        "relative-size",
                        [
                            ("width", format!("{:.1}", z.width_pct()).into()),
                            ("height", format!("{:.1}", z.height_pct()).into()),
                        ],
                    ),
                ),
                (
                    &s.text("editor-zone-size"),
                    s.pixel_size(px.width(), px.height()),
                ),
                (
                    &s.text("editor-zone-rect"),
                    s.format(
                        "pixel-position",
                        [("x", px.left.into()), ("y", px.top.into())],
                    ),
                ),
            ];
            let mut ry = zcard.y + 38.0;
            for (k, v) in rows_info {
                p.draw_text(
                    k,
                    RectF::new(zcard.x + 12.0, ry, 92.0, 18.0),
                    &p.d2d.fonts.caption,
                    p.palette.text_secondary,
                    text_align_left(),
                    para_align_center(),
                );
                p.draw_text(
                    &v,
                    RectF::new(zcard.x + 100.0, ry, zcard.w - 112.0, 18.0),
                    &p.d2d.fonts.caption,
                    p.palette.text_primary,
                    text_align_right(),
                    para_align_center(),
                );
                ry += 22.0;
            }

            // Width & Height +/- 1% nudge controls
            ry += 8.0;
            let nudge_w_m = RectF::new(zcard.x + 12.0, ry, 46.0, 26.0);
            let nudge_w_p = RectF::new(zcard.right() - 58.0, ry, 46.0, 26.0);
            p.draw_button(
                nudge_w_m,
                "-1%",
                false,
                false,
                is_hovered(&EditorAction::NudgeWidth(-100)),
                false,
            );
            p.draw_text(
                &s.text("editor-zone-width"),
                RectF::new(nudge_w_m.right(), ry, nudge_w_p.x - nudge_w_m.right(), 26.0),
                &p.d2d.fonts.caption,
                p.palette.text_secondary,
                text_align_center(),
                para_align_center(),
            );
            p.draw_button(
                nudge_w_p,
                "+1%",
                false,
                false,
                is_hovered(&EditorAction::NudgeWidth(100)),
                false,
            );
            self.hits.push(HitRegion {
                rect: nudge_w_m,
                action: EditorAction::NudgeWidth(-100),
                cursor: CursorKind::Hand,
            });
            self.hits.push(HitRegion {
                rect: nudge_w_p,
                action: EditorAction::NudgeWidth(100),
                cursor: CursorKind::Hand,
            });

            ry += 32.0;
            let nudge_h_m = RectF::new(zcard.x + 12.0, ry, 46.0, 26.0);
            let nudge_h_p = RectF::new(zcard.right() - 58.0, ry, 46.0, 26.0);
            p.draw_button(
                nudge_h_m,
                "-1%",
                false,
                false,
                is_hovered(&EditorAction::NudgeHeight(-100)),
                false,
            );
            p.draw_text(
                &s.text("editor-zone-height"),
                RectF::new(nudge_h_m.right(), ry, nudge_h_p.x - nudge_h_m.right(), 26.0),
                &p.d2d.fonts.caption,
                p.palette.text_secondary,
                text_align_center(),
                para_align_center(),
            );
            p.draw_button(
                nudge_h_p,
                "+1%",
                false,
                false,
                is_hovered(&EditorAction::NudgeHeight(100)),
                false,
            );
            self.hits.push(HitRegion {
                rect: nudge_h_m,
                action: EditorAction::NudgeHeight(-100),
                cursor: CursorKind::Hand,
            });
            self.hits.push(HitRegion {
                rect: nudge_h_p,
                action: EditorAction::NudgeHeight(100),
                cursor: CursorKind::Hand,
            });
        }

        // ============================================================
        // 4. Bottom Action Bar
        // ============================================================
        let bar_y = main_h;
        p.fill_rect(RectF::new(0.0, bar_y, width, footer_h), p.palette.bg_surface);
        p.draw_line(0.0, bar_y, width, bar_y, p.palette.border_subtle, 1.0);

        let status_msg = if self.dirty {
            &s.text("editor-unsaved")
        } else {
            &s.text("editor-saved")
        };
        p.draw_text(
            status_msg,
            RectF::new(16.0, bar_y, 260.0, footer_h),
            &p.d2d.fonts.body,
            if self.dirty {
                p.palette.accent
            } else {
                p.palette.text_secondary
            },
            text_align_left(),
            para_align_center(),
        );

        let save_btn = RectF::new(width - 134.0, bar_y + 12.0, 118.0, 32.0);
        let cancel_btn = RectF::new(save_btn.x - 94.0, bar_y + 12.0, 84.0, 32.0);

        p.draw_button(
            cancel_btn,
            &s.text("cancel"),
            false,
            false,
            is_hovered(&EditorAction::Cancel),
            false,
        );
        self.hits.push(HitRegion {
            rect: cancel_btn,
            action: EditorAction::Cancel,
            cursor: CursorKind::Hand,
        });

        p.draw_button(
            save_btn,
            &s.text("save-apply"),
            true,
            false,
            is_hovered(&EditorAction::SaveAndApply),
            false,
        );
        self.hits.push(HitRegion {
            rect: save_btn,
            action: EditorAction::SaveAndApply,
            cursor: CursorKind::Hand,
        });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorCommand {
    Continue,
    CancelAndClose,
    SaveAndApply,
}

pub fn render_editor_frame(
    view: &mut EditorView,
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
