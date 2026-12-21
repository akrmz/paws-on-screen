//! System tray icon, native context menu and global hotkeys.
//!
//! [`TrayAction`] and [`TrayEvent`] are OS-agnostic so the application loop can
//! route menu clicks and hotkey presses identically. The native plumbing lives
//! in the platform submodule: on Windows, macOS and Linux it uses `tray-icon`
//! and `muda` for the tray icon and menu, and `global-hotkey` for the
//! shortcuts. On other targets a no-op [`Tray`] keeps the crate compiling for
//! headless tests.

use crate::config::{Config, HotkeyBinding, MAX_PETS_PER_SPECIES, MAX_SCALE, MIN_SCALE};

pub const MENU_ID_TOGGLE_VISIBLE: &str = "toggle-visible";
pub const MENU_ID_FOCUS_MODE: &str = "focus-mode";
pub const MENU_ID_LASER: &str = "toggle-laser";
pub const MENU_ID_TOSS_YARN: &str = "toss-yarn";
pub const MENU_ID_TOSS_TENNIS: &str = "toss-tennis";
pub const MENU_ID_TOSS_BALL: &str = "toss-ball";
pub const MENU_ID_DROP_TREATS: &str = "drop-treats";
pub const MENU_ID_CALL_PETS: &str = "call-pets";
pub const MENU_ID_LOOK_AT_ME: &str = "look-at-me";
pub const MENU_ID_CLEAR_TOYS: &str = "clear-toys";
pub const MENU_ID_TOGGLE_MENU: &str = "toggle-menu";
pub const MENU_ID_TOGGLE_TOOLTIPS: &str = "toggle-tooltips";
pub const MENU_ID_TOGGLE_SPEECH: &str = "toggle-speech";
pub const MENU_ID_TOGGLE_AUTO_PAUSE: &str = "toggle-auto-pause";
pub const MENU_ID_PARTY_MODE: &str = "party-mode";
pub const MENU_ID_SPIN_PETS: &str = "spin-pets";
pub const MENU_ID_NAP_TIME: &str = "nap-time";
pub const MENU_ID_TOGGLE_PAUSE: &str = "toggle-pause";
pub const MENU_ID_CYCLE_SPEED: &str = "cycle-speed";
pub const MENU_ID_TOGGLE_NAMES: &str = "toggle-names";
pub const MENU_ID_RESET_CONFIG: &str = "reset-config";
pub const MENU_ID_OPEN_ABOUT: &str = "open-about";
pub const MENU_ID_OPEN_REPO: &str = "open-repo";
pub const MENU_ID_OPEN_ISSUES: &str = "open-issues";
pub const MENU_ID_OPEN_DEV_SITE: &str = "open-dev-site";
pub const MENU_ID_QUIT: &str = "quit";
pub const MENU_ID_CATS_PREFIX: &str = "cats-";
pub const MENU_ID_DOGS_PREFIX: &str = "dogs-";
pub const MENU_ID_SCALE_PREFIX: &str = "scale-";

/// A user intent coming from the tray menu, quick menu or a global hotkey.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayAction {
    /// Show or hide the overlay (Ctrl+Alt+P by default).
    ToggleVisible,
    /// Flip focus mode: pets nap, critters and toys are cleared.
    ToggleFocusMode,
    SetCats(u8),
    SetDogs(u8),
    /// Toggle the laser pointer (Ctrl+Alt+L by default).
    ToggleLaser,
    TossYarn,
    TossTennis,
    /// Toss whichever ball suits the current cast (Ctrl+Alt+B by default).
    TossBall,
    DropTreats,
    /// Summon awake pets playfully to the cursor (Ctrl+Alt+C by default).
    CallPets,
    /// Make every awake pet turn, look at the user, and say something cute.
    LookAtMe,
    /// Pop and remove all toys currently on the screen.
    ClearToys,
    /// Open or close the floating pixel-art quick menu (Ctrl+Alt+M by default).
    ToggleMenu,
    /// Toggle hover breed + mood tags above pets.
    ToggleTooltips,
    /// Toggle floating speech bubbles above pets.
    ToggleSpeech,
    /// Toggle automatic pause/hide for fullscreen apps.
    ToggleAutoPause,
    /// Freeze or resume simulation in place (0 FPS while paused, pets stay visible).
    TogglePause,
    /// Launch a joyful burst of balls + zoomies.
    PartyMode,
    /// Make every awake pet do a hilarious dizzy spin!
    SpinPets,
    /// Put every pet down for a cozy synchronized group nap.
    NapTime,
    /// Cycle speed preset: 0.5x -> 1.0x -> 1.5x -> 2.0x.
    CycleSpeed,
    /// Toggle cute names in hover mood pills.
    ToggleNames,
    /// Reset config to defaults.
    ResetConfig,
    /// Open the floating Quick Menu directly on the About tab.
    OpenAbout,
    /// Open the GitHub repository in the default browser.
    OpenRepo,
    /// Open the GitHub issues page in the default browser.
    OpenIssues,
    /// Open the developer website (akrm.eu.org) in the default browser.
    OpenDevSite,
    SetScale(u8),
    Quit,
}

