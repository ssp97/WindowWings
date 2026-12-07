use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::time::{Duration, Instant};

use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CAPTION_BUTTON_BOUNDS, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
    DWMWINDOWATTRIBUTE,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::model::layout::PixelRect;
use crate::model::state::{AppState, MonitorInfo};

use super::{
    app::handle_window_event,
    caption::{CaptionHook, WM_CAPTION_MAXIMIZE, WM_CAPTION_RESTORE},
    preferences::log_error,
};

pub const WM_WINDOW_EVENT: u32 = WM_APP + 10;
pub const DRAG_TIMER: usize = 1;
pub const PLACEMENT_TIMER: usize = 3;
const MAX_ATTEMPTS: u8 = 3;
const TAURI_WINDOW_CLASS: &str = "Tauri Window";
const ADOBE_WINDOW_CLASSES: &[&str] = &[
    "AfterFX",
    "Animate",
    "Audition",
    "Bridge",
    "Character Animator",
    "Dreamweaver",
    "Illustrator",
    "InCopy",
    "InDesign",
    "Lightroom",
    "Media Encoder",
    "Photoshop",
    "Prelude",
    "Premiere Pro",
];

const ADOBE_EXECUTABLES: &[&str] = &[
    "\\acrobat.exe",
    "\\acrord32.exe",
    "\\afterfx.exe",
    "\\animate.exe",
    "\\audition.exe",
    "\\character animator.exe",
    "\\dreamweaver.exe",
    "\\illustrator.exe",
    "\\incopy.exe",
    "\\indesign.exe",
    "\\lightroom.exe",
    "\\lightroomclassic.exe",
    "\\media encoder.exe",
    "\\photoshop.exe",
    "\\prelude.exe",
];

fn uses_zone_caption_preemption(class_name: &str) -> bool {
    class_name == TAURI_WINDOW_CLASS
        || (class_name.starts_with("Qt") && class_name.contains("QWindow"))
}

fn uses_zone_caption_mode(class_name: &str) -> bool {
    uses_zone_caption_preemption(class_name) || class_name.starts_with("Chrome_WidgetWin_")
}

fn is_adobe_window_class(class_name: &str) -> bool {
    ADOBE_WINDOW_CLASSES
        .iter()
        .any(|known| class_name.eq_ignore_ascii_case(known))
        || class_name
            .get(..7)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("Acrobat"))
}

fn is_adobe_executable_path(path: &str) -> bool {
    let path = path.replace('/', "\\").to_ascii_lowercase();
    path.contains("\\adobe\\")
        || path.contains("\\adobe_")
        || ADOBE_EXECUTABLES
            .iter()
            .any(|executable| path.ends_with(executable))
}

fn process_image_path(process_id: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id).ok()?;
        let mut path = vec![0u16; 32_768];
        let mut length = path.len() as u32;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(process);
        result.ok()?;
        Some(String::from_utf16_lossy(&path[..length as usize]))
    }
}

fn class_uses_zone_relayout(caption: bool, class_name: &str) -> bool {
    !caption || uses_zone_caption_mode(class_name) || is_adobe_window_class(class_name)
}

fn needs_unmaximized_zone_resize(info: WindowInfo) -> bool {
    let class_name = info.class_name();
    class_uses_zone_relayout(info.caption, &class_name)
        || process_image_path(info.process).is_some_and(|path| is_adobe_executable_path(&path))
}

thread_local! {
    static EVENT_HOST: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
}

unsafe extern "system" fn window_event(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object_id: i32,
    child_id: i32,
    _: u32,
    _: u32,
) {
    if hwnd.is_invalid() || object_id != OBJID_WINDOW.0 || child_id != 0 {
        return;
    }
    // Out-of-context events run on the registering thread. Handle placement
    // immediately, and queue reentrant events when the app state is borrowed.
    if handle_window_event(event, hwnd) {
        return;
    }
    EVENT_HOST.with(|host| {
        let _ = PostMessageW(
            host.get(),
            WM_WINDOW_EVENT,
            WPARAM(event as usize),
            LPARAM(hwnd.0 as isize),
        );
    });
}

#[derive(Clone, Copy)]
struct WindowInfo {
    hwnd: HWND,
    thread: u32,
    process: u32,
    outer: PixelRect,
    visible: PixelRect,
    maximized: bool,
    caption: bool,
    maximize_box: bool,
    owned: bool,
}

