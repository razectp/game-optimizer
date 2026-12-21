//! Linux WireGuard policy routing for automatically detected game processes.

#![allow(unsafe_code)]

mod gui;
mod health;
mod helper;
mod manager;
mod network_manager;
mod signals;
mod tools;
mod tunnel;
mod watch;

use std::time::Duration;

pub(super) const TICK: Duration = Duration::from_secs(2);
pub(super) const RETRY: Duration = Duration::from_secs(5);

pub(crate) use gui::GuiTunnel;
pub use helper::run_gui_tunnel_helper;
pub use manager::TunnelManager;
pub(super) use tools::run;
pub use watch::watch_tunnel;

/// Whether `pid` is a game owned by this user inside the tunnel's managed cgroup.
pub(crate) fn is_scoped_game(pid: u32) -> bool {
    // SAFETY: getuid takes no arguments and has no memory preconditions.
    let uid = unsafe { libc::getuid() };
    super::linux_game_group::is_scoped_game(pid, uid)
}
