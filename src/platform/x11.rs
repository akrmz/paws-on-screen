//! X11 (native or XWayland) overlay implementation.
//!
//! * The winit window is a borderless, always-on-top 32-bit ARGB window
//!   pinned to the top-left of the primary monitor (a Utility window: no
//!   taskbar entry, no focus stealing).
//! * Click-through uses the XShape *input* region: empty while the cursor is
//!   over empty desktop, full-screen while it hovers a pet or toy.
//! * Input is polled with `QueryPointer`, so the overlay never needs focus.
//! * Perches come from EWMH `_NET_CLIENT_LIST` (+ `_NET_FRAME_EXTENTS`), and
//!   fullscreen detection from `_NET_ACTIVE_WINDOW` / `_NET_WM_STATE_FULLSCREEN`.
//! * When winit had to use its Wayland backend (a pure Wayland session with
//!   no XWayland), there is no X11 window: the overlay degrades to a plain
//!   window with inert pets instead of refusing to start.

use std::sync::Arc;

use winit::window::Window;
use x11rb::connection::Connection;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{
    self, AtomEnum, ClientMessageEvent, ClipOrdering, ConfigureWindowAux, ConnectionExt as _,
    EventMask, KeyButMask, MapState, StackMode, Window as XWindow,
};
use x11rb::rust_connection::RustConnection;

use super::unix::local_hour as unix_local_hour;
use super::{CursorSample, ScreenMetrics, WindowRect};
use crate::present::x11::x11_window_id;

pub use super::unix::SingleInstanceGuard;

const MAX_PERCH_WINDOWS: usize = 12;
const MIN_WINDOW_WIDTH: i32 = 200;
const MIN_WINDOW_HEIGHT: i32 = 100;

struct Atoms {
    client_list: u32,
    window_type: u32,
    type_dock: u32,
    type_desktop: u32,
    type_notification: u32,
    type_utility: u32,
    frame_extents: u32,
    wm_state: u32,
    state_hidden: u32,
    state_fullscreen: u32,
    state_above: u32,
    state_skip_taskbar: u32,
    state_skip_pager: u32,
    state_sticky: u32,
    active_window: u32,
    workarea: u32,
}

/// The X11 side of the overlay. `None` when the window is not an X11 window
/// (pure Wayland session).
struct X11Inner {
    conn: RustConnection,
    root: XWindow,
    window: XWindow,
    atoms: Atoms,
}

impl X11Inner {
    fn connect(window: &Arc<Window>) -> Result<Self, String> {
        let xid = x11_window_id(window)
            .ok_or_else(|| "winit did not create an X11 window".to_string())?;
        let (conn, screen_num) = RustConnection::connect(None)
            .map_err(|err| format!("could not connect to the X11 server: {err}"))?;
        let root = conn.setup().roots[screen_num].root;
        let atoms = Atoms {
            client_list: intern(&conn, "_NET_CLIENT_LIST")?,
            window_type: intern(&conn, "_NET_WM_WINDOW_TYPE")?,
            type_dock: intern(&conn, "_NET_WM_WINDOW_TYPE_DOCK")?,
            type_desktop: intern(&conn, "_NET_WM_WINDOW_TYPE_DESKTOP")?,
            type_notification: intern(&conn, "_NET_WM_WINDOW_TYPE_NOTIFICATION")?,
            type_utility: intern(&conn, "_NET_WM_WINDOW_TYPE_UTILITY")?,
            frame_extents: intern(&conn, "_NET_FRAME_EXTENTS")?,
            wm_state: intern(&conn, "_NET_WM_STATE")?,
            state_hidden: intern(&conn, "_NET_WM_STATE_HIDDEN")?,
            state_fullscreen: intern(&conn, "_NET_WM_STATE_FULLSCREEN")?,
            state_above: intern(&conn, "_NET_WM_STATE_ABOVE")?,
            state_skip_taskbar: intern(&conn, "_NET_WM_STATE_SKIP_TASKBAR")?,
            state_skip_pager: intern(&conn, "_NET_WM_STATE_SKIP_PAGER")?,
            state_sticky: intern(&conn, "_NET_WM_STATE_STICKY")?,
            active_window: intern(&conn, "_NET_ACTIVE_WINDOW")?,
            workarea: intern(&conn, "_NET_WORKAREA")?,
        };
        Ok(Self {
            conn,
            root,
            window: xid,
            atoms,
        })
    }

