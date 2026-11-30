use std::cell::RefCell;

use windows::core::{w, Error, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_CANCELLED,
    ERROR_TIMEOUT, HANDLE, HWND, LPARAM, LRESULT, RECT, WAIT_ABANDONED, WAIT_OBJECT_0,
    WAIT_TIMEOUT, WPARAM,
};
use windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U;
use windows::Win32::Graphics::Direct2D::ID2D1HwndRenderTarget;
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_SINGLETHREADED};
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForWindow, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    FindWindowW, GetClientRect, GetMessageW, IsWindowVisible, LoadCursorW, MessageBoxW,
    PostMessageW, PostQuitMessage, RegisterClassExW, SetCursor, SetForegroundWindow, SetWindowPos,
    SetWindowTextW, ShowWindow, TranslateMessage, CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, HTCLIENT,
    HWND_TOPMOST, IDC_ARROW, IDC_HAND, IDC_IBEAM, IDC_SIZENS, IDC_SIZEWE, IDYES, MB_DEFBUTTON2,
    MB_ICONERROR, MB_ICONWARNING, MB_YESNO, MSG, MSGFLT_ALLOW, SWP_NOACTIVATE, SWP_NOZORDER,
    SW_HIDE, SW_RESTORE, SW_SHOW, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CHAR, WM_CLOSE, WM_DESTROY,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENDSESSION, WM_ERASEBKGND, WM_HOTKEY, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONUP,
    WM_SETCURSOR, WM_SETTINGCHANGE, WM_SIZE, WM_SYSKEYDOWN, WM_TIMER, WNDCLASSEXW, WS_CLIPCHILDREN,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_POPUP,
};

use crate::model::i18n::Strings;
use crate::model::state::{AppState, HotkeyAction, KeyCombo};
use crate::ui::caption::{WM_CAPTION_MAXIMIZE, WM_CAPTION_RESTORE};
use crate::ui::d2d::{CursorKind, D2dContext};
use crate::ui::editor::{
    render_editor_frame, EditorAction, EditorCommand, EditorView, EDITOR_DEFAULT_H,
    EDITOR_DEFAULT_W,
};
use crate::ui::flyout::{
    render_flyout_frame, FlyoutAction, FlyoutView, FLYOUT_HEIGHT_DIP, FLYOUT_WIDTH_DIP,
};
use crate::ui::hotkeys::{recorded_combo, Hotkeys, WM_RECORDED_SHORTCUT};
use crate::ui::monitors::enumerate_monitors;
use crate::ui::overlay::OverlayManager;
use crate::ui::preferences::{
    diagnostics_path, log_error, normalize_monitor_layouts, set_launch_on_login, SettingsStore,
};
use crate::ui::privilege::{is_elevated, restart_as_administrator, restart_enforcement};
use crate::ui::settings::{
    render_settings_frame, SettingsAction, SettingsView, SETTINGS_DEFAULT_H, SETTINGS_DEFAULT_W,
};
use crate::ui::sharing::{SharingManager, CAPTURE_TIMER};
use crate::ui::theme::{apply_window_dwm_theme, resolve_palette, ThemePalette};
use crate::ui::tray::{
    TrayController, CMD_EXIT, CMD_LAYOUT_BASE, CMD_OPEN_EDITOR, CMD_OPEN_FLYOUT, CMD_OPEN_SETTINGS,
    CMD_RESTART_ADMIN, CMD_SHARE_ZONE_BASE, CMD_STOP_ALL_SHARING, CMD_TOGGLE_ACTIVE,
    CMD_TOGGLE_BORDERS, SHARE_ZONES_PER_MONITOR, WM_TRAY_ICON,
};
use crate::ui::window_manager::{
    foreground_monitor, Direction, WindowManager, DRAG_TIMER, PLACEMENT_TIMER,
    WM_WINDOW_EVENT,
};

const CLASS_TRAY_HOST: PCWSTR = w!("WindowWingsTrayHost");
const CLASS_FLYOUT: PCWSTR = w!("WindowWingsFlyout");
const CLASS_EDITOR: PCWSTR = w!("WindowWingsEditor");
const CLASS_SETTINGS: PCWSTR = w!("WindowWingsSettings");
const WM_SHOW_FLYOUT: u32 = WM_APP + 11;

struct Instance {
    handle: HANDLE,
    owned: bool,
}

impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            if self.owned {
                let _ = ReleaseMutex(self.handle);
            }
            let _ = CloseHandle(self.handle);
        }
    }
}

impl Instance {
    fn acquire(restarting: bool) -> windows::core::Result<Option<Self>> {
        let show_existing = || unsafe {
            FindWindowW(CLASS_TRAY_HOST, None)
                .and_then(|hwnd| PostMessageW(hwnd, WM_SHOW_FLYOUT, WPARAM(0), LPARAM(0)))
                .is_ok()
        };
        let handle = match unsafe { CreateMutexW(None, true, w!("Local\\WindowWings.Instance")) } {
            Ok(handle) => handle,
            Err(err) if !restarting && err.code() == HRESULT::from_win32(ERROR_ACCESS_DENIED.0) => {
                // An elevated instance can own a mutex normal processes cannot open.
                return if show_existing() { Ok(None) } else { Err(err) };
            }
            Err(err) => return Err(err),
        };
        let mut instance = Self {
            handle,
            owned: unsafe { GetLastError() } != ERROR_ALREADY_EXISTS,
        };
        if !instance.owned {
            if !restarting {
                show_existing();
                return Ok(None);
            }
            match unsafe { WaitForSingleObject(handle, 10_000) } {
                WAIT_OBJECT_0 | WAIT_ABANDONED => instance.owned = true,
                WAIT_TIMEOUT => {
                    return Err(Error::from_hresult(HRESULT::from_win32(ERROR_TIMEOUT.0)))
                }
                _ => return Err(Error::from_win32()),
            }
        }
        Ok(Some(instance))
    }
}

struct RuntimeApartment;

impl Drop for RuntimeApartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() };
    }
}

struct WindowSurface {
    hwnd: HWND,
    rt: Option<ID2D1HwndRenderTarget>,
    dpi: u32,
}

impl WindowSurface {
    fn new(hwnd: HWND) -> Self {
        let dpi = unsafe { GetDpiForWindow(hwnd).max(96) };
        Self {
            hwnd,
            rt: None,
            dpi,
        }
    }

    fn ensure_rt(&mut self, d2d: &D2dContext) -> Option<&ID2D1HwndRenderTarget> {
        if self.rt.is_none() {
            self.dpi = unsafe { GetDpiForWindow(self.hwnd).max(96) };
            self.rt = d2d.create_hwnd_target(self.hwnd, self.dpi).ok();
        }
        self.rt.as_ref()
    }

