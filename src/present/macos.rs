//! macOS presenter: draws the frame into a Core Animation layer with real
//! per-pixel alpha.
//!
//! `softbuffer`'s Core Graphics backend creates images with
//! `CGImageAlphaInfo::NoneSkipFirst`, which discards alpha and paints the
//! colour-key background as opaque black. Here the frame is uploaded as a
//! premultiplied-first BGRA image (`0xAARRGGBB` words, key colour -> `0`), and
//! the layer sits in a non-opaque, clear-background `NSWindow` so the desktop
//! shows through.

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{self, slice_from_raw_parts_mut, NonNull};
use std::sync::Arc;

use objc2::rc::Retained;
use objc2::{msg_send, MainThreadMarker};
use objc2_app_kit::{NSColor, NSView, NSWindow};
use objc2_core_foundation::{CFRetained, CGPoint};
use objc2_core_graphics::{
    kCGColorSpaceSRGB, CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage,
    CGImageAlphaInfo, CGImageByteOrderInfo, CGImageComponentInfo, CGImagePixelFormatInfo,
};
use objc2_quartz_core::{kCAGravityTopLeft, CALayer, CATransaction};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use crate::math::Rect;
use crate::TRANSPARENT_KEY_RGB;

pub struct MacPresenter {
    layer: Retained<CALayer>,
    root_layer: Retained<CALayer>,
    window: Retained<NSWindow>,
    color_space: CFRetained<CGColorSpace>,
    /// Persistent premultiplied ARGB shadow buffer updated only inside dirty
    /// rectangles (eliminates full Retina conversion work every frame).
    argb_buf: Vec<u32>,
    size: (u32, u32),
}

impl MacPresenter {
    pub fn new(window: Arc<Window>) -> Result<Self, String> {
        let _mtm = MainThreadMarker::new()
            .ok_or_else(|| "macOS windows must be created on the main thread".to_string())?;
        let ns_view_ptr = match window
            .window_handle()
            .map_err(|err| format!("no window handle: {err}"))?
            .as_raw()
        {
            RawWindowHandle::AppKit(handle) => handle.ns_view,
            _ => return Err("window is not an AppKit window".to_string()),
        };
        // SAFETY: the handle is a valid NSView owned by the winit window.
        let view: &NSView = unsafe { ns_view_ptr.cast::<NSView>().as_ref() };
        let ns_window: Retained<NSWindow> = view
            .window()
            .ok_or_else(|| "NSView has no NSWindow".to_string())?;

        ns_window.setOpaque(false);
        ns_window.setBackgroundColor(Some(&NSColor::clearColor()));
        ns_window.setHasShadow(false);
        ns_window.setIgnoresMouseEvents(true);
        ns_window.setHidesOnDeactivate(false);

        view.setWantsLayer(true);
        // SAFETY: `layer` is a CALayer on the layer-backed view.
        let root_layer: Option<Retained<CALayer>> = unsafe { msg_send![view, layer] };
        let root_layer = root_layer.ok_or_else(|| "view is not layer-backed".to_string())?;

        let layer = CALayer::new();
        layer.setAnchorPoint(CGPoint::new(0.0, 0.0));
        layer.setGeometryFlipped(true);
        // SAFETY: constant string from QuartzCore.
        layer.setContentsGravity(unsafe { kCAGravityTopLeft });
        root_layer.addSublayer(&layer);

        // Tag every image as sRGB so pet colors stay consistent across
        // Display P3 Retina panels and external sRGB monitors.
        let color_space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
            .or_else(CGColorSpace::new_device_rgb)
            .ok_or_else(|| "could not create sRGB colour space".to_string())?;

        Ok(Self {
            layer,
            root_layer,
            window: ns_window,
            color_space,
            argb_buf: Vec::new(),
            size: (0, 0),
        })
    }

