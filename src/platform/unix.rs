//! Shared Unix helpers: single-instance socket and local time.

use std::fs;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;

/// Owns a Unix-domain socket for the lifetime of the process so a second
/// launch exits immediately. Stale sockets left by a crash are reclaimed.
pub struct SingleInstanceGuard {
    path: Option<PathBuf>,
    _listener: Option<UnixListener>,
}

impl SingleInstanceGuard {
    pub fn acquire() -> Option<Self> {
        let path = socket_path();
        match UnixListener::bind(&path) {
            Ok(listener) => Some(Self {
                path: Some(path),
                _listener: Some(listener),
            }),
            Err(err) if err.kind() == std::io::ErrorKind::AddrInUse => {
                if UnixStream::connect(&path).is_ok() {
                    // A live instance is listening on it.
                    return None;
                }
                // Stale socket from a previous crash: remove and retry once.
                let _ = fs::remove_file(&path);
                match UnixListener::bind(&path) {
                    Ok(listener) => Some(Self {
                        path: Some(path),
                        _listener: Some(listener),
                    }),
                    Err(err) => {
                        eprintln!("PawsOnScreen: single-instance socket unavailable: {err}");
                        Some(Self {
                            path: None,
                            _listener: None,
                        })
                    }
                }
            }
            Err(err) => {
                // Never refuse to start just because the lock could not be made.
                eprintln!("PawsOnScreen: single-instance socket unavailable: {err}");
                Some(Self {
                    path: None,
                    _listener: None,
                })
            }
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if let Some(path) = self.path.take() {
            let _ = fs::remove_file(path);
        }
    }
}

fn socket_path() -> PathBuf {
    let uid = unsafe { libc::getuid() };
    // AF_UNIX paths are limited to ~104 bytes, so only use XDG_RUNTIME_DIR when
    // it is short enough; otherwise fall back to /tmp.
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        let candidate = PathBuf::from(&dir).join("paws-on-screen.sock");
        if candidate.as_os_str().len() < 90 {
            return candidate;
        }
    }
    PathBuf::from(format!("/tmp/paws-on-screen-{uid}.sock"))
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