    fn resize(&mut self) {
        if let Some(ref rt) = self.rt {
            unsafe {
                let mut rc = RECT::default();
                let _ = GetClientRect(self.hwnd, &mut rc);
                let size = D2D_SIZE_U {
                    width: (rc.right - rc.left).max(1) as u32,
                    height: (rc.bottom - rc.top).max(1) as u32,
                };
                let _ = rt.Resize(&size);
            }
        }
    }

    fn update_dpi(&mut self, new_dpi: u32) {
        self.dpi = new_dpi.max(96);
        if let Some(ref rt) = self.rt {
            unsafe {
                rt.SetDpi(self.dpi as f32, self.dpi as f32);
            }
        }
        self.resize();
    }

    fn dip_size(&self) -> (f32, f32) {
        unsafe {
            let mut rc = RECT::default();
            let _ = GetClientRect(self.hwnd, &mut rc);
            let scale = self.dpi as f32 / 96.0;
            (
                (rc.right - rc.left) as f32 / scale,
                (rc.bottom - rc.top) as f32 / scale,
            )
        }
    }

    fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(self.hwnd, None, false);
        }
    }
}

struct AppRuntime {
    d2d: D2dContext,
    state: AppState,
    palette: ThemePalette,
    tray: TrayController,
    overlays: OverlayManager,
    preferences: SettingsStore,
    hotkeys: Hotkeys,
    window_manager: WindowManager,
    sharing: SharingManager,
    _tray_host: HWND,
    flyout_surf: Option<WindowSurface>,
    flyout_view: FlyoutView,
    flyout_cursor: CursorKind,
    editor_surf: Option<WindowSurface>,
    editor_view: Option<EditorView>,
    editor_cursor: CursorKind,
    settings_surf: Option<WindowSurface>,
    settings_view: SettingsView,
    settings_cursor: CursorKind,
}

impl AppRuntime {
    fn update_windows(&mut self, update: impl FnOnce(&mut WindowManager, &mut AppState)) {
        let highlight = self.window_manager.highlight.clone();
        let snaps = self.state.stats.windows_snapped;
        update(&mut self.window_manager, &mut self.state);
        if self.window_manager.highlight != highlight {
            self.overlays.sync(
                &self.state,
                &self.d2d,
                &self.palette,
                self.window_manager.highlight.as_ref(),
            );
        }
        if self.state.stats.windows_snapped != snaps {
            self.preferences.save(&self.state);
            if let Some(surf) = &self.settings_surf {
                surf.invalidate();
            }
        }
    }
}

thread_local! {
    static APP: RefCell<Option<AppRuntime>> = const { RefCell::new(None) };
}

fn with_app<R>(f: impl FnOnce(&AppRuntime) -> R) -> Option<R> {
    APP.with(|cell| cell.try_borrow().ok().and_then(|g| g.as_ref().map(f)))
}

