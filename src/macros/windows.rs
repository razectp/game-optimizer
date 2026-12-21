//! Win32 window discovery and message-based input for macro instances.

use super::{build_key_lparam, find_key_spec, WindowInspectResult};
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP,
};

#[link(name = "user32")]
extern "system" {
    fn GetAsyncKeyState(vkey: i32) -> i16;
}

pub(super) fn foreground_window_pid() -> Option<u32> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return None;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == 0 {
        None
    } else {
        Some(pid)
    }
}

pub(super) fn is_key_physically_down(key_code: &str) -> bool {
    let Some(spec) = find_key_spec(key_code) else {
        return false;
    };
    if spec.vk == 0 {
        return false;
    }
    let state = unsafe { GetAsyncKeyState(i32::from(spec.vk)) };
    (state as u16 & 0x8000) != 0
}

const MK_LBUTTON_FLAG: usize = 0x0001;
const MK_RBUTTON_FLAG: usize = 0x0002;

struct EnumContext {
    target_pid: u32,
    titled_windows: Vec<(HWND, String)>,
    untitled_windows: Vec<HWND>,
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = unsafe { &mut *(lparam.0 as *mut EnumContext) };
    let mut window_pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut window_pid)) };
    if window_pid != ctx.target_pid {
        return BOOL(1);
    }
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return BOOL(1);
    }
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len > 0 {
        let mut buf = vec![0u16; (len as usize) + 1];
        let copied = unsafe { GetWindowTextW(hwnd, &mut buf) };
        if copied > 0 {
            let title = String::from_utf16_lossy(&buf[..copied as usize])
                .trim()
                .to_string();
            if !title.is_empty() {
                ctx.titled_windows.push((hwnd, title));
                return BOOL(1);
            }
        }
    }
    ctx.untitled_windows.push(hwnd);
    BOOL(1)
}

fn collect_target_windows(pid: u32) -> EnumContext {
    let mut ctx = EnumContext {
        target_pid: pid,
        titled_windows: Vec::new(),
        untitled_windows: Vec::new(),
    };
    if pid == 0 {
        return ctx;
    }
    // SAFETY: `ctx` lives on the stack for the synchronous duration of `EnumWindows`.
    unsafe {
        let _ = EnumWindows(
            Some(enum_windows_proc),
            LPARAM(std::ptr::from_mut(&mut ctx) as isize),
        );
    }
    ctx
}

pub(super) fn query_process_windows(pid: u32) -> WindowInspectResult {
    inspect_process_windows(pid)
}

pub(super) fn inspect_process_windows(pid: u32) -> WindowInspectResult {
    let ctx = collect_target_windows(pid);
    if !ctx.titled_windows.is_empty() {
        WindowInspectResult {
            count: ctx.titled_windows.len(),
            primary_title: ctx.titled_windows.first().map(|(_, t)| t.clone()),
        }
    } else {
        WindowInspectResult {
            count: ctx.untitled_windows.len(),
            primary_title: None,
        }
    }
}

fn target_hwnds(pid: u32) -> Vec<HWND> {
    let ctx = collect_target_windows(pid);
    if !ctx.titled_windows.is_empty() {
        ctx.titled_windows.into_iter().map(|(h, _)| h).collect()
    } else {
        ctx.untitled_windows
    }
}

pub(super) fn send_key_down(pid: u32, key_code: &str) -> usize {
    let Some(spec) = find_key_spec(key_code) else {
        return 0;
    };
    let hwnds = target_hwnds(pid);
    let mut sent = 0usize;
    for hwnd in hwnds {
        let res = match spec.code {
            "MOUSE_LEFT" => unsafe {
                PostMessageW(
                    Some(hwnd),
                    WM_LBUTTONDOWN,
                    WPARAM(MK_LBUTTON_FLAG),
                    LPARAM(0),
                )
            },
            "MOUSE_RIGHT" => unsafe {
                PostMessageW(
                    Some(hwnd),
                    WM_RBUTTONDOWN,
                    WPARAM(MK_RBUTTON_FLAG),
                    LPARAM(0),
                )
            },
            _ => {
                let lparam = build_key_lparam(spec.scan_code, spec.extended, false);
                unsafe {
                    PostMessageW(
                        Some(hwnd),
                        WM_KEYDOWN,
                        WPARAM(spec.vk as usize),
                        LPARAM(lparam),
                    )
                }
            }
        };
        if res.is_ok() {
            sent += 1;
        }
    }
    sent
}

pub(super) fn send_key_up(pid: u32, key_code: &str) -> usize {
    let Some(spec) = find_key_spec(key_code) else {
        return 0;
    };
    let hwnds = target_hwnds(pid);
    let mut sent = 0usize;
    for hwnd in hwnds {
        let res = match spec.code {
            "MOUSE_LEFT" => unsafe { PostMessageW(Some(hwnd), WM_LBUTTONUP, WPARAM(0), LPARAM(0)) },
            "MOUSE_RIGHT" => unsafe {
                PostMessageW(Some(hwnd), WM_RBUTTONUP, WPARAM(0), LPARAM(0))
            },
            _ => {
                let lparam = build_key_lparam(spec.scan_code, spec.extended, true);
                unsafe {
                    PostMessageW(
                        Some(hwnd),
                        WM_KEYUP,
                        WPARAM(spec.vk as usize),
                        LPARAM(lparam),
                    )
                }
            }
        };
        if res.is_ok() {
            sent += 1;
        }
    }
    sent
}
