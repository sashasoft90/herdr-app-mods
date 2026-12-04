//! The Win32 parts: finding Herdr's window, placing ours, one instance, starting detached.

use std::path::Path;
use tao::window::Window;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, BOOL, ERROR_ALREADY_EXISTS, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, OpenProcess, QueryFullProcessImageNameW, CREATE_NEW_PROCESS_GROUP, DETACHED_PROCESS, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, SetWindowPos, ShowWindow,
    GW_OWNER, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE,
};

pub fn is_window(h: isize) -> bool {
    unsafe { IsWindow(h as HWND) != 0 }
}

pub fn is_iconic(h: isize) -> bool {
    unsafe { IsIconic(h as HWND) != 0 }
}

pub fn dpi(h: isize) -> u32 {
    let d = unsafe { GetDpiForWindow(h as HWND) };
    if d == 0 { 96 } else { d }
}

/// Screen position of the top-left of Herdr's client area, in physical px.
pub fn client_origin(h: isize) -> (i32, i32) {
    let mut p = POINT { x: 0, y: 0 };
    unsafe { ClientToScreen(h as HWND, &mut p) };
    (p.x, p.y)
}

pub fn hwnd_of(w: &Window) -> isize {
    use tao::platform::windows::WindowExtWindows;
    w.hwnd()
}

pub fn hide(h: isize) {
    unsafe { ShowWindow(h as HWND, SW_HIDE) };
}

pub fn place(h: isize, (x, y, w, hh): (i32, i32, i32, i32)) {
    unsafe {
        SetWindowPos(h as HWND, std::ptr::null_mut(), x, y, w, hh, SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_SHOWWINDOW);
    }
}

fn exe_name(pid: u32) -> Option<String> {
    unsafe {
        let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if proc.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(proc, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(proc);
        if ok == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

struct Found {
    best: isize,
    area: i64,
}

unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
    let found = &mut *(l as *mut Found);
    if IsWindowVisible(h) == 0 || !GetWindow(h, GW_OWNER).is_null() {
        return 1;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(h, &mut pid);
    let Some(name) = exe_name(pid) else { return 1 };
    if !name.to_ascii_lowercase().ends_with("\\herdr-app.exe") {
        return 1;
    }
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetWindowRect(h, &mut r);
    let area = (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
    if area > found.area {
        found.area = area;
        found.best = h as isize;
    }
    1
}

/// Herdr's main window: the largest visible unowned top-level window of herdr-app.exe.
pub fn find_herdr() -> Option<isize> {
    let mut found = Found { best: 0, area: 0 };
    unsafe { EnumWindows(Some(each), &mut found as *mut Found as LPARAM) };
    (found.best != 0).then_some(found.best)
}

/// True for the first helper of this user session; the mutex lives until the process ends.
pub fn single_instance() -> bool {
    let name: Vec<u16> = "Local\\herdr-webview-helper\0".encode_utf16().collect();
    unsafe {
        let m = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        !m.is_null() && GetLastError() != ERROR_ALREADY_EXISTS
    }
}

/// Starts `<this exe> run <dir>` without a console and detached from the caller, so `start` returns at once.
pub fn spawn_detached(dir: &Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let exe = std::env::current_exe()?;
    Command::new(exe)
        .arg("run")
        .arg(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map(|_| ())
}