fn with_app_mut<R>(f: impl FnOnce(&mut AppRuntime) -> R) -> Option<R> {
    APP.with(|cell| cell.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

pub(super) fn caption_command(hwnd: HWND) -> Option<u32> {
    with_app(|app| app.window_manager.caption_command(&app.state, hwnd)).flatten()
}

pub(super) fn handle_window_event(event: u32, hwnd: HWND) -> bool {
    with_app_mut(|app| {
        app.update_windows(|manager, state| manager.on_event(event, hwnd, state));
    })
    .is_some()
}

pub fn run() -> windows::core::Result<()> {
    let elevated = is_elevated();
    let restart_active = restart_enforcement().filter(|_| elevated);
    let Some(_instance) = Instance::acquire(restart_active.is_some())? else {
        return Ok(());
    };
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        RoInitialize(RO_INIT_SINGLETHREADED)?;
    }
    let _apartment = RuntimeApartment;

    let monitors = enumerate_monitors();
    let mut state = AppState::new(monitors);
    let preferences = SettingsStore::load(&mut state);
    if let Some(active) = restart_active {
        state.active = active;
    }
    if !elevated && state.general.run_as_administrator {
        match restart_as_administrator(HWND::default(), state.active) {
            Ok(()) => return Ok(()),
            Err(err) if err.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => {}
            Err(err) => log_error("Requesting administrator permissions on startup", &err),
        }
    }

    let d2d = D2dContext::new()?;
    if state.general.launch_on_login {
        if let Err(err) = set_launch_on_login(true) {
            log_error("Updating the login startup command", &err);
        }
    }
    let palette = resolve_palette(state.appearance.theme_mode, state.appearance.accent);

    register_window_classes();

    let hinstance = unsafe { GetModuleHandleW(None)? };
    let tray_host = unsafe {
        CreateWindowExW(
            Default::default(),
            CLASS_TRAY_HOST,
            w!("WindowWings Host"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            hinstance,
            None,
        )?
    };

    if elevated {
        // Ordinary launches can show the running instance through this one message.
        if let Err(err) =
            unsafe { ChangeWindowMessageFilterEx(tray_host, WM_SHOW_FLYOUT, MSGFLT_ALLOW, None) }
        {
            log_error("Allowing the flyout activation message", &err);
        }
    }
    let mut tray = TrayController::new(tray_host, elevated);
    tray.install(&state, palette.accent_rgb);

    let flyout_hwnd = create_flyout_window(hinstance)?;
    apply_window_dwm_theme(flyout_hwnd, &palette, true);
    let flyout_surf = WindowSurface::new(flyout_hwnd);
    let hotkeys = Hotkeys::install(tray_host, &mut state);
    let window_manager = WindowManager::new(tray_host);

    let show_on_start = !state.general.start_minimized;

    APP.with(|cell| {
        *cell.borrow_mut() = Some(AppRuntime {
            d2d,
            state,
            palette,
            tray,
            overlays: OverlayManager::new(),
            preferences,
            hotkeys,
            window_manager,
            sharing: SharingManager::new(tray_host),
            _tray_host: tray_host,
            flyout_surf: Some(flyout_surf),
            flyout_view: FlyoutView::new(),
            flyout_cursor: CursorKind::Arrow,
            editor_surf: None,
            editor_view: None,
            editor_cursor: CursorKind::Arrow,
            settings_surf: None,
            settings_view: SettingsView::new(),
            settings_cursor: CursorKind::Arrow,
        });
    });

    sync_all_views();
    if show_on_start {
        show_flyout();
    }

    // Standard Win32 message loop
    unsafe {
        let mut msg = MSG::default();
        loop {
            let result = GetMessageW(&mut msg, None, 0, 0).0;
            if result <= 0 {
                if result == -1 {
                    log_error(
                        "Reading the Windows message queue",
                        &windows::core::Error::from_win32(),
                    );
                }
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    APP.with(|cell| {
        drop(cell.borrow_mut().take());
    });

    Ok(())
}

fn register_window_classes() {
    unsafe {
        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        let classes: [(PCWSTR, unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT); 4] = [
            (CLASS_TRAY_HOST, tray_host_proc),
            (CLASS_FLYOUT, flyout_proc),
            (CLASS_EDITOR, editor_proc),
            (CLASS_SETTINGS, settings_proc),
        ];

        for (name, proc) in classes {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
                lpfnWndProc: Some(proc),
                hInstance: hinstance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: name,
                ..Default::default()
            };
            RegisterClassExW(&wc);
        }
    }
}

fn create_flyout_window(
    hinstance: windows::Win32::Foundation::HMODULE,
) -> windows::core::Result<HWND> {
    unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            CLASS_FLYOUT,
            w!("WindowWings"),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            FLYOUT_WIDTH_DIP as i32,
            FLYOUT_HEIGHT_DIP as i32,
            None,
            None,
            hinstance,
            None,
        )
    }
}

// =========================================================================
// Non-reentrant Window Lifecycle Helpers (NEVER hold RefCell across Win32 calls)
// =========================================================================

fn show_flyout() {
    let params = with_app(|app| {
        let hwnd = app.flyout_surf.as_ref()?.hwnd;
        let mon = app
            .state
            .monitors
            .iter()
            .find(|m| m.is_primary)
            .unwrap_or(&app.state.monitors[0]);
        let work = mon.work_rect;
        let scale = mon.dpi as f32 / 96.0;
        let w = (FLYOUT_WIDTH_DIP * scale).round() as i32;
        let h = (FLYOUT_HEIGHT_DIP * scale).round() as i32;
        let margin = (12.0 * scale).round() as i32;
        let x = (work.right - w - margin).max(work.left + margin);
        let y = (work.bottom - h - margin).max(work.top + margin);
        Some((hwnd, x, y, w, h, mon.dpi))
    })
    .flatten();

    if let Some((hwnd, x, y, w, h, dpi)) = params {
        unsafe {
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
        }
        with_app_mut(|app| {
            if let Some(ref mut surf) = app.flyout_surf {
                surf.update_dpi(dpi);
            }
        });
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
            let _ = InvalidateRect(hwnd, None, false);
        }
    }
}

fn hide_flyout() {
    let hwnd = with_app(|app| app.flyout_surf.as_ref().map(|s| s.hwnd)).flatten();
    if let Some(hwnd) = hwnd {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

fn toggle_flyout() {
    let hwnd = with_app(|app| app.flyout_surf.as_ref().map(|s| s.hwnd)).flatten();
    if let Some(hwnd) = hwnd {
        let visible = unsafe { IsWindowVisible(hwnd).as_bool() };
        if visible {
            hide_flyout();
        } else {
            show_flyout();
        }
    }
}

fn open_editor_window() {
    let existing = with_app(|app| app.editor_surf.as_ref().map(|s| s.hwnd)).flatten();
    if let Some(hwnd) = existing {
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
            let _ = InvalidateRect(hwnd, None, false);
        }
        return;
    }

    let setup = with_app(|app| {
        let s = Strings::new(app.state.appearance.language);
        let mon = app.state.selected_monitor();
        (
            s.editor_title().to_string(),
            mon.dpi,
            mon.work_rect,
            app.palette,
        )
    });
    let Some((title_str, dpi, work, palette)) = setup else {
        return;
    };

    let title = HSTRING::from(title_str);
    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let scale = dpi as f32 / 96.0;
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: (EDITOR_DEFAULT_W * scale).round() as i32,
        bottom: (EDITOR_DEFAULT_H * scale).round() as i32,
    };
    unsafe {
        let _ = AdjustWindowRectExForDpi(&mut rc, WS_OVERLAPPEDWINDOW, false, Default::default(), dpi);
    }
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    let x = work.left + (work.width() - w) / 2;
    let y = work.top + (work.height() - h) / 2;

    if let Ok(hwnd) = unsafe {
        CreateWindowExW(
            Default::default(),
            CLASS_EDITOR,
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            x,
            y,
            w,
            h,
            None,
            None,
            hinstance,
            None,
        )
    } {
        apply_window_dwm_theme(hwnd, &palette, false);
        with_app_mut(|app| {
            app.editor_view = Some(EditorView::new_from_state(&app.state));
            app.editor_surf = Some(WindowSurface::new(hwnd));
        });
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
            let _ = InvalidateRect(hwnd, None, false);
        }
    }
}

fn open_settings_window() {
    let existing = with_app(|app| app.settings_surf.as_ref().map(|s| s.hwnd)).flatten();
    if let Some(hwnd) = existing {
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
            let _ = InvalidateRect(hwnd, None, false);
        }
        return;
    }

    let setup = with_app(|app| {
        let s = Strings::new(app.state.appearance.language);
        let mon = app.state.selected_monitor();
        (
            s.settings_title().to_string(),
            mon.dpi,
            mon.work_rect,
            app.palette,
        )
    });
    let Some((title_str, dpi, work, palette)) = setup else {
        return;
    };

    let title = HSTRING::from(title_str);
    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let scale = dpi as f32 / 96.0;
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: (SETTINGS_DEFAULT_W * scale).round() as i32,
        bottom: (SETTINGS_DEFAULT_H * scale).round() as i32,
    };
    unsafe {
        let _ = AdjustWindowRectExForDpi(&mut rc, WS_OVERLAPPEDWINDOW, false, Default::default(), dpi);
    }
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    let x = work.left + (work.width() - w) / 2;
    let y = work.top + (work.height() - h) / 2;

    if let Ok(hwnd) = unsafe {
        CreateWindowExW(
            Default::default(),
            CLASS_SETTINGS,
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            x,
            y,
            w,
            h,
            None,
            None,
            hinstance,
            None,
        )
    } {
        apply_window_dwm_theme(hwnd, &palette, false);
        with_app_mut(|app| {
            app.settings_surf = Some(WindowSurface::new(hwnd));
        });
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
            let _ = InvalidateRect(hwnd, None, false);
        }
    }
}

