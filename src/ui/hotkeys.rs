use std::cell::Cell;

use windows::core::Result;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT, MOD_WIN, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetForegroundWindow, PostMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    HHOOK, KBDLLHOOKSTRUCT, LLKHF_ALTDOWN, WH_KEYBOARD_LL, WM_APP, WM_KEYDOWN, WM_SYSKEYDOWN,
};

use crate::model::i18n::Strings;
use crate::model::state::{AppState, HotkeyAction, KeyCombo};

use super::preferences::log_error;

pub const WM_RECORDED_SHORTCUT: u32 = WM_APP + 12;

thread_local! {
    static RECORDING_WINDOW: Cell<Option<(HWND, HWND)>> = const { Cell::new(None) };
}

unsafe extern "system" fn record_shortcut(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 && matches!(message.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN) {
        let captured = RECORDING_WINDOW.with(|slot| {
            let Some((host, settings)) = slot.get() else {
                return false;
            };
            if GetForegroundWindow() != settings {
                return false;
            }
            let key = &*(data.0 as *const KBDLLHOOKSTRUCT);
            if matches!(key.vkCode, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5) {
                return false;
            }
            let down = |vk: VIRTUAL_KEY| GetAsyncKeyState(i32::from(vk.0)) < 0;
            let modifiers = (if down(VK_CONTROL) { MOD_CONTROL.0 } else { 0 })
                | (if key.flags.contains(LLKHF_ALTDOWN) || down(VK_MENU) {
                    MOD_ALT.0
                } else {
                    0
                })
                | (if down(VK_SHIFT) { MOD_SHIFT.0 } else { 0 })
                | (if down(VK_LWIN) || down(VK_RWIN) {
                    MOD_WIN.0
                } else {
                    0
                });
            if key.vkCode != 0x1B && modifiers == 0 {
                return false;
            }
            PostMessageW(
                host,
                WM_RECORDED_SHORTCUT,
                WPARAM(key.vkCode as usize),
                LPARAM(modifiers as isize),
            )
            .is_ok()
        });
        if captured {
            return LRESULT(1);
        }
    }
    CallNextHookEx(None, code, message, data)
}

pub fn recorded_combo(vk: u32, modifiers: u32) -> KeyCombo {
    KeyCombo {
        ctrl: modifiers & MOD_CONTROL.0 != 0,
        alt: modifiers & MOD_ALT.0 != 0,
        shift: modifiers & MOD_SHIFT.0 != 0,
        win: modifiers & MOD_WIN.0 != 0,
        vk,
    }
}

struct Registration {
    id: i32,
    action: HotkeyAction,
    combo: KeyCombo,
}

pub struct Hotkeys {
    host: HWND,
    next_id: i32,
    registrations: Vec<Registration>,
    recorder: Option<HHOOK>,
}

impl Hotkeys {
    pub fn install(host: HWND, state: &mut AppState) -> Self {
        let mut keys = Self {
            host,
            next_id: 1,
            registrations: Vec::new(),
            recorder: None,
        };
        for entry in &mut state.hotkeys {
            if let Some(combo) = entry.combo {
                if let Err(err) = keys.register(entry.action, combo) {
                    let strings = Strings::new(state.appearance.language);
                    entry.conflict_msg = Some(
                        strings
                            .pick(
                                "Windows 无法注册此快捷键",
                                "Windows could not register this shortcut",
                            )
                            .into(),
                    );
                    log_error(&format!("Registering {}", combo.display()), &err);
                }
            }
        }
        keys
    }

    pub fn record_for(&mut self, settings: Option<HWND>) {
        if let Some(settings) = settings {
            if self.recorder.is_some() {
                return;
            }
            let hook = unsafe {
                GetModuleHandleW(None).and_then(|instance| {
                    SetWindowsHookExW(WH_KEYBOARD_LL, Some(record_shortcut), instance, 0)
                })
            };
            match hook {
                Ok(hook) => {
                    self.recorder = Some(hook);
                    RECORDING_WINDOW.with(|slot| slot.set(Some((self.host, settings))));
                }
                Err(err) => log_error("Starting shortcut recording", &err),
            }
        } else if let Some(hook) = self.recorder.take() {
            RECORDING_WINDOW.with(|slot| slot.set(None));
            let _ = unsafe { UnhookWindowsHookEx(hook) };
        }
    }

