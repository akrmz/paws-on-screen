//! macOS overlay implementation (AppKit + CoreGraphics).
//!
//! * The winit window is borderless, transparent, always-on-top and hidden
//!   from the Dock (`Accessory` activation policy, tray-only app).
//! * The overlay window always ignores mouse events, so a click can never
//!   activate this accessory app or steal focus from the window below.
//!   Petting and dragging still work because the cursor and the left button
//!   are polled globally with `NSEvent`.
//! * Perches and fullscreen detection come from `CGWindowListCopyWindowInfo`.

use std::cell::Cell;
use std::sync::Arc;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSEvent, NSScreen, NSView, NSWindow,
    NSWindowCollectionBehavior,
};
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_graphics::{
    kCGWindowBounds, kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerPID,
    CGWindowListCopyWindowInfo, CGWindowListOption,
};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use super::unix::local_hour as unix_local_hour;
use super::{CursorSample, ScreenMetrics, WindowRect};

const MAX_PERCH_WINDOWS: usize = 12;
/// Minimum perch window size in points.
const MIN_WINDOW_WIDTH: f64 = 180.0;
const MIN_WINDOW_HEIGHT: f64 = 80.0;

pub use super::unix::SingleInstanceGuard;

/// One on-screen window from `CGWindowListCopyWindowInfo` (points, top-left origin).
struct CgWindow {
    number: u64,
    pid: i32,
    layer: i32,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

pub struct Overlay {
    winit_window: Arc<Window>,
    ns_window: Retained<NSWindow>,
    click_through: bool,
    visible: bool,
    metrics: ScreenMetrics,
    /// Primary screen frame in points (origin + size) and its backing scale.
    screen_origin: (f64, f64),
    screen_size: (f64, f64),
    visible_bottom: f64,
    scale: f64,
    own_pid: i32,
    /// `CGWindowListCopyWindowInfo` is comparatively expensive, so the
    /// fullscreen answer is cached for a short while.
    fullscreen_cache: Cell<Option<(Instant, bool)>>,
}

/// How long a fullscreen detection result stays valid.
const FULLSCREEN_CACHE: Duration = Duration::from_millis(250);

impl Overlay {
    pub fn new(window: &Arc<Window>) -> Result<Self, String> {
        let mtm = MainThreadMarker::new()
            .ok_or_else(|| "macOS windows must be created on the main thread".to_string())?;
        let ns_view_ptr = match window
            .window_handle()
            .map_err(|err| format!("no window handle: {err}"))?
            .as_raw()
        {
            RawWindowHandle::AppKit(handle) => handle.ns_view,
            _ => return Err("window is not an AppKit window".to_string()),
        };
        // SAFETY: valid NSView owned by the winit window on the main thread.
        let view: &NSView = unsafe { ns_view_ptr.cast::<NSView>().as_ref() };
        let ns_window: Retained<NSWindow> = view
            .window()
            .ok_or_else(|| "NSView has no NSWindow".to_string())?;

        // Menu-bar app: no Dock icon, no app switcher entry.
        let app = NSApplication::sharedApplication(mtm);
        let _ = app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

        ns_window.setOpaque(false);
        ns_window.setHasShadow(false);
        ns_window.setIgnoresMouseEvents(true);
        ns_window.setHidesOnDeactivate(false);
        ns_window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );

        let mut overlay = Self {
            winit_window: window.clone(),
            ns_window,
            click_through: true,
            visible: true,
            metrics: ScreenMetrics {
                origin_x: 0,
                origin_y: 0,
                width: window.inner_size().width.max(1) as i32,
                height: window.inner_size().height.max(1) as i32,
                floor_y: window.inner_size().height.max(1) as i32,
            },
            screen_origin: (0.0, 0.0),
            screen_size: (0.0, 0.0),
            visible_bottom: 0.0,
            scale: 1.0,
            own_pid: std::process::id() as i32,
            fullscreen_cache: Cell::new(None),
        };
        overlay.update_screen();
        overlay.recompute_metrics();
        Ok(overlay)
    }

    pub fn metrics(&self) -> ScreenMetrics {
        self.metrics
    }

    pub fn refresh_metrics(&mut self) -> ScreenMetrics {
        self.update_screen();
        self.recompute_metrics();
        self.metrics
    }

