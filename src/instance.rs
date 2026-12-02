//! One menu bar app per user.

use std::fs::File;
use std::os::unix::io::AsRawFd;

/// Takes a per-user lock for the lifetime of the menu bar app. `Err` means
/// another instance holds it; `Ok(None)` means no lock file could be made,
/// in which case running anyway beats refusing to start.
pub fn lock() -> Result<Option<File>, ()> {
    // SAFETY: getuid cannot fail.
    let uid = unsafe { libc::getuid() };
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let path = dir.join(format!("cocaine-{uid}.lock"));
    let Ok(file) = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
    else {
        return Ok(None);
    };
    // SAFETY: the fd is valid while `file` lives; the lock is released when it closes.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
        Ok(Some(file))
    } else {
        Err(())
    }
}

/// Whether the menu bar app is running (for this user).
pub fn menu_bar_app_running() -> bool {
    lock().is_err()
}