fn sync_all_views() {
    let ui_updates = with_app_mut(|app| {
        app.palette = resolve_palette(app.state.appearance.theme_mode, app.state.appearance.accent);
        let recording_window = app
            .settings_surf
            .as_ref()
            .filter(|_| app.settings_view.recording_hotkey.is_some())
            .map(|surf| surf.hwnd);
        app.hotkeys.record_for(recording_window);

        // Sync live preview layout from editor if active
        if let Some(ref ed) = app.editor_view {
            if ed.live_preview && !app.state.monitors.is_empty() {
                let mid = app.state.monitors[ed
                    .ref_monitor_idx
                    .min(app.state.monitors.len().saturating_sub(1))]
                .id
                .clone();
                app.state.live_preview_layout = Some((mid, ed.current_layout().clone()));
            } else {
                app.state.live_preview_layout = None;
            }
        } else {
            app.state.live_preview_layout = None;
        }

        app.window_manager.sync(&mut app.state);
        app.sharing.reconcile(&mut app.state);
        app.preferences.save(&app.state);
        app.tray.update(&app.state, app.palette.accent_rgb);
        app.overlays.sync(
            &app.state,
            &app.d2d,
            &app.palette,
            app.window_manager.highlight.as_ref(),
        );

        let s = Strings::new(app.state.appearance.language);
        (
            app.palette,
            app.flyout_surf.as_ref().map(|w| w.hwnd),
            app.editor_surf.as_ref().map(|w| w.hwnd),
            app.settings_surf.as_ref().map(|w| w.hwnd),
            s.editor_title().to_string(),
            s.settings_title().to_string(),
        )
    });

    if let Some((palette, flyout, editor, settings, ed_title, set_title)) = ui_updates {
        if let Some(hwnd) = flyout {
            apply_window_dwm_theme(hwnd, &palette, true);
            unsafe {
                let _ = InvalidateRect(hwnd, None, false);
            }
        }
        if let Some(hwnd) = editor {
            apply_window_dwm_theme(hwnd, &palette, false);
            let t = HSTRING::from(ed_title);
            unsafe {
                let _ = SetWindowTextW(hwnd, PCWSTR(t.as_ptr()));
                let _ = InvalidateRect(hwnd, None, false);
            }
        }
        if let Some(hwnd) = settings {
            apply_window_dwm_theme(hwnd, &palette, false);
            let t = HSTRING::from(set_title);
            unsafe {
                let _ = SetWindowTextW(hwnd, PCWSTR(t.as_ptr()));
                let _ = InvalidateRect(hwnd, None, false);
            }
        }
    }
}

fn set_cursor_kind(kind: CursorKind) {
    unsafe {
        let id = match kind {
            CursorKind::Arrow => IDC_ARROW,
            CursorKind::Hand => IDC_HAND,
            CursorKind::SizeWE => IDC_SIZEWE,
            CursorKind::SizeNS => IDC_SIZENS,
            CursorKind::IBeam => IDC_IBEAM,
        };
        if let Ok(cur) = LoadCursorW(None, id) {
            SetCursor(cur);
        }
    }
}

fn lparam_to_dip(lparam: LPARAM, dpi: u32) -> (f32, f32) {
    let x = (lparam.0 & 0xFFFF) as i16 as f32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    let scale = dpi.max(96) as f32 / 96.0;
    (x / scale, y / scale)
}

fn request_exit() {
    unsafe {
        PostQuitMessage(0);
    }
}