    fn update_screen(&mut self) {
        let mtm = match MainThreadMarker::new() {
            Some(mtm) => mtm,
            None => return,
        };
        // Prefer the screen currently hosting our overlay window for accurate
        // mixed-DPI scaling on multi-monitor Macs; fall back to screens[0].
        let Some(screen) = self
            .ns_window
            .screen()
            .or_else(|| NSScreen::screens(mtm).firstObject())
            .or_else(|| NSScreen::mainScreen(mtm))
        else {
            return;
        };
        let frame = screen.frame();
        let visible = screen.visibleFrame();
        self.screen_origin = (frame.origin.x, frame.origin.y);
        self.screen_size = (frame.size.width, frame.size.height);
        self.visible_bottom = visible.origin.y;
        let scale = screen.backingScaleFactor();
        self.scale = if scale > 0.0 { scale } else { 1.0 };
    }

    fn recompute_metrics(&mut self) {
        let size = self.winit_window.inner_size();
        let width = size.width.max(1) as i32;
        let height = size.height.max(1) as i32;
        // Distance from the bottom of the screen to the top of the Dock (0 if
        // the Dock is hidden or on a side).
        let dock_points = (self.visible_bottom - self.screen_origin.1).max(0.0);
        let dock_px = (dock_points * self.scale).round() as i32;
        let floor_y = (height - dock_px).clamp(1, height);
        self.metrics = ScreenMetrics {
            origin_x: 0,
            origin_y: 0,
            width,
            height,
            floor_y,
        };
    }

    /// Track whether the simulation currently wants the pointer. The NSWindow
    /// keeps `ignoresMouseEvents = true` for its whole lifetime: disabling it
    /// would let a click on a pet activate the app and pull focus away from
    /// the window underneath. Clicks and drags are read through global
    /// `NSEvent` polling instead, so the overlay never takes focus.
    pub fn set_click_through(&mut self, enabled: bool) {
        self.click_through = enabled;
    }

