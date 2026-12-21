//! Shared Unix helpers: hardened single-instance file lock and local time.

use std::fs::{self, File, OpenOptions};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::PathBuf;

/// Owns an exclusive non-blocking `flock` for the lifetime of the process so
/// a second launch exits immediately. Unlike a world-writable `/tmp` socket,
/// this uses a private `0o600` lock file with `O_NOFOLLOW | O_CLOEXEC` and
/// avoids leaving stale sockets after crashes.
pub struct SingleInstanceGuard {
    _file: Option<File>,
}

impl SingleInstanceGuard {
    pub fn acquire() -> Option<Self> {
        let Some(path) = lock_path() else {
            return Some(Self { _file: None });
        };
        let mut opts = OpenOptions::new();
        opts.read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC);

        let Ok(file) = opts.open(&path) else {
            // Never refuse to start solely because a lock file cannot be opened.
            return Some(Self { _file: None });
        };

        // Ensure the lock file is a regular file owned by the current user.
        if let Ok(meta) = file.metadata() {
            let uid = unsafe { libc::getuid() };
            if !meta.is_file() || meta.uid() != uid {
                return Some(Self { _file: None });
            }
        }

        // SAFETY: `file` is a valid open descriptor owned by this struct.
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc == 0 {
            Some(Self { _file: Some(file) })
        } else {
            None
        }
    }
}

fn lock_path() -> Option<PathBuf> {
    let uid = unsafe { libc::getuid() };
    // Prefer XDG_RUNTIME_DIR (already per-user mode 0700).
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()) {
        let dir_path = PathBuf::from(dir);
        if let Ok(meta) = fs::metadata(&dir_path) {
            if meta.is_dir() && meta.uid() == uid {
                return Some(dir_path.join("paws-on-screen.lock"));
            }
        }
    }
    // Fall back to a private per-user directory inside /tmp (mode 0700).
    let dir = PathBuf::from(format!("/tmp/paws-on-screen-{uid}"));
    if !dir.exists() {
        let _ = fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir);
    }
    let meta = fs::symlink_metadata(&dir).ok()?;
    if !meta.is_dir() || meta.uid() != uid {
        return None;
    }
    Some(dir.join("instance.lock"))
}

/// Local wall-clock hour (0..23), used to pick evening fireflies.
pub fn local_hour() -> u8 {
    // SAFETY: libc::time(NULL) and localtime_r with valid pointers.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            12
        } else {
            tm.tm_hour.clamp(0, 23) as u8
        }
    }
}