    fn window_type_skipped(&self, win: XWindow) -> bool {
        let Some(types) = self.property_u32(win, self.atoms.window_type) else {
            return false;
        };
        types.iter().any(|t| {
            *t == self.atoms.type_dock
                || *t == self.atoms.type_desktop
                || *t == self.atoms.type_notification
                || *t == self.atoms.type_utility
        })
    }

    fn has_atom(&self, win: XWindow, prop: u32, atom: u32) -> bool {
        self.property_u32(win, prop)
            .is_some_and(|vals| vals.contains(&atom))
    }

    fn translate_to_root(&self, win: XWindow) -> Option<(i32, i32)> {
        let reply = self
            .conn
            .translate_coordinates(win, self.root, 0, 0)
            .ok()?
            .reply()
            .ok()?;
        Some((reply.dst_x as i32, reply.dst_y as i32))
    }

    fn property_u32(&self, win: XWindow, prop: u32) -> Option<Vec<u32>> {
        let reply = self
            .conn
            .get_property(false, win, prop, AtomEnum::ANY, 0, 4096)
            .ok()?
            .reply()
            .ok()?;
        let vals: Vec<u32> = reply.value32()?.collect();
        Some(vals)
    }
}

pub struct Overlay {
    x11: Option<X11Inner>,
    winit_window: Arc<Window>,
    /// Physical-pixel metrics (window size, origin, floor).
    metrics: ScreenMetrics,
    /// Integer HiDPI factor: simulation & renderer run at `physical / ui_scale`.
    ui_scale: i32,
    /// User preference (`0` = auto-detect, `1..=4` = forced).
    requested_scale: u8,
    click_through: bool,
    visible: bool,
    input_rects_scratch: Vec<xproto::Rectangle>,
    input_sig: u64,
    input_valid: bool,
}

impl Overlay {
    /// Wrap the already-created winit window with the X11 overlay behaviour.
    pub fn new(window: &Arc<Window>) -> Result<Self, String> {
        let size = window.inner_size();
        let width = size.width.max(1) as i32;
        let height = size.height.max(1) as i32;
        let mut overlay = Self {
            x11: None,
            winit_window: window.clone(),
            metrics: ScreenMetrics {
                origin_x: 0,
                origin_y: 0,
                width,
                height,
                floor_y: height,
            },
            ui_scale: 1,
            requested_scale: 0,
            click_through: true,
            visible: true,
            input_rects_scratch: Vec::with_capacity(24),
            input_sig: 0,
            input_valid: false,
        };
        match X11Inner::connect(window) {
            Ok(inner) => {
                overlay.x11 = Some(inner);
                overlay.apply_input_shape(true);
                overlay.apply_wm_state();
                overlay.refresh_metrics();
            }
            Err(err) => {
                eprintln!(
                    "PawsOnScreen: X11 overlay unavailable ({err}); \
                     running as a plain window without transparency, click-through, \
                     cursor tracking, perches or fullscreen pause"
                );
            }
        }
        Ok(overlay)
    }

    /// Logical metrics used by the simulation, renderer and Quick Menu.
    /// `origin_x`/`origin_y` remain in physical virtual-screen coordinates.
    pub fn metrics(&self) -> ScreenMetrics {
        self.logical_metrics()
    }

    /// Physical metrics of the overlay window.
    pub fn physical_metrics(&self) -> ScreenMetrics {
        self.metrics
    }

    /// Active integer HiDPI scale factor (`1` on standard-DPI screens).
    pub fn ui_scale(&self) -> i32 {
        self.ui_scale
    }

