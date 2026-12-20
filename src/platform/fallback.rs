//! Non-Windows fallback so the crate still compiles for documentation and tests
//! on other hosts. The real overlay implementation targets Windows 11.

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
    pub fn new(_hwnd_raw: isize) -> Self {
        Self {
            click_through: true,
            visible: true,
            metrics: ScreenMetrics {
                origin_x: 0,
                origin_y: 0,
                width: 1920,
                height: 1080,
                floor_y: 1040,
            },
        }
    }

    pub fn hwnd_raw(&self) -> isize {
        0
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