    pub fn is_click_through(&self) -> bool {
        self.click_through
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        // Drive the NSWindow directly instead of `Window::set_visible`: winit
        // uses `makeKeyAndOrderFront`, which would make the overlay key and
        // activate this accessory app. `orderFrontRegardless` shows the window
        // on every space without touching focus.
        if visible {
            self.ns_window.orderFrontRegardless();
        } else {
            self.ns_window.orderOut(None);
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn ensure_topmost(&self) {
        if self.visible {
            self.ns_window.orderFrontRegardless();
        }
    }

    pub fn cursor(&self) -> CursorSample {
        // Global cursor position in points, origin at the bottom-left of the
        // primary screen.
        let p = NSEvent::mouseLocation();
        let buttons = NSEvent::pressedMouseButtons();
        let left_down = buttons & 1 != 0;
        let right_down = buttons & 2 != 0;
        let gx = ((p.x - self.screen_origin.0) * self.scale).round() as i32;
        let gy = ((self.screen_origin.1 + self.screen_size.1 - p.y) * self.scale).round() as i32;
        let (lx, ly) = self.metrics.to_local(gx, gy);
        CursorSample {
            global_x: gx,
            global_y: gy,
            local_x: lx,
            local_y: ly,
            left_down,
            right_down,
            inside: self.metrics.contains_global(gx, gy),
        }
    }

    pub fn enumerate_windows(&self) -> Vec<WindowRect> {
        let mut out = Vec::new();
        for w in self.window_list() {
            if out.len() >= MAX_PERCH_WINDOWS {
                break;
            }
            if w.pid == self.own_pid || w.layer != 0 {
                continue;
            }
            if w.width < MIN_WINDOW_WIDTH || w.height < MIN_WINDOW_HEIGHT {
                continue;
            }
            let (x, y, width, height) = self.points_to_pixels(w.x, w.y, w.width, w.height);
            let m = self.metrics;
            if x + width <= 0 || x >= m.width || y + height <= 0 || y >= m.height {
                continue;
            }
            // Skip windows covering the whole screen (fullscreen apps pause us).
            if x <= 2 && y <= 2 && x + width >= m.width - 2 && y + height >= m.height - 2 {
                continue;
            }
            out.push(WindowRect {
                hwnd: w.number,
                x,
                y,
                width,
                height,
            });
        }
        out
    }

    pub fn foreground_is_fullscreen(&self) -> bool {
        let now = Instant::now();
        if let Some((at, result)) = self.fullscreen_cache.get() {
            if now.duration_since(at) < FULLSCREEN_CACHE {
                return result;
            }
        }
        let result = self.compute_fullscreen();
        self.fullscreen_cache.set(Some((now, result)));
        result
    }

    fn compute_fullscreen(&self) -> bool {
        for w in self.window_list() {
            if w.layer != 0 || w.pid == self.own_pid {
                continue;
            }
            if w.width < 1.0 || w.height < 1.0 {
                continue;
            }
            // Frontmost normal window: fullscreen when it covers the screen.
            let sw = self.screen_size.0.max(1.0);
            let sh = self.screen_size.1.max(1.0);
            return w.x <= self.screen_origin.0 + 2.0
                && w.y <= self.screen_origin.1 + 2.0
                && w.x + w.width >= self.screen_origin.0 + sw - 2.0
                && w.y + w.height >= self.screen_origin.1 + sh - 2.0;
        }
        false
    }

    pub fn local_hour() -> u8 {
        unix_local_hour()
    }

    /// Convert CG window bounds (points, top-left origin) to physical pixels.
    fn points_to_pixels(&self, x: f64, y: f64, w: f64, h: f64) -> (i32, i32, i32, i32) {
        let s = self.scale;
        let px = ((x - self.screen_origin.0) * s).round() as i32;
        let py = ((y - self.screen_origin.1) * s).round() as i32;
        let pw = (w * s).round() as i32;
        let ph = (h * s).round() as i32;
        (px, py, pw, ph)
    }

    /// On-screen windows ordered front-to-back.
    fn window_list(&self) -> Vec<CgWindow> {
        let mut out = Vec::new();
        let Some(list) = CGWindowListCopyWindowInfo(
            CGWindowListOption::OptionOnScreenOnly
                | CGWindowListOption::ExcludeDesktopElements,
            0,
        ) else {
            return out;
        };
        // SAFETY: CGWindowListCopyWindowInfo returns an array of dictionaries.
        let list: CFRetained<CFArray<CFDictionary>> =
            unsafe { CFRetained::cast_unchecked(list) };
        for i in 0..list.len() {
            let Some(entry) = list.get(i) else {
                continue;
            };
            // SAFETY: each element is a CFDictionary keyed by CFString.
            let dict: CFRetained<CFDictionary<CFString, CFType>> =
                unsafe { CFRetained::cast_unchecked(entry) };
            let number = dict
                .get(unsafe { kCGWindowNumber })
                .and_then(|v| v.downcast::<CFNumber>().ok())
                .and_then(|n| n.as_i64())
                .unwrap_or(0);
            let pid = dict
                .get(unsafe { kCGWindowOwnerPID })
                .and_then(|v| v.downcast::<CFNumber>().ok())
                .and_then(|n| n.as_i32())
                .unwrap_or(0);
            let layer = dict
                .get(unsafe { kCGWindowLayer })
                .and_then(|v| v.downcast::<CFNumber>().ok())
                .and_then(|n| n.as_i32())
                .unwrap_or(-1);
            let Some(bounds) = dict
                .get(unsafe { kCGWindowBounds })
                .and_then(|v| v.downcast::<CFDictionary>().ok())
            else {
                continue;
            };
            // SAFETY: kCGWindowBounds is a dictionary of CFNumbers.
            let bounds: CFRetained<CFDictionary<CFString, CFNumber>> =
                unsafe { CFRetained::cast_unchecked(bounds) };
            let get = |name: &str| -> f64 {
                let key = CFString::from_str(name);
                bounds
                    .get(&key)
                    .and_then(|n| n.as_f64())
                    .unwrap_or(0.0)
            };
            let (x, y, width, height) = (get("X"), get("Y"), get("Width"), get("Height"));
            if width <= 0.0 || height <= 0.0 {
                continue;
            }
            out.push(CgWindow {
                number: number as u64,
                pid,
                layer,
                x,
                y,
                width,
                height,
            });
        }
        out
    }
}
