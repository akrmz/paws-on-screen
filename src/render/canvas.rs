//! A tiny CPU pixel canvas with clipped fills and integer nearest-neighbor
//! indexed-pattern blitting.
//!
//! In `ColorKey` mode colors are `0x00RRGGBB` and the background uses
//! [`crate::TRANSPARENT_KEY_RGB`]. In `Alpha` mode opaque pixels carry
//! `0xFF00_0000` (premultiplied ARGB) and empty pixels are `0x0000_0000`.
//! Inside lookup tables, `0` is always reserved as the "transparent" sentinel.

use crate::math::Rect;
use crate::PixelMode;

#[derive(Debug)]
pub struct Canvas<'a> {
    pub pixels: &'a mut [u32],
    pub width: i32,
    pub height: i32,
    pub mode: PixelMode,
}

impl<'a> Canvas<'a> {
    pub fn new(pixels: &'a mut [u32], width: u32, height: u32) -> Self {
        Self::with_mode(pixels, width, height, PixelMode::ColorKey)
    }

    pub fn with_mode(pixels: &'a mut [u32], width: u32, height: u32, mode: PixelMode) -> Self {
        let width = width as i32;
        let height = height as i32;
        debug_assert!(pixels.len() >= width as usize * height as usize);
        Self {
            pixels,
            width,
            height,
            mode,
        }
    }

    #[inline]
    pub fn encode(&self, rgb: u32) -> u32 {
        self.mode.opaque(rgb)
    }

    pub fn fill(&mut self, color: u32) {
        self.pixels.fill(color);
    }

    /// Fill a rectangle clipped to the canvas.
    pub fn fill_rect(&mut self, rect: Rect, color: u32) {
        let Some(r) = rect.clamp_to_screen(self.width, self.height) else {
            return;
        };
        let w = self.width as usize;
        for y in r.y..r.bottom() {
            let start = y as usize * w + r.x as usize;
            let end = start + r.w as usize;
            self.pixels[start..end].fill(color);
        }
    }

    /// Draw a 1px rectangular border inside `rect`.
    pub fn stroke_rect(&mut self, rect: Rect, color: u32) {
        if rect.w <= 0 || rect.h <= 0 {
            return;
        }
        self.fill_rect(Rect::new(rect.x, rect.y, rect.w, 1), color);
        if rect.h > 1 {
            self.fill_rect(Rect::new(rect.x, rect.bottom() - 1, rect.w, 1), color);
        }
        if rect.h > 2 {
            self.fill_rect(Rect::new(rect.x, rect.y + 1, 1, rect.h - 2), color);
            if rect.w > 1 {
                self.fill_rect(
                    Rect::new(rect.right() - 1, rect.y + 1, 1, rect.h - 2),
                    color,
                );
            }
        }
    }

    /// Blend a translucent RGB color over `rect` in `Alpha` mode, or fill it
    /// solidly in `ColorKey` mode. `alpha` is in `0..=255`.
    pub fn fill_rect_alpha(&mut self, rect: Rect, rgb: u32, alpha: u8) {
        if self.mode == PixelMode::ColorKey || alpha == 255 {
            self.fill_rect(rect, self.mode.opaque(rgb));
            return;
        }
        if alpha == 0 {
            return;
        }
        let Some(r) = rect.clamp_to_screen(self.width, self.height) else {
            return;
        };
        let sr = (rgb >> 16) & 0xFF;
        let sg = (rgb >> 8) & 0xFF;
        let sb = rgb & 0xFF;
        let sa = alpha as u32;
        let inv = 255 - sa;
        let prem_r = (sr * sa + 127) / 255;
        let prem_g = (sg * sa + 127) / 255;
        let prem_b = (sb * sa + 127) / 255;
        let w = self.width as usize;
        for y in r.y..r.bottom() {
            let row = y as usize * w;
            for x in r.x..r.right() {
                let dst = self.pixels[row + x as usize];
                let da = (dst >> 24) & 0xFF;
                let dr = (dst >> 16) & 0xFF;
                let dg = (dst >> 8) & 0xFF;
                let db = dst & 0xFF;
                let oa = sa + (da * inv + 127) / 255;
                let or = prem_r + (dr * inv + 127) / 255;
                let og = prem_g + (dg * inv + 127) / 255;
                let ob = prem_b + (db * inv + 127) / 255;
                self.pixels[row + x as usize] =
                    (oa.min(255) << 24) | (or.min(255) << 16) | (og.min(255) << 8) | ob.min(255);
            }
        }
    }