    pub fn present(&mut self, frame: &[u32], width: u32, height: u32, regions: &[Rect]) {
        if width == 0 || height == 0 {
            return;
        }
        let expected = width as usize * height as usize;
        let resized = self.size != (width, height) || self.argb_buf.len() != expected;
        if resized {
            self.size = (width, height);
            self.argb_buf.resize(expected, 0);
            self.argb_buf.fill(0);
        }

        let (w, h) = (width as i32, height as i32);
        let stride = width as usize;
        if resized {
            let count = expected.min(frame.len());
            for (dst, &px) in self.argb_buf[..count].iter_mut().zip(&frame[..count]) {
                *dst = if px == TRANSPARENT_KEY_RGB {
                    0
                } else {
                    0xFF00_0000 | (px & 0x00FF_FFFF)
                };
            }
        } else {
            let mut any_dirty = false;
            for r in regions {
                let Some(cr) = r.clamp_to_screen(w, h) else {
                    continue;
                };
                if cr.w <= 0 || cr.h <= 0 {
                    continue;
                }
                any_dirty = true;
                for y in cr.y..cr.bottom() {
                    let start = y as usize * stride + cr.x as usize;
                    let end = (start + cr.w as usize)
                        .min(frame.len())
                        .min(self.argb_buf.len());
                    if start < end {
                        for (dst, &px) in
                            self.argb_buf[start..end].iter_mut().zip(&frame[start..end])
                        {
                            *dst = if px == TRANSPARENT_KEY_RGB {
                                0
                            } else {
                                0xFF00_0000 | (px & 0x00FF_FFFF)
                            };
                        }
                    }
                }
            }
            if !any_dirty {
                return;
            }
        }

        let bounds = self.root_layer.bounds();
        let scale = self.window.backingScaleFactor();

        // Clone the persistent buffer so Core Graphics owns its snapshot safely
        // while skipping full-frame key-colour conversion on dirty frames.
        let pixels = self.argb_buf.clone();

        // SAFETY: valid pixel buffer; the provider owns the boxed slice.
        let Some(image) = (unsafe {
            image_from_argb(pixels, width as usize, height as usize, &self.color_space)
        }) else {
            return;
        };

        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.layer.setContentsScale(scale);
        self.layer.setFrame(bounds);
        // SAFETY: `image` is a CGImage, a valid `contents` object.
        unsafe { self.layer.setContents(Some(image.as_ref())) };
        CATransaction::commit();
    }
}

/// Create a CGImage that takes ownership of `pixels` (premultiplied ARGB,
/// 32-bit little-endian, alpha in the high byte).
unsafe fn image_from_argb(
    pixels: Vec<u32>,
    width: usize,
    height: usize,
    color_space: &CGColorSpace,
) -> Option<CFRetained<CGImage>> {
    unsafe extern "C-unwind" fn release(_info: *mut c_void, data: NonNull<c_void>, size: usize) {
        let data = data.cast::<u32>();
        let slice = slice_from_raw_parts_mut(data.as_ptr(), size / size_of::<u32>());
        // SAFETY: the same boxed slice that was passed to `CGDataProvider::with_data`.
        drop(unsafe { Box::from_raw(slice) });
    }

    let len = pixels.len() * size_of::<u32>();
    let buffer: *mut [u32] = Box::into_raw(pixels.into_boxed_slice());
    let data_ptr = buffer.cast::<c_void>();
    // SAFETY: data_ptr/len stay valid until `release` is called by Core Graphics.
    let data_provider =
        unsafe { CGDataProvider::with_data(ptr::null_mut(), data_ptr, len, Some(release)) }?;

    let bitmap_info = CGBitmapInfo(
        CGImageAlphaInfo::PremultipliedFirst.0
            | CGImageComponentInfo::Integer.0
            | CGImageByteOrderInfo::Order32Little.0
            | CGImagePixelFormatInfo::Packed.0,
    );

    // SAFETY: all parameters are valid for the lifetime of the returned image.
    let image = unsafe {
        CGImage::new(
            width,
            height,
            8,
            32,
            width * 4,
            Some(color_space),
            bitmap_info,
            Some(&data_provider),
            ptr::null(),
            false,
            CGColorRenderingIntent::RenderingIntentDefault,
        )
    }?;
    Some(image)
}