impl WindowInfo {
    fn is_same_window(self, hwnd: HWND) -> bool {
        let mut process = 0;
        let thread = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut process)) };
        self.hwnd == hwnd && self.thread == thread && self.process == process
    }

    fn read(hwnd: HWND) -> Option<Self> {
        unsafe {
            if hwnd.is_invalid()
                || hwnd == GetDesktopWindow()
                || hwnd == GetShellWindow()
                || !IsWindowVisible(hwnd).as_bool()
                || IsIconic(hwnd).as_bool()
                || GetAncestor(hwnd, GA_ROOT) != hwnd
            {
                return None;
            }
            let mut process = 0;
            let thread = GetWindowThreadProcessId(hwnd, Some(&mut process));
            if thread == 0 || process == std::process::id() {
                return None;
            }
            let style = WINDOW_STYLE(GetWindowLongW(hwnd, GWL_STYLE) as u32);
            let ex_style = WINDOW_EX_STYLE(GetWindowLongW(hwnd, GWL_EXSTYLE) as u32);
            if style.contains(WS_CHILD)
                || ex_style.contains(WS_EX_NOACTIVATE)
                || (ex_style.contains(WS_EX_TOOLWINDOW) && !ex_style.contains(WS_EX_APPWINDOW))
                || dwm_attribute::<u32>(hwnd, DWMWA_CLOAKED).unwrap_or(0) != 0
            {
                return None;
            }
            let mut rc = RECT::default();
            GetWindowRect(hwnd, &mut rc).ok()?;
            let outer = from_rect(rc);
            let visible = dwm_attribute::<RECT>(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS)
                .map(from_rect)
                .filter(|r| r.width() > 0 && r.height() > 0)
                .unwrap_or(outer);
            if outer.width() < 32 || outer.height() < 32 {
                return None;
            }
            Some(Self {
                hwnd,
                thread,
                process,
                outer,
                visible,
                maximized: IsZoomed(hwnd).as_bool(),
                caption: style.contains(WS_CAPTION),
                maximize_box: style.contains(WS_MAXIMIZEBOX | WS_THICKFRAME),
                owned: GetWindow(hwnd, GW_OWNER).is_ok() && !ex_style.contains(WS_EX_APPWINDOW),
            })
        }
    }

    fn set_visible(self, target: PixelRect) -> bool {
        self.set_outer(self.outer_for(target))
    }

    fn outer_for(self, target: PixelRect) -> PixelRect {
        let margins = [
            self.visible.left - self.outer.left,
            self.visible.top - self.outer.top,
            self.outer.right - self.visible.right,
            self.outer.bottom - self.visible.bottom,
        ];
        // DWM can report the last frame while USER32 already reports the new
        // position. A mismatch that large is not an invisible resize border.
        if !margins.iter().all(|margin| (0..=64).contains(margin)) {
            return if self.maximized && self.maximize_box {
                self.maximize_outer(target)
            } else {
                target
            };
        }
        PixelRect::new(
            target.left - margins[0],
            target.top - margins[1],
            target.right + margins[2],
            target.bottom + margins[3],
        )
    }

    fn set_outer(self, target: PixelRect) -> bool {
        unsafe {
            SetWindowPos(
                self.hwnd,
                None,
                target.left,
                target.top,
                target.width(),
                target.height(),
                SWP_ASYNCWINDOWPOS
                    | SWP_NOACTIVATE
                    | SWP_NOOWNERZORDER
                    | SWP_NOZORDER
                    | SWP_NOSENDCHANGING,
            )
            .is_ok()
        }
    }

    fn maximize_outer(self, target: PixelRect) -> PixelRect {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);
        let inset = |metric| unsafe {
            GetSystemMetricsForDpi(metric, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
        };
        let x = inset(SM_CXSIZEFRAME);
        let y = inset(SM_CYSIZEFRAME);
        PixelRect::new(
            target.left - x,
            target.top - y,
            target.right + x,
            target.bottom + y,
        )
    }

    fn set_caption_state(self, rect: PixelRect, maximized: bool) -> bool {
        unsafe {
            let style = GetWindowLongW(self.hwnd, GWL_STYLE);
            let maximize_bit = WS_MAXIMIZE.0 as i32;
            let next_style = if maximized {
                style | maximize_bit
            } else {
                style & !maximize_bit
            };
            if SetWindowLongW(self.hwnd, GWL_STYLE, next_style) == 0 {
                return false;
            }
            // Set the show state first so Windows saves these bounds to the
            // matching placement slot and sends the appropriate WM_SIZE.
            if SetWindowPos(
                self.hwnd,
                None,
                rect.left,
                rect.top,
                rect.width(),
                rect.height(),
                SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSENDCHANGING,
            )
            .is_ok()
                && IsZoomed(self.hwnd).as_bool() == maximized
            {
                return true;
            }
            SetWindowLongW(self.hwnd, GWL_STYLE, style);
            false
        }
    }

    fn class_name(self) -> String {
        let mut name = [0u16; 64];
        let len = unsafe { GetClassNameW(self.hwnd, &mut name) } as usize;
        String::from_utf16_lossy(&name[..len])
    }

    fn is_borderless_fullscreen(self, monitor: PixelRect) -> bool {
        // RemoteApp draws a server-side window into this local proxy. Resizing
        // the proxy alone can clip the surface instead of resizing its content.
        !self.caption
            && (covers(self.visible, monitor) || covers(self.outer, monitor))
            && self.class_name() != "RAIL_WINDOW"
    }
}

fn dwm_attribute<T: Default>(hwnd: HWND, attr: DWMWINDOWATTRIBUTE) -> Option<T> {
    let mut value = T::default();
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            attr,
            (&mut value as *mut T).cast(),
            size_of::<T>() as u32,
        )
    }
    .ok()?;
    Some(value)
}

fn from_rect(rc: RECT) -> PixelRect {
    PixelRect::new(rc.left, rc.top, rc.right, rc.bottom)
}

fn cursor() -> Option<(i32, i32)> {
    let mut pt = POINT::default();
    unsafe { GetCursorPos(&mut pt).ok()? };
    Some((pt.x, pt.y))
}

fn shift_pressed() -> bool {
    unsafe { GetAsyncKeyState(i32::from(VK_SHIFT.0)) < 0 }
}

fn resize_cursor() -> bool {
    let mut info = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        GetCursorInfo(&mut info).is_ok()
            && [IDC_SIZEWE, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZENESW]
                .iter()
                .any(|id| LoadCursorW(None, *id).is_ok_and(|cursor| cursor == info.hCursor))
    }
}

