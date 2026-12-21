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

/// Transparent color-key used by the layered overlay, in `0x00RRGGBB` order.
/// The Win32 layer converts it to a `COLORREF` (`0x00BBGGRR`) when configuring
/// `SetLayeredWindowAttributes`; X11, Wayland and macOS presenters map this
/// exact sentinel to fully transparent alpha (`0x0000_0000`).
pub const TRANSPARENT_KEY_RGB: u32 = 0x0001_0203;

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
