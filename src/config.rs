//! Persistent user settings, stored as TOML in the OS config directory.

use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const MAX_PETS_PER_SPECIES: u8 = 12;
pub const MIN_SCALE: u8 = 1;
pub const MAX_SCALE: u8 = 3;
/// Largest Linux HiDPI `ui_scale` (`0` = auto).
pub const MAX_UI_SCALE: u8 = 4;
/// Hard ceiling on config file size read from disk (prevents OOM/hang on bad files).
pub const MAX_CONFIG_BYTES: u64 = 64 * 1024;
/// Supported simulation speed presets (percent: 50%, 100%, 150%, 200%).
pub const SPEED_PRESETS: [u16; 4] = [50, 100, 150, 200];

pub const DEFAULT_TOGGLE_VISIBLE: &str = "Ctrl+Alt+P";
pub const DEFAULT_TOGGLE_LASER: &str = "Ctrl+Alt+L";
pub const DEFAULT_TOSS_BALL: &str = "Ctrl+Alt+B";
pub const DEFAULT_CALL_PETS: &str = "Ctrl+Alt+C";
pub const DEFAULT_TOGGLE_MENU: &str = "Ctrl+Alt+M";

/// A parsed hotkey chord such as `Ctrl+Alt+P`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HotkeyBinding {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Uppercase ASCII letter or digit.
    pub key: char,
}

impl HotkeyBinding {
    pub fn parse(input: &str) -> Option<Self> {
        let mut ctrl = false;
        let mut alt = false;
        let mut shift = false;
        let mut key = None;

        for raw in input.split('+') {
            let part = raw.trim();
            if part.is_empty() {
                continue;
            }
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => ctrl = true,
                "alt" => alt = true,
                "shift" => shift = true,
                "win" | "super" | "meta" => {}
                other => {
                    let mut chars = other.chars();
                    let ch = chars.next()?;
                    if chars.next().is_some() || !ch.is_ascii_alphanumeric() {
                        return None;
                    }
                    if key.is_some() {
                        return None;
                    }
                    key = Some(ch.to_ascii_uppercase());
                }
            }
        }

        let key = key?;
        if !(ctrl || alt || shift) {
            // Require at least one modifier so a stray letter cannot grab the whole desktop.
            return None;
        }
        Some(Self {
            ctrl,
            alt,
            shift,
            key,
        })
    }

    pub fn canonical_string(&self) -> String {
        let mut out = String::new();
        if self.ctrl {
            out.push_str("Ctrl+");
        }
        if self.alt {
            out.push_str("Alt+");
        }
        if self.shift {
            out.push_str("Shift+");
        }
        out.push(self.key);
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeyConfig {
    pub toggle_visible: String,
    pub toggle_laser: String,
    pub toss_ball: String,
    pub call_pets: String,
    pub toggle_menu: String,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            toggle_visible: DEFAULT_TOGGLE_VISIBLE.to_string(),
            toggle_laser: DEFAULT_TOGGLE_LASER.to_string(),
            toss_ball: DEFAULT_TOSS_BALL.to_string(),
            call_pets: DEFAULT_CALL_PETS.to_string(),
            toggle_menu: DEFAULT_TOGGLE_MENU.to_string(),
        }
    }
}

impl HotkeyConfig {
    pub fn binding_toggle_visible(&self) -> HotkeyBinding {
        HotkeyBinding::parse(&self.toggle_visible)
            .or_else(|| HotkeyBinding::parse(DEFAULT_TOGGLE_VISIBLE))
            .expect("default hotkey is valid")
    }

    pub fn binding_toggle_laser(&self) -> HotkeyBinding {
        HotkeyBinding::parse(&self.toggle_laser)
            .or_else(|| HotkeyBinding::parse(DEFAULT_TOGGLE_LASER))
            .expect("default hotkey is valid")
    }

    pub fn binding_toss_ball(&self) -> HotkeyBinding {
        HotkeyBinding::parse(&self.toss_ball)
            .or_else(|| HotkeyBinding::parse(DEFAULT_TOSS_BALL))
            .expect("default hotkey is valid")
    }

    pub fn binding_call_pets(&self) -> HotkeyBinding {
        HotkeyBinding::parse(&self.call_pets)
            .or_else(|| HotkeyBinding::parse(DEFAULT_CALL_PETS))
            .expect("default hotkey is valid")
    }

