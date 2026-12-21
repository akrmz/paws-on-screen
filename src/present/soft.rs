//! `softbuffer` presenter: Windows layered colour-key window and the opaque
//! Wayland fallback.

use std::num::NonZeroU32;
use std::sync::Arc;

use winit::window::Window;

use crate::math::Rect;
use crate::TRANSPARENT_KEY_RGB;

pub struct SoftPresenter {
    // Kept alive for the lifetime of the surface.
    _context: softbuffer::Context<Arc<Window>>,
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    size: (u32, u32),
    regions_scratch: Vec<Rect>,
    sb_rects_scratch: Vec<softbuffer::Rect>,
}

impl SoftPresenter {
    pub fn new(window: Arc<Window>) -> Result<Self, String> {
        let context = softbuffer::Context::new(window.clone())
            .map_err(|err| format!("could not create the software buffer context: {err}"))?;
        let surface = softbuffer::Surface::new(&context, window)
            .map_err(|err| format!("could not create the software buffer surface: {err}"))?;
        Ok(Self {
            _context: context,
            surface,
            size: (0, 0),
            regions_scratch: Vec::with_capacity(32),
            sb_rects_scratch: Vec::with_capacity(32),
        })
    }

    pub fn present(&mut self, frame: &[u32], width: u32, height: u32, regions: &[Rect]) {
        let (Some(w), Some(h)) = (NonZeroU32::new(width), NonZeroU32::new(height)) else {
            return;
        };
        let resized = self.size != (width, height);
        if resized {
            if self.surface.resize(w, h).is_err() {
                return;
            }
            self.size = (width, height);
        }

        let full = Rect::new(0, 0, width as i32, height as i32);
        let mut clamped = std::mem::take(&mut self.regions_scratch);
        clamped.clear();
        if resized {
            clamped.push(full);
        } else {
            for r in regions {
                if let Some(cr) = r.clamp_to_screen(width as i32, height as i32) {
                    if cr.w > 0 && cr.h > 0 {
                        clamped.push(cr);
                    }
                }
            }
        }
        if clamped.is_empty() {
            self.regions_scratch = clamped;
            return;
        }

        if let Ok(mut buffer) = self.surface.buffer_mut() {
            let stride = width as usize;
            for region in &clamped {
                for y in region.y..region.bottom() {
                    let start = y as usize * stride + region.x as usize;
                    let end = start + region.w as usize;
                    if end <= frame.len() && end <= buffer.len() {
                        // Stamp alpha=0xFF on every non-key pixel so Windows DWM
                        // always treats animals as 100% solid opaque (never ghostly
                        // or translucent on white, semi-white or dark backgrounds).
                        // Empty key pixels stay exact `TRANSPARENT_KEY_RGB` so
                        // `LWA_COLORKEY` punches them out cleanly.
                        for (dst, &px) in buffer[start..end].iter_mut().zip(&frame[start..end]) {
                            *dst = if px == TRANSPARENT_KEY_RGB {
                                TRANSPARENT_KEY_RGB
                            } else {
                                0xFF00_0000 | (px & 0x00FF_FFFF)
                            };
                        }
                    }
                }
            }
            if clamped.len() == 1 && clamped[0] == full {
                let _ = buffer.present();
            } else {
                let mut rects = std::mem::take(&mut self.sb_rects_scratch);
                rects.clear();
                for region in &clamped {
                    if let (Ok(rw), Ok(rh)) = (u32::try_from(region.w), u32::try_from(region.h)) {
                        if let (Some(rw), Some(rh)) = (NonZeroU32::new(rw), NonZeroU32::new(rh)) {
                            rects.push(softbuffer::Rect {
                                x: region.x as u32,
                                y: region.y as u32,
                                width: rw,
                                height: rh,
                            });
                        }
                    }
                }
                if !rects.is_empty() {
                    let _ = buffer.present_with_damage(&rects);
                }
                self.sb_rects_scratch = rects;
            }
        }
        self.regions_scratch = clamped;
    }
}
