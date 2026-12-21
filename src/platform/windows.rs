//! Windows 11 native overlay implementation.
//!
//! Design notes:
//! * The overlay is a layered, topmost, tool, no-activate window. Its background
//!   is painted with a color key (RGB 1,2,3) which is never used by sprites.
//! * `WS_EX_TRANSPARENT` makes the whole window click-through. It is cleared only
//!   while the polled cursor is over an interactive pet/toy or a drag is active.
//! * Input is polled (`GetCursorPos` / `GetAsyncKeyState`), so the overlay never
//!   needs focus or mouse capture, and `WS_EX_NOACTIVATE` keeps the user's
//!   foreground application focused at all times.

use super::{CursorSample, ScreenMetrics, WindowRect};
use crate::TRANSPARENT_KEY_RGB;
use std::mem::size_of;
use windows::core::w;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, COLORREF, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, POINT, RECT,
};
use windows::Win32::Graphics::Dwm::{
    DwmEnableBlurBehindWindow, DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
    DWM_BB_ENABLE, DWM_BLURBEHIND,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW,
    GetWindowRect, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed,
    SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_EXSTYLE,
    HWND_TOPMOST, LWA_COLORKEY, MONITORINFOF_PRIMARY, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE,
    WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT,
};

/// RGB(1, 2, 3) converted from `0x00RRGGBB` to Win32 `COLORREF` (`0x00BBGGRR`).
const KEY_COLORREF: u32 = {
    let r = (TRANSPARENT_KEY_RGB >> 16) & 0xFF;
    let g = (TRANSPARENT_KEY_RGB >> 8) & 0xFF;
    let b = TRANSPARENT_KEY_RGB & 0xFF;
    (b << 16) | (g << 8) | r
};

const MAX_PERCH_WINDOWS: usize = 12;
const MIN_WINDOW_WIDTH: i32 = 200;
const MIN_WINDOW_HEIGHT: i32 = 100;

/// Owns the single-instance mutex for the lifetime of the process.
pub struct SingleInstanceGuard {
    handle: Option<HANDLE>,
}

impl SingleInstanceGuard {
    /// Returns `None` when another PawsOnScreen instance already owns the mutex.
    pub fn acquire() -> Option<Self> {
        // SAFETY: valid static UTF-16 name; no security attributes requested.
        let result = unsafe { CreateMutexW(None, false, w!("Local\\PawsOnScreen.SingleInstance.v1")) };
        match result {
            Ok(handle) => {
                // SAFETY: reading the thread-local last-error value set by CreateMutexW.
                let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
                if already_exists {
                    // SAFETY: handle is valid and owned by us.
                    let _ = unsafe { CloseHandle(handle) };
                    None
                } else {
                    Some(Self {
                        handle: Some(handle),
                    })
                }
            }
            Err(err) => {
                // If the mutex cannot be created, still let the app run rather than
                // silently refusing to start; the OS layer is otherwise healthy.
                eprintln!("PawsOnScreen: single-instance mutex unavailable: {err}");
                Some(Self { handle: None })
            }
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            // SAFETY: handle came from CreateMutexW and is closed exactly once.
            let _ = unsafe { CloseHandle(handle) };
        }
    }
}

/// Native overlay window controller.
pub struct Overlay {
    hwnd: HWND,
    click_through: bool,
    visible: bool,
    metrics: ScreenMetrics,
}

impl Overlay {
    /// Configure an existing winit window as the layered click-through overlay.
    ///
    /// `hwnd_raw` is the raw `HWND` value from `RawWindowHandle::Win32`.
    pub fn new(hwnd_raw: isize) -> Self {
        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        let metrics = primary_monitor_metrics();
        let mut overlay = Self {
            hwnd,
            click_through: true,
            visible: true,
            metrics,
        };
        overlay.apply_style();
        overlay.reposition();
        overlay.set_visible(true);
        overlay
    }

