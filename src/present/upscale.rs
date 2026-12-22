//! Integer nearest-neighbour upscaling for HiDPI Linux desktops.
//!
//! On Linux the overlay window is backed by physical pixels, so on a HiDPI
//! display (e.g. a 4K laptop running at 200% on Hyprland, GNOME, KDE, Sway, or
//! XWayland with `force_zero_scaling`) sprites, icons, the Quick Menu and fonts
//! would render at a fraction of their intended size. Instead, the simulation
//! and renderer run at a logical resolution (`physical / ui_scale`) and this
//! module scales only the dirty regions up by an integer factor right before
//! presenting, keeping pixel art razor-sharp with minimal CPU overhead.
//!
//! Windows and macOS do not use this module: Windows relies on OS DPI scaling
//! and macOS uses AppKit `backingScaleFactor`.

use crate::math::Rect;
use crate::TRANSPARENT_KEY_RGB;

/// Largest supported integer UI scale factor on Linux.
pub const MAX_UI_SCALE: i32 = 4;

/// Resolve the integer UI scale factor used on Linux.
///
/// Priority (first valid value wins):
/// 1. `PAWS_UI_SCALE` environment variable (`1..=4`),
/// 2. `ui_scale` from `config.toml` / `--ui-scale` (`1..=4`; `0` = auto),
/// 3. compositor / Xft / XRandR scale factor reported by `winit`, rounded,
/// 4. `GDK_SCALE` when `winit` reports `1.0` (common under XWayland).
pub fn resolve_ui_scale(
    requested: u8,
    env_override: Option<&str>,
    gdk_scale: Option<&str>,
    winit_scale: f64,
) -> i32 {
    let parse = |v: Option<&str>| {
        v.and_then(|s| s.trim().parse::<f64>().ok())
            .filter(|f| f.is_finite() && *f >= 1.0)
            .map(|f| (f.round() as i32).clamp(1, MAX_UI_SCALE))
    };
    if let Some(s) = parse(env_override) {
        return s;
    }
    if requested > 0 {
        return (requested as i32).clamp(1, MAX_UI_SCALE);
    }
    let auto = if winit_scale.is_finite() && winit_scale >= 1.0 {
        (winit_scale.round() as i32).clamp(1, MAX_UI_SCALE)
    } else {
        1
    };
    if auto == 1 {
        if let Some(s) = parse(gdk_scale) {
            return s;
        }
    }
    auto
}

/// Reusable physical-resolution buffer fed to Linux presenters.
#[derive(Default)]
pub struct Upscaler {
    buf: Vec<u32>,
    width: u32,
    height: u32,
    scale: i32,
    regions: Vec<Rect>,
}

