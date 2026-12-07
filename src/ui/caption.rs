use std::cell::RefCell;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::WindowsAndMessaging::*;

use super::app::caption_command;
use super::preferences::log_error;
use super::privilege::{current_integrity, process_integrity};
use super::window_manager::custom_caption_hit;

pub const WM_CAPTION_MAXIMIZE: u32 = WM_APP + 13;
pub const WM_CAPTION_RESTORE: u32 = WM_APP + 14;

#[derive(Clone, Copy)]
struct Click {
    window: HWND,
    point: POINT,
    time: u32,
    radius: (i32, i32),
    command: Option<u32>,
    caption: Option<bool>,
    process: u32,
}

impl Click {
    fn near(self, point: POINT) -> bool {
        (self.point.x - point.x).abs() <= self.radius.0
            && (self.point.y - point.y).abs() <= self.radius.1
    }

    fn matches(self, current: Self, interval: u32) -> bool {
        self.window == current.window
            && self.process == current.process
            && current.time.wrapping_sub(self.time) <= interval
            && self.near(current.point)
    }
}

struct InputState {
    host: HWND,
    integrity: u32,
    first: Option<Click>,
    eat_release: bool,
}

thread_local! {
    static INPUT: RefCell<Option<InputState>> = const { RefCell::new(None) };
}

pub struct CaptionHook(HHOOK);

impl CaptionHook {
    pub fn install(host: HWND) -> Option<Self> {
        let integrity = current_integrity()?;
        let hook = unsafe {
            GetModuleHandleW(None)
                .and_then(|instance| SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), instance, 0))
        };
        match hook {
            Ok(hook) => {
                INPUT.with(|input| {
                    *input.borrow_mut() = Some(InputState {
                        host,
                        integrity,
                        first: None,
                        eat_release: false,
                    });
                });
                Some(Self(hook))
            }
            Err(err) => {
                log_error("Installing the title bar mouse hook", &err);
                None
            }
        }
    }
}

impl Drop for CaptionHook {
    fn drop(&mut self) {
        INPUT.with(|input| {
            input.borrow_mut().take();
        });
        let _ = unsafe { UnhookWindowsHookEx(self.0) };
    }
}

unsafe extern "system" fn mouse_hook(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 && data.0 != 0 {
        let event = &*(data.0 as *const MSLLHOOKSTRUCT);
        let consumed = INPUT.with(|state| {
            let Ok(mut state) = state.try_borrow_mut() else {
                return false;
            };
            let Some(state) = state.as_mut() else {
                return false;
            };
            match message.0 as u32 {
                WM_LBUTTONDOWN => state.on_press(event),
                WM_LBUTTONUP => std::mem::take(&mut state.eat_release),
                WM_MOUSEMOVE => {
                    if state.first.is_some_and(|first| !first.near(event.pt)) {
                        state.first = None;
                    }
                    false
                }
                WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN => {
                    state.first = None;
                    false
                }
                _ => false,
            }
        });
        if consumed {
            return LRESULT(1);
        }
    }
    CallNextHookEx(None, code, message, data)
}

impl InputState {
    unsafe fn on_press(&mut self, event: &MSLLHOOKSTRUCT) -> bool {
        let window = GetAncestor(WindowFromPoint(event.pt), GA_ROOT);
        if window.is_invalid() {
            self.first = None;
            return false;
        }
        let dpi = GetDpiForWindow(window).max(96);
        let mut process = 0;
        GetWindowThreadProcessId(window, Some(&mut process));
        let mut click = Click {
            window,
            point: event.pt,
            time: event.time,
            radius: (
                GetSystemMetricsForDpi(SM_CXDOUBLECLK, dpi) / 2,
                GetSystemMetricsForDpi(SM_CYDOUBLECLK, dpi) / 2,
            ),
            command: None,
            caption: None,
            process,
        };
        let first = self
            .first
            .take()
            .filter(|first| first.matches(click, GetDoubleClickTime()));
        let Some(first) = first else {
            click.command = caption_command(window);
            if click.command.is_some() {
                if !process_integrity(process).is_some_and(|level| level <= self.integrity) {
                    return false;
                }
                // Resolve the hit during the first press so a busy browser can
                // still recognize the second press without a synchronous query.
                click.caption = caption_target_hit(window, click.point, 20);
            }
            self.first = Some(click);
            return false;
        };
        if GetForegroundWindow() != window {
            return false;
        }
        let Some(command) = caption_command(window).or(first.command) else {
            return false;
        };
        if first.command.is_none()
            && !process_integrity(process).is_some_and(|level| level <= self.integrity)
        {
            return false;
        }
        let first_is_caption = first
            .caption
            .or_else(|| caption_target_hit(window, first.point, 120));
        if first_is_caption != Some(true)
            || (first.point != click.point
                && caption_target_hit(window, click.point, 35) != Some(true))
        {
            return false;
        }

        if PostMessageW(
            self.host,
            command,
            WPARAM(process as usize),
            LPARAM(window.0 as isize),
        )
        .is_err()
        {
            return false;
        }
        self.eat_release = true;
        true
    }
}

unsafe fn caption_hit(window: HWND, point: POINT, timeout: u32) -> Option<bool> {
    let x = i16::try_from(point.x).ok()?;
    let y = i16::try_from(point.y).ok()?;
    let mut hit = 0;
    let packed = u32::from(x as u16) | (u32::from(y as u16) << 16);
    let delivered = SendMessageTimeoutW(
        window,
        WM_NCHITTEST,
        WPARAM(0),
        LPARAM(packed as isize),
        SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT,
        timeout,
        Some(&mut hit),
    )
    .0 != 0;
    delivered.then_some(hit == HTCAPTION as usize)
}

unsafe fn caption_target_hit(window: HWND, point: POINT, timeout: u32) -> Option<bool> {
    let native = caption_hit(window, point, timeout);
    if native == Some(true) || custom_caption_hit(window, point) {
        Some(true)
    } else {
        native
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn double_click_requires_the_same_window_and_system_time_and_distance() {
        let first = Click {
            window: HWND(1usize as *mut _),
            point: POINT { x: -30, y: 25 },
            time: u32::MAX - 15,
            radius: (3, 3),
            command: None,
            caption: None,
            process: 1,
        };
        let second = Click {
            time: 100,
            point: POINT { x: -28, y: 23 },
            ..first
        };
        assert!(first.matches(second, 300));
        assert!(!first.matches(second, 100));
        assert!(!first.matches(
            Click {
                point: POINT { x: -25, y: 23 },
                ..second
            },
            300
        ));
        assert!(!first.matches(
            Click {
                window: HWND(2usize as *mut _),
                ..second
            },
            300
        ));
    }
}