    fn register(&mut self, action: HotkeyAction, combo: KeyCombo) -> Result<()> {
        let id = self.next_id;
        let mut modifiers = MOD_NOREPEAT;
        for (enabled, modifier) in [
            (combo.alt, MOD_ALT),
            (combo.ctrl, MOD_CONTROL),
            (combo.shift, MOD_SHIFT),
            (combo.win, MOD_WIN),
        ] {
            if enabled {
                modifiers |= modifier;
            }
        }
        unsafe { RegisterHotKey(self.host, id, modifiers, combo.vk)? };
        self.registrations.push(Registration { id, action, combo });
        self.next_id = id % 0xBFFF + 1;
        while self.registrations.iter().any(|r| r.id == self.next_id) {
            self.next_id = self.next_id % 0xBFFF + 1;
        }
        Ok(())
    }

    pub fn action(&self, id: i32) -> Option<(HotkeyAction, KeyCombo)> {
        self.registrations
            .iter()
            .find(|r| r.id == id)
            .map(|r| (r.action, r.combo))
    }

    pub fn rebind(&mut self, state: &mut AppState, action: HotkeyAction, combo: KeyCombo) {
        let idx = state
            .hotkeys
            .iter()
            .position(|entry| entry.action == action)
            .unwrap();
        let old_combo = state.hotkeys[idx].combo;
        if state.rebind_hotkey(action, combo).is_err() {
            return;
        }
        let old_registration = self.registrations.iter().position(|r| r.action == action);
        if old_registration.is_some_and(|index| self.registrations[index].combo == combo) {
            return;
        }
        if let Err(err) = self.register(action, combo) {
            state.hotkeys[idx].combo = old_combo;
            let strings = Strings::new(state.appearance.language);
            state.hotkeys[idx].conflict_msg = Some(
                strings
                    .pick(
                        "快捷键被占用或由系统保留",
                        "Shortcut is in use or reserved by Windows",
                    )
                    .into(),
            );
            log_error(&format!("Registering {}", combo.display()), &err);
            return;
        }
        if let Some(index) = old_registration {
            self.unregister_at(index);
        }
    }

    pub fn unbind(&mut self, state: &mut AppState, action: HotkeyAction) {
        if let Some(index) = self.registrations.iter().position(|r| r.action == action) {
            self.unregister_at(index);
        }
        state.unbind_hotkey(action);
    }

    pub fn reset(&mut self, state: &mut AppState) {
        let defaults = AppState::default_hotkeys();
        let mut removed = Vec::new();
        for index in (0..self.registrations.len()).rev() {
            let current = &self.registrations[index];
            if !defaults
                .iter()
                .any(|e| e.action == current.action && e.combo == Some(current.combo))
            {
                removed.push(self.unregister_at(index));
            }
        }
        let mut added = Vec::new();
        for entry in &defaults {
            let Some(combo) = entry.combo else { continue };
            if self.registrations.iter().any(|r| r.action == entry.action) {
                continue;
            }
            if let Err(err) = self.register(entry.action, combo) {
                log_error(&format!("Restoring {}", combo.display()), &err);
                for index in added.into_iter().rev() {
                    self.unregister_at(index);
                }
                for previous in removed {
                    if let Err(err) = self.register(previous.action, previous.combo) {
                        log_error("Restoring the previous shortcut", &err);
                        mark_conflict(
                            state,
                            previous.action,
                            "原快捷键现已被占用",
                            "Previous shortcut is now in use",
                        );
                    }
                }
                mark_conflict(
                    state,
                    entry.action,
                    "默认快捷键被占用或由系统保留",
                    "Default shortcut is in use or reserved by Windows",
                );
                return;
            }
            added.push(self.registrations.len() - 1);
        }
        state.hotkeys = defaults;
    }

    fn unregister_at(&mut self, index: usize) -> Registration {
        let registration = self.registrations.remove(index);
        if let Err(err) = unsafe { UnregisterHotKey(self.host, registration.id) } {
            log_error("Unregistering a shortcut", &err);
        }
        registration
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        self.record_for(None);
        while !self.registrations.is_empty() {
            self.unregister_at(self.registrations.len() - 1);
        }
    }
}

fn mark_conflict(state: &mut AppState, action: HotkeyAction, cn: &str, en: &str) {
    if let Some(entry) = state.hotkeys.iter_mut().find(|e| e.action == action) {
        entry.conflict_msg = Some(Strings::new(state.appearance.language).pick(cn, en).into());
    }
}
