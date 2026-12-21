//! Native Wayland presenter using `wl_shm::Format::Argb8888`.
//!
//! `softbuffer` 0.4 hardcodes `wl_shm::Format::Xrgb8888`, which causes pure
//! Wayland sessions (no XWayland) to display an opaque black window covering
//! the desktop. This presenter allocates an `ARGB8888` shared-memory buffer,
//! maps [`TRANSPARENT_KEY_RGB`] to `0x0000_0000`, clears `opaque_region`, and
//! commits only damaged rectangles via `damage_buffer`.

use std::fs::File;
use std::os::fd::{AsFd, AsRawFd};
use std::slice;
use std::sync::Arc;

use memmap2::MmapMut;
use rustix::fs::{fcntl_add_seals, memfd_create, MemfdFlags, SealFlags};
use wayland_client::backend::{Backend, ObjectId};
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_region, wl_registry, wl_shm, wl_shm_pool, wl_surface,
};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use winit::raw_window_handle::{
    HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
};
use winit::window::Window;

use crate::math::Rect;
use crate::TRANSPARENT_KEY_RGB;

struct WlGlobals {
    shm: Option<wl_shm::WlShm>,
    compositor: Option<wl_compositor::WlCompositor>,
    has_argb8888: bool,
}

impl Dispatch<wl_registry::WlRegistry, ()> for WlGlobals {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_shm" => {
                    state.shm =
                        Some(registry.bind::<wl_shm::WlShm, _, _>(name, version.min(1), qh, ()));
                }
                "wl_compositor" => {
                    state.compositor = Some(registry.bind::<wl_compositor::WlCompositor, _, _>(
                        name,
                        version.min(4),
                        qh,
                        (),
                    ));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_shm::WlShm, ()> for WlGlobals {
    fn event(
        state: &mut Self,
        _: &wl_shm::WlShm,
        event: wl_shm::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_shm::Event::Format {
            format: wayland_client::WEnum::Value(wl_shm::Format::Argb8888),
        } = event
        {
            state.has_argb8888 = true;
        }
    }
}

impl Dispatch<wl_compositor::WlCompositor, ()> for WlGlobals {
    fn event(
        _: &mut Self,
        _: &wl_compositor::WlCompositor,
        _: wl_compositor::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_shm_pool::WlShmPool, ()> for WlGlobals {
    fn event(
        _: &mut Self,
        _: &wl_shm_pool::WlShmPool,
        _: wl_shm_pool::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for WlGlobals {
    fn event(
        _: &mut Self,
        _: &wl_buffer::WlBuffer,
        _: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_region::WlRegion, ()> for WlGlobals {
    fn event(
        _: &mut Self,
        _: &wl_region::WlRegion,
        _: wl_region::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

struct ShmSurface {
    _file: File,
    map: MmapMut,
    pool: wl_shm_pool::WlShmPool,
    pool_size: i32,
    buffer: wl_buffer::WlBuffer,
    width: i32,
    height: i32,
}

impl ShmSurface {
    fn new(
        shm: &wl_shm::WlShm,
        width: i32,
        height: i32,
        qh: &QueueHandle<WlGlobals>,
    ) -> Result<Self, String> {
        let pool_size =
            ((width as i64 * height as i64 * 4).max(4096) as u32).next_power_of_two() as i32;
        let fd = memfd_create(
            c"paws-on-screen",
            MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING,
        )
        .map_err(|e| format!("memfd_create failed: {e}"))?;
        let _ = fcntl_add_seals(&fd, SealFlags::SHRINK | SealFlags::SEAL);
        let file = File::from(fd);
        file.set_len(pool_size as u64)
            .map_err(|e| format!("set_len failed: {e}"))?;
        // SAFETY: file is owned by us and sized to `pool_size`.
        let map = unsafe { MmapMut::map_mut(file.as_raw_fd()) }
            .map_err(|e| format!("mmap failed: {e}"))?;
        let pool = shm.create_pool(file.as_fd(), pool_size, qh, ());
        let buffer = pool.create_buffer(
            0,
            width,
            height,
            width * 4,
            wl_shm::Format::Argb8888,
            qh,
            (),
        );
        Ok(Self {
            _file: file,
            map,
            pool,
            pool_size,
            buffer,
            width,
            height,
        })
    }

    fn resize(
        &mut self,
        width: i32,
        height: i32,
        qh: &QueueHandle<WlGlobals>,
    ) -> Result<(), String> {
        if self.width == width && self.height == height {
            return Ok(());
        }
        self.buffer.destroy();
        let needed =
            ((width as i64 * height as i64 * 4).max(4096) as u32).next_power_of_two() as i32;
        if needed > self.pool_size {
            self._file
                .set_len(needed as u64)
                .map_err(|e| format!("resize set_len failed: {e}"))?;
            self.pool.resize(needed);
            self.pool_size = needed;
            // SAFETY: file is owned by us and resized to `needed`.
            self.map = unsafe { MmapMut::map_mut(self._file.as_raw_fd()) }
                .map_err(|e| format!("resize mmap failed: {e}"))?;
        }
        self.buffer = self.pool.create_buffer(
            0,
            width,
            height,
            width * 4,
            wl_shm::Format::Argb8888,
            qh,
            (),
        );
        self.width = width;
        self.height = height;
        Ok(())
    }

    fn pixels_mut(&mut self) -> &mut [u32] {
        let len = self.width as usize * self.height as usize;
        // SAFETY: `self.map` is page-aligned and sized >= len * 4.
        unsafe { slice::from_raw_parts_mut(self.map.as_mut_ptr() as *mut u32, len) }
    }
}

impl Drop for ShmSurface {
    fn drop(&mut self) {
        self.buffer.destroy();
        self.pool.destroy();
    }
}

pub struct WaylandPresenter {
    conn: Connection,
    queue: EventQueue<WlGlobals>,
    globals: WlGlobals,
    surface: wl_surface::WlSurface,
    shm_buf: Option<ShmSurface>,
    regions_scratch: Vec<Rect>,
    input_sig: u64,
    input_valid: bool,
}

impl WaylandPresenter {
    pub fn new(window: Arc<Window>) -> Result<Self, String> {
        let (RawDisplayHandle::Wayland(d), RawWindowHandle::Wayland(w)) = (
            window
                .display_handle()
                .map_err(|e| format!("no display handle: {e}"))?
                .as_raw(),
            window
                .window_handle()
                .map_err(|e| format!("no window handle: {e}"))?
                .as_raw(),
        ) else {
            return Err("window is not a Wayland window".to_string());
        };

        // SAFETY: pointers come from winit's active Wayland display and window handles.
        let backend = unsafe { Backend::from_foreign_display(d.display.as_ptr().cast()) };
        let conn = Connection::from_backend(backend);
        let display = conn.display();
        let mut queue = conn.new_event_queue::<WlGlobals>();
        let qh = queue.handle();
        let _registry = display.get_registry(&qh, ());
        let mut globals = WlGlobals {
            shm: None,
            compositor: None,
            has_argb8888: false,
        };
        queue
            .roundtrip(&mut globals)
            .map_err(|e| format!("wayland roundtrip failed: {e}"))?;
        queue
            .roundtrip(&mut globals)
            .map_err(|e| format!("wayland shm format roundtrip failed: {e}"))?;
        if globals.shm.is_none() || globals.compositor.is_none() {
            return Err("compositor missing wl_shm or wl_compositor".to_string());
        }
        if !globals.has_argb8888 {
            return Err("compositor does not advertise ARGB8888 wl_shm format".to_string());
        }
        let surface_id = unsafe {
            ObjectId::from_ptr(
                wl_surface::WlSurface::interface(),
                w.surface.as_ptr().cast(),
            )
        }
        .map_err(|e| format!("invalid wl_surface id: {e}"))?;
        let surface = wl_surface::WlSurface::from_id(&conn, surface_id)
            .map_err(|e| format!("wl_surface::from_id failed: {e}"))?;

        // Keep opaque region empty so the compositor blends transparent pixels.
        surface.set_opaque_region(None);
        eprintln!("PawsOnScreen: Wayland overlay (wl_shm ARGB8888 transparency)");

        Ok(Self {
            conn,
            queue,
            globals,
            surface,
            shm_buf: None,
            regions_scratch: Vec::with_capacity(32),
            input_sig: 0,
            input_valid: false,
        })
    }

    /// Update the Wayland surface input region to match interactive pets, toys,
    /// and the open Quick Menu so empty pixels pass clicks straight through to
    /// the desktop while pets and toys remain directly clickable & draggable on
    /// pure Wayland sessions.
    pub fn set_input_regions(&mut self, rects: &[Rect]) {
        let mut sig: u64 = 0xcbf2_9ce4_8422_2325;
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

        let Some(compositor) = &self.globals.compositor else {
            return;
        };
        let qh = self.queue.handle();
        let region = compositor.create_region(&qh, ());
        for r in rects {
            if r.w > 0 && r.h > 0 {
                region.add(r.x, r.y, r.w, r.h);
            }
        }
        self.surface.set_input_region(Some(&region));
        region.destroy();
        self.surface.commit();
        let _ = self.conn.flush();
    }

    pub fn present(&mut self, frame: &[u32], width: u32, height: u32, regions: &[Rect]) {
        if width == 0 || height == 0 {
            return;
        }
        let (w, h) = (width as i32, height as i32);
        let qh = self.queue.handle();
        let Some(shm) = &self.globals.shm else { return };
        let resized = self
            .shm_buf
            .as_ref()
            .is_none_or(|b| b.width != w || b.height != h);
        if self.shm_buf.is_none() {
            match ShmSurface::new(shm, w, h, &qh) {
                Ok(buf) => self.shm_buf = Some(buf),
                Err(err) => {
                    eprintln!("PawsOnScreen: {err}");
                    return;
                }
            }
        } else if let Some(buf) = self.shm_buf.as_mut() {
            if let Err(err) = buf.resize(w, h, &qh) {
                eprintln!("PawsOnScreen: {err}");
                return;
            }
        }
        let Some(buf) = self.shm_buf.as_mut() else {
            return;
        };
        let dst = buf.pixels_mut();
        let stride = w as usize;

        let full = Rect::new(0, 0, w, h);
        let mut clamped = std::mem::take(&mut self.regions_scratch);
        clamped.clear();
        if resized {
            clamped.push(full);
        } else {
            for r in regions {
                if let Some(cr) = r.clamp_to_screen(w, h) {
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

        for r in &clamped {
            for y in r.y..r.bottom() {
                let start = y as usize * stride + r.x as usize;
                let end = (start + r.w as usize).min(frame.len()).min(dst.len());
                if start < end {
                    for (out, &px) in dst[start..end].iter_mut().zip(&frame[start..end]) {
                        *out = if px == TRANSPARENT_KEY_RGB {
                            0
                        } else {
                            0xFF00_0000 | (px & 0x00FF_FFFF)
                        };
                    }
                }
            }
            if self.surface.version() >= 4 {
                self.surface.damage_buffer(r.x, r.y, r.w, r.h);
            } else {
                self.surface.damage(r.x, r.y, r.w, r.h);
            }
        }
        self.regions_scratch = clamped;

        self.surface.attach(Some(&buf.buffer), 0, 0);
        self.surface.set_opaque_region(None);
        self.surface.commit();
        let _ = self.conn.flush();
    }
}
