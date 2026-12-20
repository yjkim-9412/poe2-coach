//! Game window geometry, executable path and elevation status. No game memory access.

use crate::overlay::Rect;
use std::path::{Path, PathBuf};
use windows::core::{BOOL, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClientRect, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
};

/// The Kakao client's executables, then the international client's.
pub const GAME_EXES: &[&str] = &["PathOfExile_x64_KG.exe", "PathOfExile_KG.exe", "PathOfExile_x64.exe", "PathOfExile.exe"];

#[derive(Debug, Clone)]
pub struct GameWindow {
    pub hwnd: isize,
    /// The client area (without borders), in screen pixels.
    pub rect: Rect,
    pub exe_path: PathBuf,
}

impl GameWindow {
    /// The display scale of the monitor the game is on (1.5 = 150%).
    pub fn scale(&self) -> f64 {
        match unsafe { GetDpiForWindow(hwnd(self.hwnd)) } {
            0 => 1.0,
            dpi => f64::from(dpi) / 96.0,
        }
    }
}

pub fn is_game_exe(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| GAME_EXES.iter().any(|exe| n.eq_ignore_ascii_case(exe)))
}

fn hwnd(h: isize) -> HWND {
    HWND(h as *mut _)
}

/// Compare the two processes directly. A log path or an executable name says nothing
/// about elevation. Lack of permission to query a token leaves the result unknown.
fn elevated(process: HANDLE) -> Option<bool> {
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }.ok()?;
    let mut info = TOKEN_ELEVATION::default();
    let mut size = 0;
    let result = unsafe {
        GetTokenInformation(
            token, TokenElevation, Some((&raw mut info).cast()), size_of::<TOKEN_ELEVATION>() as u32, &mut size,
        )
    };
    let _ = unsafe { CloseHandle(token) };
    result.ok().map(|()| info.TokenIsElevated != 0)
}

pub fn coach_elevated() -> Option<bool> {
    elevated(unsafe { GetCurrentProcess() })
}

pub fn game_elevated(window: &GameWindow) -> Option<bool> {
    let process = window_process(hwnd(window.hwnd))?;
    let result = elevated(process);
    let _ = unsafe { CloseHandle(process) };
    result
}

fn window_process(window: HWND) -> Option<HANDLE> {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    if pid == 0 {
        return None;
    }
    unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()
}

fn exe_of(window: HWND) -> Option<PathBuf> {
    let process = window_process(window)?;
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let read = unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) };
    let _ = unsafe { CloseHandle(process) };
    read.ok()?;
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
}

fn client_rect(window: HWND) -> Option<Rect> {
    let mut rc = RECT::default();
    unsafe { GetClientRect(window, &mut rc) }.ok()?;
    let mut origin = POINT::default();
    if !unsafe { ClientToScreen(window, &mut origin) }.as_bool() {
        return None;
    }
    let rect = Rect { x: origin.x, y: origin.y, w: rc.right - rc.left, h: rc.bottom - rc.top };
    (rect.w > 0 && rect.h > 0).then_some(rect)
}

/// The game window behind `h`, if it is still a visible, non-minimised game window.
pub fn game_window_at(h: isize) -> Option<GameWindow> {
    let window = hwnd(h);
    if !unsafe { IsWindowVisible(window) }.as_bool() || unsafe { IsIconic(window) }.as_bool() {
        return None;
    }
    let exe_path = exe_of(window).filter(|p| is_game_exe(p))?;
    Some(GameWindow { hwnd: h, rect: client_rect(window)?, exe_path })
}

/// Looks through the top-level windows for the game's.
pub fn find_game_window() -> Option<GameWindow> {
    unsafe extern "system" fn visit(window: HWND, found: LPARAM) -> BOOL {
        let found = unsafe { &mut *(found.0 as *mut Option<GameWindow>) };
        *found = game_window_at(window.0 as isize);
        // Returning FALSE stops the enumeration.
        BOOL::from(found.is_none())
    }
    let mut found: Option<GameWindow> = None;
    // EnumWindows reports an error when the callback stops it early; the result is in `found`.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut found as *mut _ as isize)) };
    found
}

/// The game's window when it is the one in front. Cheaper than looking through every window.
pub fn foreground_game_window() -> Option<GameWindow> {
    game_window_at(unsafe { GetForegroundWindow() }.0 as isize)
}

pub fn is_foreground(h: isize) -> bool {
    unsafe { GetForegroundWindow() }.0 as isize == h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_executables_are_recognised_by_file_name() {
        assert!(is_game_exe(Path::new(r"C:\Kakaogames\Path of Exile2\PathOfExile_x64_KG.exe")));
        assert!(is_game_exe(Path::new(r"D:\Games\PathOfExile.EXE")));
        assert!(!is_game_exe(Path::new(r"C:\Kakaogames\Path of Exile2\PathOfExile_x64_KG.exe.bak")));
        assert!(!is_game_exe(Path::new(r"C:\Windows\explorer.exe")));
    }
}
