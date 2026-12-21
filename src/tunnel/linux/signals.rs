//! Process-wide stop flag and signal handlers shared by tunnel loops.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};

pub(super) static STOP: AtomicBool = AtomicBool::new(false);

pub(super) fn install_stop_handlers() -> io::Result<()> {
    // The handler only writes to a lock-free atomic; cleanup runs in the main loop.
    extern "C" fn stop(_: libc::c_int) {
        STOP.store(true, Ordering::Relaxed);
    }
    // SAFETY: Both handlers have the required C ABI and are valid for the program lifetime.
    unsafe {
        for signal in [libc::SIGINT, libc::SIGTERM] {
            if libc::signal(signal, stop as *const () as libc::sighandler_t) == libc::SIG_ERR {
                return Err(io::Error::last_os_error());
            }
        }
    }
    Ok(())
}