pub fn foreground_monitor(state: &AppState) -> Option<usize> {
    let info = WindowInfo::read(unsafe { GetForegroundWindow() })?;
    Some(monitor_for_rect(&state.monitors, info.visible))
}

fn monitor_for_rect(monitors: &[MonitorInfo], rect: PixelRect) -> usize {
    monitors
        .iter()
        .enumerate()
        .min_by_key(|(_, monitor)| {
            (
                -monitor.full_rect.overlap_area(rect),
                monitor.full_rect.distance_squared(rect.center()),
            )
        })
        .unwrap()
        .0
}

fn zone_at_cursor(state: &AppState) -> Option<(usize, usize, PixelRect)> {
    let point = cursor()?;
    let (index, monitor) = state
        .monitors
        .iter()
        .enumerate()
        .find(|(_, m)| m.enabled && m.active_bounds().contains(point))?;
    let bounds = monitor.active_bounds();
    let (zone_idx, rect) = state
        .layout_by_id(&monitor.layout_id)
        .zones
        .iter()
        .map(|zone| zone.project(bounds))
        .enumerate()
        .find(|(_, rect)| rect.contains(point))?;
    Some((index, zone_idx, rect))
}

fn closest_zone(state: &AppState, index: usize, rect: PixelRect) -> Option<PixelRect> {
    let monitor = &state.monitors[index];
    state
        .layout_by_id(&monitor.layout_id)
        .zones
        .iter()
        .map(|z| z.project(monitor.active_bounds()))
        .min_by_key(|zone| {
            (
                -zone.overlap_area(rect),
                zone.distance_squared(rect.center()),
            )
        })
}

fn caption_target(state: &AppState, hwnd: HWND) -> Option<(WindowInfo, usize, PixelRect)> {
    if !state.active {
        return None;
    }
    let info = WindowInfo::read(hwnd)?;
    let has_caption_target = info.caption || uses_zone_caption_preemption(&info.class_name());
    if !has_caption_target || !info.maximize_box || info.owned || info.maximized {
        return None;
    }
    let index = monitor_for_rect(&state.monitors, info.visible);
    let monitor = &state.monitors[index];
    if !monitor.enabled || state.layout_by_id(&monitor.layout_id).zones.len() <= 1 {
        return None;
    }
    let prior = if state.general.maximize_uses_pre_position {
        info.visible
    } else {
        monitor.work_rect
    };
    Some((info, index, closest_zone(state, index, prior)?))
}

fn in_custom_caption_band(
    visible: PixelRect,
    point: POINT,
    caption_height: i32,
    left_guard: i32,
    right_guard: i32,
) -> bool {
    point.x >= visible.left + left_guard
        && point.x < visible.right - right_guard
        && point.y >= visible.top
        && point.y < visible.top + caption_height
}

pub(super) fn custom_caption_hit(hwnd: HWND, point: POINT) -> bool {
    let Some(info) = WindowInfo::read(hwnd) else {
        return false;
    };
    if info.owned || info.maximized || !uses_zone_caption_preemption(&info.class_name()) {
        return false;
    }
    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
    let scale = |metric| unsafe { GetSystemMetricsForDpi(metric, dpi) };
    let frame = scale(SM_CYSIZEFRAME) + scale(SM_CXPADDEDBORDER);
    let standard_height = scale(SM_CYCAPTION) + frame * 2;
    let caption_buttons = dwm_attribute::<RECT>(hwnd, DWMWA_CAPTION_BUTTON_BOUNDS).map(from_rect);
    let button_height = caption_buttons
        .filter(|rect| rect.height() > 0)
        .map(|rect| rect.height())
        .unwrap_or(0);
    let button_width = caption_buttons
        .filter(|rect| rect.width() > 0)
        .map(|rect| rect.width())
        .unwrap_or_else(|| {
            3 * (scale(SM_CXSIZE) + scale(SM_CXSIZEFRAME) + scale(SM_CXPADDEDBORDER))
        });
    // Custom title bars commonly extend a few DIPs beyond DWM's button box.
    let titlebar_margin = 8 * dpi as i32 / 96;
    let caption_height = standard_height
        .max(button_height + titlebar_margin)
        .clamp(24 * dpi as i32 / 96, 48 * dpi as i32 / 96);
    let left_guard = scale(SM_CXSIZE) + scale(SM_CXSIZEFRAME) + scale(SM_CXPADDEDBORDER);
    in_custom_caption_band(
        info.visible,
        point,
        caption_height,
        left_guard,
        button_width,
    )
}

#[derive(Clone, Copy)]
pub enum Direction {
    Up,
    Left,
    Down,
    Right,
}

fn directional_score(
    from: PixelRect,
    to: PixelRect,
    direction: Direction,
) -> Option<(bool, i64, i32)> {
    let (left, top, right, bottom, other_left, other_top, other_right, other_bottom) =
        match direction {
            Direction::Right => (
                from.left,
                from.top,
                from.right,
                from.bottom,
                to.left,
                to.top,
                to.right,
                to.bottom,
            ),
            Direction::Left => (
                -from.right,
                from.top,
                -from.left,
                from.bottom,
                -to.right,
                to.top,
                -to.left,
                to.bottom,
            ),
            Direction::Down => (
                from.top,
                from.left,
                from.bottom,
                from.right,
                to.top,
                to.left,
                to.bottom,
                to.right,
            ),
            Direction::Up => (
                -from.bottom,
                from.left,
                -from.top,
                from.right,
                -to.bottom,
                to.left,
                -to.top,
                to.right,
            ),
        };
    if other_left + other_right <= left + right {
        return None;
    }
    let shared_span = bottom.min(other_bottom) - top.max(other_top);
    let along = i64::from((other_left - right).max(0));
    let perpendicular = i64::from((-shared_span).max(0));
    let center_offset = (top + bottom - other_top - other_bottom).abs();
    Some((
        shared_span <= 0,
        along * along + perpendicular * perpendicular,
        center_offset,
    ))
}

