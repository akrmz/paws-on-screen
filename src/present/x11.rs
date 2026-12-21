//! X11 presenter with real per-pixel transparency.
//!
//! The winit window is created with `with_transparent(true)`, which makes it
//! use a 32-bit ARGB visual when the X server offers one. Pixels are uploaded
//! as premultiplied ARGB (`0xAARRGGBB`, key colour -> `0x00000000`), so a
//! compositing window manager (or XWayland's compositor) shows the desktop
//! through the transparent pixels.
//!
//! When there is no compositor (or no depth-32 visual), alpha is ignored by
//! the X server, so we fall back to an XShape bounding region built from the
//! opaque pixels of the frame - binary transparency that works everywhere.

use std::sync::Arc;

use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;
use x11rb::connection::Connection;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{
    self, ClipOrdering, ConnectionExt as _, CreateGCAux, ImageFormat, VisualClass,
};
use x11rb::rust_connection::RustConnection;

use crate::math::Rect;
use crate::TRANSPARENT_KEY_RGB;

/// Largest number of rows uploaded in a single PutImage request.
const BAND_ROWS: i32 = 64;

struct ChannelShift {
    shift: u32,
    bits: u32,
}

impl ChannelShift {
    fn from_mask(mask: u32) -> Self {
        if mask == 0 {
            return Self { shift: 0, bits: 0 };
        }
        let shift = mask.trailing_zeros();
        let bits = (mask >> shift).trailing_ones();
        Self { shift, bits }
    }

    #[inline]
    fn pack(&self, value8: u32) -> u32 {
        if self.bits == 0 {
            0
        } else if self.bits >= 8 {
            value8 << (self.shift + self.bits - 8)
        } else {
            (value8 >> (8 - self.bits)) << self.shift
        }
    }
}

pub struct X11Presenter {
    conn: RustConnection,
    window: xproto::Window,
    gc: xproto::Gcontext,
    depth: u8,
    size: (u32, u32),
    /// True when the window has a depth-32 visual and a compositor is running.
    alpha: bool,
    native_argb: bool,
    red: ChannelShift,
    green: ChannelShift,
    blue: ChannelShift,
    scratch: Vec<u8>,
    regions_scratch: Vec<Rect>,
    shape_rects: Vec<xproto::Rectangle>,
    shape_sig: u64,
    shape_valid: bool,
}

impl X11Presenter {
    pub fn new(window: Arc<Window>) -> Result<Self, String> {
        let xid = x11_window_id(&window).ok_or_else(|| "window is not an X11 window".to_string())?;
        let (conn, screen_num) =
            RustConnection::connect(None).map_err(|err| format!("could not connect to X11: {err}"))?;
        let depth = conn
            .get_geometry(xid)
            .map_err(|err| format!("X11 window query failed: {err}"))?
            .reply()
            .map_err(|err| format!("X11 window query failed: {err}"))?
            .depth;
        let visual_id = conn
            .get_window_attributes(xid)
            .ok()
            .and_then(|c| c.reply().ok())
            .map_or(0, |r| r.visual);
        let (mut red_mask, mut green_mask, mut blue_mask) = (0x00FF_0000u32, 0x0000_FF00u32, 0x0000_00FFu32);
        let screen = &conn.setup().roots[screen_num];
        for d in &screen.allowed_depths {
            for v in &d.visuals {
                if v.visual_id == visual_id
                    && (v.class == VisualClass::TRUE_COLOR || v.class == VisualClass::DIRECT_COLOR)
                {
                    red_mask = v.red_mask;
                    green_mask = v.green_mask;
                    blue_mask = v.blue_mask;
                    break;
                }
            }
        }
        let native_argb = depth == 32
            && red_mask == 0x00FF_0000
            && green_mask == 0x0000_FF00
            && blue_mask == 0x0000_00FF;
        let gc = conn.generate_id().map_err(|err| format!("X11 id error: {err}"))?;
        conn.create_gc(gc, xid, &CreateGCAux::new())
            .map_err(|err| format!("X11 GC creation failed: {err}"))?
            .check()
            .map_err(|err| format!("X11 GC creation failed: {err}"))?;

        // _NET_WM_CM_S<screen> is owned by the compositing manager when one runs.
        let cm_atom = intern(&conn, &format!("_NET_WM_CM_S{screen_num}"))?;
        let owner = conn
            .get_selection_owner(cm_atom)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|reply| reply.owner)
            .unwrap_or(x11rb::NONE);
        let alpha = depth == 32 && owner != x11rb::NONE;
        eprintln!(
            "PawsOnScreen: X11 overlay depth {} ({})",
            depth,
            if alpha {
                "ARGB compositing"
            } else {
                "XShape transparency"
            }
        );

