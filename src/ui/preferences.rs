use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
};

use crate::model::layout::{Layout, BPS_MAX, MIN_ZONE_BPS};
use crate::model::state::{
    AppState, AppearancePrefs, GeneralPrefs, HotkeyAction, KeyCombo, LocalStats, MonitorInfo,
    SharingPrefs, UpdatePrefs,
};

const VERSION: u32 = 1;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
struct MonitorConfig {
    enabled: bool,
    cover_taskbar: bool,
    layout_id: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Config {
    version: u32,
    general: GeneralPrefs,
    sharing: SharingPrefs,
    appearance: AppearancePrefs,
    updates: UpdatePrefs,
    stats: LocalStats,
    layouts: Vec<Layout>,
    monitors: BTreeMap<String, MonitorConfig>,
    #[serde(default)]
    selected_monitor: String,
    hotkeys: Vec<(HotkeyAction, Option<KeyCombo>)>,
    show_borders: bool,
    next_custom_id: u32,
}

impl Config {
    fn snapshot(state: &AppState, mut monitors: BTreeMap<String, MonitorConfig>) -> Self {
        for m in &state.monitors {
            monitors.insert(
                m.id.clone(),
                MonitorConfig {
                    enabled: m.enabled,
                    cover_taskbar: m.cover_taskbar,
                    layout_id: m.layout_id.clone(),
                },
            );
        }
        let mut updates = state.updates.clone();
        updates.last_check_status.clear();
        Self {
            version: VERSION,
            general: state.general.clone(),
            sharing: state.sharing.clone(),
            appearance: state.appearance.clone(),
            updates,
            stats: state.stats.clone(),
            layouts: state.layouts.clone(),
            monitors,
            selected_monitor: state.selected_monitor().id.clone(),
            hotkeys: state.hotkeys.iter().map(|e| (e.action, e.combo)).collect(),
            show_borders: state.show_borders,
            next_custom_id: state.next_custom_id,
        }
    }

    fn apply_monitors(&self, monitors: &mut [MonitorInfo]) {
        for monitor in monitors {
            let config = self
                .monitors
                .get(&monitor.id)
                .or_else(|| self.monitors.get(&monitor.device_name));
            if let Some(config) = config {
                monitor.enabled = config.enabled;
                monitor.cover_taskbar = config.cover_taskbar;
                monitor.layout_id = config.layout_id.clone();
            }
        }
    }

    fn apply(&self, state: &mut AppState) {
        state.general = self.general.clone();
        state.sharing = self.sharing.clone();
        state.appearance = self.appearance.clone();
        state.appearance.border_width_px = state.appearance.border_width_px.clamp(1, 6);
        state.appearance.border_opacity_pct = state.appearance.border_opacity_pct.clamp(20, 100);
        state.updates = self.updates.clone();
        state.stats = self.stats.clone();
        state.show_borders = self.show_borders;
        let mut ids = HashSet::new();
        let layouts: Vec<_> = self
            .layouts
            .iter()
            .filter(|layout| valid_layout(layout) && ids.insert(&layout.id))
            .cloned()
            .collect();
        if !layouts.is_empty() {
            state.layouts = layouts;
        }
        state.next_custom_id = self.next_custom_id.max(1);
        self.apply_monitors(&mut state.monitors);
        let selected = state
            .monitors
            .iter()
            .position(|m| m.id == self.selected_monitor || m.device_name == self.selected_monitor);
        if let Some(selected) = selected {
            state.selected_monitor_idx = selected;
        }
        let mut used = Vec::new();
        for entry in &mut state.hotkeys {
            let saved = self
                .hotkeys
                .iter()
                .find(|(action, _)| *action == entry.action);
            let combo = saved.map_or(entry.combo, |(_, combo)| *combo);
            entry.combo = combo.filter(|combo| {
                let valid = (1..=254).contains(&combo.vk)
                    && (combo.alt || combo.ctrl || combo.shift || combo.win)
                    && !used.contains(combo);
                if valid {
                    used.push(*combo);
                }
                valid
            });
        }
    }
}

fn valid_layout(layout: &Layout) -> bool {
    if layout.id.is_empty()
        || layout.name.trim().is_empty()
        || !(1..=100).contains(&layout.zones.len())
    {
        return false;
    }
    let mut area = 0i64;
    for (index, zone) in layout.zones.iter().enumerate() {
        if !(0..BPS_MAX).contains(&zone.left)
            || !(0..BPS_MAX).contains(&zone.top)
            || zone.right > BPS_MAX
            || zone.bottom > BPS_MAX
            || zone.right < zone.left + MIN_ZONE_BPS
            || zone.bottom < zone.top + MIN_ZONE_BPS
        {
            return false;
        }
        area += i64::from(zone.width_bps()) * i64::from(zone.height_bps());
        if layout.zones[..index].iter().any(|other| {
            zone.left < other.right
                && zone.right > other.left
                && zone.top < other.bottom
                && zone.bottom > other.top
        }) {
            return false;
        }
    }
    area == i64::from(BPS_MAX).pow(2)
}

pub struct SettingsStore {
    path: Option<PathBuf>,
    saved: Option<Config>,
    read_only: bool,
    last_save_error: Option<String>,
}

impl SettingsStore {
    pub fn load(state: &mut AppState) -> Self {
        let path = settings_dir().map(|dir| dir.join("settings.json"));
        let mut store = Self {
            path,
            saved: None,
            read_only: false,
            last_save_error: None,
        };
        if let Some(path) = &store.path {
            match read_config(path) {
                Ok(config) => {
                    config.apply(state);
                    store.saved = Some(config);
                }
                Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                Err(err) => {
                    log_error("Reading settings", &err);
                    store.read_only = true;
                }
            }
        }
        state.active = state.general.enable_on_startup;
        normalize_monitor_layouts(state);
        store
    }

