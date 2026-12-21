//! Per-game hotkeys and macro rules for Windows and X11.

#![allow(unsafe_code)]

mod keys;
mod manager;

pub use keys::*;
pub use manager::*;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(crate) const WINE_BRIDGE_MARKER: &str = "GAME_OPTIMIZER_WINE_MACRO_BRIDGE";

/// Whether game macro input is available in the current desktop session.
pub fn input_supported() -> bool {
    #[cfg(target_os = "linux")]
    {
        imp::available()
    }
    #[cfg(not(target_os = "linux"))]
    {
        cfg!(windows)
    }
}

/// Minimum allowed interval between macro steps or key presses (ms).
pub const MIN_MACRO_INTERVAL_MS: u64 = 10;
/// Default interval between sequential macro steps (ms).
pub const DEFAULT_MACRO_INTERVAL_MS: u64 = 50;
/// Default interval between full sequence triggers/cycles (ms) — 5 seconds.
pub const DEFAULT_CYCLE_INTERVAL_MS: u64 = 5_000;
/// Default in-window hotkey to toggle (start/pause) macros for the focused game window.
pub const DEFAULT_TOGGLE_KEY: &str = "F8";
/// Maximum allowed interval between macro steps or key presses (ms) — 1 hour.
pub const MAX_MACRO_INTERVAL_MS: u64 = 3_600_000;
/// Minimum key hold duration before sending `WM_KEYUP` (ms).
pub const MIN_MACRO_HOLD_MS: u64 = 5;
/// Default key hold duration before sending `WM_KEYUP` (ms).
pub const DEFAULT_MACRO_HOLD_MS: u64 = 15;
/// Maximum key hold duration before sending `WM_KEYUP` (ms).
pub const MAX_MACRO_HOLD_MS: u64 = 5_000;

/// Window discovery summary returned by the platform backend.
#[derive(Clone, Debug, Default)]
struct WindowInspectResult {
    count: usize,
    primary_title: Option<String>,
}

#[cfg(windows)]
#[path = "windows.rs"]
mod imp;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod imp;

#[cfg(not(any(windows, target_os = "linux")))]
mod imp {
    use super::WindowInspectResult;

    pub(super) fn foreground_window_pid() -> Option<u32> {
        None
    }

    pub(super) fn is_key_physically_down(_key_code: &str) -> bool {
        false
    }

    pub(super) fn query_process_windows(pid: u32) -> WindowInspectResult {
        inspect_process_windows(pid)
    }

    pub(super) fn inspect_process_windows(_pid: u32) -> WindowInspectResult {
        WindowInspectResult::default()
    }

    pub(super) fn send_key_down(_pid: u32, _key_code: &str) -> usize {
        0
    }

    pub(super) fn send_key_up(_pid: u32, _key_code: &str) -> usize {
        0
    }
}
