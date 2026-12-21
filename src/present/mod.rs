//! Frame presentation for the transparent overlay.
//!
//! The renderer produces `0x00RRGGBB` pixels where [`TRANSPARENT_KEY_RGB`]
//! marks fully transparent pixels (there is no per-pixel alpha blending).
//! Each platform turns that into a genuinely transparent window:
//!
//! * **Windows** - layered window with a colour key (`softbuffer`).
//! * **macOS** - Core Animation layer fed with a premultiplied ARGB image.
//! * **Linux X11** - 32-bit ARGB window composited by the window manager, or
//!   an XShape bounding region when no compositor is running.
//! * **Wayland fallback** - plain `softbuffer` window (opaque).
//!
//! [`TRANSPARENT_KEY_RGB`]: crate::TRANSPARENT_KEY_RGB

use std::sync::Arc;

use winit::window::Window;

use crate::math::Rect;

#[cfg(any(windows, all(unix, not(target_os = "macos"))))]
mod soft;

#[cfg(target_os = "linux")]
pub(crate) mod wayland;

#[cfg(target_os = "linux")]
pub(crate) mod x11;

#[cfg(target_os = "macos")]
mod macos;

/// Owns the platform-specific drawing surface of the overlay window.
pub enum Presenter {
    #[cfg(any(windows, all(unix, not(target_os = "macos"))))]
    Soft(soft::SoftPresenter),
    #[cfg(target_os = "linux")]
    Wayland(Box<wayland::WaylandPresenter>),
    #[cfg(target_os = "linux")]
    X11(Box<x11::X11Presenter>),
    #[cfg(target_os = "macos")]
    Mac(macos::MacPresenter),
}

impl Presenter {
    /// Create the best presenter for the current window/desktop session.
    pub fn new(window: Arc<Window>) -> Result<Self, String> {
        #[cfg(target_os = "macos")]
        {
            macos::MacPresenter::new(window).map(Presenter::Mac)
        }
        #[cfg(target_os = "linux")]
        {
            // Prefer X11 ARGB/XShape when running on X11 or XWayland. On pure
            // Wayland sessions use direct wl_shm ARGB8888 (never softbuffer's
            // opaque Xrgb8888, which paints a black box over the desktop).
            if let Ok(presenter) = x11::X11Presenter::new(window.clone()) {
                return Ok(Presenter::X11(Box::new(presenter)));
            }
            match wayland::WaylandPresenter::new(window.clone()) {
                Ok(presenter) => Ok(Presenter::Wayland(Box::new(presenter))),
                Err(err) => {
                    eprintln!(
                        "PawsOnScreen: Wayland ARGB8888 unavailable ({err}); \
                         falling back to software surface"
                    );
                    soft::SoftPresenter::new(window).map(Presenter::Soft)
                }
            }
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            soft::SoftPresenter::new(window).map(Presenter::Soft)
        }
    }

    /// Blit `regions` of `frame` (width x height, `0x00RRGGBB`, key colour =
    /// transparent) to the window. A size change forces a full-frame present.
    pub fn present(&mut self, frame: &[u32], width: u32, height: u32, regions: &[Rect]) {
        match self {
            #[cfg(any(windows, all(unix, not(target_os = "macos"))))]
            Presenter::Soft(p) => p.present(frame, width, height, regions),
            #[cfg(target_os = "linux")]
            Presenter::Wayland(p) => p.present(frame, width, height, regions),
            #[cfg(target_os = "linux")]
            Presenter::X11(p) => p.present(frame, width, height, regions),
            #[cfg(target_os = "macos")]
            Presenter::Mac(p) => p.present(frame, width, height, regions),
        }
    }
}

/// Clamp damage rectangles to the frame and drop empty ones.
#[cfg(not(target_os = "macos"))]
pub(crate) fn clamp_regions(regions: &[Rect], width: u32, height: u32) -> Vec<Rect> {
    regions
        .iter()
        .filter_map(|r| r.clamp_to_screen(width as i32, height as i32))
        .filter(|r| r.w > 0 && r.h > 0)
        .collect()
}
