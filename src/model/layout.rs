use std::borrow::Cow;

use crate::model::i18n::Strings;

/// Basis points scale: 10_000 == 100.00%.
/// Using integer basis points guarantees exact shared boundaries with zero float drift.
pub const BPS_MAX: i32 = 10_000;
pub const MIN_ZONE_BPS: i32 = 1_000; // 10% minimum dimension

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PixelRect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn width(&self) -> i32 {
        self.right - self.left
    }

    pub const fn height(&self) -> i32 {
        self.bottom - self.top
    }

    pub fn center(self) -> (i32, i32) {
        (self.left + self.width() / 2, self.top + self.height() / 2)
    }

    pub fn contains(self, (x, y): (i32, i32)) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    pub fn overlap_area(self, other: Self) -> i64 {
        let width = (self.right.min(other.right) - self.left.max(other.left)).max(0);
        let height = (self.bottom.min(other.bottom) - self.top.max(other.top)).max(0);
        i64::from(width) * i64::from(height)
    }

    pub fn distance_squared(self, (x, y): (i32, i32)) -> i64 {
        let dx = i64::from((self.left - x).max(x - self.right).max(0));
        let dy = i64::from((self.top - y).max(y - self.bottom).max(0));
        dx * dx + dy * dy
    }
}

/// Normalized rectangle in basis points [0, 10_000].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ZoneRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl ZoneRect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn width_bps(&self) -> i32 {
        self.right - self.left
    }

    pub const fn height_bps(&self) -> i32 {
        self.bottom - self.top
    }

    pub fn width_pct(&self) -> f32 {
        self.width_bps() as f32 / 100.0
    }

    pub fn height_pct(&self) -> f32 {
        self.height_bps() as f32 / 100.0
    }

    /// Project normalized coordinates onto a monitor/work-area rectangle using
    /// shared boundary rounding so adjacent zones never leave 1px seams.
    pub fn project(&self, bounds: PixelRect) -> PixelRect {
        let map_axis = |start: i32, span: i32, bps: i32| -> i32 {
            let num = (span as i64) * (bps as i64) + (BPS_MAX as i64 / 2);
            start + (num / BPS_MAX as i64) as i32
        };
        PixelRect {
            left: map_axis(bounds.left, bounds.width(), self.left),
            top: map_axis(bounds.top, bounds.height(), self.top),
            right: map_axis(bounds.left, bounds.width(), self.right),
            bottom: map_axis(bounds.top, bounds.height(), self.bottom),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DividerOrientation {
    /// Vertical line separating left/right zones (moves horizontally).
    Vertical,
    /// Horizontal line separating top/bottom zones (moves vertically).
    Horizontal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedDivider {
    pub orientation: DividerOrientation,
    /// Position along the perpendicular axis in basis points (x for Vertical, y for Horizontal).
    pub pos_bps: i32,
    /// Span start/end along the parallel axis in basis points.
    pub start_bps: i32,
    pub end_bps: i32,
    /// Indices of zones whose right (or bottom) edge touches this divider.
    pub before_zones: Vec<usize>,
    /// Indices of zones whose left (or top) edge touches this divider.
    pub after_zones: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Layout {
    pub id: String,
    pub name: String,
    pub builtin_key: Option<String>,
    #[serde(default)]
    pub name_is_custom: bool,
    pub zones: Vec<ZoneRect>,
}

impl Layout {
    pub fn display_name(&self, strings: Strings) -> Cow<'_, str> {
        // Settings from earlier versions stored the default preset names as text.
        if !self.name_is_custom {
            let key = match (self.builtin_key.as_deref(), self.name.as_str()) {
                (Some("preset-100"), "100%") => "preset-100",
                (Some("preset-50-50"), "50 / 50") => "preset-50-50",
                (Some("preset-thirds"), "等宽三栏") => "preset-thirds",
                (Some("preset-25-50-25"), "25 / 50 / 25") => "preset-25-50-25",
                _ => return Cow::Borrowed(&self.name),
            };
            return strings.text(key);
        }
        Cow::Borrowed(&self.name)
    }

    pub fn builtin_presets() -> Vec<Layout> {
        vec![
            Layout {
                id: "preset-100".to_string(),
                name: "100%".to_string(),
                builtin_key: Some("preset-100".to_string()),
                name_is_custom: false,
                zones: vec![ZoneRect::new(0, 0, BPS_MAX, BPS_MAX)],
            },
            Layout {
                id: "preset-50-50".to_string(),
                name: "50 / 50".to_string(),
                builtin_key: Some("preset-50-50".to_string()),
                name_is_custom: false,
                zones: vec![
                    ZoneRect::new(0, 0, 5_000, BPS_MAX),
                    ZoneRect::new(5_000, 0, BPS_MAX, BPS_MAX),
                ],
            },
            Layout {
                id: "preset-thirds".to_string(),
                name: "等宽三栏".to_string(),
                builtin_key: Some("preset-thirds".to_string()),
                name_is_custom: false,
                zones: vec![
                    ZoneRect::new(0, 0, 3_333, BPS_MAX),
                    ZoneRect::new(3_333, 0, 6_667, BPS_MAX),
                    ZoneRect::new(6_667, 0, BPS_MAX, BPS_MAX),
                ],
            },
            Layout {
                id: "preset-25-50-25".to_string(),
                name: "25 / 50 / 25".to_string(),
                builtin_key: Some("preset-25-50-25".to_string()),
                name_is_custom: false,
                zones: vec![
                    ZoneRect::new(0, 0, 2_500, BPS_MAX),
                    ZoneRect::new(2_500, 0, 7_500, BPS_MAX),
                    ZoneRect::new(7_500, 0, BPS_MAX, BPS_MAX),
                ],
            },
        ]
    }

    /// Split a zone left/right at its midpoint. Returns the new zone index if split succeeded.
    pub fn split_vertical(&mut self, index: usize) -> Option<usize> {
        let z = *self.zones.get(index)?;
        if z.width_bps() < MIN_ZONE_BPS * 2 {
            return None;
        }
        let mid = ((z.left + z.right) / 2 / 50) * 50;
        let mid = mid.clamp(z.left + MIN_ZONE_BPS, z.right - MIN_ZONE_BPS);
        self.zones[index] = ZoneRect::new(z.left, z.top, mid, z.bottom);
        let next = ZoneRect::new(mid, z.top, z.right, z.bottom);
        self.zones.insert(index + 1, next);
        Some(index + 1)
    }

    /// Split a zone top/bottom at its midpoint. Returns the new zone index if split succeeded.
    pub fn split_horizontal(&mut self, index: usize) -> Option<usize> {
        let z = *self.zones.get(index)?;
        if z.height_bps() < MIN_ZONE_BPS * 2 {
            return None;
        }
        let mid = ((z.top + z.bottom) / 2 / 50) * 50;
        let mid = mid.clamp(z.top + MIN_ZONE_BPS, z.bottom - MIN_ZONE_BPS);
        self.zones[index] = ZoneRect::new(z.left, z.top, z.right, mid);
        let next = ZoneRect::new(z.left, mid, z.right, z.bottom);
        self.zones.insert(index + 1, next);
        Some(index + 1)
    }

    /// Find an adjacent zone that shares a complete edge so merging yields a valid rectangle.
    pub fn find_mergeable_neighbor(&self, index: usize) -> Option<usize> {
        let z = *self.zones.get(index)?;
        for (i, other) in self.zones.iter().enumerate() {
            if i == index {
                continue;
            }
            let shares_vertical_edge =
                z.top == other.top && z.bottom == other.bottom && (z.right == other.left || other.right == z.left);
            let shares_horizontal_edge =
                z.left == other.left && z.right == other.right && (z.bottom == other.top || other.bottom == z.top);
            if shares_vertical_edge || shares_horizontal_edge {
                return Some(i);
            }
        }
        None
    }

    /// Merge `index` with a valid edge-sharing neighbor. Returns surviving zone index.
    pub fn merge_with_neighbor(&mut self, index: usize) -> Option<usize> {
        let neighbor = self.find_mergeable_neighbor(index)?;
        let a = self.zones[index];
        let b = self.zones[neighbor];
        let merged = ZoneRect::new(
            a.left.min(b.left),
            a.top.min(b.top),
            a.right.max(b.right),
            a.bottom.max(b.bottom),
        );
        let keep = index.min(neighbor);
        let remove = index.max(neighbor);
        self.zones[keep] = merged;
        self.zones.remove(remove);
        Some(keep)
    }

    /// Apply a quick grid preset to the current layout's zones.
    pub fn apply_grid_template(&mut self, cols: usize, rows: usize) {
        if cols == 0 || rows == 0 {
            return;
        }
        let mut xs = Vec::with_capacity(cols + 1);
        for c in 0..=cols {
            xs.push(((c as i64 * BPS_MAX as i64 + (cols as i64 / 2)) / cols as i64) as i32);
        }
        let mut ys = Vec::with_capacity(rows + 1);
        for r in 0..=rows {
            ys.push(((r as i64 * BPS_MAX as i64 + (rows as i64 / 2)) / rows as i64) as i32);
        }
        let mut next = Vec::with_capacity(cols * rows);
        for r in 0..rows {
            for c in 0..cols {
                next.push(ZoneRect::new(xs[c], ys[r], xs[c + 1], ys[r + 1]));
            }
        }
        self.zones = next;
    }

    /// Apply "Left Primary + Right Stacked" 3-zone template.
    pub fn apply_left_primary_template(&mut self) {
        self.zones = vec![
            ZoneRect::new(0, 0, 6_000, BPS_MAX),
            ZoneRect::new(6_000, 0, BPS_MAX, 5_000),
            ZoneRect::new(6_000, 5_000, BPS_MAX, BPS_MAX),
        ];
    }

    /// Collect all draggable internal shared dividers.
    pub fn shared_dividers(&self) -> Vec<SharedDivider> {
        let mut dividers = Vec::new();

        // Unique internal vertical positions
        let mut v_positions: Vec<i32> = self
            .zones
            .iter()
            .flat_map(|z| [z.left, z.right])
            .filter(|&x| x > 0 && x < BPS_MAX)
            .collect();
        v_positions.sort_unstable();
        v_positions.dedup();

        for x in v_positions {
            let mut before = Vec::new();
            let mut after = Vec::new();
            let mut min_y = BPS_MAX;
            let mut max_y = 0;
            for (i, z) in self.zones.iter().enumerate() {
                if z.right == x {
                    before.push(i);
                    min_y = min_y.min(z.top);
                    max_y = max_y.max(z.bottom);
                } else if z.left == x {
                    after.push(i);
                    min_y = min_y.min(z.top);
                    max_y = max_y.max(z.bottom);
                }
            }
            if !before.is_empty() && !after.is_empty() {
                dividers.push(SharedDivider {
                    orientation: DividerOrientation::Vertical,
                    pos_bps: x,
                    start_bps: min_y,
                    end_bps: max_y,
                    before_zones: before,
                    after_zones: after,
                });
            }
        }

        // Unique internal horizontal positions
        let mut h_positions: Vec<i32> = self
            .zones
            .iter()
            .flat_map(|z| [z.top, z.bottom])
            .filter(|&y| y > 0 && y < BPS_MAX)
            .collect();
        h_positions.sort_unstable();
        h_positions.dedup();

        for y in h_positions {
            let mut before = Vec::new();
            let mut after = Vec::new();
            let mut min_x = BPS_MAX;
            let mut max_x = 0;
            for (i, z) in self.zones.iter().enumerate() {
                if z.bottom == y {
                    before.push(i);
                    min_x = min_x.min(z.left);
                    max_x = max_x.max(z.right);
                } else if z.top == y {
                    after.push(i);
                    min_x = min_x.min(z.left);
                    max_x = max_x.max(z.right);
                }
            }
            if !before.is_empty() && !after.is_empty() {
                dividers.push(SharedDivider {
                    orientation: DividerOrientation::Horizontal,
                    pos_bps: y,
                    start_bps: min_x,
                    end_bps: max_x,
                    before_zones: before,
                    after_zones: after,
                });
            }
        }

        dividers
    }

    /// Move a shared divider to `target_bps` (clamped so all affected zones stay >= MIN_ZONE_BPS).
    pub fn move_divider(&mut self, divider: &SharedDivider, target_bps: i32, snap_bps: i32) -> i32 {
        let mut min_pos = MIN_ZONE_BPS;
        let mut max_pos = BPS_MAX - MIN_ZONE_BPS;

        match divider.orientation {
            DividerOrientation::Vertical => {
                for &i in &divider.before_zones {
                    if let Some(z) = self.zones.get(i) {
                        min_pos = min_pos.max(z.left + MIN_ZONE_BPS);
                    }
                }
                for &i in &divider.after_zones {
                    if let Some(z) = self.zones.get(i) {
                        max_pos = max_pos.min(z.right - MIN_ZONE_BPS);
                    }
                }
                let snapped = if snap_bps > 1 {
                    ((target_bps + snap_bps / 2) / snap_bps) * snap_bps
                } else {
                    target_bps
                };
                let clamped = snapped.clamp(min_pos, max_pos);
                for &i in &divider.before_zones {
                    if let Some(z) = self.zones.get_mut(i) {
                        z.right = clamped;
                    }
                }
                for &i in &divider.after_zones {
                    if let Some(z) = self.zones.get_mut(i) {
                        z.left = clamped;
                    }
                }
                clamped
            }
            DividerOrientation::Horizontal => {
                for &i in &divider.before_zones {
                    if let Some(z) = self.zones.get(i) {
                        min_pos = min_pos.max(z.top + MIN_ZONE_BPS);
                    }
                }
                for &i in &divider.after_zones {
                    if let Some(z) = self.zones.get(i) {
                        max_pos = max_pos.min(z.bottom - MIN_ZONE_BPS);
                    }
                }
                let snapped = if snap_bps > 1 {
                    ((target_bps + snap_bps / 2) / snap_bps) * snap_bps
                } else {
                    target_bps
                };
                let clamped = snapped.clamp(min_pos, max_pos);
                for &i in &divider.before_zones {
                    if let Some(z) = self.zones.get_mut(i) {
                        z.bottom = clamped;
                    }
                }
                for &i in &divider.after_zones {
                    if let Some(z) = self.zones.get_mut(i) {
                        z.top = clamped;
                    }
                }
                clamped
            }
        }
    }

    /// Nudge a specific edge of a zone via shared divider if available.
    pub fn nudge_zone_dimension(&mut self, zone_idx: usize, horizontal: bool, delta_bps: i32) -> bool {
        let Some(z) = self.zones.get(zone_idx).copied() else {
            return false;
        };
        let dividers = self.shared_dividers();
        let orient = if horizontal {
            DividerOrientation::Vertical
        } else {
            DividerOrientation::Horizontal
        };

        // Prefer moving right/bottom shared edge, fallback to left/top shared edge
        if let Some(div) = dividers.iter().find(|d| {
            d.orientation == orient && d.before_zones.contains(&zone_idx)
        }) {
            let target = div.pos_bps + delta_bps;
            self.move_divider(div, target, 100);
            return true;
        }
        if let Some(div) = dividers.iter().find(|d| {
            d.orientation == orient && d.after_zones.contains(&zone_idx)
        }) {
            let target = div.pos_bps - delta_bps;
            self.move_divider(div, target, 100);
            return true;
        }
        let _ = z;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_boundary_projection_has_no_seams_even_with_negative_coords() {
        let presets = Layout::builtin_presets();
        let thirds = &presets[2];
        let bounds = PixelRect::new(-1920, -1080, 0, 0);
        let p0 = thirds.zones[0].project(bounds);
        let p1 = thirds.zones[1].project(bounds);
        let p2 = thirds.zones[2].project(bounds);

        assert_eq!(p0.left, -1920);
        assert_eq!(p0.right, p1.left);
        assert_eq!(p1.right, p2.left);
        assert_eq!(p2.right, 0);
        assert_eq!(p0.width() + p1.width() + p2.width(), 1920);
    }

    #[test]
    fn split_and_merge_roundtrip() {
        let mut layout = Layout::builtin_presets()[0].clone();
        assert_eq!(layout.zones.len(), 1);
        let idx = layout.split_vertical(0).unwrap();
        assert_eq!(idx, 1);
        assert_eq!(layout.zones.len(), 2);
        let merged = layout.merge_with_neighbor(1).unwrap();
        assert_eq!(merged, 0);
        assert_eq!(layout.zones.len(), 1);
        assert_eq!(layout.zones[0], ZoneRect::new(0, 0, BPS_MAX, BPS_MAX));
    }

    #[test]
    fn divider_drag_keeps_shared_edge_and_clamps() {
        let mut layout = Layout::builtin_presets()[1].clone();
        let divs = layout.shared_dividers();
        assert_eq!(divs.len(), 1);
        let moved = layout.move_divider(&divs[0], 3_000, 100);
        assert_eq!(moved, 3_000);
        assert_eq!(layout.zones[0].right, 3_000);
        assert_eq!(layout.zones[1].left, 3_000);
    }
}
