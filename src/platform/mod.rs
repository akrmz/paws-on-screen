//! Platform abstraction for the transparent overlay.
//!
//! The simulation and renderer only ever see overlay-local pixel coordinates.
//! Everything OS-specific lives behind [`Overlay`]: layered click-through window
//! styles, global cursor polling, top-level window enumeration, fullscreen
//! detection and the single-instance mutex.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{Overlay, SingleInstanceGuard};

#[cfg(target_os = "linux")]
mod unix;
#[cfg(target_os = "linux")]
mod x11;
#[cfg(target_os = "linux")]
pub use x11::{Overlay, SingleInstanceGuard};

#[cfg(target_os = "macos")]
mod unix;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{Overlay, SingleInstanceGuard};

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod fallback;
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub use fallback::{Overlay, SingleInstanceGuard};

/// Build the overlay around a freshly created winit window. The Windows
/// implementation works on the raw `HWND`; the X11 and macOS implementations
/// wrap the window's native handle and screen metrics.
pub fn overlay_for(
    window: &std::sync::Arc<winit::window::Window>,
) -> Result<Overlay, String> {
    #[cfg(windows)]
    {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let hwnd_raw = match window.window_handle() {
            Ok(handle) => match handle.as_raw() {
                RawWindowHandle::Win32(win32) => win32.hwnd.get(),
                _ => 0,
            },
            Err(err) => {
                eprintln!("PawsOnScreen: could not read the native window handle: {err}");
                0
            }
        };
        Ok(Overlay::new(hwnd_raw))
    }
    #[cfg(not(windows))]
    {
        Overlay::new(window)
    }
}

/// Primary-monitor metrics in physical pixels. `origin_x/origin_y` are virtual
/// screen coordinates of the overlay's top-left corner; all simulation and
/// rendering coordinates are relative to that corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenMetrics {
    pub origin_x: i32,
    pub origin_y: i32,
    pub width: i32,
    pub height: i32,
    /// Local Y coordinate of the floor: the top of a bottom taskbar, or the
    /// bottom of the monitor when the taskbar is elsewhere / auto-hidden.
    pub floor_y: i32,
}

impl ScreenMetrics {
    /// Build metrics from virtual-screen monitor and work-area rectangles.
    pub fn from_rects(
        monitor: (i32, i32, i32, i32),
        work: (i32, i32, i32, i32),
    ) -> Self {
        let (left, top, right, bottom) = monitor;
        let width = (right - left).max(1);
        let height = (bottom - top).max(1);
        let floor_global = if work.3 < bottom { work.3 } else { bottom };
        let floor_y = (floor_global - top).clamp(1, height);
        Self {
            origin_x: left,
            origin_y: top,
            width,
            height,
            floor_y,
        }
    }

    pub fn to_local(&self, global_x: i32, global_y: i32) -> (i32, i32) {
        (global_x - self.origin_x, global_y - self.origin_y)
    }

    pub fn contains_global(&self, global_x: i32, global_y: i32) -> bool {
        let (x, y) = self.to_local(global_x, global_y);
        x >= 0 && y >= 0 && x < self.width && y < self.height
    }

    pub fn center(&self) -> (i32, i32) {
        (self.width / 2, self.height / 2)
    }
}

/// A top-level application window rectangle in virtual-screen coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowRect {
    pub hwnd: u64,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl WindowRect {
    pub fn right(&self) -> i32 {
        self.x.saturating_add(self.width)
    }

    pub fn bottom(&self) -> i32 {
        self.y.saturating_add(self.height)
    }
}

/// One global cursor sample. Coordinates are both virtual-screen and local.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorSample {
    pub global_x: i32,
    pub global_y: i32,
    pub local_x: i32,
    pub local_y: i32,
    pub left_down: bool,
    pub right_down: bool,
    pub inside: bool,
}

impl CursorSample {
    pub fn none() -> Self {
        Self {
            global_x: 0,
            global_y: 0,
            local_x: 0,
            local_y: 0,
            left_down: false,
            right_down: false,
            inside: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrics_floor_tracks_bottom_taskbar() {
        let m = ScreenMetrics::from_rects((0, 0, 1920, 1080), (0, 0, 1920, 1032));
        assert_eq!(m.width, 1920);
        assert_eq!(m.height, 1080);
        assert_eq!(m.floor_y, 1032);
        assert_eq!(m.to_local(100, 200), (100, 200));
        assert!(m.contains_global(1919, 1079));
        assert!(!m.contains_global(1920, 1079));
    }

    #[test]
    fn metrics_floor_handles_auto_hide_and_secondary_origin() {
        let auto_hide = ScreenMetrics::from_rects((100, 50, 2020, 1130), (100, 50, 2020, 1130));
        assert_eq!(auto_hide.floor_y, 1080);
        assert_eq!(auto_hide.to_local(150, 80), (50, 30));
        assert!(auto_hide.contains_global(150, 80));
        assert!(!auto_hide.contains_global(50, 80));

        let top_bar = ScreenMetrics::from_rects((0, 0, 2560, 1440), (0, 48, 2560, 1440));
        assert_eq!(top_bar.floor_y, 1440);
    }
}