fn window_placement(hwnd: HWND) -> Option<WINDOWPLACEMENT> {
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    unsafe { GetWindowPlacement(hwnd, &mut placement).ok()? };
    Some(placement)
}

fn normal_placement(info: WindowInfo, monitor: &MonitorInfo) -> Option<PixelRect> {
    let rc = window_placement(info.hwnd)?.rcNormalPosition;
    let dx = monitor.work_rect.left - monitor.full_rect.left;
    let dy = monitor.work_rect.top - monitor.full_rect.top;
    Some(PixelRect::new(
        rc.left + dx,
        rc.top + dy,
        rc.right + dx,
        rc.bottom + dy,
    ))
}

fn covers(rect: PixelRect, bounds: PixelRect) -> bool {
    (rect.left - bounds.left).abs() <= 2
        && (rect.top - bounds.top).abs() <= 2
        && (rect.right - bounds.right).abs() <= 2
        && (rect.bottom - bounds.bottom).abs() <= 2
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Maximized,
    Fullscreen,
    Caption,
}

impl Mode {
    fn unrestricted_bounds(self, monitor: &MonitorInfo) -> PixelRect {
        match self {
            Self::Maximized | Self::Caption => monitor.work_rect,
            Self::Fullscreen => monitor.full_rect,
        }
    }
}

struct Restricted {
    original: WindowInfo,
    mode: Mode,
    monitor_id: String,
    original_monitor_id: String,
    original_bounds: PixelRect,
    target: PixelRect,
    attempts: u8,
    last_attempt: Option<Instant>,
    needs_retry: bool,
    matched_since: Option<Instant>,
    caption_restore: Option<PixelRect>,
    reconfigure_on_show: bool,
}

impl Restricted {
    fn new(original: WindowInfo, mode: Mode, monitor: &MonitorInfo, target: PixelRect) -> Self {
        Self {
            original,
            mode,
            monitor_id: monitor.id.clone(),
            original_monitor_id: monitor.id.clone(),
            original_bounds: mode.unrestricted_bounds(monitor),
            target,
            attempts: 0,
            last_attempt: None,
            needs_retry: false,
            matched_since: None,
            caption_restore: None,
            reconfigure_on_show: false,
        }
    }

    fn after_caption_resize(
        original: WindowInfo,
        mode: Mode,
        monitor: &MonitorInfo,
        target: PixelRect,
        restore: PixelRect,
    ) -> Self {
        let mut entry = Self::new(original, mode, monitor, target);
        entry.caption_restore = Some(restore);
        entry.attempts = 1;
        entry.last_attempt = Some(Instant::now());
        entry.needs_retry = true;
        entry
    }

    fn refresh_original_bounds(&mut self, monitors: &[MonitorInfo]) {
        if let Some(monitor) = monitors
            .iter()
            .find(|monitor| monitor.id == self.original_monitor_id)
        {
            let old = self.original_bounds;
            let bounds = self.mode.unrestricted_bounds(monitor);
            let outer = self.original.outer;
            let right = if self.mode == Mode::Caption {
                bounds.left - old.left
            } else {
                bounds.right - old.right
            };
            let bottom = if self.mode == Mode::Caption {
                bounds.top - old.top
            } else {
                bounds.bottom - old.bottom
            };
            self.original.outer = PixelRect::new(
                bounds.left + (outer.left - old.left),
                bounds.top + (outer.top - old.top),
                outer.right + right,
                outer.bottom + bottom,
            );
            if self.mode == Mode::Caption {
                self.caption_restore = Some(self.original.outer);
            }
            self.original_bounds = bounds;
        }
    }

    fn matches(&self, info: WindowInfo) -> bool {
        self.original.process == info.process
            && self.original.thread == info.thread
            && match self.mode {
                Mode::Maximized => info.maximized && info.caption,
                Mode::Fullscreen => !info.caption,
                Mode::Caption => !info.maximized,
            }
    }

    fn apply(&mut self, info: WindowInfo) -> bool {
        if covers(info.visible, self.target) && covers(info.outer, info.outer_for(self.target)) {
            self.matched_since.get_or_insert_with(Instant::now);
            self.needs_retry = false;
            return false;
        }
        if self
            .matched_since
            .take()
            .is_some_and(|at| at.elapsed() >= Duration::from_millis(250))
        {
            self.attempts = 0;
            self.last_attempt = None;
        }
        self.needs_retry = self.attempts < MAX_ATTEMPTS;
        if !self.needs_retry
            || self
                .last_attempt
                .is_some_and(|at| at.elapsed() < Duration::from_millis(40))
        {
            return false;
        }
        self.attempts += 1;
        self.last_attempt = Some(Instant::now());
        let moved = info.set_visible(self.target);
        moved && self.attempts == 1
    }