    /// Apply the user's `ui_scale` preference (`0` = auto) and refresh metrics.
    pub fn set_ui_scale_preference(&mut self, requested: u8) -> ScreenMetrics {
        self.requested_scale = requested;
        self.refresh_metrics()
    }

    fn logical_metrics(&self) -> ScreenMetrics {
        let s = self.ui_scale.max(1);
        let m = self.metrics;
        let height = (m.height / s).max(1);
        ScreenMetrics {
            origin_x: m.origin_x,
            origin_y: m.origin_y,
            width: (m.width / s).max(1),
            height,
            floor_y: (m.floor_y / s).clamp(1, height),
        }
    }

    /// Re-read the window origin, size, `_NET_WORKAREA` and bottom dock panels.
    pub fn refresh_metrics(&mut self) -> ScreenMetrics {
        self.ui_scale = crate::present::upscale::resolve_ui_scale(
            self.requested_scale,
            std::env::var("PAWS_UI_SCALE").ok().as_deref(),
            std::env::var("GDK_SCALE").ok().as_deref(),
            self.winit_window.scale_factor(),
        );
        let size = self.winit_window.inner_size();
        let width = size.width.max(1) as i32;
        let height = size.height.max(1) as i32;
        let mut origin_x = 0;
        let mut origin_y = 0;
        let mut floor_y = height;

        if let Some(x11) = &self.x11 {
            // Translate our overlay window's real root coordinates so clicks
            // line up accurately even with top bars (GNOME), left docks
            // (Ubuntu), or secondary monitors with non-zero offsets.
            if let Some((ox, oy)) = x11.translate_to_root(x11.window) {
                origin_x = ox;
                origin_y = oy;
            }
            if let Some(vals) = x11.property_u32(x11.root, x11.atoms.workarea) {
                if vals.len() >= 4 {
                    let bottom_local = (vals[1] as i32 + vals[3] as i32) - origin_y;
                    if bottom_local > height / 2 && bottom_local <= height {
                        floor_y = floor_y.min(bottom_local);
                    }
                }
            }
            if let Some(wins) = x11.property_u32(x11.root, x11.atoms.client_list) {
                for w in wins {
                    if w == x11.window
                        || !x11.has_atom(w, x11.atoms.window_type, x11.atoms.type_dock)
                    {
                        continue;
                    }
                    if let Some((_, wy)) = x11.translate_to_root(w) {
                        let y_local = wy - origin_y;
                        if y_local > height / 2 && y_local < floor_y {
                            floor_y = y_local;
                        }
                    }
                }
            }
        }

        self.metrics = ScreenMetrics {
            origin_x,
            origin_y,
            width,
            height,
            floor_y: floor_y.clamp(1, height),
        };
        self.logical_metrics()
    }

    /// Whether this Linux overlay has global X11 pointer polling (`QueryPointer`).
    /// False on pure Wayland sessions where input comes from `winit` events.
    pub fn has_global_cursor(&self) -> bool {
        self.x11.is_some()
    }

