//! PawsOnScreen: a tiny native desktop-pet world in pure Rust.
//!
//! The crate is split into an OS-agnostic core (`sim`, `render`, `config`, `math`)
//! and a thin native layer (`platform`, `tray`). The library target exists so the
//! simulation, renderer and config can be unit-tested and previewed without a GUI.

pub mod config;
pub mod math;
pub mod platform;
pub mod present;
pub mod render;
pub mod sim;
pub mod tray;

/// Compute the interactive surface input rectangles for Linux (X11/XWayland
/// `SK::INPUT` and pure Wayland `wl_surface::set_input_region`).
///
/// Priority order prevents input deadlocks (e.g. clicking "Laser" inside the
/// Quick Menu must never wipe the menu's own input region, and pure Wayland
/// cannot receive cursor motion without an input region):
/// 1. Quick Menu open OR active pet/toy drag -> full-screen
/// 2. Laser pointer ON on pure Wayland       -> full-screen (no global polling)
/// 3. Normal mode OR X11/XWayland laser ON   -> per-entity pet & toy boxes
#[allow(clippy::too_many_arguments)]
pub fn compute_linux_input_regions(
    out: &mut Vec<math::Rect>,
    screen_w: i32,
    screen_h: i32,
    menu_open: bool,
    dragging_any: bool,
    laser_on: bool,
    has_global_cursor: bool,
    pets: &[sim::Pet],
    toys: &[sim::Toy],
    pet_scale: u8,
) {
    out.clear();
    if menu_open || dragging_any || (laser_on && !has_global_cursor) {
        out.push(math::Rect::new(0, 0, screen_w.max(1), screen_h.max(1)));
        return;
    }
    for pet in pets {
        out.push(pet.hit_rect(pet_scale).inflate(6, 6));
    }
    for toy in toys {
        if toy.alive {
            out.push(toy.hit_rect(pet_scale).inflate(6, 6));
        }
    }
}

/// Transparent color-key used by the layered overlay, in `0x00RRGGBB` order.
/// The Win32 layer converts it to a `COLORREF` (`0x00BBGGRR`) when configuring
/// `SetLayeredWindowAttributes`; X11, Wayland and macOS presenters map this
/// exact sentinel to fully transparent alpha (`0x0000_0000`).
pub const TRANSPARENT_KEY_RGB: u32 = 0x0001_0203;

/// Shared 32x32 RGBA app icon (smiling orange tabby cat with waving cream paw).
/// Embedded once and reused for both the system tray icon and the in-app About tab.
pub const APP_ICON_SIZE: u32 = 32;
pub const APP_ICON_RGBA: &[u8] = include_bytes!("../packaging/icons/tray-32.rgba");

/// Project links surfaced in the About tab and system tray menu.
pub const REPO_URL: &str = "https://github.com/akrmz/paws-on-screen";
pub const ISSUES_URL: &str = "https://github.com/akrmz/paws-on-screen/issues";
pub const DEV_SITE_URL: &str = "https://akrm.eu.org";
pub const DEV_NAME: &str = "akram";

/// Open one of the hardcoded project URLs in the user's default browser using
/// direct argv (no shell). Rejects any URL not in the compile-time allowlist.
pub fn open_known_url(url: &str) -> bool {
    let allowed = match url {
        REPO_URL => REPO_URL,
        ISSUES_URL => ISSUES_URL,
        DEV_SITE_URL => DEV_SITE_URL,
        _ => return false,
    };

    #[cfg(windows)]
    let mut cmd = {
        let mut c = std::process::Command::new("rundll32.exe");
        c.arg("url.dll,FileProtocolHandler").arg(allowed);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(allowed);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(allowed);
        c
    };
    #[cfg(not(any(windows, unix)))]
    {
        let _ = allowed;
        return false;
    }

    #[cfg(any(windows, unix))]
    {
        use std::process::Stdio;
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
    }
}

/// Canonical pixel encoding produced by [`render::Renderer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelMode {
    /// Empty pixels hold [`TRANSPARENT_KEY_RGB`] and opaque pixels hold
    /// `0x00RRGGBB`. Platform presenters turn the key into true alpha on Linux
    /// (Wayland `ARGB8888` / X11 ARGB or `XShape`) and macOS (`CGImage`).
    ColorKey,
    /// Per-pixel premultiplied ARGB (`0xAARRGGBB` in native `u32`): empty
    /// pixels are `0x0000_0000` and opaque pixels carry `0xFF00_0000`.
    Alpha,
}

impl PixelMode {
    #[inline]
    pub const fn platform_default() -> Self {
        Self::ColorKey
    }

    #[inline]
    pub const fn clear_pixel(self) -> u32 {
        match self {
            Self::ColorKey => TRANSPARENT_KEY_RGB,
            Self::Alpha => 0x0000_0000,
        }
    }

    #[inline]
    pub const fn alpha_mask(self) -> u32 {
        match self {
            Self::ColorKey => 0x0000_0000,
            Self::Alpha => 0xFF00_0000,
        }
    }

    #[inline]
    pub const fn opaque(self, rgb: u32) -> u32 {
        (rgb & 0x00FF_FFFF) | self.alpha_mask()
    }
}