/// An event delivered by the native tray/hotkey layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    Menu(TrayAction),
    Hotkey(TrayAction),
}

pub fn menu_id_for_cats(count: u8) -> String {
    format!("{MENU_ID_CATS_PREFIX}{count}")
}

pub fn menu_id_for_dogs(count: u8) -> String {
    format!("{MENU_ID_DOGS_PREFIX}{count}")
}

pub fn menu_id_for_scale(scale: u8) -> String {
    format!("{MENU_ID_SCALE_PREFIX}{scale}")
}

/// Translate a `muda` menu id back into a [`TrayAction`].
/// Out-of-range counts/scales and unknown ids are rejected.
pub fn parse_menu_id(id: &str) -> Option<TrayAction> {
    match id {
        MENU_ID_TOGGLE_VISIBLE => Some(TrayAction::ToggleVisible),
        MENU_ID_FOCUS_MODE => Some(TrayAction::ToggleFocusMode),
        MENU_ID_LASER => Some(TrayAction::ToggleLaser),
        MENU_ID_TOSS_YARN => Some(TrayAction::TossYarn),
        MENU_ID_TOSS_TENNIS => Some(TrayAction::TossTennis),
        MENU_ID_TOSS_BALL => Some(TrayAction::TossBall),
        MENU_ID_DROP_TREATS => Some(TrayAction::DropTreats),
        MENU_ID_CALL_PETS => Some(TrayAction::CallPets),
        MENU_ID_LOOK_AT_ME => Some(TrayAction::LookAtMe),
        MENU_ID_CLEAR_TOYS => Some(TrayAction::ClearToys),
        MENU_ID_TOGGLE_MENU => Some(TrayAction::ToggleMenu),
        MENU_ID_TOGGLE_TOOLTIPS => Some(TrayAction::ToggleTooltips),
        MENU_ID_TOGGLE_SPEECH => Some(TrayAction::ToggleSpeech),
        MENU_ID_TOGGLE_AUTO_PAUSE => Some(TrayAction::ToggleAutoPause),
        MENU_ID_PARTY_MODE => Some(TrayAction::PartyMode),
        MENU_ID_SPIN_PETS => Some(TrayAction::SpinPets),
        MENU_ID_NAP_TIME => Some(TrayAction::NapTime),
        MENU_ID_TOGGLE_PAUSE => Some(TrayAction::TogglePause),
        MENU_ID_CYCLE_SPEED => Some(TrayAction::CycleSpeed),
        MENU_ID_TOGGLE_NAMES => Some(TrayAction::ToggleNames),
        MENU_ID_RESET_CONFIG => Some(TrayAction::ResetConfig),
        MENU_ID_OPEN_ABOUT => Some(TrayAction::OpenAbout),
        MENU_ID_OPEN_REPO => Some(TrayAction::OpenRepo),
        MENU_ID_OPEN_ISSUES => Some(TrayAction::OpenIssues),
        MENU_ID_OPEN_DEV_SITE => Some(TrayAction::OpenDevSite),
        MENU_ID_QUIT => Some(TrayAction::Quit),
        other => {
            if let Some(rest) = other.strip_prefix(MENU_ID_CATS_PREFIX) {
                rest.parse::<u8>()
                    .ok()
                    .filter(|n| *n <= MAX_PETS_PER_SPECIES)
                    .map(TrayAction::SetCats)
            } else if let Some(rest) = other.strip_prefix(MENU_ID_DOGS_PREFIX) {
                rest.parse::<u8>()
                    .ok()
                    .filter(|n| *n <= MAX_PETS_PER_SPECIES)
                    .map(TrayAction::SetDogs)
            } else if let Some(rest) = other.strip_prefix(MENU_ID_SCALE_PREFIX) {
                rest.parse::<u8>()
                    .ok()
                    .filter(|n| (MIN_SCALE..=MAX_SCALE).contains(n))
                    .map(TrayAction::SetScale)
            } else {
                None
            }
        }
    }
}