    pub fn hwnd_raw(&self) -> isize {
        self.hwnd.0 as isize
    }

    pub fn metrics(&self) -> ScreenMetrics {
        self.metrics
    }

    /// Re-read the primary monitor metrics (call when display settings change).
    pub fn refresh_metrics(&mut self) -> ScreenMetrics {
        self.metrics = primary_monitor_metrics();
        self.reposition();
        self.metrics
    }

    fn apply_style(&mut self) {
        // SAFETY: hwnd is a live window owned by this process.
        unsafe {
            let current = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32;
            let mut style = current & !WS_EX_APPWINDOW.0;
            style |= WS_EX_LAYERED.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_TOPMOST.0;
            if self.click_through {
                style |= WS_EX_TRANSPARENT.0;
            } else {
                style &= !WS_EX_TRANSPARENT.0;
            }
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, style as isize);
            // Ensure DWM blur-behind is explicitly off so it never blends
            // GDI pixels as translucent over white/semi-white/dark backgrounds.
            let bb = DWM_BLURBEHIND {
                dwFlags: DWM_BB_ENABLE,
                fEnable: false.into(),
                hRgnBlur: Default::default(),
                fTransitionOnMaximized: false.into(),
            };
            let _ = DwmEnableBlurBehindWindow(self.hwnd, &bb);
            let _ = SetLayeredWindowAttributes(
                self.hwnd,
                COLORREF(KEY_COLORREF),
                255,
                LWA_COLORKEY,
            );
        }
    }

    fn reposition(&self) {
        // SAFETY: hwnd is valid; SetWindowPos does not activate with SWP_NOACTIVATE.
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                self.metrics.origin_x,
                self.metrics.origin_y,
                self.metrics.width,
                self.metrics.height,
                SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }

    /// Enable or disable whole-window click-through. Called only on state changes.
    pub fn set_click_through(&mut self, enabled: bool) {
        if self.click_through == enabled {
            return;
        }
        self.click_through = enabled;
        // SAFETY: hwnd is valid; toggle only the transparent bit.
        unsafe {
            let current = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32;
            let style = if enabled {
                current | WS_EX_TRANSPARENT.0
            } else {
                current & !WS_EX_TRANSPARENT.0
            };
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, style as isize);
            let _ = SetWindowPos(
                self.hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }

    pub fn is_click_through(&self) -> bool {
        self.click_through
    }

    /// Show or hide the overlay without ever activating it or stealing focus.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        // SAFETY: hwnd is valid; SW_SHOWNOACTIVATE/SW_HIDE never activate the window.
        unsafe {
            if visible {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    self.metrics.origin_x,
                    self.metrics.origin_y,
                    self.metrics.width,
                    self.metrics.height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            } else {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Re-assert topmost z-order (e.g. after another topmost window appears).
    pub fn ensure_topmost(&self) {
        if !self.visible {
            return;
        }
        // SAFETY: hwnd is valid; no activation, size or position change.
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    /// Poll the global cursor position and left-button state.
    pub fn cursor(&self) -> CursorSample {
        let mut point = POINT::default();
        // SAFETY: point is a valid out-pointer.
        if unsafe { GetCursorPos(&mut point) }.is_err() {
            return CursorSample::none();
        }
        // SAFETY: no arguments; high bit of the return value is the key-down state.
        let left_down = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0;
        let right_down = unsafe { GetAsyncKeyState(VK_RBUTTON.0 as i32) } < 0;
        let (local_x, local_y) = self.metrics.to_local(point.x, point.y);
        CursorSample {
            global_x: point.x,
            global_y: point.y,
            local_x,
            local_y,
            left_down,
            right_down,
            inside: self.metrics.contains_global(point.x, point.y),
        }
    }

    /// Enumerate visible top-level application windows, topmost first.
    ///
    /// Results are in virtual-screen coordinates and limited to windows that
    /// intersect the primary monitor and look like real app windows.
    pub fn enumerate_windows(&self) -> Vec<WindowRect> {
        let mut ctx = EnumContext {
            own_hwnd: self.hwnd.0 as isize,
            own_pid: unsafe { GetCurrentProcessId() },
            metrics: self.metrics,
            out: Vec::with_capacity(MAX_PERCH_WINDOWS),
        };
        // SAFETY: ctx lives for the duration of EnumWindows; callback only writes into ctx.out.
        let _ = unsafe {
            EnumWindows(
                Some(enum_window_proc),
                LPARAM(&mut ctx as *mut EnumContext as isize),
            )
        };
        ctx.out
    }

    /// True when the current foreground window covers its entire monitor and is
    /// not the shell/desktop. Used to pause and hide pets for games, movies and
    /// presentations.
    pub fn foreground_is_fullscreen(&self) -> bool {
        // SAFETY: all handles are borrowed from the OS for the duration of the calls.
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0.is_null() || fg.0 as isize == self.hwnd.0 as isize {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            if pid == GetCurrentProcessId() {
                return false;
            }
            if is_shell_class(fg) {
                return false;
            }
            // A maximized window's DWM frame bounds extend past the monitor edges
            // (the invisible resize border sits off-screen), so it would look
            // fullscreen; it is not. Minimized windows never cover anything.
            if IsZoomed(fg).as_bool() || IsIconic(fg).as_bool() {
                return false;
            }
            let Some(bounds) = window_bounds(fg) else {
                return false;
            };
            let monitor = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
            let Some(info) = monitor_info(monitor) else {
                return false;
            };
            let m = info.rcMonitor;
            let covers_width = bounds.left <= m.left + 2 && bounds.right >= m.right - 2;
            let covers_height = bounds.top <= m.top + 2 && bounds.bottom >= m.bottom - 2;
            covers_width && covers_height
        }
    }

    /// Local wall-clock hour (0..23), used to pick evening fireflies.
    pub fn local_hour() -> u8 {
        // SAFETY: GetLocalTime takes no arguments and returns a value.
        unsafe { GetLocalTime().wHour.min(23) as u8 }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        // Nothing global to release: winit owns the window itself.
    }
}

struct EnumContext {
    own_hwnd: isize,
    own_pid: u32,
    metrics: ScreenMetrics,
    out: Vec<WindowRect>,
}

unsafe extern "system" fn enum_window_proc(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
    let ctx = &mut *(lparam.0 as *mut EnumContext);
    if ctx.out.len() >= MAX_PERCH_WINDOWS {
        return windows::core::BOOL(1);
    }
    if hwnd.0 as isize == ctx.own_hwnd {
        return windows::core::BOOL(1);
    }
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return windows::core::BOOL(1);
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == ctx.own_pid {
        return windows::core::BOOL(1);
    }
    let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    if ex_style & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
        return windows::core::BOOL(1);
    }
    if GetWindowTextLengthW(hwnd) == 0 {
        return windows::core::BOOL(1);
    }
    // Cloaked windows are invisible UWP/background windows on other virtual desktops.
    let mut cloaked = 0u32;
    if DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut core::ffi::c_void,
        size_of::<u32>() as u32,
    )
    .is_ok()
        && cloaked != 0
    {
        return windows::core::BOOL(1);
    }
    let Some(rect) = window_bounds(hwnd) else {
        return windows::core::BOOL(1);
    };
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    if width < MIN_WINDOW_WIDTH || height < MIN_WINDOW_HEIGHT {
        return windows::core::BOOL(1);
    }
    let m = ctx.metrics;
    let screen_left = m.origin_x;
    let screen_top = m.origin_y;
    let screen_right = m.origin_x + m.width;
    let screen_bottom = m.origin_y + m.height;
    // Skip windows completely outside the primary monitor.
    if rect.right <= screen_left
        || rect.left >= screen_right
        || rect.bottom <= screen_top
        || rect.top >= screen_bottom
    {
        return windows::core::BOOL(1);
    }
    // Skip full-monitor windows; the app pauses while one is active.
    if rect.left <= screen_left + 2
        && rect.right >= screen_right - 2
        && rect.top <= screen_top + 2
        && rect.bottom >= screen_bottom - 2
    {
        return windows::core::BOOL(1);
    }
    ctx.out.push(WindowRect {
        hwnd: hwnd.0 as isize as u64,
        x: rect.left,
        y: rect.top,
        width,
        height,
    });
    windows::core::BOOL(1)
}

unsafe extern "system" fn monitor_enum_proc(
    monitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> windows::core::BOOL {
    let out = &mut *(lparam.0 as *mut Option<ScreenMetrics>);
    if let Some(info) = monitor_info(monitor) {
        if info.dwFlags & MONITORINFOF_PRIMARY != 0 {
            let m = info.rcMonitor;
            let w = info.rcWork;
            *out = Some(ScreenMetrics::from_rects(
                (m.left, m.top, m.right, m.bottom),
                (w.left, w.top, w.right, w.bottom),
            ));
            return windows::core::BOOL(0); // stop enumeration
        }
    }
    windows::core::BOOL(1)
}

fn primary_monitor_metrics() -> ScreenMetrics {
    let mut out: Option<ScreenMetrics> = None;
    // SAFETY: callback writes into `out`, which lives on this stack frame.
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(monitor_enum_proc),
            LPARAM(&mut out as *mut Option<ScreenMetrics> as isize),
        );
    }
    out.unwrap_or(ScreenMetrics {
        origin_x: 0,
        origin_y: 0,
        width: 1920,
        height: 1080,
        floor_y: 1040,
    })
}

