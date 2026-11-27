use std::mem::size_of;

use windows::core::{w, Error, Result, HSTRING};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TokenIntegrityLevel,
    TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const HIGH_INTEGRITY_RID: u32 = 0x3000;
const RESTART_ACTIVE: &str = "--elevated-restart-active";
const RESTART_PAUSED: &str = "--elevated-restart-paused";

pub fn current_integrity() -> Option<u32> {
    integrity_level(unsafe { GetCurrentProcess() })
}

pub fn is_elevated() -> bool {
    current_integrity().is_some_and(|level| level >= HIGH_INTEGRITY_RID)
}

pub fn process_integrity(pid: u32) -> Option<u32> {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let level = integrity_level(process);
    let _ = unsafe { CloseHandle(process) };
    level
}

fn integrity_level(process: HANDLE) -> Option<u32> {
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }.ok()?;
    let level = unsafe { read_integrity(token) };
    let _ = unsafe { CloseHandle(token) };
    level
}

unsafe fn read_integrity(token: HANDLE) -> Option<u32> {
    let mut bytes = 0;
    let _ = GetTokenInformation(token, TokenIntegrityLevel, None, 0, &mut bytes);
    if (bytes as usize) < size_of::<TOKEN_MANDATORY_LABEL>() {
        return None;
    }
    // A usize buffer provides the alignment needed for TOKEN_MANDATORY_LABEL.
    let mut buffer = vec![0usize; (bytes as usize).div_ceil(size_of::<usize>())];
    GetTokenInformation(
        token,
        TokenIntegrityLevel,
        Some(buffer.as_mut_ptr().cast()),
        bytes,
        &mut bytes,
    )
    .ok()?;
    let label = &*buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>();
    let count = u32::from(*GetSidSubAuthorityCount(label.Label.Sid));
    Some(*GetSidSubAuthority(label.Label.Sid, count.checked_sub(1)?))
}

pub fn restart_enforcement() -> Option<bool> {
    match std::env::args_os().nth(1)?.to_str()? {
        RESTART_ACTIVE => Some(true),
        RESTART_PAUSED => Some(false),
        _ => None,
    }
}

pub fn restart_as_administrator(owner: HWND, active: bool) -> Result<()> {
    let executable = std::env::current_exe().map_err(|err| {
        Error::from_hresult(windows::core::HRESULT::from_win32(
            err.raw_os_error().unwrap_or(1) as u32,
        ))
    })?;
    let executable = HSTRING::from(executable.as_os_str());
    let arguments = HSTRING::from(if active {
        RESTART_ACTIVE
    } else {
        RESTART_PAUSED
    });
    let mut launch = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC,
        hwnd: owner,
        lpVerb: w!("runas"),
        lpFile: windows::core::PCWSTR(executable.as_ptr()),
        lpParameters: windows::core::PCWSTR(arguments.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut launch) }
}