    #[inline]
    pub fn put_pixel(&mut self, x: i32, y: i32, color: u32) {
        if x >= 0 && y >= 0 && x < self.width && y < self.height {
            self.pixels[y as usize * self.width as usize + x as usize] = color;
        }
    }

    /// Blit an indexed ASCII pattern using a 256-entry color lookup (0 = skip).
    ///
    /// `x`/`y` are the top-left corner of the *unflipped* sprite. When
    /// `flip_x` is true the pattern is mirrored horizontally around its own
    /// width, so the same anchor keeps the sprite centered.
    #[allow(clippy::too_many_arguments)]
    pub fn blit_indexed(
        &mut self,
        pattern: &[&str],
        lookup: &[u32; 256],
        x: i32,
        y: i32,
        scale: i32,
        flip_x: bool,
    ) {
        let scale = scale.max(1);
        let cols = pattern.first().map_or(0, |r| r.len()) as i32;
        if cols == 0 || pattern.is_empty() {
            return;
        }
        let sprite_w = cols * scale;
        let sprite_h = pattern.len() as i32 * scale;
        if x + sprite_w <= 0 || x >= self.width || y + sprite_h <= 0 || y >= self.height {
            return;
        }
        let alpha_mask = self.mode.alpha_mask();
        let w = self.width as usize;
        let fully_inside_x = x >= 0 && x + sprite_w <= self.width;

        for (row_idx, row) in pattern.iter().enumerate() {
            let py = y + row_idx as i32 * scale;
            if py + scale <= 0 || py >= self.height {
                continue;
            }
            let dy_start = (-py).max(0);
            let dy_end = scale.min(self.height - py);
            let bytes = row.as_bytes();

            if fully_inside_x {
                // Fast unclipped path: slice fills let LLVM emit wide stores.
                for (col_idx, &ch) in bytes.iter().enumerate() {
                    if ch == b'.' || ch == b' ' {
                        continue;
                    }
                    let raw = lookup[ch as usize];
                    if raw == 0 {
                        continue;
                    }
                    let color = raw | alpha_mask;
                    let col = if flip_x {
                        cols - 1 - col_idx as i32
                    } else {
                        col_idx as i32
                    };
                    let px = (x + col * scale) as usize;
                    if scale == 1 {
                        let start = (py + dy_start) as usize * w + px;
                        self.pixels[start] = color;
                    } else {
                        let su = scale as usize;
                        for dy in dy_start..dy_end {
                            let start = (py + dy) as usize * w + px;
                            self.pixels[start..start + su].fill(color);
                        }
                    }
                }
            } else {
                for (col_idx, &ch) in bytes.iter().enumerate() {
                    if ch == b'.' || ch == b' ' {
                        continue;
                    }
                    let raw = lookup[ch as usize];
                    if raw == 0 {
                        continue;
                    }
                    let color = raw | alpha_mask;
                    let col = if flip_x {
                        cols - 1 - col_idx as i32
                    } else {
                        col_idx as i32
                    };
                    let px = x + col * scale;
                    if px + scale <= 0 || px >= self.width {
                        continue;
                    }
                    let dx_start = (-px).max(0);
                    let dx_end = scale.min(self.width - px);
                    for dy in dy_start..dy_end {
                        let start = (py + dy) as usize * w + (px + dx_start) as usize;
                        let end = start + (dx_end - dx_start) as usize;
                        self.pixels[start..end].fill(color);
                    }
                }
            }
        }
    }