    fn release(self) {
        if let Some(info) = WindowInfo::read(self.original.hwnd) {
            if self.matches(info)
                && (self.mode != Mode::Fullscreen || covers(info.visible, self.target))
            {
                info.set_outer(self.original.outer);
            }
        }
    }
}

struct Drag {
    initial: WindowInfo,
    resizing: bool,
}

#[derive(PartialEq, Eq)]
struct MonitorZones {
    monitor_id: String,
    enabled: bool,
    bounds: PixelRect,
    full_rect: PixelRect,
    work_rect: PixelRect,
    zones: Vec<crate::model::layout::ZoneRect>,
}

pub struct WindowManager {
    host: HWND,
    hooks: Vec<HWINEVENTHOOK>,
    restricted: HashMap<*mut c_void, Restricted>,
    last_foreground: HWND,
    desktop_layout: Vec<MonitorZones>,
    drag: Option<Drag>,
    caption_hook: Option<CaptionHook>,
    placement_timer: bool,
    pub highlight: Option<(String, usize)>,
}

impl WindowManager {
    pub fn new(host: HWND) -> Self {
        EVENT_HOST.with(|cell| cell.set(host));
        let mut hooks = Vec::new();
        for event in [
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_MOVESIZESTART,
            EVENT_SYSTEM_MOVESIZEEND,
            EVENT_SYSTEM_MINIMIZEEND,
            EVENT_OBJECT_SHOW,
            EVENT_OBJECT_DESTROY,
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_STATECHANGE,
        ] {
            let hook = unsafe {
                SetWinEventHook(
                    event,
                    event,
                    None,
                    Some(window_event),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
            };
            if hook.is_invalid() {
                log_error(
                    "Installing window event hook",
                    &format_args!("event {event:#x}"),
                );
            } else {
                hooks.push(hook);
            }
        }
        Self {
            host,
            hooks,
            restricted: HashMap::new(),
            last_foreground: unsafe { GetForegroundWindow() },
            desktop_layout: Vec::new(),
            drag: None,
            caption_hook: None,
            placement_timer: false,
            highlight: None,
        }
    }

    pub fn sync(&mut self, state: &mut AppState) {
        if !state.active {
            self.caption_hook = None;
            self.cancel_drag();
            self.restore_all();
            self.update_placement_timer();
            self.desktop_layout.clear();
            return;
        }
        let layout: Vec<_> = state
            .monitors
            .iter()
            .map(|monitor| MonitorZones {
                monitor_id: monitor.id.clone(),
                enabled: monitor.enabled,
                bounds: monitor.active_bounds(),
                full_rect: monitor.full_rect,
                work_rect: monitor.work_rect,
                zones: state.layout_by_id(&monitor.layout_id).zones.clone(),
            })
            .collect();
        if self.desktop_layout == layout {
            return;
        }
        if layout
            .iter()
            .any(|monitor| monitor.enabled && monitor.zones.len() > 1)
        {
            if self.caption_hook.is_none() {
                self.caption_hook = CaptionHook::install(self.host);
            }
        } else {
            self.caption_hook = None;
        }
        self.desktop_layout = layout;
        self.refresh_highlight(state);
        for hwnd in self
            .restricted
            .values()
            .map(|entry| entry.original.hwnd)
            .collect::<Vec<_>>()
        {
            self.observe(hwnd, state, true);
        }
        self.observe(self.last_foreground, state, false);
        self.update_placement_timer();
    }

    pub fn caption_command(&self, state: &AppState, hwnd: HWND) -> Option<u32> {
        if !state.active {
            return None;
        }
        if self.restricted.get(&hwnd.0).is_some_and(|entry| {
            entry.caption_restore.is_some()
                && WindowInfo::read(hwnd).is_some_and(|info| entry.matches(info))
        }) {
            return Some(WM_CAPTION_RESTORE);
        }
        caption_target(state, hwnd).map(|_| WM_CAPTION_MAXIMIZE)
    }

    pub fn on_caption_command(
        &mut self,
        state: &mut AppState,
        command: u32,
        hwnd: HWND,
        process: u32,
    ) {
        let mut current_process = 0;
        if unsafe { GetWindowThreadProcessId(hwnd, Some(&mut current_process)) } == 0
            || current_process != process
        {
            return;
        }
        if command == WM_CAPTION_RESTORE {
            self.restore_caption(hwnd);
            return;
        }
        if let Some((info, index, target)) = caption_target(state, hwnd) {
            // Web, Qt, Chromium, and Adobe apps can derive layout from the
            // monitor when maximized, or reset bounds during frame relayout.
            let mode = if needs_unmaximized_zone_resize(info) {
                Mode::Caption
            } else {
                Mode::Maximized
            };
            let applied = match mode {
                Mode::Caption => info.set_visible(target),
                _ => info.set_caption_state(info.maximize_outer(target), true),
            };
            if applied {
                let monitor = &state.monitors[index];
                let mut original = info;
                if mode == Mode::Maximized {
                    original.outer = info.maximize_outer(monitor.work_rect);
                }
                let entry =
                    Restricted::after_caption_resize(original, mode, monitor, target, info.outer);
                self.restricted.insert(hwnd.0, entry);
                self.update_placement_timer();
                state.stats.windows_snapped = state.stats.windows_snapped.saturating_add(1);
                return;
            }
        }
        unsafe {
            if !IsZoomed(hwnd).as_bool() {
                let _ = PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(SC_MAXIMIZE as usize), LPARAM(0));
            }
        }
    }