/// The five global hotkeys, in registration order, paired with their actions.
pub fn hotkey_bindings(config: &Config) -> [(HotkeyBinding, TrayAction); 5] {
    [
        (
            config.hotkeys.binding_toggle_visible(),
            TrayAction::ToggleVisible,
        ),
        (
            config.hotkeys.binding_toggle_laser(),
            TrayAction::ToggleLaser,
        ),
        (config.hotkeys.binding_toss_ball(), TrayAction::TossBall),
        (config.hotkeys.binding_call_pets(), TrayAction::CallPets),
        (config.hotkeys.binding_toggle_menu(), TrayAction::ToggleMenu),
    ]
}

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
mod desktop;
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
pub use desktop::Tray;

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod fallback;
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub use fallback::Tray;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{HotkeyBinding, MAX_PETS_PER_SPECIES};

    #[test]
    fn fixed_menu_ids_round_trip() {
        let cases = [
            (MENU_ID_TOGGLE_VISIBLE, TrayAction::ToggleVisible),
            (MENU_ID_FOCUS_MODE, TrayAction::ToggleFocusMode),
            (MENU_ID_LASER, TrayAction::ToggleLaser),
            (MENU_ID_TOSS_YARN, TrayAction::TossYarn),
            (MENU_ID_TOSS_TENNIS, TrayAction::TossTennis),
            (MENU_ID_TOSS_BALL, TrayAction::TossBall),
            (MENU_ID_DROP_TREATS, TrayAction::DropTreats),
            (MENU_ID_CALL_PETS, TrayAction::CallPets),
            (MENU_ID_LOOK_AT_ME, TrayAction::LookAtMe),
            (MENU_ID_CLEAR_TOYS, TrayAction::ClearToys),
            (MENU_ID_TOGGLE_MENU, TrayAction::ToggleMenu),
            (MENU_ID_TOGGLE_TOOLTIPS, TrayAction::ToggleTooltips),
            (MENU_ID_TOGGLE_SPEECH, TrayAction::ToggleSpeech),
            (MENU_ID_TOGGLE_AUTO_PAUSE, TrayAction::ToggleAutoPause),
            (MENU_ID_PARTY_MODE, TrayAction::PartyMode),
            (MENU_ID_SPIN_PETS, TrayAction::SpinPets),
            (MENU_ID_NAP_TIME, TrayAction::NapTime),
            (MENU_ID_TOGGLE_PAUSE, TrayAction::TogglePause),
            (MENU_ID_CYCLE_SPEED, TrayAction::CycleSpeed),
            (MENU_ID_TOGGLE_NAMES, TrayAction::ToggleNames),
            (MENU_ID_RESET_CONFIG, TrayAction::ResetConfig),
            (MENU_ID_OPEN_ABOUT, TrayAction::OpenAbout),
            (MENU_ID_OPEN_REPO, TrayAction::OpenRepo),
            (MENU_ID_OPEN_ISSUES, TrayAction::OpenIssues),
            (MENU_ID_OPEN_DEV_SITE, TrayAction::OpenDevSite),
            (MENU_ID_QUIT, TrayAction::Quit),
        ];
        for (id, action) in cases {
            assert_eq!(parse_menu_id(id), Some(action), "id {id}");
        }
    }

    #[test]
    fn count_and_scale_ids_are_range_checked() {
        for n in 0..=MAX_PETS_PER_SPECIES {
            assert_eq!(
                parse_menu_id(&menu_id_for_cats(n)),
                Some(TrayAction::SetCats(n))
            );
            assert_eq!(
                parse_menu_id(&menu_id_for_dogs(n)),
                Some(TrayAction::SetDogs(n))
            );
        }
        for n in MIN_SCALE..=MAX_SCALE {
            assert_eq!(
                parse_menu_id(&menu_id_for_scale(n)),
                Some(TrayAction::SetScale(n))
            );
        }
        assert_eq!(parse_menu_id("cats-13"), None);
        assert_eq!(parse_menu_id("dogs-13"), None);
        assert_eq!(parse_menu_id("scale-0"), None);
        assert_eq!(parse_menu_id("scale-4"), None);
        assert_eq!(parse_menu_id("cats-"), None);
        assert_eq!(parse_menu_id("cats-x"), None);
        assert_eq!(parse_menu_id("nonsense"), None);
        assert_eq!(parse_menu_id(""), None);
    }

    #[test]
    fn default_hotkeys_map_to_expected_actions() {
        let config = Config::default();
        let bindings = hotkey_bindings(&config);
        assert_eq!(bindings[0].0, HotkeyBinding::parse("Ctrl+Alt+P").unwrap());
        assert_eq!(bindings[0].1, TrayAction::ToggleVisible);
        assert_eq!(bindings[1].0, HotkeyBinding::parse("Ctrl+Alt+L").unwrap());
        assert_eq!(bindings[1].1, TrayAction::ToggleLaser);
        assert_eq!(bindings[2].0, HotkeyBinding::parse("Ctrl+Alt+B").unwrap());
        assert_eq!(bindings[2].1, TrayAction::TossBall);
        assert_eq!(bindings[3].0, HotkeyBinding::parse("Ctrl+Alt+C").unwrap());
        assert_eq!(bindings[3].1, TrayAction::CallPets);
        assert_eq!(bindings[4].0, HotkeyBinding::parse("Ctrl+Alt+M").unwrap());
        assert_eq!(bindings[4].1, TrayAction::ToggleMenu);
    }

    #[test]
    fn custom_hotkeys_are_honoured() {
        let mut config = Config::default();
        config.hotkeys.toggle_visible = "Shift+Ctrl+H".into();
        config.hotkeys.toggle_laser = "Alt+Q".into();
        config.hotkeys.toss_ball = "Ctrl+9".into();
        let bindings = hotkey_bindings(&config);
        assert_eq!(bindings[0].0, HotkeyBinding::parse("Shift+Ctrl+H").unwrap());
        assert_eq!(bindings[1].0, HotkeyBinding::parse("Alt+Q").unwrap());
        assert_eq!(bindings[2].0, HotkeyBinding::parse("Ctrl+9").unwrap());
    }
}