    pub fn binding_toggle_menu(&self) -> HotkeyBinding {
        HotkeyBinding::parse(&self.toggle_menu)
            .or_else(|| HotkeyBinding::parse(DEFAULT_TOGGLE_MENU))
            .expect("default hotkey is valid")
    }
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Number of cats, 0..=12.
    pub cats: u8,
    /// Number of dogs, 0..=12.
    pub dogs: u8,
    /// Pixel-art scale: 1, 2 or 3.
    pub scale: u8,
    /// Focus mode: pets nap, no critters or zoomies.
    pub focus_mode: bool,
    /// Whether the overlay is currently visible in this session (runtime-only;
    /// never persisted to `config.toml`, so restarting the app always shows
    /// pets unless `--hidden` is passed).
    #[serde(skip, default = "default_true")]
    pub visible: bool,
    /// Automatically hide and pause pets when a fullscreen app is in the foreground.
    pub auto_pause_fullscreen: bool,
    /// Show a small name + breed + mood pill when hovering over a pet.
    pub show_mood_tooltips: bool,
    /// Show cute pet names alongside breeds in hover pills.
    pub show_pet_names: bool,
    /// Show playful pixel-art speech bubbles above pets when they react or chat.
    pub show_speech_bubbles: bool,
    /// Simulation speed percentage (50..=200; default 100 = 1.0x).
    pub speed_percent: u16,
    /// Lifetime ball/toy throws persisted in config.toml.
    pub total_throws: u32,
    /// Lifetime times pets were petted/double-clicked persisted in config.toml.
    pub total_pats: u32,
    /// Linux-only HiDPI multiplier for the whole overlay (pets, icons, menu, text):
    /// `0` = auto-detect from compositor / Xft / XRandR scale, `1..=4` = forced.
    /// Ignored on Windows and macOS, which handle DPI natively.
    pub ui_scale: u8,
    pub hotkeys: HotkeyConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            cats: 2,
            dogs: 1,
            scale: 2,
            focus_mode: false,
            visible: true,
            auto_pause_fullscreen: true,
            show_mood_tooltips: true,
            show_pet_names: true,
            show_speech_bubbles: true,
            speed_percent: 100,
            total_throws: 0,
            total_pats: 0,
            ui_scale: 0,
            hotkeys: HotkeyConfig::default(),
        }
    }
}

impl Config {
    /// Clamp all values into supported ranges and repair invalid hotkey strings.
    pub fn sanitized(mut self) -> Self {
        self.cats = self.cats.min(MAX_PETS_PER_SPECIES);
        self.dogs = self.dogs.min(MAX_PETS_PER_SPECIES);
        self.scale = self.scale.clamp(MIN_SCALE, MAX_SCALE);
        self.speed_percent = self.speed_percent.clamp(50, 200);
        self.ui_scale = self.ui_scale.min(MAX_UI_SCALE);

        if HotkeyBinding::parse(&self.hotkeys.toggle_visible).is_none() {
            self.hotkeys.toggle_visible = DEFAULT_TOGGLE_VISIBLE.to_string();
        }
        if HotkeyBinding::parse(&self.hotkeys.toggle_laser).is_none() {
            self.hotkeys.toggle_laser = DEFAULT_TOGGLE_LASER.to_string();
        }
        if HotkeyBinding::parse(&self.hotkeys.toss_ball).is_none() {
            self.hotkeys.toss_ball = DEFAULT_TOSS_BALL.to_string();
        }
        if HotkeyBinding::parse(&self.hotkeys.call_pets).is_none() {
            self.hotkeys.call_pets = DEFAULT_CALL_PETS.to_string();
        }
        if HotkeyBinding::parse(&self.hotkeys.toggle_menu).is_none() {
            self.hotkeys.toggle_menu = DEFAULT_TOGGLE_MENU.to_string();
        }
        self
    }

    pub fn speed_factor(&self) -> f32 {
        (self.speed_percent.clamp(50, 200) as f32) / 100.0
    }

    pub fn next_speed_preset(&self) -> u16 {
        SPEED_PRESETS
            .iter()
            .copied()
            .find(|&p| p > self.speed_percent)
            .unwrap_or(SPEED_PRESETS[0])
    }

    pub fn validate(&mut self) {
        *self = std::mem::take(self).sanitized();
    }