    fn restore_caption(&mut self, hwnd: HWND) {
        if let Some(entry) = self.restricted.get(&hwnd.0) {
            let restored = WindowInfo::read(hwnd).is_some_and(|info| {
                entry.matches(info)
                    && entry.caption_restore.is_some_and(|rect| {
                        if entry.mode == Mode::Caption {
                            info.set_outer(rect)
                        } else {
                            info.set_caption_state(rect, false)
                        }
                    })
            });
            if restored {
                self.restricted.remove(&hwnd.0);
                self.update_placement_timer();
                return;
            }
        }
        unsafe {
            if IsZoomed(hwnd).as_bool() {
                let _ = PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(SC_RESTORE as usize), LPARAM(0));
            }
        }
    }

    pub fn retry_placements(&mut self, state: &mut AppState) {
        let pending: Vec<_> = self
            .restricted
            .values()
            .filter(|entry| entry.needs_retry)
            .map(|entry| entry.original.hwnd)
            .collect();
        for hwnd in pending {
            self.observe(hwnd, state, false);
        }
        self.update_placement_timer();
    }

    fn update_placement_timer(&mut self) {
        let pending = self.restricted.values().any(|entry| entry.needs_retry);
        match (pending, self.placement_timer) {
            (true, false) => {
                self.placement_timer =
                    unsafe { SetTimer(self.host, PLACEMENT_TIMER, 30, None) } != 0
            }
            (false, true) => {
                let _ = unsafe { KillTimer(self.host, PLACEMENT_TIMER) };
                self.placement_timer = false;
            }
            _ => {}
        }
    }

    pub fn on_event(&mut self, event: u32, hwnd: HWND, state: &mut AppState) {
        if event == EVENT_OBJECT_DESTROY {
            self.restricted.remove(&hwnd.0);
            self.update_placement_timer();
            if self.last_foreground == hwnd {
                self.last_foreground = HWND::default();
            }
            if self
                .drag
                .as_ref()
                .is_some_and(|drag| drag.initial.hwnd == hwnd)
            {
                self.cancel_drag();
            }
            return;
        }
        if event == EVENT_SYSTEM_FOREGROUND && WindowInfo::read(hwnd).is_some() {
            self.last_foreground = hwnd;
        }
        if !state.active {
            return;
        }
        match event {
            EVENT_SYSTEM_MOVESIZESTART => {
                if let Some(initial) = WindowInfo::read(hwnd).filter(|info| !info.owned) {
                    self.drag = Some(Drag {
                        initial,
                        resizing: resize_cursor(),
                    });
                    self.refresh_highlight(state);
                    unsafe { SetTimer(self.host, DRAG_TIMER, 30, None) };
                }
            }
            EVENT_SYSTEM_MOVESIZEEND => {
                if self.drag.as_ref().is_some_and(|d| d.initial.hwnd == hwnd) {
                    self.refresh_highlight(state);
                    if self
                        .restricted
                        .get(&hwnd.0)
                        .is_some_and(|entry| entry.mode == Mode::Caption)
                        && WindowInfo::read(hwnd).is_some_and(|info| {
                            self.drag
                                .as_ref()
                                .is_some_and(|drag| info.outer != drag.initial.outer)
                        })
                    {
                        self.restricted.remove(&hwnd.0);
                    }
                    if self.highlight.is_some() {
                        if let (Some(info), Some((_, _, target))) =
                            (WindowInfo::read(hwnd), zone_at_cursor(state))
                        {
                            if !info.maximized
                                && self
                                    .drag
                                    .as_ref()
                                    .is_some_and(|drag| drag.initial.outer != info.outer)
                                && info.set_visible(target)
                            {
                                state.stats.windows_snapped =
                                    state.stats.windows_snapped.saturating_add(1);
                            }
                        }
                    }
                    self.cancel_drag();
                }
                self.observe(hwnd, state, false);
            }
            _ => {
                if self.drag.as_ref().is_some_and(|d| d.initial.hwnd == hwnd) {
                    self.refresh_highlight(state);
                } else {
                    self.observe(hwnd, state, false);
                }
            }
        }
        self.update_placement_timer();
    }

    pub fn refresh_highlight(&mut self, state: &AppState) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        let Some(info) = WindowInfo::read(drag.initial.hwnd) else {
            self.cancel_drag();
            return;
        };
        // Moving between DPI scales can resize the window as well. The native resize cursor
        // distinguishes sizing from a move at the beginning of a normal mouse interaction.
        if resize_cursor() {
            drag.resizing = true;
        }
        self.highlight = if state.active && !drag.resizing && !info.maximized && shift_pressed() {
            zone_at_cursor(state).map(|(index, zone, _)| (state.monitors[index].id.clone(), zone))
        } else {
            None
        };
    }

    fn cancel_drag(&mut self) {
        if self.drag.take().is_some() {
            let _ = unsafe { KillTimer(self.host, DRAG_TIMER) };
        }
        self.highlight = None;
    }

    fn restore_all(&mut self) {
        for (_, restricted) in self.restricted.drain() {
            restricted.release();
        }
    }

    fn observe(&mut self, hwnd: HWND, state: &mut AppState, reconfigure: bool) {
        let Some(info) = WindowInfo::read(hwnd) else {
            // Minimized or temporarily hidden windows can come back with the
            // same handle. Preserve the size from before the title-bar toggle.
            if let Some(entry) = self.restricted.get_mut(&hwnd.0).filter(|entry| {
                entry.caption_restore.is_some() && entry.original.is_same_window(hwnd)
            }) {
                entry.needs_retry = false;
                entry.reconfigure_on_show |= reconfigure;
                return;
            }
            self.restricted.remove(&hwnd.0);
            return;
        };
        let current_index = monitor_for_rect(&state.monitors, info.visible);
        let monitor = &state.monitors[current_index];
        let fullscreen = info.is_borderless_fullscreen(monitor.full_rect);

        if let Some(mut entry) = self.restricted.remove(&hwnd.0) {
            // Web, Qt, or custom-frame title bars can toggle native maximize
            // without going through the caption mouse hook.
            if entry.mode == Mode::Caption
                && info.maximized
                && entry.original.thread == info.thread
                && entry.original.process == info.process
                && entry
                    .caption_restore
                    .is_some_and(|rect| info.set_caption_state(rect, false))
            {
                return;
            }
            let reconfigure = std::mem::take(&mut entry.reconfigure_on_show) || reconfigure;
            if entry.matches(info)
                && (entry.mode != Mode::Fullscreen
                    || fullscreen
                    || covers(info.visible, entry.target)
                    || covers(info.outer, info.outer_for(entry.target)))
            {
                if reconfigure {
                    entry.refresh_original_bounds(&state.monitors);
                    let index = state.monitors.iter().position(|m| m.id == entry.monitor_id);
                    let Some(index) = index.filter(|&index| {
                        let monitor = &state.monitors[index];
                        monitor.enabled && state.layout_by_id(&monitor.layout_id).zones.len() > 1
                    }) else {
                        // Windows will relocate the window itself if the monitor was disconnected.
                        if index.is_some() {
                            entry.release();
                        }
                        return;
                    };
                    if let Some(target) = closest_zone(state, index, entry.target) {
                        if entry.target != target {
                            entry.target = target;
                            entry.attempts = 0;
                            entry.last_attempt = None;
                        }
                    }
                }
                if entry.apply(info) {
                    state.stats.windows_snapped = state.stats.windows_snapped.saturating_add(1);
                }
                self.restricted.insert(hwnd.0, entry);
                return;
            }
        }

        let mode = if fullscreen {
            Mode::Fullscreen
        } else if info.maximized && !info.owned {
            Mode::Maximized
        } else {
            return;
        };
        // An owned borderless window can be a slide show, but small owned popups
        // and tool windows should never enter the automatic placement path.
        let normal = if mode == Mode::Maximized && state.general.maximize_uses_pre_position {
            normal_placement(info, monitor).unwrap_or(info.visible)
        } else {
            info.visible
        };
        let (index, target) = if mode == Mode::Fullscreen
            && state.general.f11_uses_cursor_zone
            && hwnd == unsafe { GetForegroundWindow() }
        {
            zone_at_cursor(state)
                .filter(|(index, _, _)| {
                    state
                        .layout_by_id(&state.monitors[*index].layout_id)
                        .zones
                        .len()
                        > 1
                })
                .map(|(index, _, target)| (index, Some(target)))
                .unwrap_or((current_index, closest_zone(state, current_index, normal)))
        } else {
            let index = monitor_for_rect(&state.monitors, normal);
            (index, closest_zone(state, index, normal))
        };
        if !state.monitors[index].enabled
            || state
                .layout_by_id(&state.monitors[index].layout_id)
                .zones
                .len()
                <= 1
        {
            return;
        }
        if let Some(target) = target {
            // Web, Qt, or custom-frame title bars can initiate native maximize
            // inside the client area. Restore a normal frame before resizing.
            if let Some(restore) = (mode == Mode::Maximized && needs_unmaximized_zone_resize(info))
                .then(|| normal_placement(info, monitor))
                .flatten()
                .filter(|_| info.set_caption_state(info.outer_for(target), false))
            {
                let original = WindowInfo {
                    outer: restore,
                    ..info
                };
                let entry = Restricted::after_caption_resize(
                    original,
                    Mode::Caption,
                    &state.monitors[index],
                    target,
                    restore,
                );
                self.restricted.insert(hwnd.0, entry);
                state.stats.windows_snapped = state.stats.windows_snapped.saturating_add(1);
                return;
            }
            if covers(info.visible, target) {
                return;
            }
            let mut entry = Restricted::new(info, mode, monitor, target);
            entry.monitor_id.clone_from(&state.monitors[index].id);
            if entry.apply(info) {
                state.stats.windows_snapped = state.stats.windows_snapped.saturating_add(1);
            }
            self.restricted.insert(hwnd.0, entry);
        }
    }

    pub fn move_foreground(&mut self, state: &mut AppState, direction: Direction) {
        if !state.active {
            return;
        }
        let Some(info) = WindowInfo::read(unsafe { GetForegroundWindow() }).filter(|i| !i.owned)
        else {
            return;
        };
        let index = monitor_for_rect(&state.monitors, info.visible);
        let origin = if state.monitors[index].enabled {
            closest_zone(state, index, info.visible).unwrap_or(info.visible)
        } else {
            info.visible
        };
        let target = state
            .monitors
            .iter()
            .enumerate()
            .filter(|(_, monitor)| monitor.enabled)
            .flat_map(|(i, monitor)| {
                state
                    .layout_by_id(&monitor.layout_id)
                    .zones
                    .iter()
                    .map(move |zone| (i, zone.project(monitor.active_bounds())))
            })
            .filter_map(|(i, rect)| {
                directional_score(origin, rect, direction).map(|score| (score, i, rect))
            })
            .min_by_key(|(score, _, _)| *score);
        let Some((_, target_monitor, target)) = target else {
            return;
        };
        let current = &state.monitors[index];
        let fullscreen = info.is_borderless_fullscreen(current.full_rect);
        if self.restricted.contains_key(&info.hwnd.0) || info.maximized || fullscreen {
            let monitor = &state.monitors[target_monitor];
            let mode = if fullscreen {
                Mode::Fullscreen
            } else {
                Mode::Maximized
            };
            let entry = self
                .restricted
                .entry(info.hwnd.0)
                .or_insert_with(|| Restricted::new(info, mode, current, target));
            if entry.monitor_id != monitor.id {
                if entry.mode != Mode::Caption {
                    entry.original_bounds = entry.mode.unrestricted_bounds(monitor);
                    entry.original.outer = info.outer_for(entry.original_bounds);
                    entry.original_monitor_id.clone_from(&monitor.id);
                }
                entry.monitor_id.clone_from(&monitor.id);
            }
            entry.target = target;
            entry.attempts = 0;
            entry.last_attempt = None;
            if entry.apply(info) {
                state.stats.windows_snapped = state.stats.windows_snapped.saturating_add(1);
            }
            self.update_placement_timer();
        } else if info.set_visible(target) {
            state.stats.windows_snapped = state.stats.windows_snapped.saturating_add(1);
        }
    }
}

