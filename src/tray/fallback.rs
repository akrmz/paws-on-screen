//! No-op tray for non-Windows targets (the overlay itself is a stub there too).

use crate::config::Config;
use crate::tray::TrayEvent;

pub struct Tray;

impl Tray {
    pub fn new<F>(_config: &Config, _notify: F) -> Option<Self>
    where
        F: Fn(TrayEvent) + Send + Sync + 'static,
    {
        None
    }

    pub fn sync(&self, _config: &Config, _laser_on: bool, _paused: bool) {}
}