    /// Blit an indexed sprite with a crisp 1px dark-ink contour around every
    /// exposed non-outline pixel (strictly inside the pattern's bounding box).
    /// This keeps white paws, cream fur, tails and muzzles razor-sharp on pure
    /// white backgrounds without altering the sprite's hit box or dirty rect.
    #[allow(clippy::too_many_arguments)]
    pub fn blit_outlined(
        &mut self,
        pattern: &[&str],
        lookup: &[u32; 256],
        outline_rgb: u32,
        x: i32,
        y: i32,
        scale: i32,
        flip_x: bool,
    ) {
        let scale = scale.max(1);
        let rows = pattern.len();
        let cols = pattern.first().map_or(0, |r| r.len());
        if rows == 0 || cols == 0 {
            return;
        }
        let sprite_w = cols as i32 * scale;
        let sprite_h = rows as i32 * scale;
        if x + sprite_w <= 0 || x >= self.width || y + sprite_h <= 0 || y >= self.height {
            return;
        }

        let outline_color = self.mode.opaque(outline_rgb);
        let alpha_mask = self.mode.alpha_mask();
        let w = self.width as usize;

        // Fast single-pass stack mask for 32x32 (or smaller) sprites: avoids
        // 4x redundant LUT lookups per empty neighbor inside the blit loop.
        // 0 = empty, 1 = non-outline solid (needs dark ink border), 2 = outline (`o`).
        let mut kind = [0u8; 32 * 32];
        let use_mask = rows <= 32 && cols <= 32;
        if use_mask {
            for (r, row) in pattern.iter().enumerate() {
                for (c, &b) in row.as_bytes().iter().enumerate() {
                    if b != b'.' && b != b' ' && lookup[b as usize] != 0 {
                        kind[r * cols + c] = if b == b'o' { 2 } else { 1 };
                    }
                }
            }
        }

        let is_non_outline_solid = |r: usize, c: usize| -> bool {
            if use_mask {
                kind[r * cols + c] == 1
            } else {
                let b = pattern[r].as_bytes()[c];
                b != b'.' && b != b' ' && b != b'o' && lookup[b as usize] != 0
            }
        };

        for (row_idx, row) in pattern.iter().enumerate() {
            let py = y + row_idx as i32 * scale;
            if py + scale <= 0 || py >= self.height {
                continue;
            }
            let dy_start = (-py).max(0);
            let dy_end = scale.min(self.height - py);
            let bytes = row.as_bytes();

            for (col_idx, &ch) in bytes.iter().enumerate() {
                let raw = if ch == b'.' || ch == b' ' {
                    0
                } else {
                    lookup[ch as usize]
                };
                let color = if raw != 0 {
                    raw | alpha_mask
                } else {
                    // Draw a crisp dark outline on empty cells touching any
                    // non-outline solid pixel (4-connected).
                    let touch = (row_idx > 0 && is_non_outline_solid(row_idx - 1, col_idx))
                        || (row_idx + 1 < rows && is_non_outline_solid(row_idx + 1, col_idx))
                        || (col_idx > 0 && is_non_outline_solid(row_idx, col_idx - 1))
                        || (col_idx + 1 < cols && is_non_outline_solid(row_idx, col_idx + 1));
                    if !touch {
                        continue;
                    }
                    outline_color
                };

                let col = if flip_x {
                    cols as i32 - 1 - col_idx as i32
                } else {
                    col_idx as i32
                };
                let px = x + col * scale;
                if px + scale <= 0 || px >= self.width {
                    continue;
                }
                if scale == 1 {
                    self.pixels[(py + dy_start) as usize * w + px as usize] = color;
                } else {
                    let dx_start = (-px).max(0);
                    let dx_end = scale.min(self.width - px);
                    for dy in dy_start..dy_end {
                        let start = (py + dy) as usize * w + (px + dx_start) as usize;
                        let end = start + (dx_end - dx_start) as usize;
                        self.pixels[start..end].fill(color);
                    }
                }
            }
        }
    }