impl Drop for WindowManager {
    fn drop(&mut self) {
        self.caption_hook = None;
        self.cancel_drag();
        self.restore_all();
        self.update_placement_timer();
        EVENT_HOST.with(|cell| cell.set(HWND::default()));
        for hook in self.hooks.drain(..) {
            let _ = unsafe { UnhookWinEvent(hook) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        class_uses_zone_relayout, directional_score, in_custom_caption_band,
        is_adobe_executable_path, is_adobe_window_class, uses_zone_caption_mode,
        uses_zone_caption_preemption, Direction, PixelRect, POINT,
    };

    #[test]
    fn web_qt_adobe_and_captionless_windows_use_zone_resize() {
        assert!(uses_zone_caption_mode("Tauri Window"));
        assert!(uses_zone_caption_mode("Chrome_WidgetWin_1"));
        assert!(uses_zone_caption_mode("Qt51511QWindowIcon"));
        assert!(uses_zone_caption_mode("Qt652QWindowIcon"));
        assert!(!uses_zone_caption_mode("QWidget"));
        assert!(!uses_zone_caption_mode("ApplicationFrameWindow"));
        assert!(class_uses_zone_relayout(
            false,
            "WindowsForms10.Window.8.app.0.141b42a_r7_ad1"
        ));
        assert!(class_uses_zone_relayout(true, "Tauri Window"));
        assert!(class_uses_zone_relayout(true, "Photoshop"));
        assert!(class_uses_zone_relayout(true, "Illustrator"));
        assert!(class_uses_zone_relayout(true, "AcrobatSDIWindow"));
        assert!(!class_uses_zone_relayout(
            true,
            "WindowsForms10.Window.8.app.0.141b42a_r7_ad1"
        ));
        assert!(is_adobe_window_class("AfterFX"));
        assert!(is_adobe_window_class("Premiere Pro"));
        assert!(!is_adobe_window_class("QWidget"));
        assert!(is_adobe_executable_path(
            r"C:\Program Files\Adobe\Adobe Premiere Pro\Adobe Premiere Pro.exe"
        ));
        assert!(is_adobe_executable_path(
            r"C:\App\Adobe_Photoshop_CC_(64Bit)_\Photoshop.exe"
        ));
        assert!(is_adobe_executable_path(r"C:\Tools\AfterFX.exe"));
        assert!(!is_adobe_executable_path(r"C:\Tools\notepad.exe"));
    }

    #[test]
    fn custom_caption_preemption_avoids_window_controls() {
        assert!(uses_zone_caption_preemption("Tauri Window"));
        assert!(uses_zone_caption_preemption("Qt51511QWindowIcon"));
        assert!(!uses_zone_caption_preemption("Photoshop"));
        assert!(!uses_zone_caption_preemption("Chrome_WidgetWin_1"));
        let visible = PixelRect::new(605, 210, 1605, 871);
        assert!(in_custom_caption_band(
            visible,
            POINT { x: 805, y: 225 },
            32,
            36,
            146
        ));
        assert!(!in_custom_caption_band(
            visible,
            POINT { x: 620, y: 225 },
            32,
            36,
            146
        ));
        assert!(!in_custom_caption_band(
            visible,
            POINT { x: 1500, y: 225 },
            32,
            36,
            146
        ));
        assert!(!in_custom_caption_band(
            visible,
            POINT { x: 805, y: 250 },
            32,
            36,
            146
        ));
    }

    #[test]
    fn direction_favors_aligned_zones_across_negative_display_coordinates() {
        let origin = PixelRect::new(-960, 0, 0, 1080);
        let adjacent_display = PixelRect::new(0, 0, 960, 1080);
        let diagonal = PixelRect::new(-480, -1080, 480, -1);
        let right = directional_score(origin, adjacent_display, Direction::Right).unwrap();
        let diagonal_right = directional_score(origin, diagonal, Direction::Right).unwrap();
        assert!(right < diagonal_right);
        assert!(directional_score(origin, adjacent_display, Direction::Left).is_none());
        assert!(directional_score(origin, diagonal, Direction::Up).is_some());
    }
}
