use std::borrow::Cow;
use std::collections::HashSet;

use crate::model::i18n::{Language, Locale, Strings};
use crate::model::layout::{Layout, PixelRect};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CaptureBackend {
    Auto,
    WindowsGraphicsCapture,
    DxgiDuplication,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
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
    pub const SHARE: [Self; 3] = [Self::ShareZone1, Self::ShareZone2, Self::ShareZone3];

    pub fn label(self, strings: Strings) -> Cow<'static, str> {
        if let Some(zone) = Self::SHARE.iter().position(|&action| action == self) {
            return strings.format("hotkey-share-zone", [("number", (zone + 1).into())]);
        }
        strings.text(match self {
            Self::MoveUp => "hotkey-move-up",
            Self::MoveLeft => "hotkey-move-left",
            Self::MoveDown => "hotkey-move-down",
            Self::MoveRight => "hotkey-move-right",
            Self::ToggleActive => "hotkey-toggle-active",
            Self::ToggleBorders => "hotkey-toggle-borders",
            Self::CycleLayout => "hotkey-cycle-layout",
            Self::ShareZone1 | Self::ShareZone2 | Self::ShareZone3 => unreachable!(),
        })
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

    pub fn display(&self, strings: Strings) -> String {
        let modifiers = [
            (self.ctrl, "key-ctrl"),
            (self.alt, "key-alt"),
            (self.shift, "key-shift"),
            (self.win, "key-win"),
        ];
        modifiers
            .into_iter()
            .filter(|(pressed, _)| *pressed)
            .map(|(_, id)| strings.text(id))
            .chain(std::iter::once(vk_to_name(self.vk, strings)))
            .collect::<Vec<_>>()
            .join("+")
    }
}

