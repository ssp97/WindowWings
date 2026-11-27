use std::collections::HashSet;

use crate::model::i18n::Language;
use crate::model::layout::{Layout, PixelRect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentPreset {
    OceanBlue,
    Indigo,
    Emerald,
    Amber,
    Crimson,
    Teal,
}

impl AccentPreset {
    pub const ALL: [AccentPreset; 6] = [
        AccentPreset::OceanBlue,
        AccentPreset::Indigo,
        AccentPreset::Emerald,
        AccentPreset::Amber,
        AccentPreset::Crimson,
        AccentPreset::Teal,
    ];

    pub const fn rgb_light(&self) -> u32 {
        match self {
            AccentPreset::OceanBlue => 0x2563EB,
            AccentPreset::Indigo => 0x6366F1,
            AccentPreset::Emerald => 0x059669,
            AccentPreset::Amber => 0xD97706,
            AccentPreset::Crimson => 0xE11D48,
            AccentPreset::Teal => 0x0D9488,
        }
    }

    pub const fn rgb_dark(&self) -> u32 {
        match self {
            AccentPreset::OceanBlue => 0x4F8BFF,
            AccentPreset::Indigo => 0x818CF8,
            AccentPreset::Emerald => 0x34D399,
            AccentPreset::Amber => 0xFBBF24,
            AccentPreset::Crimson => 0xFB7185,
            AccentPreset::Teal => 0x2DD4BF,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureBackend {
    Auto,
    WindowsGraphicsCapture,
    DxgiDuplication,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HotkeyAction {
    MoveUp,
    MoveLeft,
    MoveDown,
    MoveRight,
    ToggleActive,
    ToggleBorders,
    CycleLayout,
    ShareZone1,
    ShareZone2,
    ShareZone3,
}

impl HotkeyAction {
    #[allow(dead_code)]
    pub const ALL: [HotkeyAction; 10] = [
        HotkeyAction::MoveUp,
        HotkeyAction::MoveLeft,
        HotkeyAction::MoveDown,
        HotkeyAction::MoveRight,
        HotkeyAction::ToggleActive,
        HotkeyAction::ToggleBorders,
        HotkeyAction::CycleLayout,
        HotkeyAction::ShareZone1,
        HotkeyAction::ShareZone2,
        HotkeyAction::ShareZone3,
    ];

    pub const fn label(&self, lang: Language) -> &'static str {
        match (self, lang) {
            (HotkeyAction::MoveUp, Language::ZhCn) => "向上移动前台窗口",
            (HotkeyAction::MoveUp, Language::EnUs) => "Move Window Up",
            (HotkeyAction::MoveLeft, Language::ZhCn) => "向左移动前台窗口",
            (HotkeyAction::MoveLeft, Language::EnUs) => "Move Window Left",
            (HotkeyAction::MoveDown, Language::ZhCn) => "向下移动前台窗口",
            (HotkeyAction::MoveDown, Language::EnUs) => "Move Window Down",
            (HotkeyAction::MoveRight, Language::ZhCn) => "向右移动前台窗口",
            (HotkeyAction::MoveRight, Language::EnUs) => "Move Window Right",
            (HotkeyAction::ToggleActive, Language::ZhCn) => "切换限制启停状态",
            (HotkeyAction::ToggleActive, Language::EnUs) => "Toggle Zone Enforcement",
            (HotkeyAction::ToggleBorders, Language::ZhCn) => "切换桌面区域边框",
            (HotkeyAction::ToggleBorders, Language::EnUs) => "Toggle Zone Borders",
            (HotkeyAction::CycleLayout, Language::ZhCn) => "循环切换当前屏布局",
            (HotkeyAction::CycleLayout, Language::EnUs) => "Cycle Monitor Layout",
            (HotkeyAction::ShareZone1, Language::ZhCn) => "切换共享 · 区域 1",
            (HotkeyAction::ShareZone1, Language::EnUs) => "Toggle Share · Zone 1",
            (HotkeyAction::ShareZone2, Language::ZhCn) => "切换共享 · 区域 2",
            (HotkeyAction::ShareZone2, Language::EnUs) => "Toggle Share · Zone 2",
            (HotkeyAction::ShareZone3, Language::ZhCn) => "切换共享 · 区域 3",
            (HotkeyAction::ShareZone3, Language::EnUs) => "Toggle Share · Zone 3",
        }
    }

    pub const fn group_index(&self) -> usize {
        match self {
            HotkeyAction::MoveUp
            | HotkeyAction::MoveLeft
            | HotkeyAction::MoveDown
            | HotkeyAction::MoveRight => 0,
            HotkeyAction::ToggleActive | HotkeyAction::ToggleBorders | HotkeyAction::CycleLayout => 1,
            HotkeyAction::ShareZone1 | HotkeyAction::ShareZone2 | HotkeyAction::ShareZone3 => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyCombo {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// Win32 Virtual-Key code (e.g. 'W' as u32, '1' as u32).
    pub vk: u32,
}

impl KeyCombo {
    pub const fn ctrl_alt(vk: u32) -> Self {
        Self {
            ctrl: true,
            alt: true,
            shift: false,
            win: false,
            vk,
        }
    }

    pub fn display(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.ctrl {
            parts.push("Ctrl".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        if self.win {
            parts.push("Win".to_string());
        }
        parts.push(vk_to_name(self.vk));
        parts.join("+")
    }
}

pub fn vk_to_name(vk: u32) -> String {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x70..=0x7B => format!("F{}", vk - 0x6F),
        0x20 => "Space".to_string(),
        0x25 => "Left".to_string(),
        0x26 => "Up".to_string(),
        0x27 => "Right".to_string(),
        0x28 => "Down".to_string(),
        0x09 => "Tab".to_string(),
        0x0D => "Enter".to_string(),
        _ => format!("VK_{:02X}", vk),
    }
}

#[derive(Debug, Clone)]
pub struct HotkeyEntry {
    pub action: HotkeyAction,
    pub combo: Option<KeyCombo>,
    pub conflict_msg: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MonitorInfo {
    pub id: String,
    pub device_name: String,
    pub friendly_name: String,
    pub is_primary: bool,
    pub dpi: u32,
    pub full_rect: PixelRect,
    pub work_rect: PixelRect,
    pub enabled: bool,
    pub cover_taskbar: bool,
    pub layout_id: String,
}

impl MonitorInfo {
    pub fn active_bounds(&self) -> PixelRect {
        if self.cover_taskbar {
            self.full_rect
        } else {
            self.work_rect
        }
    }

    pub fn resolution_label(&self) -> String {
        let scale = (self.dpi as f32 / 96.0 * 100.0).round() as u32;
        format!(
            "{}×{} · {}%",
            self.full_rect.width(),
            self.full_rect.height(),
            scale
        )
    }
}

#[derive(Debug, Clone)]
pub struct GeneralPrefs {
    pub minimize_to_tray_on_close: bool,
    pub start_minimized: bool,
    pub launch_on_login: bool,
    pub enable_on_startup: bool,
    pub maximize_uses_pre_position: bool,
    pub f11_uses_cursor_zone: bool,
}

#[derive(Debug, Clone)]
pub struct SharingPrefs {
    pub backend: CaptureBackend,
    pub show_local_badge: bool,
    pub exclude_overlay_from_capture: bool,
    pub mirror_title_prefix: String,
}

#[derive(Debug, Clone)]
pub struct AppearancePrefs {
    pub theme_mode: ThemeMode,
    pub accent: AccentPreset,
    pub border_width_px: u32,
    pub border_opacity_pct: u32,
    pub show_zone_numbers: bool,
    pub language: Language,
}

#[derive(Debug, Clone)]
pub struct UpdatePrefs {
    pub auto_check: bool,
    pub auto_download: bool,
    #[allow(dead_code)]
    pub skipped_version: Option<String>,
    pub last_check_status: String,
}

#[derive(Debug, Clone)]
pub struct LocalStats {
    pub windows_snapped: u64,
    pub regions_shared: u64,
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub active: bool,
    pub show_borders: bool,
    pub flyout_pinned: bool,
    pub monitors: Vec<MonitorInfo>,
    pub selected_monitor_idx: usize,
    pub layouts: Vec<Layout>,
    /// Active shared regions keyed by (monitor_id, zone_index).
    pub shared_zones: HashSet<(String, usize)>,
    pub hotkeys: Vec<HotkeyEntry>,
    pub general: GeneralPrefs,
    pub sharing: SharingPrefs,
    pub appearance: AppearancePrefs,
    pub updates: UpdatePrefs,
    pub stats: LocalStats,
    /// Optional live draft layout preview pushed by Layout Editor.
    pub live_preview_layout: Option<(String, Layout)>,
    pub next_custom_id: u32,
}

impl AppState {
    pub fn new(monitors: Vec<MonitorInfo>) -> Self {
        let layouts = Layout::builtin_presets();
        let mut monitors = monitors;
        if monitors.is_empty() {
            monitors.push(MonitorInfo {
                id: "DISPLAY-1".to_string(),
                device_name: r"\\.\DISPLAY1".to_string(),
                friendly_name: "显示器 1".to_string(),
                is_primary: true,
                dpi: 96,
                full_rect: PixelRect::new(0, 0, 1920, 1080),
                work_rect: PixelRect::new(0, 0, 1920, 1040),
                enabled: true,
                cover_taskbar: false,
                layout_id: "preset-25-50-25".to_string(),
            });
        } else {
            // Following roadmap: first monitor defaults to 25/50/25 for prototype showcase,
            // additional monitors default to 100% until selected.
            for (i, m) in monitors.iter_mut().enumerate() {
                m.layout_id = if i == 0 {
                    "preset-25-50-25".to_string()
                } else {
                    "preset-100".to_string()
                };
            }
        }

        let hotkeys = Self::default_hotkeys();

        Self {
            active: true,
            show_borders: false,
            flyout_pinned: false,
            monitors,
            selected_monitor_idx: 0,
            layouts,
            shared_zones: HashSet::new(),
            hotkeys,
            general: GeneralPrefs {
                minimize_to_tray_on_close: true,
                start_minimized: false,
                launch_on_login: false,
                enable_on_startup: true,
                maximize_uses_pre_position: true,
                f11_uses_cursor_zone: true,
            },
            sharing: SharingPrefs {
                backend: CaptureBackend::Auto,
                show_local_badge: true,
                exclude_overlay_from_capture: true,
                mirror_title_prefix: "SplitSpace".to_string(),
            },
            appearance: AppearancePrefs {
                theme_mode: ThemeMode::System,
                accent: AccentPreset::OceanBlue,
                border_width_px: 2,
                border_opacity_pct: 78,
                show_zone_numbers: true,
                language: Language::ZhCn,
            },
            updates: UpdatePrefs {
                auto_check: true,
                auto_download: false,
                skipped_version: None,
                last_check_status: "当前已是最新版本 (v0.1.0)".to_string(),
            },
            stats: LocalStats {
                windows_snapped: 0,
                regions_shared: 0,
            },
            live_preview_layout: None,
            next_custom_id: 1,
        }
    }

    pub fn default_hotkeys() -> Vec<HotkeyEntry> {
        vec![
            HotkeyEntry {
                action: HotkeyAction::MoveUp,
                combo: Some(KeyCombo::ctrl_alt(b'W' as u32)),
                conflict_msg: None,
            },
            HotkeyEntry {
                action: HotkeyAction::MoveLeft,
                combo: Some(KeyCombo::ctrl_alt(b'A' as u32)),
                conflict_msg: None,
            },
            HotkeyEntry {
                action: HotkeyAction::MoveDown,
                combo: Some(KeyCombo::ctrl_alt(b'S' as u32)),
                conflict_msg: None,
            },
            HotkeyEntry {
                action: HotkeyAction::MoveRight,
                combo: Some(KeyCombo::ctrl_alt(b'D' as u32)),
                conflict_msg: None,
            },
            HotkeyEntry {
                action: HotkeyAction::ToggleActive,
                combo: Some(KeyCombo::ctrl_alt(b'R' as u32)),
                conflict_msg: None,
            },
            HotkeyEntry {
                action: HotkeyAction::ToggleBorders,
                combo: Some(KeyCombo::ctrl_alt(b'Z' as u32)),
                conflict_msg: None,
            },
            HotkeyEntry {
                action: HotkeyAction::CycleLayout,
                combo: Some(KeyCombo::ctrl_alt(b'C' as u32)),
                conflict_msg: None,
            },
            HotkeyEntry {
                action: HotkeyAction::ShareZone1,
                combo: Some(KeyCombo::ctrl_alt(b'1' as u32)),
                conflict_msg: None,
            },
            HotkeyEntry {
                action: HotkeyAction::ShareZone2,
                combo: Some(KeyCombo::ctrl_alt(b'2' as u32)),
                conflict_msg: None,
            },
            HotkeyEntry {
                action: HotkeyAction::ShareZone3,
                combo: Some(KeyCombo::ctrl_alt(b'3' as u32)),
                conflict_msg: None,
            },
        ]
    }

    pub fn selected_monitor(&self) -> &MonitorInfo {
        let idx = self
            .selected_monitor_idx
            .min(self.monitors.len().saturating_sub(1));
        &self.monitors[idx]
    }

    pub fn selected_monitor_mut(&mut self) -> &mut MonitorInfo {
        let idx = self
            .selected_monitor_idx
            .min(self.monitors.len().saturating_sub(1));
        &mut self.monitors[idx]
    }

    pub fn layout_by_id(&self, id: &str) -> &Layout {
        self.layouts
            .iter()
            .find(|l| l.id == id)
            .unwrap_or(&self.layouts[0])
    }

    pub fn effective_layout_for_monitor(&self, monitor: &MonitorInfo) -> &Layout {
        if let Some((ref target_id, ref draft)) = self.live_preview_layout {
            if target_id == &monitor.id {
                return draft;
            }
        }
        self.layout_by_id(&monitor.layout_id)
    }

    pub fn toggle_share_zone(&mut self, monitor_id: &str, zone_idx: usize) -> bool {
        let key = (monitor_id.to_string(), zone_idx);
        if self.shared_zones.contains(&key) {
            self.shared_zones.remove(&key);
            false
        } else {
            self.shared_zones.insert(key);
            self.stats.regions_shared += 1;
            true
        }
    }

    pub fn is_zone_shared(&self, monitor_id: &str, zone_idx: usize) -> bool {
        self.shared_zones
            .contains(&(monitor_id.to_string(), zone_idx))
    }

    pub fn clear_shares_for_monitor(&mut self, monitor_id: &str) {
        self.shared_zones.retain(|(mid, _)| mid != monitor_id);
    }

    pub fn set_monitor_layout(&mut self, monitor_idx: usize, layout_id: String) {
        if let Some(m) = self.monitors.get_mut(monitor_idx) {
            if m.layout_id != layout_id {
                let mid = m.id.clone();
                m.layout_id = layout_id;
                // Roadmap M4: changing layout clears sharing sessions on that monitor
                self.clear_shares_for_monitor(&mid);
            }
        }
    }

    #[allow(dead_code)]
    pub fn cycle_selected_monitor_layout(&mut self) {
        if self.layouts.is_empty() {
            return;
        }
        let cur_id = self.selected_monitor().layout_id.clone();
        let pos = self
            .layouts
            .iter()
            .position(|l| l.id == cur_id)
            .unwrap_or(0);
        let next = self.layouts[(pos + 1) % self.layouts.len()].id.clone();
        let idx = self.selected_monitor_idx;
        self.set_monitor_layout(idx, next);
    }

    /// Restore only missing built-in presets without overwriting existing layouts.
    #[allow(dead_code)]
    pub fn restore_missing_default_presets(&mut self) -> usize {
        let mut added = 0;
        for preset in Layout::builtin_presets() {
            let exists = self
                .layouts
                .iter()
                .any(|l| l.builtin_key == preset.builtin_key || l.id == preset.id);
            if !exists {
                self.layouts.insert(added, preset);
                added += 1;
            }
        }
        added
    }

    pub fn rebind_hotkey(&mut self, action: HotkeyAction, combo: KeyCombo) -> Result<(), String> {
        // Check conflicts with other SplitSpace hotkeys
        for entry in &self.hotkeys {
            if entry.action != action && entry.combo == Some(combo) {
                let conflict = format!(
                    "{} ({})",
                    match self.appearance.language {
                        Language::ZhCn => "与已有快捷键冲突",
                        Language::EnUs => "Conflicts with",
                    },
                    entry.action.label(self.appearance.language)
                );
                if let Some(target) = self.hotkeys.iter_mut().find(|e| e.action == action) {
                    target.conflict_msg = Some(conflict.clone());
                }
                return Err(conflict);
            }
        }
        if let Some(target) = self.hotkeys.iter_mut().find(|e| e.action == action) {
            target.combo = Some(combo);
            target.conflict_msg = None;
        }
        Ok(())
    }

    pub fn unbind_hotkey(&mut self, action: HotkeyAction) {
        if let Some(target) = self.hotkeys.iter_mut().find(|e| e.action == action) {
            target.combo = None;
            target.conflict_msg = None;
        }
    }

    pub fn reset_hotkeys(&mut self) {
        self.hotkeys = Self::default_hotkeys();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_defaults_only_adds_missing_presets() {
        let mut state = AppState::new(vec![]);
        // Rename preset-50-50 and delete preset-thirds
        state.layouts[1].name = "My 50/50".to_string();
        state.layouts.retain(|l| l.id != "preset-thirds");
        assert_eq!(state.layouts.len(), 3);

        let added = state.restore_missing_default_presets();
        assert_eq!(added, 1);
        assert_eq!(state.layouts.len(), 4);
        assert!(state.layouts.iter().any(|l| l.name == "My 50/50"));
        assert!(state.layouts.iter().any(|l| l.id == "preset-thirds"));
    }

    #[test]
    fn hotkey_conflict_preserves_old_binding() {
        let mut state = AppState::new(vec![]);
        let old = state.hotkeys[0].combo;
        // Try binding MoveUp to MoveLeft's combo (Ctrl+Alt+A)
        let res = state.rebind_hotkey(HotkeyAction::MoveUp, KeyCombo::ctrl_alt(b'A' as u32));
        assert!(res.is_err());
        assert_eq!(state.hotkeys[0].combo, old);
        assert!(state.hotkeys[0].conflict_msg.is_some());
    }
}
