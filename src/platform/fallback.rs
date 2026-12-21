//! Fallback for targets without a native overlay backend (neither Windows,
//! Linux X11 nor macOS). The window is a plain transparent winit window with
//! no click-through, no cursor polling and no window enumeration, so pets are
//! simulated but inert.

use std::sync::Arc;

use winit::window::Window;

use super::{CursorSample, ScreenMetrics, WindowRect};

pub struct SingleInstanceGuard;

impl SingleInstanceGuard {
    pub fn acquire() -> Option<Self> {
        Some(Self)
    }
}

pub struct Overlay {
    click_through: bool,
    visible: bool,
    metrics: ScreenMetrics,
}

impl Overlay {
    pub fn new(window: &Arc<Window>) -> Result<Self, String> {
        let size = window.inner_size();
        let width = size.width.max(1) as i32;
        let height = size.height.max(1) as i32;
        let floor_y = (height - 56).clamp(1, height);
        Ok(Self {
            click_through: true,
            visible: true,
            metrics: ScreenMetrics {
                origin_x: 0,
                origin_y: 0,
                width,
                height,
                floor_y,
            },
        })
    }

    pub fn metrics(&self) -> ScreenMetrics {
        self.metrics
    }

    pub fn refresh_metrics(&mut self) -> ScreenMetrics {
        self.metrics
    }

    pub fn set_click_through(&mut self, enabled: bool) {
        self.click_through = enabled;
    }

    pub fn is_click_through(&self) -> bool {
        self.click_through
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn ensure_topmost(&self) {}

    pub fn cursor(&self) -> CursorSample {
        CursorSample::none()
    }

    pub fn enumerate_windows(&self) -> Vec<WindowRect> {
        Vec::new()
    }

    pub fn foreground_is_fullscreen(&self) -> bool {
        false
    }

    pub fn local_hour() -> u8 {
        12
    }
}