        Ok(Self {
            conn,
            window: xid,
            gc,
            depth,
            size: (0, 0),
            alpha,
            native_argb,
            red: ChannelShift::from_mask(red_mask),
            green: ChannelShift::from_mask(green_mask),
            blue: ChannelShift::from_mask(blue_mask),
            scratch: Vec::new(),
            regions_scratch: Vec::with_capacity(32),
            shape_rects: Vec::new(),
            shape_sig: 0,
            shape_valid: false,
        })
    }

    pub fn present(&mut self, frame: &[u32], width: u32, height: u32, regions: &[Rect]) {
        if width == 0 || height == 0 {
            return;
        }
        let resized = self.size != (width, height);
        if resized {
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

        for region in &clamped {
            self.put_region(frame, width as usize, region);
        }
        self.regions_scratch = clamped;
        if !self.alpha {
            self.update_bounding_shape(frame, width as usize, height as usize);
        }
        let _ = self.conn.flush();
    }

    fn put_region(&mut self, frame: &[u32], stride: usize, region: &Rect) {
        let mut y0 = region.y;
        while y0 < region.bottom() {
            let y1 = (y0 + BAND_ROWS).min(region.bottom());
            let band_h = (y1 - y0) as u16;
            self.scratch.clear();
            self.scratch
                .reserve(region.w as usize * band_h as usize * 4);
            for y in y0..y1 {
                let row = y as usize * stride;
                for x in region.x..region.x + region.w {
                    let px = frame
                        .get(row + x as usize)
                        .copied()
                        .unwrap_or(TRANSPARENT_KEY_RGB);
                    let pixel: u32 = if px == TRANSPARENT_KEY_RGB {
                        0
                    } else if self.native_argb {
                        0xFF00_0000 | (px & 0x00FF_FFFF)
                    } else {
                        let r = (px >> 16) & 0xFF;
                        let g = (px >> 8) & 0xFF;
                        let b = px & 0xFF;
                        let a = if self.depth == 32 { 0xFF00_0000 } else { 0 };
                        a | self.red.pack(r) | self.green.pack(g) | self.blue.pack(b)
                    };
                    self.scratch.extend_from_slice(&pixel.to_ne_bytes());
                }
            }
            let _ = self.conn.put_image(
                ImageFormat::Z_PIXMAP,
                self.window,
                self.gc,
                region.w as u16,
                band_h,
                region.x as i16,
                y0 as i16,
                0,
                self.depth,
                &self.scratch,
            );
            y0 = y1;
        }
    }

    /// Build an XShape bounding region from the opaque pixels (no compositor).
    fn update_bounding_shape(&mut self, frame: &[u32], width: usize, height: usize) {
        let mut sig: u64 = 0xcbf2_9ce4_8422_2325;
        for &px in frame.iter().take(width * height) {
            let v = if px == TRANSPARENT_KEY_RGB { 0u64 } else { 1u64 };
            sig = (sig ^ v).wrapping_mul(0x0000_0100_0000_01b3);
        }
        sig ^= ((width as u64) << 32) | height as u64;
        if self.shape_valid && sig == self.shape_sig {
            return;
        }
        self.shape_sig = sig;
        self.shape_valid = true;
        self.shape_rects.clear();
        for y in 0..height {
            let row = y * width;
            let mut x = 0;
            while x < width {
                if frame[row + x] != TRANSPARENT_KEY_RGB {
                    let start = x;
                    while x < width && frame[row + x] != TRANSPARENT_KEY_RGB {
                        x += 1;
                    }
                    self.shape_rects.push(xproto::Rectangle {
                        x: start as i16,
                        y: y as i16,
                        width: (x - start) as u16,
                        height: 1,
                    });
                } else {
                    x += 1;
                }
            }
        }
        let _ = self.conn.shape_rectangles(
            SO::SET,
            SK::BOUNDING,
            ClipOrdering::UNSORTED,
            self.window,
            0,
            0,
            &self.shape_rects,
        );
    }
}

/// Raw X11 window id of a winit window.
pub(crate) fn x11_window_id(window: &Window) -> Option<u32> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(handle) => Some(handle.window as u32),
        RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
        _ => None,
    }
}

fn intern(conn: &RustConnection, name: &str) -> Result<xproto::Atom, String> {
    conn.intern_atom(false, name.as_bytes())
        .map_err(|err| format!("X11 intern_atom failed: {err}"))?
        .reply()
        .map(|reply| reply.atom)
        .map_err(|err| format!("X11 intern_atom failed: {err}"))
}