impl Upscaler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Upscale `damage` rectangles of a logical `frame` (`fw` x `fh`) by
    /// `scale` into a physical `out_w` x `out_h` buffer. Returns the physical
    /// buffer, its dimensions, and the matching physical damage rectangles.
    /// Any remainder pixels on odd-sized windows remain transparent.
    #[allow(clippy::too_many_arguments)]
    pub fn upscale(
        &mut self,
        frame: &[u32],
        fw: u32,
        fh: u32,
        damage: &[Rect],
        scale: u32,
        out_w: u32,
        out_h: u32,
    ) -> (&[u32], u32, u32, &[Rect]) {
        let s = scale.max(1) as i32;
        let (ow, oh) = (out_w.max(1), out_h.max(1));
        let resized = self.width != ow || self.height != oh || self.scale != s;
        if resized {
            let size_changed = self.width != ow || self.height != oh;
            self.width = ow;
            self.height = oh;
            self.scale = s;
            if size_changed {
                self.buf.clear();
                self.buf
                    .resize(ow as usize * oh as usize, TRANSPARENT_KEY_RGB);
            } else {
                self.buf.fill(TRANSPARENT_KEY_RGB);
            }
        }
        self.regions.clear();

        let full = [Rect::new(0, 0, fw as i32, fh as i32)];
        let src: &[Rect] = if resized { &full } else { damage };
        let (fw_i, fh_i) = (fw as i32, fh as i32);
        let stride_out = ow as usize;
        for r in src {
            let Some(cr) = r.clamp_to_screen(fw_i, fh_i) else {
                continue;
            };
            if cr.w <= 0 || cr.h <= 0 {
                continue;
            }
            let Some(dst) = Rect::new(cr.x * s, cr.y * s, cr.w * s, cr.h * s)
                .clamp_to_screen(ow as i32, oh as i32)
            else {
                continue;
            };
            if dst.w <= 0 || dst.h <= 0 {
                continue;
            }
            let (dx0, dx1) = (dst.x as usize, dst.right() as usize);
            let mut dy = dst.y;
            while dy < dst.bottom() {
                let sy = (dy / s) as usize;
                let src_row = sy * fw as usize;
                let row = dy as usize * stride_out;
                // Expand one source row horizontally...
                for dx in dx0..dx1 {
                    let sx = dx / s as usize;
                    self.buf[row + dx] = frame
                        .get(src_row + sx)
                        .copied()
                        .unwrap_or(TRANSPARENT_KEY_RGB);
                }
                // ...then copy it for the remaining rows of this logical pixel.
                let rows_left = (s - dy % s).min(dst.bottom() - dy);
                for k in 1..rows_left as usize {
                    let to = row + k * stride_out;
                    self.buf.copy_within(row + dx0..row + dx1, to + dx0);
                }
                dy += rows_left;
            }
            self.regions.push(dst);
        }
        if resized {
            self.regions.clear();
            self.regions.push(Rect::new(0, 0, ow as i32, oh as i32));
        }
        (&self.buf, ow, oh, &self.regions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_prefers_env_then_config_then_auto() {
        assert_eq!(resolve_ui_scale(0, Some("3"), None, 1.0), 3);
        assert_eq!(resolve_ui_scale(2, Some("garbage"), None, 1.0), 2);
        assert_eq!(resolve_ui_scale(0, None, None, 2.0), 2);
        assert_eq!(resolve_ui_scale(0, None, None, 1.5), 2);
        assert_eq!(resolve_ui_scale(0, None, None, 1.25), 1);
        assert_eq!(resolve_ui_scale(0, None, Some("2"), 1.0), 2);
        assert_eq!(resolve_ui_scale(0, None, Some("3"), 2.0), 2);
        assert_eq!(resolve_ui_scale(9, None, None, 1.0), MAX_UI_SCALE);
        assert_eq!(resolve_ui_scale(0, Some("0"), None, f64::NAN), 1);
    }

    #[test]
    fn upscale_duplicates_pixels_and_scales_damage() {
        let k = TRANSPARENT_KEY_RGB;
        let frame = [1, 2, 3, 4]; // 2x2
        let mut up = Upscaler::new();
        let (buf, w, h, regs) = up.upscale(&frame, 2, 2, &[], 2, 5, 4);
        assert_eq!((w, h), (5, 4));
        assert_eq!(regs, &[Rect::new(0, 0, 5, 4)]);
        assert_eq!(&buf[0..5], &[1, 1, 2, 2, k]);
        assert_eq!(&buf[5..10], &[1, 1, 2, 2, k]);
        assert_eq!(&buf[10..15], &[3, 3, 4, 4, k]);
        assert_eq!(&buf[15..20], &[3, 3, 4, 4, k]);

        let frame2 = [9, 2, 3, 4];
        let (buf, _, _, regs) = up.upscale(&frame2, 2, 2, &[Rect::new(0, 0, 1, 1)], 2, 5, 4);
        assert_eq!(regs, &[Rect::new(0, 0, 2, 2)]);
        assert_eq!(&buf[0..5], &[9, 9, 2, 2, k]);
        assert_eq!(&buf[10..15], &[3, 3, 4, 4, k]);
    }

    #[test]
    fn upscale_clears_buffer_when_scale_changes_without_resize() {
        let k = TRANSPARENT_KEY_RGB;
        let mut up = Upscaler::new();
        // Fill 6x6 at 2x from a 3x3 frame.
        let frame_2x = [7; 9];
        let (buf, _, _, _) = up.upscale(&frame_2x, 3, 3, &[], 2, 6, 6);
        assert!(buf.iter().all(|&p| p == 7));

        // Switch to 3x on the exact same 6x6 physical window with a 1x1 lit top-left
        // pixel in a 2x2 logical frame: stale 7s from 2x must all be wiped to key/new pixels.
        let frame_3x = [1, 2, 3, 4];
        let (buf, w, h, regs) = up.upscale(&frame_3x, 2, 2, &[Rect::new(0, 0, 1, 1)], 3, 6, 6);
        assert_eq!((w, h), (6, 6));
        assert_eq!(regs, &[Rect::new(0, 0, 6, 6)]);
        assert_eq!(&buf[0..6], &[1, 1, 1, 2, 2, 2]);
        assert_eq!(&buf[18..24], &[3, 3, 3, 4, 4, 4]);
        assert!(buf.iter().all(|&p| p != 7 && p != k));
    }
}
