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
/// `SetLayeredWindowAttributes`.
pub const TRANSPARENT_KEY_RGB: u32 = 0x0001_0203;