fn restart_elevated() {
    let Some((owner, active, busy, language)) = with_app(|app| {
        (
            app.tray.hwnd(),
            app.state.active,
            !app.state.shared_zones.is_empty()
                || app.editor_view.as_ref().is_some_and(|editor| editor.dirty),
            app.state.appearance.language,
        )
    }) else {
        return;
    };
    let s = Strings::new(language);
    if busy {
        let text = HSTRING::from(s.pick(
            "重启会结束正在进行的区域共享，并丢弃未保存的布局编辑。是否继续？",
            "Restarting will end active region sharing and discard unsaved layout edits. Continue?",
        ));
        if unsafe {
            MessageBoxW(
                owner,
                &text,
                w!("WindowWings"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
            )
        } != IDYES
        {
            return;
        }
    }
    match restart_as_administrator(owner, active) {
        Ok(()) => request_exit(),
        Err(err) if err.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => {}
        Err(err) => {
            log_error("Restarting as administrator", &err);
            let text = HSTRING::from(s.pick(
                "无法以管理员身份重启。",
                "Could not restart as administrator.",
            ));
            unsafe {
                MessageBoxW(owner, &text, w!("WindowWings"), MB_ICONERROR);
            }
        }
    }
}

// =========================================================================
// Tray Host Window Proc
// =========================================================================
unsafe extern "system" fn tray_host_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_SHOW_FLYOUT => {
            show_flyout();
            LRESULT(0)
        }
        WM_CLOSE | WM_ENDSESSION if msg == WM_CLOSE || wparam.0 != 0 => {
            request_exit();
            LRESULT(0)
        }
        WM_HOTKEY => {
            handle_hotkey(wparam.0 as i32);
            LRESULT(0)
        }
        WM_RECORDED_SHORTCUT => {
            record_hotkey(recorded_combo(wparam.0 as u32, lparam.0 as u32));
            LRESULT(0)
        }
        WM_WINDOW_EVENT => {
            handle_window_event(wparam.0 as u32, HWND(lparam.0 as *mut _));
            LRESULT(0)
        }
        WM_CAPTION_MAXIMIZE | WM_CAPTION_RESTORE => {
            with_app_mut(|app| {
                app.update_windows(|manager, state| {
                    manager.on_caption_command(state, msg, HWND(lparam.0 as *mut _), wparam.0 as u32);
                });
            });
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == PLACEMENT_TIMER => {
            with_app_mut(|app| app.update_windows(WindowManager::retry_placements));
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == DRAG_TIMER => {
            with_app_mut(|app| {
                app.update_windows(|manager, state| manager.refresh_highlight(state));
            });
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == CAPTURE_TIMER => {
            if with_app_mut(|app| app.sharing.capture(&mut app.state)) == Some(true) {
                sync_all_views();
            }
            LRESULT(0)
        }
        WM_TRAY_ICON => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_LBUTTONUP {
                toggle_flyout();
            } else if ev == WM_RBUTTONUP {
                // Clone state and drop borrow BEFORE TrackPopupMenuEx runs its modal loop
                let snapshot =
                    with_app(|app| (app.tray.hwnd(), app.tray.elevated(), app.state.clone()));
                if let Some((tray_hwnd, elevated, state_copy)) = snapshot {
                    let cmd = TrayController::show_context_menu(tray_hwnd, &state_copy, elevated);
                    if cmd != 0 {
                        handle_tray_command(cmd);
                    }
                }
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
            with_app_mut(|app| {
                refresh_monitors_preserving_config(app);
            });
            sync_all_views();
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn refresh_monitors_preserving_config(app: &mut AppRuntime) {
    let mut fresh = enumerate_monitors();
    if fresh.is_empty() {
        return;
    }
    app.preferences.apply_saved_monitors(&mut fresh);
    let selected = app.state.selected_monitor().id.clone();
    let editor_monitor = app
        .editor_view
        .as_ref()
        .and_then(|ed| app.state.monitors.get(ed.ref_monitor_idx))
        .map(|m| m.id.clone());
    for m in &mut fresh {
        if let Some(prev) = app.state.monitors.iter().find(|o| o.id == m.id) {
            m.enabled = prev.enabled;
            m.cover_taskbar = prev.cover_taskbar;
            m.layout_id = prev.layout_id.clone();
        }
    }
    app.state.monitors = fresh;
    let index_of = |id: &str| app.state.monitors.iter().position(|m| m.id == id);
    app.state.selected_monitor_idx = index_of(&selected)
        .or_else(|| app.state.monitors.iter().position(|m| m.is_primary))
        .unwrap_or(0);
    if let (Some(editor), Some(id)) = (&mut app.editor_view, editor_monitor) {
        editor.ref_monitor_idx = index_of(&id).unwrap_or(app.state.selected_monitor_idx);
    }
    normalize_monitor_layouts(&mut app.state);
}

fn handle_hotkey(id: i32) {
    let handled = with_app_mut(|app| {
        let Some((action, combo)) = app.hotkeys.action(id) else {
            return false;
        };
        if let Some(recording) = app.settings_view.recording_hotkey.take() {
            app.hotkeys.rebind(&mut app.state, recording, combo);
            return true;
        }
        match action {
            HotkeyAction::MoveUp => app
                .window_manager
                .move_foreground(&mut app.state, Direction::Up),
            HotkeyAction::MoveLeft => app
                .window_manager
                .move_foreground(&mut app.state, Direction::Left),
            HotkeyAction::MoveDown => app
                .window_manager
                .move_foreground(&mut app.state, Direction::Down),
            HotkeyAction::MoveRight => app
                .window_manager
                .move_foreground(&mut app.state, Direction::Right),
            HotkeyAction::ToggleActive => app.state.active = !app.state.active,
            HotkeyAction::ToggleBorders => app.state.show_borders = !app.state.show_borders,
            HotkeyAction::CycleLayout => {
                let monitor =
                    foreground_monitor(&app.state).unwrap_or(app.state.selected_monitor_idx);
                app.state.cycle_monitor_layout(monitor);
            }
            HotkeyAction::ShareZone1 | HotkeyAction::ShareZone2 | HotkeyAction::ShareZone3 => {
                let Some(monitor) = foreground_monitor(&app.state) else {
                    return false;
                };
                let zone = HotkeyAction::SHARE
                    .iter()
                    .position(|&candidate| candidate == action)
                    .unwrap();
                app.sharing.toggle(&mut app.state, monitor, zone);
            }
        }
        true
    });
    if handled == Some(true) {
        sync_all_views();
    }
}

fn record_hotkey(combo: KeyCombo) {
    if with_app_mut(|app| {
        let Some(action) = app.settings_view.recording_hotkey.take() else {
            return false;
        };
        if combo.vk != 0x1B {
            app.hotkeys.rebind(&mut app.state, action, combo);
        }
        true
    }) == Some(true)
    {
        sync_all_views();
    }
}

fn handle_tray_command(cmd: u32) {
    match cmd {
        CMD_OPEN_FLYOUT => show_flyout(),
        CMD_OPEN_EDITOR => open_editor_window(),
        CMD_OPEN_SETTINGS => open_settings_window(),
        CMD_RESTART_ADMIN => restart_elevated(),
        CMD_EXIT => request_exit(),
        CMD_TOGGLE_ACTIVE => {
            with_app_mut(|app| app.state.active = !app.state.active);
            sync_all_views();
        }
        CMD_TOGGLE_BORDERS => {
            with_app_mut(|app| app.state.show_borders = !app.state.show_borders);
            sync_all_views();
        }
        CMD_STOP_ALL_SHARING => {
            with_app_mut(|app| app.state.shared_zones.clear());
            sync_all_views();
        }
        c if c >= CMD_LAYOUT_BASE && c < CMD_SHARE_ZONE_BASE => {
            with_app_mut(|app| {
                let idx = (c - CMD_LAYOUT_BASE) as usize;
                if let Some(lay) = app.state.layouts.get(idx) {
                    let lid = lay.id.clone();
                    let mon_idx = app.state.selected_monitor_idx;
                    app.state.set_monitor_layout(mon_idx, lid);
                }
            });
            sync_all_views();
        }
        c if c >= CMD_SHARE_ZONE_BASE => {
            with_app_mut(|app| {
                let offset = c - CMD_SHARE_ZONE_BASE;
                let monitor = (offset / SHARE_ZONES_PER_MONITOR) as usize;
                let zone = (offset % SHARE_ZONES_PER_MONITOR) as usize;
                if monitor < app.state.monitors.len() {
                    app.sharing.toggle(&mut app.state, monitor, zone);
                }
            });
            sync_all_views();
        }
        _ => {}
    }
}

// =========================================================================
// Tray Flyout Window Proc
// =========================================================================
unsafe extern "system" fn flyout_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_CLOSE => {
            if with_app(|app| app.state.general.minimize_to_tray_on_close) == Some(false) {
                request_exit();
            } else {
                hide_flyout();
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE {
                let should_hide = with_app(|app| !app.state.flyout_pinned).unwrap_or(false);
                if should_hide {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wparam.0 as u32 == 0x1B {
                let _ = ShowWindow(hwnd, SW_HIDE);
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_SIZE => {
            with_app_mut(|app| {
                if let Some(ref mut surf) = app.flyout_surf {
                    surf.resize();
                }
            });
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam.0 & 0xFFFF) as u32;
            with_app_mut(|app| {
                if let Some(ref mut surf) = app.flyout_surf {
                    surf.update_dpi(new_dpi);
                    surf.invalidate();
                }
            });
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                if let Some(cur) = with_app(|app| app.flyout_cursor) {
                    set_cursor_kind(cur);
                }
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            let cursor = with_app_mut(|app| {
                let dpi = app.flyout_surf.as_ref().map(|s| s.dpi).unwrap_or(96);
                let (x, y) = lparam_to_dip(lparam, dpi);
                let hit = app.flyout_view.hit_test(x, y);
                let (next_hover, cursor) = match hit {
                    Some((a, c)) => (Some(a), c),
                    None => (None, CursorKind::Arrow),
                };
                app.flyout_cursor = cursor;
                if app.flyout_view.hovered != next_hover {
                    app.flyout_view.hovered = next_hover;
                    if let Some(ref surf) = app.flyout_surf {
                        surf.invalidate();
                    }
                }
                cursor
            });
            if let Some(c) = cursor {
                set_cursor_kind(c);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let action = with_app(|app| {
                let dpi = app.flyout_surf.as_ref().map(|s| s.dpi).unwrap_or(96);
                let (x, y) = lparam_to_dip(lparam, dpi);
                app.flyout_view.hit_test(x, y).map(|(a, _)| a)
            })
            .flatten();
            if let Some(act) = action {
                handle_flyout_action(act);
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut ps);
            with_app_mut(|app| {
                let d2d = &app.d2d;
                let palette = &app.palette;
                let state = &app.state;
                if let Some(ref mut surf) = app.flyout_surf {
                    let (w, h) = surf.dip_size();
                    if let Some(rt) = surf.ensure_rt(d2d) {
                        render_flyout_frame(
                            &mut app.flyout_view,
                            rt,
                            d2d,
                            palette,
                            state,
                            w,
                            h,
                        );
                    }
                }
            });
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn handle_flyout_action(action: FlyoutAction) {
    match action {
        FlyoutAction::ToggleMasterActive => {
            with_app_mut(|app| app.state.active = !app.state.active);
            sync_all_views();
        }
        FlyoutAction::TogglePin => {
            with_app_mut(|app| app.state.flyout_pinned = !app.state.flyout_pinned);
            sync_all_views();
        }
        FlyoutAction::OpenSettings => {
            let pinned = with_app(|app| app.state.flyout_pinned).unwrap_or(false);
            if !pinned {
                hide_flyout();
            }
            open_settings_window();
        }
        FlyoutAction::OpenEditor => {
            let pinned = with_app(|app| app.state.flyout_pinned).unwrap_or(false);
            if !pinned {
                hide_flyout();
            }
            open_editor_window();
        }
        FlyoutAction::SelectMonitor(idx) => {
            with_app_mut(|app| {
                if idx < app.state.monitors.len() {
                    app.state.selected_monitor_idx = idx;
                }
            });
            sync_all_views();
        }
        FlyoutAction::SelectLayout(lid) => {
            with_app_mut(|app| {
                let idx = app.state.selected_monitor_idx;
                app.state.set_monitor_layout(idx, lid);
            });
            sync_all_views();
        }
        FlyoutAction::ToggleMonitorEnabled => {
            with_app_mut(|app| {
                let mon = app.state.selected_monitor_mut();
                mon.enabled = !mon.enabled;
            });
            sync_all_views();
        }
        FlyoutAction::ToggleBorders => {
            with_app_mut(|app| app.state.show_borders = !app.state.show_borders);
            sync_all_views();
        }
        FlyoutAction::ToggleCoverTaskbar => {
            with_app_mut(|app| {
                let mon = app.state.selected_monitor_mut();
                mon.cover_taskbar = !mon.cover_taskbar;
            });
            sync_all_views();
        }
        FlyoutAction::ToggleShareZone(zi) => {
            with_app_mut(|app| {
                let monitor = app.state.selected_monitor_idx;
                app.sharing.toggle(&mut app.state, monitor, zi);
            });
            sync_all_views();
        }
        FlyoutAction::StopAllSharing => {
            with_app_mut(|app| app.state.shared_zones.clear());
            sync_all_views();
        }
        FlyoutAction::ExitApp => request_exit(),
    }
}

// =========================================================================
// 2D Layout Editor Window Proc
// =========================================================================
unsafe extern "system" fn editor_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_SIZE => {
            with_app_mut(|app| {
                if let Some(ref mut surf) = app.editor_surf {
                    surf.resize();
                    surf.invalidate();
                }
            });
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam.0 & 0xFFFF) as u32;
            let suggested = *(lparam.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                None,
                suggested.left,
                suggested.top,
                suggested.right - suggested.left,
                suggested.bottom - suggested.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            with_app_mut(|app| {
                if let Some(ref mut surf) = app.editor_surf {
                    surf.update_dpi(new_dpi);
                    surf.invalidate();
                }
            });
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                if let Some(cur) = with_app(|app| app.editor_cursor) {
                    set_cursor_kind(cur);
                }
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            let mut need_sync = false;
            let cursor = with_app_mut(|app| {
                let dpi = app.editor_surf.as_ref().map(|s| s.dpi).unwrap_or(96);
                let (x, y) = lparam_to_dip(lparam, dpi);
                let dragging = app
                    .editor_view
                    .as_ref()
                    .map(|v| v.active_drag.is_some())
                    .unwrap_or(false);

                if dragging {
                    if let Some(ref mut ed) = app.editor_view {
                        if ed.handle_drag_move(x, y) {
                            if ed.live_preview {
                                need_sync = true;
                            } else if let Some(ref surf) = app.editor_surf {
                                surf.invalidate();
                            }
                        }
                    }
                    return app.editor_cursor;
                }

                if let Some(ref mut ed) = app.editor_view {
                    let hit = ed.hit_test(x, y);
                    let (next_hover, cursor) = match hit {
                        Some((a, c)) => (Some(a), c),
                        None => (None, CursorKind::Arrow),
                    };
                    app.editor_cursor = cursor;
                    if ed.hovered != next_hover {
                        ed.hovered = next_hover;
                        if let Some(ref surf) = app.editor_surf {
                            surf.invalidate();
                        }
                    }
                    return cursor;
                }
                CursorKind::Arrow
            });
            if let Some(c) = cursor {
                set_cursor_kind(c);
            }
            if need_sync {
                sync_all_views();
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let started_drag = with_app_mut(|app| {
                let dpi = app.editor_surf.as_ref().map(|s| s.dpi).unwrap_or(96);
                let (x, y) = lparam_to_dip(lparam, dpi);
                let hit = app.editor_view.as_ref().and_then(|v| v.hit_test(x, y));
                if let Some((action, _)) = hit {
                    if matches!(action, EditorAction::DragDivider(_)) {
                        if let Some(ref mut ed) = app.editor_view {
                            let _ = ed.apply_action(action, &app.state);
                        }
                        if let Some(ref surf) = app.editor_surf {
                            surf.invalidate();
                        }
                        return true;
                    }
                }
                false
            })
            .unwrap_or(false);
            if started_drag {
                let _ = SetCapture(hwnd);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let was_dragging = with_app_mut(|app| {
                app.editor_view
                    .as_mut()
                    .map(|v| v.active_drag.take().is_some())
                    .unwrap_or(false)
            })
            .unwrap_or(false);

            if was_dragging {
                let _ = ReleaseCapture();
                sync_all_views();
                return LRESULT(0);
            }

            let cmd = with_app_mut(|app| {
                let dpi = app.editor_surf.as_ref().map(|s| s.dpi).unwrap_or(96);
                let (x, y) = lparam_to_dip(lparam, dpi);
                let hit = app.editor_view.as_ref().and_then(|v| v.hit_test(x, y));
                if let Some((action, _)) = hit {
                    if !matches!(action, EditorAction::DragDivider(_)) {
                        let cmd = if let Some(ref mut ed) = app.editor_view {
                            ed.apply_action(action, &app.state)
                        } else {
                            EditorCommand::Continue
                        };
                        if cmd == EditorCommand::SaveAndApply {
                            if let Some(ref ed) = app.editor_view {
                                let changed: Vec<_> = app
                                    .state
                                    .monitors
                                    .iter()
                                    .filter(|monitor| {
                                        ed.draft_layouts
                                            .iter()
                                            .find(|layout| layout.id == monitor.layout_id)
                                            .is_none_or(|layout| {
                                                layout.zones
                                                    != app
                                                        .state
                                                        .layout_by_id(&monitor.layout_id)
                                                        .zones
                                            })
                                    })
                                    .map(|monitor| monitor.id.clone())
                                    .collect();
                                for id in changed {
                                    app.state.clear_shares_for_monitor(&id);
                                }
                                app.state.layouts.clone_from(&ed.draft_layouts);
                                app.state.next_custom_id = ed.next_temp_id;
                                let sel_id = ed.current_layout().id.clone();
                                let mon_idx = ed.ref_monitor_idx;
                                app.state.set_monitor_layout(mon_idx, sel_id);
                                normalize_monitor_layouts(&mut app.state);
                            }
                        }
                        return Some(cmd);
                    }
                }
                None
            })
            .flatten();

            if let Some(cmd) = cmd {
                match cmd {
                    EditorCommand::Continue => sync_all_views(),
                    EditorCommand::CancelAndClose | EditorCommand::SaveAndApply => {
                        let _ = DestroyWindow(hwnd);
                    }
                }
            }
            LRESULT(0)
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                with_app_mut(|app| {
                    if let Some(ref mut ed) = app.editor_view {
                        if ed.handle_char(ch) {
                            if let Some(ref surf) = app.editor_surf {
                                surf.invalidate();
                            }
                        }
                    }
                });
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            with_app_mut(|app| {
                app.editor_surf = None;
                app.editor_view = None;
                app.state.live_preview_layout = None;
            });
            sync_all_views();
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut ps);
            with_app_mut(|app| {
                let d2d = &app.d2d;
                let palette = &app.palette;
                let state = &app.state;
                if let (Some(ref mut surf), Some(ref mut ed)) =
                    (&mut app.editor_surf, &mut app.editor_view)
                {
                    let (w, h) = surf.dip_size();
                    if let Some(rt) = surf.ensure_rt(d2d) {
                        render_editor_frame(ed, rt, d2d, palette, state, w, h);
                    }
                }
            });
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// =========================================================================
// Full Settings Window Proc
// =========================================================================
unsafe extern "system" fn settings_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ACTIVATE if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE => {
            with_app_mut(|app| {
                let was_recording = app.settings_view.recording_hotkey.take().is_some();
                app.hotkeys.record_for(None);
                let was_editing = app.settings_view.mirror_title_draft.take().is_some();
                if was_recording || was_editing {
                    if let Some(surf) = &app.settings_surf {
                        surf.invalidate();
                    }
                }
            });
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_SIZE => {
            with_app_mut(|app| {
                if let Some(ref mut surf) = app.settings_surf {
                    surf.resize();
                    surf.invalidate();
                }
            });
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam.0 & 0xFFFF) as u32;
            let suggested = *(lparam.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                None,
                suggested.left,
                suggested.top,
                suggested.right - suggested.left,
                suggested.bottom - suggested.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            with_app_mut(|app| {
                if let Some(ref mut surf) = app.settings_surf {
                    surf.update_dpi(new_dpi);
                    surf.invalidate();
                }
            });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let wheel_delta = ((wparam.0 >> 16) as i16) as f32;
            with_app_mut(|app| {
                app.settings_view.scroll(wheel_delta / 120.0 * 48.0);
                if let Some(ref surf) = app.settings_surf {
                    surf.invalidate();
                }
            });
            LRESULT(0)
        }
        WM_CHAR if with_app(|app| app.settings_view.mirror_title_draft.is_some()) == Some(true) => {
            with_app_mut(|app| {
                let draft = &mut app.settings_view.mirror_title_draft;
                match wparam.0 {
                    0x0d => {
                        let title = draft.take().unwrap();
                        let trimmed = title.trim();
                        app.state.sharing.mirror_title_prefix = if trimmed.is_empty() {
                            crate::APP_NAME.into()
                        } else {
                            trimmed.into()
                        };
                    }
                    0x1b => *draft = None,
                    8 => {
                        draft.as_mut().unwrap().pop();
                    }
                    code => {
                        let title = draft.as_mut().unwrap();
                        if let Some(ch) = char::from_u32(code as u32)
                            .filter(|ch| !ch.is_control() && title.chars().count() < 48)
                        {
                            title.push(ch);
                        }
                    }
                }
            });
            sync_all_views();
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = wparam.0 as u32;
            let ctrl = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
            let alt = (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;
            let shift = (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
            let win = ((GetKeyState(VK_LWIN.0 as i32) | GetKeyState(VK_RWIN.0 as i32)) as u16
                & 0x8000)
                != 0;
            let handled = with_app_mut(|app| {
                let Some(action) = app.settings_view.recording_hotkey else {
                    return false;
                };
                if vk == 0x1B {
                    app.settings_view.recording_hotkey = None;
                } else if !matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
                    && (ctrl || alt || shift || win)
                {
                    app.settings_view.recording_hotkey = None;
                    app.hotkeys.rebind(
                        &mut app.state,
                        action,
                        KeyCombo {
                            ctrl,
                            alt,
                            shift,
                            win,
                            vk,
                        },
                    );
                }
                true
            })
            .unwrap_or(false);
            if handled {
                sync_all_views();
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                if let Some(cur) = with_app(|app| app.settings_cursor) {
                    set_cursor_kind(cur);
                }
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            let cursor = with_app_mut(|app| {
                let dpi = app.settings_surf.as_ref().map(|s| s.dpi).unwrap_or(96);
                let (x, y) = lparam_to_dip(lparam, dpi);
                let hit = app.settings_view.hit_test(x, y);
                let (next_hover, cursor) = match hit {
                    Some((a, c)) => (Some(a), c),
                    None => (None, CursorKind::Arrow),
                };
                app.settings_cursor = cursor;
                if app.settings_view.hovered != next_hover {
                    app.settings_view.hovered = next_hover;
                    if let Some(ref surf) = app.settings_surf {
                        surf.invalidate();
                    }
                }
                cursor
            });
            if let Some(c) = cursor {
                set_cursor_kind(c);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let hit = with_app(|app| {
                let dpi = app.settings_surf.as_ref().map(|s| s.dpi).unwrap_or(96);
                let (x, y) = lparam_to_dip(lparam, dpi);
                app.settings_view.hit_test(x, y).map(|(a, _)| a)
            })
            .flatten();

            if let Some(action) = hit {
                handle_settings_action(action);
            } else {
                let cleared = with_app_mut(|app| {
                    let recording = app.settings_view.recording_hotkey.take().is_some();
                    app.settings_view.mirror_title_draft.take().is_some() || recording
                })
                .unwrap_or(false);
                if cleared {
                    sync_all_views();
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            with_app_mut(|app| {
                app.settings_surf = None;
                app.settings_view.recording_hotkey = None;
                app.hotkeys.record_for(None);
                app.settings_view.mirror_title_draft = None;
            });
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut ps);
            with_app_mut(|app| {
                let d2d = &app.d2d;
                let palette = &app.palette;
                let state = &app.state;
                if let Some(ref mut surf) = app.settings_surf {
                    let (w, h) = surf.dip_size();
                    if let Some(rt) = surf.ensure_rt(d2d) {
                        render_settings_frame(
                            &mut app.settings_view,
                            rt,
                            d2d,
                            palette,
                            state,
                            w,
                            h,
                        );
                    }
                }
            });
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn handle_settings_action(action: SettingsAction) {
    if matches!(action, SettingsAction::OpenEditorFromSettings) {
        with_app_mut(|app| app.settings_view.recording_hotkey = None);
        open_editor_window();
        return;
    }

    with_app_mut(|app| {
        if !matches!(action, SettingsAction::StartRecordHotkey(_)) {
            app.settings_view.recording_hotkey = None;
        }
        if !matches!(action, SettingsAction::EditMirrorTitle) {
            app.settings_view.mirror_title_draft = None;
        }

        match action {
            SettingsAction::SelectTab(tab) => {
                app.settings_view.tab = tab;
                app.settings_view.scroll_y = 0.0;
            }
            SettingsAction::ToggleMinimizeOnClose => {
                app.state.general.minimize_to_tray_on_close =
                    !app.state.general.minimize_to_tray_on_close;
            }
            SettingsAction::ToggleStartMinimized => {
                app.state.general.start_minimized = !app.state.general.start_minimized;
            }
            SettingsAction::ToggleLaunchOnLogin => {
                let enabled = !app.state.general.launch_on_login;
                match set_launch_on_login(enabled) {
                    Ok(()) => app.state.general.launch_on_login = enabled,
                    Err(err) => log_error("Changing Windows login startup", &err),
                }
            }
            SettingsAction::ToggleRunAsAdministrator => {
                app.state.general.run_as_administrator = !app.state.general.run_as_administrator;
            }
            SettingsAction::ToggleEnableOnStartup => {
                app.state.general.enable_on_startup = !app.state.general.enable_on_startup;
            }
            SettingsAction::ToggleMaximizePrePos => {
                app.state.general.maximize_uses_pre_position =
                    !app.state.general.maximize_uses_pre_position;
            }
            SettingsAction::ToggleF11CursorZone => {
                app.state.general.f11_uses_cursor_zone = !app.state.general.f11_uses_cursor_zone;
            }
            SettingsAction::SelectMonitor(idx) => {
                if idx < app.state.monitors.len() {
                    app.state.selected_monitor_idx = idx;
                }
            }
            SettingsAction::ToggleMonitorEnabled(idx) => {
                if let Some(m) = app.state.monitors.get_mut(idx) {
                    m.enabled = !m.enabled;
                }
            }
            SettingsAction::ToggleMonitorCoverTaskbar(idx) => {
                if let Some(m) = app.state.monitors.get_mut(idx) {
                    m.cover_taskbar = !m.cover_taskbar;
                }
            }
            SettingsAction::SetMonitorLayout(idx, lid) => {
                app.state.set_monitor_layout(idx, lid);
            }
            SettingsAction::OpenEditorFromSettings => {}
            SettingsAction::StartRecordHotkey(hk) => {
                app.settings_view.recording_hotkey = Some(hk);
            }
            SettingsAction::UnbindHotkey(hk) => {
                app.hotkeys.unbind(&mut app.state, hk);
            }
            SettingsAction::ResetHotkeys => {
                app.hotkeys.reset(&mut app.state);
            }
            SettingsAction::SetCaptureBackend(b) => {
                app.state.sharing.backend = b;
                app.state.sharing_error = false;
            }
            SettingsAction::ToggleShowLocalBadge => {
                app.state.sharing.show_local_badge = !app.state.sharing.show_local_badge;
            }
            SettingsAction::ToggleExcludeFromCapture => {
                app.state.sharing.exclude_overlay_from_capture =
                    !app.state.sharing.exclude_overlay_from_capture;
            }
            SettingsAction::EditMirrorTitle => {
                app.settings_view
                    .mirror_title_draft
                    .get_or_insert_with(|| app.state.sharing.mirror_title_prefix.clone());
            }
            SettingsAction::StopShareSession(mid, zi) => {
                app.state.shared_zones.remove(&(mid, zi));
            }
            SettingsAction::StopAllSharing => {
                app.state.shared_zones.clear();
            }
            SettingsAction::SetThemeMode(tm) => {
                app.state.appearance.theme_mode = tm;
            }
            SettingsAction::SetAccent(acc) => {
                app.state.appearance.accent = acc;
            }
            SettingsAction::StepBorderWidth(d) => {
                let v = (app.state.appearance.border_width_px as i32 + d).clamp(1, 6) as u32;
                app.state.appearance.border_width_px = v;
            }
            SettingsAction::StepBorderOpacity(d) => {
                let v = (app.state.appearance.border_opacity_pct as i32 + d).clamp(20, 100) as u32;
                app.state.appearance.border_opacity_pct = v;
            }
            SettingsAction::ToggleShowZoneNumbers => {
                app.state.appearance.show_zone_numbers = !app.state.appearance.show_zone_numbers;
            }
            SettingsAction::SetLanguage(lang) => {
                app.state.appearance.language = lang;
            }
            SettingsAction::ToggleAutoCheckUpdate => {
                app.state.updates.auto_check = !app.state.updates.auto_check;
            }
            SettingsAction::ToggleAutoDownloadUpdate => {
                app.state.updates.auto_download = !app.state.updates.auto_download;
            }
            SettingsAction::CheckUpdateNow => {
                let s = Strings::new(app.state.appearance.language);
                app.state.updates.last_check_status = s
                    .pick(
                        "当前构建没有配置更新源。",
                        "This build has no update source configured.",
                    )
                    .to_string();
            }
            SettingsAction::OpenDiagnostics => match diagnostics_path() {
                Ok(path) => unsafe {
                    let file = HSTRING::from(path.as_os_str());
                    let result = ShellExecuteW(None, w!("open"), &file, None, None, SW_SHOW);
                    if result.0 as isize <= 32 {
                        log_error(
                            "Opening diagnostics",
                            &format_args!("ShellExecuteW returned {}", result.0 as isize),
                        );
                    }
                },
                Err(err) => log_error("Opening diagnostics", &err),
            },
        }
    });

    sync_all_views();
}