fn vk_to_name(vk: u32, strings: Strings) -> Cow<'static, str> {
    strings.text(match vk {
        0x30..=0x39 | 0x41..=0x5A => return char::from(vk as u8).to_string().into(),
        0x70..=0x7B => return format!("F{}", vk - 0x6F).into(),
        0x20 => "key-space",
        0x25 => "key-left",
        0x26 => "key-up",
        0x27 => "key-right",
        0x28 => "key-down",
        0x09 => "key-tab",
        0x0D => "key-enter",
        _ => return format!("VK_{vk:02X}").into(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyConflict {
    InApp(HotkeyAction),
    RegistrationFailed,
    Unavailable,
    PreviousUnavailable,
    DefaultUnavailable,
}

impl HotkeyConflict {
    pub fn label(self, strings: Strings) -> Cow<'static, str> {
        strings.text(match self {
            Self::InApp(action) => {
                return strings.format(
                    "hotkey-conflict",
                    [("action", action.label(strings).into())],
                )
            }
            Self::RegistrationFailed => "hotkey-registration-failed",
            Self::Unavailable => "hotkey-unavailable",
            Self::PreviousUnavailable => "hotkey-previous-unavailable",
            Self::DefaultUnavailable => "hotkey-default-unavailable",
        })
    }
}

#[derive(Debug, Clone)]
pub struct HotkeyEntry {
    pub action: HotkeyAction,
    pub combo: Option<KeyCombo>,
    pub conflict: Option<HotkeyConflict>,
}

#[derive(Debug, Clone)]
pub enum MonitorName {
    Device(String),
    Number(usize),
}

#[derive(Debug, Clone)]
pub struct MonitorInfo {
    pub id: String,
    pub device_name: String,
    pub name: MonitorName,
    pub is_primary: bool,
    pub dpi: u32,
    pub full_rect: PixelRect,
    pub work_rect: PixelRect,
    pub enabled: bool,
    pub cover_taskbar: bool,
    pub layout_id: String,
}

impl MonitorInfo {
    pub fn display_name(&self, strings: Strings) -> Cow<'_, str> {
        match &self.name {
            MonitorName::Device(name) => Cow::Borrowed(name),
            MonitorName::Number(number) => {
                strings.format("display-name", [("number", (*number).into())])
            }
        }
    }

    pub fn active_bounds(&self) -> PixelRect {
        if self.cover_taskbar {
            self.full_rect
        } else {
            self.work_rect
        }
    }

    pub fn resolution_label(&self, strings: Strings) -> Cow<'static, str> {
        let scale = (self.dpi as f32 / 96.0 * 100.0).round() as u32;
        strings.format(
            "display-resolution",
            [
                ("width", self.full_rect.width().into()),
                ("height", self.full_rect.height().into()),
                ("scale", scale.into()),
            ],
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GeneralPrefs {
    pub minimize_to_tray_on_close: bool,
    pub start_minimized: bool,
    pub launch_on_login: bool,
    #[serde(default)]
    pub run_as_administrator: bool,
    pub enable_on_startup: bool,
    pub maximize_uses_pre_position: bool,
    pub f11_uses_cursor_zone: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SharingPrefs {
    pub backend: CaptureBackend,
    pub show_local_badge: bool,
    pub exclude_overlay_from_capture: bool,
    pub mirror_title_prefix: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AppearancePrefs {
    pub theme_mode: ThemeMode,
    pub accent: AccentPreset,
    pub border_width_px: u32,
    pub border_opacity_pct: u32,
    pub show_zone_numbers: bool,
    #[serde(default)]
    pub language: Language,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UpdatePrefs {
    pub auto_check: bool,
    pub auto_download: bool,
    pub skipped_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
    pub sharing_error: bool,
    pub hotkeys: Vec<HotkeyEntry>,
    pub general: GeneralPrefs,
    pub sharing: SharingPrefs,
    pub appearance: AppearancePrefs,
    pub system_locale: Locale,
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
                name: MonitorName::Number(1),
                is_primary: true,
                dpi: 96,
                full_rect: PixelRect::new(0, 0, 1920, 1080),
                work_rect: PixelRect::new(0, 0, 1920, 1040),
                enabled: true,
                cover_taskbar: false,
                layout_id: "preset-100".to_string(),
            });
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
            sharing_error: false,
            hotkeys,
            general: GeneralPrefs {
                minimize_to_tray_on_close: true,
                start_minimized: false,
                launch_on_login: false,
                run_as_administrator: false,
                enable_on_startup: true,
                maximize_uses_pre_position: true,
                f11_uses_cursor_zone: true,
            },
            sharing: SharingPrefs {
                backend: CaptureBackend::Auto,
                show_local_badge: true,
                exclude_overlay_from_capture: true,
                mirror_title_prefix: crate::APP_NAME.into(),
            },
            appearance: AppearancePrefs {
                theme_mode: ThemeMode::System,
                accent: AccentPreset::OceanBlue,
                border_width_px: 2,
                border_opacity_pct: 78,
                show_zone_numbers: true,
                language: Language::default(),
            },
            system_locale: Locale::default(),
            updates: UpdatePrefs {
                auto_check: true,
                auto_download: false,
                skipped_version: None,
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
        use HotkeyAction::*;
        [
            (MoveUp, b'W'),
            (MoveLeft, b'A'),
            (MoveDown, b'S'),
            (MoveRight, b'D'),
            (ToggleActive, b'R'),
            (ToggleBorders, b'Z'),
            (CycleLayout, b'C'),
            (ShareZone1, b'1'),
            (ShareZone2, b'2'),
            (ShareZone3, b'3'),
        ]
        .into_iter()
        .map(|(action, key)| HotkeyEntry {
            action,
            combo: Some(KeyCombo::ctrl_alt(u32::from(key))),
            conflict: None,
        })
        .collect()
    }

    pub fn locale(&self) -> Locale {
        self.appearance.language.resolve(self.system_locale)
    }

    pub fn strings(&self) -> Strings {
        Strings::new(self.locale())
    }

    pub fn hotkey_label(&self, action: HotkeyAction) -> Option<String> {
        self.hotkeys
            .iter()
            .find(|entry| entry.action == action)?
            .combo
            .map(|combo| combo.display(self.strings()))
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

    pub fn cycle_monitor_layout(&mut self, idx: usize) {
        let cur_id = &self.monitors[idx].layout_id;
        let pos = self
            .layouts
            .iter()
            .position(|l| &l.id == cur_id)
            .unwrap_or(0);
        let next = self.layouts[(pos + 1) % self.layouts.len()].id.clone();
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

    pub fn rebind_hotkey(
        &mut self,
        action: HotkeyAction,
        combo: KeyCombo,
    ) -> Result<(), HotkeyConflict> {
        // Check conflicts with other WindowWings hotkeys
        for entry in &self.hotkeys {
            if entry.action != action && entry.combo == Some(combo) {
                let conflict = HotkeyConflict::InApp(entry.action);
                if let Some(target) = self.hotkeys.iter_mut().find(|e| e.action == action) {
                    target.conflict = Some(conflict);
                }
                return Err(conflict);
            }
        }
        if let Some(target) = self.hotkeys.iter_mut().find(|e| e.action == action) {
            target.combo = Some(combo);
            target.conflict = None;
        }
        Ok(())
    }

    pub fn unbind_hotkey(&mut self, action: HotkeyAction) {
        if let Some(target) = self.hotkeys.iter_mut().find(|e| e.action == action) {
            target.combo = None;
            target.conflict = None;
        }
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
        assert!(state.hotkeys[0].conflict.is_some());
    }

    #[test]
    fn switching_language_reformats_existing_state() {
        let mut state = AppState::new(vec![]);
        let combo = KeyCombo::ctrl_alt(b'A' as u32);
        let conflict = state
            .rebind_hotkey(HotkeyAction::MoveUp, combo)
            .unwrap_err();

        state.appearance.language = Language::EnUs;
        assert_eq!(
            conflict.label(state.strings()),
            "Conflicts with (Move Window Left)"
        );
        assert_eq!(
            state.selected_monitor().display_name(state.strings()),
            "Display 1"
        );
        assert_eq!(
            state.layouts[2].display_name(state.strings()),
            "Equal Thirds"
        );

        state.appearance.language = Language::ZhCn;
        assert_eq!(
            conflict.label(state.strings()),
            "与已有快捷键冲突（向左移动前台窗口）"
        );
        assert_eq!(
            state.selected_monitor().display_name(state.strings()),
            "显示器 1"
        );
        assert_eq!(state.layouts[2].display_name(state.strings()), "等宽三栏");

        state.layouts[2].name_is_custom = true;
        state.appearance.language = Language::EnUs;
        assert_eq!(state.layouts[2].display_name(state.strings()), "等宽三栏");
    }
}