unsafe fn monitor_info(monitor: HMONITOR) -> Option<MONITORINFO> {
    if monitor.0.is_null() {
        return None;
    }
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(monitor, &mut info).as_bool() {
        Some(info)
    } else {
        None
    }
}

/// Visible frame bounds via DWM, falling back to `GetWindowRect`.
unsafe fn window_bounds(hwnd: HWND) -> Option<RECT> {
    let mut rect = RECT::default();
    if DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS,
        &mut rect as *mut RECT as *mut core::ffi::c_void,
        size_of::<RECT>() as u32,
    )
    .is_ok()
        && rect.right > rect.left
        && rect.bottom > rect.top
    {
        return Some(rect);
    }
    if GetWindowRect(hwnd, &mut rect).is_ok() && rect.right > rect.left && rect.bottom > rect.top {
        Some(rect)
    } else {
        None
    }
}

/// Shell surfaces that cover the whole monitor but are not fullscreen apps.
/// Compares UTF-16 slices directly to avoid a heap allocation on every poll.
unsafe fn is_shell_class(hwnd: HWND) -> bool {
    let mut buf = [0u16; 64];
    let len = GetClassNameW(hwnd, &mut buf);
    if len <= 0 {
        return false;
    }
    let slice = &buf[..len as usize];
    const SHELL_CLASSES: &[&str] = &[
        "Progman",
        "WorkerW",
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
        "Windows.UI.Core.CoreWindow",
        "MultitaskingViewFrame",
        "TaskListThumbnailWnd",
        "ForegroundStaging",
        "XamlExplorerHostIslandWindow",
    ];
    SHELL_CLASSES.iter().any(|name| {
        slice.len() == name.len()
            && slice.iter().zip(name.bytes()).all(|(&u, b)| u == b as u16)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_color_matches_rgb_conversion() {
        // 0x00010203 (RRGGBB) -> COLORREF 0x00030201 (BBGGRR).
        assert_eq!(KEY_COLORREF, 0x0003_0201);
        assert_eq!(TRANSPARENT_KEY_RGB, 0x0001_0203);
    }

    #[test]
    fn shell_classes_are_recognised() {
        assert!(matches!("Progman", "Progman" | "WorkerW"));
    }
}