    pub fn from_toml(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str::<Config>(text).map(Config::sanitized)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).unwrap_or_default()
    }

    /// Load from `path`; missing, oversized, non-regular or corrupt files fall
    /// back safely to defaults.
    pub fn load_from(path: &Path) -> Self {
        let Ok(meta) = fs::metadata(path) else {
            return Self::default();
        };
        if !meta.is_file() || meta.len() > MAX_CONFIG_BYTES {
            eprintln!(
                "PawsOnScreen: ignoring unexpected config at {} ({} bytes)",
                path.display(),
                meta.len()
            );
            return Self::default();
        }
        let Ok(file) = File::open(path) else {
            return Self::default();
        };
        let mut text = String::new();
        if file
            .take(MAX_CONFIG_BYTES + 1)
            .read_to_string(&mut text)
            .is_err()
            || text.len() as u64 > MAX_CONFIG_BYTES
        {
            eprintln!(
                "PawsOnScreen: ignoring oversized/unreadable config at {}",
                path.display()
            );
            return Self::default();
        }
        match Self::from_toml(&text) {
            Ok(cfg) => cfg,
            Err(err) => {
                eprintln!(
                    "PawsOnScreen: ignoring invalid config at {}: {err}",
                    path.display()
                );
                Self::default()
            }
        }
    }

    /// Atomically persist config via a sibling temp file + flush + rename so a
    /// crash mid-write can never corrupt or truncate the user's settings.
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let payload = self.clone().sanitized().to_toml();
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("config.toml");
        let tmp_path = path.with_file_name(format!(".{file_name}.tmp.{}", std::process::id()));

        {
            let mut opts = fs::OpenOptions::new();
            opts.write(true).create(true).truncate(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            let mut file = opts.open(&tmp_path)?;
            file.write_all(payload.as_bytes())?;
            file.sync_all()?;
        }

        if let Err(err) = fs::rename(&tmp_path, path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(err);
        }
        Ok(())
    }
}

/// Default config file path in the OS config directory.
pub fn default_config_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("com", "PawsOnScreen", "PawsOnScreen")
        .map(|dirs| dirs.config_dir().join("config.toml"))
}

pub fn load_config() -> Config {
    default_config_path()
        .map(|path| Config::load_from(&path))
        .unwrap_or_default()
}