    /// Update the X11 XShape `SK::INPUT` region directly from per-entity
    /// rectangles (pets, toys, open Quick Menu). Unlike toggling between empty
    /// and full-screen *after* hovering, this ensures the very first click
    /// lands directly on our window on X11, XWayland, and WSLg while leaving
    /// empty desktop pixels 100% click-through.
    pub fn set_input_regions(&mut self, rects: &[crate::math::Rect]) {
        let Some(x11) = &self.x11 else {
            return;
        };
        let s = self.ui_scale.max(1);
        let mut sig: u64 = 0xcbf2_9ce4_8422_2325 ^ (s as u64);
        for r in rects {
            for v in [r.x, r.y, r.w, r.h] {
                sig = (sig ^ v as u64).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        sig ^= rects.len() as u64;
        if self.input_valid && sig == self.input_sig {
            return;
        }
        self.input_sig = sig;
        self.input_valid = true;
        self.click_through = rects.is_empty();

        let (mw, mh) = (self.metrics.width.max(1), self.metrics.height.max(1));
        self.input_rects_scratch.clear();
        for r in rects {
            // Convert simulation (logical) rectangles to physical X11 pixels.
            let r = crate::math::Rect::new(r.x * s, r.y * s, r.w * s, r.h * s);
            let Some(cr) = r.clamp_to_screen(mw, mh) else {
                continue;
            };
            if cr.w > 0 && cr.h > 0 {
                self.input_rects_scratch.push(xproto::Rectangle {
                    x: cr.x.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                    y: cr.y.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                    width: cr.w.clamp(1, u16::MAX as i32) as u16,
                    height: cr.h.clamp(1, u16::MAX as i32) as u16,
                });
            }
        }
        let _ = x11.conn.shape_rectangles(
            SO::SET,
            SK::INPUT,
            ClipOrdering::UNSORTED,
            x11.window,
            0,
            0,
            &self.input_rects_scratch,
        );
        let _ = x11.conn.flush();
    }

    /// Empty XShape input region = whole window click-through.
    pub fn set_click_through(&mut self, enabled: bool) {
        if self.click_through == enabled && self.input_valid {
            return;
        }
        self.click_through = enabled;
        self.input_valid = false;
        self.apply_input_shape(enabled);
    }

    fn apply_input_shape(&self, click_through: bool) {
        let Some(x11) = &self.x11 else {
            return;
        };
        let single = [xproto::Rectangle {
            x: 0,
            y: 0,
            width: self.metrics.width.clamp(1, u16::MAX as i32) as u16,
            height: self.metrics.height.clamp(1, u16::MAX as i32) as u16,
        }];
        let rects: &[xproto::Rectangle] = if click_through { &[] } else { &single };
        let _ = x11.conn.shape_rectangles(
            SO::SET,
            SK::INPUT,
            ClipOrdering::UNSORTED,
            x11.window,
            0,
            0,
            rects,
        );
        let _ = x11.conn.flush();
    }

    /// Ask the window manager to keep the overlay above normal windows, off
    /// the taskbar and pager, and visible on every workspace.
    fn apply_wm_state(&self) {
        let Some(x11) = &self.x11 else {
            return;
        };
        for atom in [
            x11.atoms.state_above,
            x11.atoms.state_skip_taskbar,
            x11.atoms.state_skip_pager,
            x11.atoms.state_sticky,
        ] {
            // _NET_WM_STATE message: action 1 = add, property = atom.
            let event =
                ClientMessageEvent::new(32, x11.window, x11.atoms.wm_state, [1u32, atom, 0, 1, 0]);
            let _ = x11.conn.send_event(
                false,
                x11.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                event,
            );
        }
        let _ = x11.conn.flush();
    }

    pub fn is_click_through(&self) -> bool {
        self.click_through
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        self.winit_window.set_visible(visible);
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn ensure_topmost(&self) {
        let Some(x11) = &self.x11 else {
            return;
        };
        if !self.visible {
            return;
        }
        let _ = x11.conn.configure_window(
            x11.window,
            &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
        );
        let _ = x11.conn.flush();
    }

    pub fn cursor(&self) -> CursorSample {
        let Some(x11) = &self.x11 else {
            return CursorSample::none();
        };
        let Some(reply) = x11
            .conn
            .query_pointer(x11.root)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
        else {
            return CursorSample::none();
        };
        let gx = reply.root_x as i32;
        let gy = reply.root_y as i32;
        let left_down = reply.mask.contains(KeyButMask::BUTTON1);
        let (lx, ly) = self.metrics.to_local(gx, gy);
        let s = self.ui_scale.max(1);
        let (lx, ly) = (lx.div_euclid(s), ly.div_euclid(s));
        let right_down = reply.mask.contains(xproto::KeyButMask::BUTTON3);
        let inside = reply.same_screen && self.metrics.contains_global(gx, gy);
        CursorSample {
            global_x: gx,
            global_y: gy,
            local_x: lx,
            local_y: ly,
            left_down,
            right_down,
            inside,
        }
    }

    /// Visible top-level application windows, topmost-first as EWMH orders them.
    pub fn enumerate_windows(&self) -> Vec<WindowRect> {
        let mut out = Vec::new();
        let Some(x11) = &self.x11 else {
            return out;
        };
        let Some(wins) = x11.property_u32(x11.root, x11.atoms.client_list) else {
            return out;
        };
        let m = self.metrics;
        for w in wins {
            if out.len() >= MAX_PERCH_WINDOWS {
                break;
            }
            if w == 0 || w == x11.window {
                continue;
            }
            let Ok(cookie) = x11.conn.get_window_attributes(w) else {
                continue;
            };
            let Ok(attrs) = cookie.reply() else {
                continue;
            };
            if attrs.map_state != MapState::VIEWABLE {
                continue;
            }
            if x11.window_type_skipped(w) {
                continue;
            }
            if x11.has_atom(w, x11.atoms.wm_state, x11.atoms.state_hidden) {
                continue;
            }
            let Ok(cookie) = x11.conn.get_geometry(w) else {
                continue;
            };
            let Ok(geom) = cookie.reply() else {
                continue;
            };
            let Some((cx, cy)) = x11.translate_to_root(w) else {
                continue;
            };
            let ext = x11
                .property_u32(w, x11.atoms.frame_extents)
                .filter(|v| v.len() >= 4)
                .unwrap_or_else(|| vec![0, 0, 0, 0]);
            let (left, right, top, bottom) =
                (ext[0] as i32, ext[1] as i32, ext[2] as i32, ext[3] as i32);
            let x = cx - left;
            let y = cy - top;
            let width = geom.width as i32 + left + right;
            let height = geom.height as i32 + top + bottom;
            if width < MIN_WINDOW_WIDTH || height < MIN_WINDOW_HEIGHT {
                continue;
            }
            // Must intersect the primary monitor.
            if x + width <= 0 || x >= m.width || y + height <= 0 || y >= m.height {
                continue;
            }
            // Skip windows that cover the whole monitor (app pauses for those).
            if x <= 2 && y <= 2 && x + width >= m.width - 2 && y + height >= m.height - 2 {
                continue;
            }
            // Report logical coordinates relative to the physical origin so
            // `w.x - origin_x` lands in simulation space.
            let s = self.ui_scale.max(1);
            out.push(WindowRect {
                hwnd: w as u64,
                x: m.origin_x + (x - m.origin_x).div_euclid(s),
                y: m.origin_y + (y - m.origin_y).div_euclid(s),
                width: width / s,
                height: height / s,
            });
        }
        out
    }

    pub fn foreground_is_fullscreen(&self) -> bool {
        let Some(x11) = &self.x11 else {
            return false;
        };
        let Some(active) = x11
            .property_u32(x11.root, x11.atoms.active_window)
            .and_then(|v| v.first().copied())
        else {
            return false;
        };
        if active == 0 || active == x11.window || x11.window_type_skipped(active) {
            return false;
        }
        if x11.has_atom(active, x11.atoms.wm_state, x11.atoms.state_fullscreen) {
            return true;
        }
        let Ok(cookie) = x11.conn.get_geometry(active) else {
            return false;
        };
        let Ok(geom) = cookie.reply() else {
            return false;
        };
        let Some((x, y)) = x11.translate_to_root(active) else {
            return false;
        };
        let m = self.metrics;
        x <= 2 && y <= 2 && geom.width as i32 >= m.width - 2 && geom.height as i32 >= m.height - 2
    }

    pub fn local_hour() -> u8 {
        unix_local_hour()
    }
}

fn intern(conn: &RustConnection, name: &str) -> Result<u32, String> {
    conn.intern_atom(false, name.as_bytes())
        .map_err(|err| format!("X11 intern_atom failed: {err}"))?
        .reply()
        .map(|reply| reply.atom)
        .map_err(|err| format!("X11 intern_atom failed: {err}"))
}