    pub fn apply_saved_monitors(&self, monitors: &mut [MonitorInfo]) {
        if let Some(config) = &self.saved {
            config.apply_monitors(monitors);
        }
    }

    pub fn save(&mut self, state: &AppState) {
        let Some(path) = self.path.as_ref().filter(|_| !self.read_only) else {
            return;
        };
        let remembered = self
            .saved
            .as_ref()
            .map(|c| c.monitors.clone())
            .unwrap_or_default();
        let config = Config::snapshot(state, remembered);
        if self.saved.as_ref() == Some(&config) {
            return;
        }
        match write_config(path, &config) {
            Ok(()) => {
                self.saved = Some(config);
                self.last_save_error = None;
            }
            Err(err) => {
                let message = err.to_string();
                if self.last_save_error.as_ref() != Some(&message) {
                    log_error("Saving settings", &err);
                    self.last_save_error = Some(message);
                }
            }
        }
    }
}

pub fn normalize_monitor_layouts(state: &mut AppState) {
    let fallback = state
        .layouts
        .iter()
        .find(|layout| layout.id == "preset-100")
        .unwrap_or(&state.layouts[0])
        .id
        .clone();
    for monitor in &mut state.monitors {
        if !state
            .layouts
            .iter()
            .any(|layout| layout.id == monitor.layout_id)
        {
            monitor.layout_id = fallback.clone();
        }
    }
}

fn read_config(path: &Path) -> io::Result<Config> {
    let file = File::open(path)?;
    let config: Config = serde_json::from_reader(io::BufReader::new(file))?;
    if config.version != VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unsupported settings version {}", config.version),
        ));
    }
    Ok(config)
}

fn write_config(path: &Path, config: &Config) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    let result = (|| {
        let mut file = File::create(&temp)?;
        serde_json::to_writer_pretty(&mut file, config)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        drop(file);
        unsafe {
            MoveFileExW(
                &HSTRING::from(temp.as_os_str()),
                &HSTRING::from(path.as_os_str()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        }
        .map_err(io::Error::other)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn settings_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .filter(|dir| !dir.is_empty())
        .map(|dir| PathBuf::from(dir).join("SplitSpace"))
}

pub fn diagnostics_path() -> io::Result<PathBuf> {
    let dir = settings_dir()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "APPDATA is unavailable"))?;
    fs::create_dir_all(&dir)?;
    let path = dir.join("diagnostics.log");
    OpenOptions::new().create(true).append(true).open(&path)?;
    Ok(path)
}

pub fn log_error(context: &str, err: &dyn std::fmt::Display) {
    let Ok(path) = diagnostics_path() else { return };
    if let Ok(mut log) = OpenOptions::new().append(true).open(path) {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let _ = writeln!(log, "[{seconds}] {context}: {err}");
    }
}

pub fn set_launch_on_login(enabled: bool) -> io::Result<()> {
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = w!("SplitSpace");
    let result = if enabled {
        let exe = std::env::current_exe()?;
        let mut command = std::ffi::OsString::from("\"");
        command.push(exe);
        command.push("\"");
        let command = HSTRING::from(command.as_os_str());
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key,
                name,
                REG_SZ.0,
                Some(command.as_ptr().cast()),
                ((command.len() + 1) * 2) as u32,
            )
        }
    } else {
        let result = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, name) };
        if result == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        result
    };
    result.ok().map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::layout::ZoneRect;

    #[test]
    fn administrator_startup_is_opt_in_and_persists() {
        let mut state = AppState::new(Vec::new());
        let config = Config::snapshot(&state, BTreeMap::new());
        assert!(!config.general.run_as_administrator);

        let mut json = serde_json::to_value(config).unwrap();
        let general = json["general"].as_object_mut().unwrap();
        general.remove("run_as_administrator");
        let legacy: Config = serde_json::from_value(json.clone()).unwrap();
        assert!(!legacy.general.run_as_administrator);

        json["general"]["run_as_administrator"] = serde_json::Value::Bool(true);
        let enabled: Config = serde_json::from_value(json).unwrap();
        enabled.apply(&mut state);
        let saved = Config::snapshot(&state, BTreeMap::new());
        assert!(saved.general.run_as_administrator);
    }

    #[test]
    fn settings_reject_layouts_with_overlaps_or_out_of_range_edges() {
        let mut layout = Layout::builtin_presets().remove(1);
        assert!(valid_layout(&layout));
        layout.zones[1] = layout.zones[0];
        assert!(!valid_layout(&layout));
        layout.zones[1] = ZoneRect::new(i32::MAX, 0, BPS_MAX, BPS_MAX);
        assert!(!valid_layout(&layout));
    }
}