pub fn save_config(config: &Config) {
    let Some(path) = default_config_path() else {
        return;
    };
    if let Err(err) = config.save_to(&path) {
        eprintln!(
            "PawsOnScreen: could not save config to {}: {err}",
            path.display()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_product_spec() {
        let cfg = Config::default();
        assert_eq!(cfg.cats, 2);
        assert_eq!(cfg.dogs, 1);
        assert_eq!(cfg.scale, 2);
        assert!(!cfg.focus_mode);
        assert_eq!(cfg.hotkeys.toggle_visible, "Ctrl+Alt+P");
        assert_eq!(cfg.hotkeys.toggle_laser, "Ctrl+Alt+L");
        assert_eq!(cfg.hotkeys.toss_ball, "Ctrl+Alt+B");
    }

    #[test]
    fn toml_round_trip() {
        let cfg = Config {
            cats: 7,
            dogs: 4,
            scale: 3,
            focus_mode: true,
            visible: false,
            auto_pause_fullscreen: false,
            show_mood_tooltips: false,
            show_pet_names: false,
            show_speech_bubbles: false,
            speed_percent: 150,
            total_throws: 12,
            total_pats: 7,
            ui_scale: 2,
            hotkeys: HotkeyConfig {
                toggle_visible: "Ctrl+Shift+P".into(),
                ..HotkeyConfig::default()
            },
        };
        let text = cfg.to_toml();
        assert!(!text.lines().any(|l| l.trim_start().starts_with("visible ")));
        let parsed = Config::from_toml(&text).unwrap();
        let mut expected = cfg.sanitized();
        expected.visible = true;
        assert_eq!(parsed, expected);
    }

    #[test]
    fn visible_is_not_persisted_and_legacy_false_is_ignored() {
        let hidden = Config {
            visible: false,
            ..Config::default()
        };
        let toml = hidden.to_toml();
        assert!(!toml.lines().any(|l| l.trim_start().starts_with("visible")));
        let reloaded = Config::from_toml(&toml).unwrap();
        assert!(reloaded.visible);

        // Existing config.toml files written by older versions with `visible = false`
        // must still load cleanly and start visible on restart.
        let legacy = Config::from_toml("cats = 3\nvisible = false\n").unwrap();
        assert_eq!(legacy.cats, 3);
        assert!(legacy.visible);
    }

    #[test]
    fn partial_toml_uses_defaults_for_missing_fields() {
        let parsed = Config::from_toml("cats = 5\nfocus_mode = true\n").unwrap();
        assert_eq!(parsed.cats, 5);
        assert_eq!(parsed.dogs, 1);
        assert_eq!(parsed.scale, 2);
        assert!(parsed.focus_mode);
        assert!(parsed.auto_pause_fullscreen);
        assert!(parsed.show_mood_tooltips);
        assert_eq!(parsed.hotkeys.toggle_visible, "Ctrl+Alt+P");
        assert_eq!(parsed.hotkeys.call_pets, "Ctrl+Alt+C");
        assert_eq!(parsed.hotkeys.toggle_menu, "Ctrl+Alt+M");
    }

    #[test]
    fn sanitize_clamps_counts_scale_and_bad_hotkeys() {
        let cfg = Config {
            cats: 200,
            dogs: 99,
            scale: 0,
            focus_mode: false,
            visible: true,
            auto_pause_fullscreen: true,
            show_mood_tooltips: true,
            show_pet_names: true,
            show_speech_bubbles: true,
            speed_percent: 999,
            total_throws: 0,
            total_pats: 0,
            ui_scale: 0,
            hotkeys: HotkeyConfig {
                toggle_visible: "P".into(), // no modifier -> invalid
                toggle_laser: "ctrl + alt + l".into(),
                toss_ball: "Bogus+Key".into(),
                call_pets: "C".into(),
                toggle_menu: "Ctrl+Alt+M".into(),
            },
        }
        .sanitized();
        assert_eq!(cfg.cats, 12);
        assert_eq!(cfg.dogs, 12);
        assert_eq!(cfg.scale, 1);
        assert_eq!(cfg.speed_percent, 200);
        assert_eq!(cfg.hotkeys.toggle_visible, "Ctrl+Alt+P");
        assert_eq!(cfg.hotkeys.toggle_laser, "ctrl + alt + l");
        assert_eq!(cfg.hotkeys.toss_ball, "Ctrl+Alt+B");
        assert_eq!(cfg.hotkeys.call_pets, "Ctrl+Alt+C");
        assert_eq!(cfg.hotkeys.toggle_menu, "Ctrl+Alt+M");

        let high = Config {
            scale: 9,
            ui_scale: 200,
            ..Config::default()
        }
        .sanitized();
        assert_eq!(high.scale, 3);
        assert_eq!(high.ui_scale, MAX_UI_SCALE);
    }

    #[test]
    fn hotkey_binding_parses_chords() {
        let b = HotkeyBinding::parse("ctrl + alt + l").unwrap();
        assert_eq!(
            b,
            HotkeyBinding {
                ctrl: true,
                alt: true,
                shift: false,
                key: 'L'
            }
        );
        assert_eq!(b.canonical_string(), "Ctrl+Alt+L");
        assert_eq!(HotkeyBinding::parse("Ctrl+Shift+7").unwrap().key, '7');
        assert!(HotkeyBinding::parse("Ctrl+Alt").is_none());
        assert!(HotkeyBinding::parse("P").is_none());
        assert!(HotkeyBinding::parse("Ctrl+Alt+PP").is_none());
        assert!(HotkeyBinding::parse("Ctrl+Alt+!").is_none());
    }

    #[test]
    fn load_missing_and_corrupt_files_fall_back() {
        let dir = std::env::temp_dir().join(format!(
            "paws-on-screen-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("config.toml");
        assert_eq!(Config::load_from(&path), Config::default());

        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, "cats = [not valid").unwrap();
        assert_eq!(Config::load_from(&path), Config::default());

        let cfg = Config {
            cats: 9,
            ..Config::default()
        };
        cfg.save_to(&path).unwrap();
        assert_eq!(Config::load_from(&path).cats, 9);

        // Oversized files are rejected safely without OOM.
        let huge = "a".repeat((MAX_CONFIG_BYTES + 128) as usize);
        fs::write(&path, huge).unwrap();
        assert_eq!(Config::load_from(&path), Config::default());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn speed_presets_cycle_cleanly() {
        let mut cfg = Config::default();
        assert_eq!(cfg.speed_factor(), 1.0);
        cfg.speed_percent = cfg.next_speed_preset();
        assert_eq!(cfg.speed_percent, 150);
        cfg.speed_percent = cfg.next_speed_preset();
        assert_eq!(cfg.speed_percent, 200);
        cfg.speed_percent = cfg.next_speed_preset();
        assert_eq!(cfg.speed_percent, 50);
    }
}