    /// Draw a filled circle (clipped). `cx`/`cy`/`radius` are in pixels.
    pub fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, color: u32) {
        if radius <= 0.0 {
            return;
        }
        let y0 = (cy - radius).floor() as i32;
        let y1 = (cy + radius).ceil() as i32;
        let r2 = radius * radius;
        for y in y0..=y1 {
            let dy = y as f32 + 0.5 - cy;
            let inside = r2 - dy * dy;
            if inside < 0.0 {
                continue;
            }
            let dx = inside.sqrt();
            let xa = (cx - dx).round() as i32;
            let xb = (cx + dx).round() as i32 - 1;
            if xb >= xa {
                self.hline(xa, xb, y, color);
            }
        }
    }

    /// Draw a horizontal 1px line (clipped).
    pub fn hline(&mut self, x0: i32, x1: i32, y: i32, color: u32) {
        if y < 0 || y >= self.height {
            return;
        }
        let x0 = x0.max(0);
        let x1 = x1.min(self.width - 1);
        if x1 < x0 {
            return;
        }
        let start = y as usize * self.width as usize + x0 as usize;
        let end = y as usize * self.width as usize + x1 as usize + 1;
        self.pixels[start..end].fill(color);
    }
}

/// Build a 256-entry color lookup table from ASCII role characters.
pub fn lookup_from<F>(f: F) -> [u32; 256]
where
    F: Fn(u8) -> Option<u32>,
{
    let mut table = [0u32; 256];
    for ch in 0u8..=127 {
        if let Some(color) = f(ch) {
            table[ch as usize] = color;
        }
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_rect_clips_to_canvas() {
        let mut pixels = vec![0u32; 20 * 10];
        {
            let mut canvas = Canvas::new(&mut pixels, 20, 10);
            canvas.fill_rect(Rect::new(-5, -5, 10, 10), 0x00ff0000);
            canvas.fill_rect(Rect::new(100, 100, 5, 5), 0x00ffffff);
        }
        assert_eq!(pixels[0], 0x00ff0000);
        assert_eq!(pixels[4 * 20 + 4], 0x00ff0000);
        assert_eq!(pixels[5 * 20 + 5], 0);
        assert!(pixels.iter().all(|&p| p == 0 || p == 0x00ff0000));
    }

    #[test]
    fn blit_scales_and_mirrors() {
        let table = lookup_from(|ch| match ch {
            b'x' => Some(0x00112233),
            b'y' => Some(0x00445566),
            _ => None,
        });
        let pattern = ["xy", ".x"];
        let mut pixels = vec![0u32; 16 * 8];
        {
            let mut canvas = Canvas::new(&mut pixels, 16, 8);
            canvas.blit_indexed(&pattern, &table, 0, 0, 2, false);
        }
        // Row 0: x at (0,0)-(1,1), y at (2,0)-(3,1); row 1: x at (2,2)-(3,3).
        assert_eq!(pixels[0], 0x00112233);
        assert_eq!(pixels[2], 0x00445566);
        assert_eq!(pixels[2 * 16 + 2], 0x00112233);

        let mut pixels2 = vec![0u32; 16 * 8];
        {
            let mut canvas2 = Canvas::new(&mut pixels2, 16, 8);
            canvas2.blit_indexed(&pattern, &table, 0, 0, 2, true);
        }
        // Mirrored: y at cols 0-1, x at cols 2-3 on row 0; row 1 x at cols 0-1.
        assert_eq!(pixels2[0], 0x00445566);
        assert_eq!(pixels2[2], 0x00112233);
        assert_eq!(pixels2[2 * 16], 0x00112233);
    }

    #[test]
    fn blit_clips_negative_origins() {
        let mut pixels = vec![0u32; 8 * 8];
        {
            let mut canvas = Canvas::new(&mut pixels, 8, 8);
            let table = lookup_from(|ch| (ch == b'x').then_some(0x00abcdef));
            canvas.blit_indexed(&["xx", "xx"], &table, -1, -1, 1, false);
        }
        assert_eq!(pixels[0], 0x00abcdef);
        assert_eq!(pixels[1], 0);
    }
}
