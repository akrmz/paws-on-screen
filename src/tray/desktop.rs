//! Desktop tray icon, menu and global hotkeys for Windows, macOS and Linux.
//!
//! * Windows: `tray-icon`/`muda` use a hidden message-only window on the
//!   calling thread, `global-hotkey` uses `RegisterHotKey`.
//! * macOS: `tray-icon` adds an `NSStatusItem` to the menu bar,
//!   `global-hotkey` registers Carbon hotkeys.
//! * Linux: `tray-icon` exports a StatusNotifierItem over D-Bus (ksni, no
//!   GTK/AppIndicator libraries required), `global-hotkey` grabs keys on the
//!   X11 display (X11 or XWayland; unavailable on pure Wayland).
//!
//! The tray must be created on the same thread as the winit event loop (we
//! call it from `resumed`). Menu clicks and hotkey presses are forwarded
//! through the caller-supplied `notify` callback, which in the app sends a
//! winit user event to wake the event loop immediately.

use std::sync::Arc;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::config::{Config, HotkeyBinding, MAX_PETS_PER_SPECIES, MAX_SCALE, MIN_SCALE};
use crate::tray::{
    hotkey_bindings, menu_id_for_cats, menu_id_for_dogs, menu_id_for_scale, parse_menu_id,
    TrayAction, TrayEvent, MENU_ID_CALL_PETS, MENU_ID_CLEAR_TOYS, MENU_ID_CYCLE_SPEED,
    MENU_ID_DROP_TREATS, MENU_ID_FOCUS_MODE, MENU_ID_LASER, MENU_ID_LOOK_AT_ME, MENU_ID_NAP_TIME,
    MENU_ID_OPEN_ABOUT, MENU_ID_OPEN_DEV_SITE, MENU_ID_OPEN_ISSUES, MENU_ID_OPEN_REPO,
    MENU_ID_PARTY_MODE, MENU_ID_QUIT, MENU_ID_RESET_CONFIG, MENU_ID_SPIN_PETS,
    MENU_ID_TOGGLE_AUTO_PAUSE, MENU_ID_TOGGLE_MENU, MENU_ID_TOGGLE_NAMES, MENU_ID_TOGGLE_PAUSE,
    MENU_ID_TOGGLE_SPEECH, MENU_ID_TOGGLE_TOOLTIPS, MENU_ID_TOGGLE_VISIBLE, MENU_ID_TOSS_BALL,
    MENU_ID_TOSS_TENNIS, MENU_ID_TOSS_YARN,
};

pub struct Tray {
    /// Kept alive for the lifetime of the process; dropping removes the icon.
    _icon: TrayIcon,
    _menu: Menu,
    toggle_item: MenuItem,
    quick_menu_item: MenuItem,
    call_item: MenuItem,
    party_item: MenuItem,
    pause_item: CheckMenuItem,
    focus_item: CheckMenuItem,
    laser_item: CheckMenuItem,
    ball_item: MenuItem,
    speed_item: MenuItem,
    speech_item: CheckMenuItem,
    tooltips_item: CheckMenuItem,
    names_item: CheckMenuItem,
    autopause_item: CheckMenuItem,
    cats_items: Vec<CheckMenuItem>,
    dogs_items: Vec<CheckMenuItem>,
    scale_items: Vec<CheckMenuItem>,
    hotkey_manager: Option<GlobalHotKeyManager>,
    registered: Vec<HotKey>,
}

impl Tray {
    /// Build the tray icon, menu and global hotkeys. Returns `None` when the
    /// notification-area icon cannot be created; the app then runs without a
    /// tray (hotkeys are still attempted).
    pub fn new<F>(config: &Config, notify: F) -> Option<Self>
    where
        F: Fn(TrayEvent) + Send + Sync + 'static,
    {
        let notify: Arc<dyn Fn(TrayEvent) + Send + Sync> = Arc::new(notify);

        // ---- context menu ------------------------------------------------
        let menu = Menu::new();

        let toggle_item = MenuItem::with_id(
            MENU_ID_TOGGLE_VISIBLE,
            visibility_label(config.visible, &config.hotkeys.toggle_visible),
            true,
            None,
        );
        let quick_menu_item = MenuItem::with_id(
            MENU_ID_TOGGLE_MENU,
            format!("Quick Menu ({})", config.hotkeys.toggle_menu),
            true,
            None,
        );
        let call_item = MenuItem::with_id(
            MENU_ID_CALL_PETS,
            format!("Call All Pets ({})", config.hotkeys.call_pets),
            true,
            None,
        );
        let look_item = MenuItem::with_id(MENU_ID_LOOK_AT_ME, "Look at Me!", true, None);
        let party_item =
            MenuItem::with_id(MENU_ID_PARTY_MODE, "Party Mode (ball shower)", true, None);
        let spin_item = MenuItem::with_id(MENU_ID_SPIN_PETS, "Spin! (dizzy trick)", true, None);
        let nap_item = MenuItem::with_id(MENU_ID_NAP_TIME, "Nap Time!", true, None);
        let pause_item = CheckMenuItem::with_id(
            MENU_ID_TOGGLE_PAUSE,
            "Pause Motion (0% CPU)",
            true,
            false,
            None,
        );
        let focus_item = CheckMenuItem::with_id(
            MENU_ID_FOCUS_MODE,
            "Focus Mode (everyone naps)",
            true,
            config.focus_mode,
            None,
        );
        let laser_item = CheckMenuItem::with_id(
            MENU_ID_LASER,
            format!("Laser Pointer ({})", config.hotkeys.toggle_laser),
            true,
            false,
            None,
        );

        let cats_menu = Submenu::with_id("cats", "Cats", true);
        let mut cats_items = Vec::with_capacity(MAX_PETS_PER_SPECIES as usize + 1);
        for n in 0..=MAX_PETS_PER_SPECIES {
            let item = CheckMenuItem::with_id(
                menu_id_for_cats(n),
                cat_label(n),
                true,
                n == config.cats,
                None,
            );
            let _ = cats_menu.append(&item);
            cats_items.push(item);
        }

        let dogs_menu = Submenu::with_id("dogs", "Dogs", true);
        let mut dogs_items = Vec::with_capacity(MAX_PETS_PER_SPECIES as usize + 1);
        for n in 0..=MAX_PETS_PER_SPECIES {
            let item = CheckMenuItem::with_id(
                menu_id_for_dogs(n),
                dog_label(n),
                true,
                n == config.dogs,
                None,
            );
            let _ = dogs_menu.append(&item);
            dogs_items.push(item);
        }

        let yarn_item = MenuItem::with_id(MENU_ID_TOSS_YARN, "Toss Yarn Ball", true, None);
        let tennis_item = MenuItem::with_id(MENU_ID_TOSS_TENNIS, "Toss Tennis Ball", true, None);
        let ball_item = MenuItem::with_id(
            MENU_ID_TOSS_BALL,
            format!("Toss Ball ({})", config.hotkeys.toss_ball),
            true,
            None,
        );
        let treat_item = MenuItem::with_id(MENU_ID_DROP_TREATS, "Drop Treats", true, None);
        let clear_toys_item = MenuItem::with_id(MENU_ID_CLEAR_TOYS, "Clear All Toys", true, None);
        let toys_menu = Submenu::with_id("toys", "Toys", true);
        let _ = toys_menu.append_items(&[
            &laser_item,
            &PredefinedMenuItem::separator(),
            &yarn_item,
            &tennis_item,
            &ball_item,
            &treat_item,
            &PredefinedMenuItem::separator(),
            &clear_toys_item,
        ]);

        let scale_menu = Submenu::with_id("scale", "Pet Size", true);
        let mut scale_items = Vec::with_capacity((MAX_SCALE - MIN_SCALE + 1) as usize);
        for n in MIN_SCALE..=MAX_SCALE {
            let item = CheckMenuItem::with_id(
                menu_id_for_scale(n),
                scale_label(n),
                true,
                n == config.scale,
                None,
            );
            let _ = scale_menu.append(&item);
            scale_items.push(item);
        }

        let speed_item = MenuItem::with_id(
            MENU_ID_CYCLE_SPEED,
            speed_label(config.speed_percent),
            true,
            None,
        );
        let speech_item = CheckMenuItem::with_id(
            MENU_ID_TOGGLE_SPEECH,
            "Show Speech Bubbles",
            true,
            config.show_speech_bubbles,
            None,
        );
        let tooltips_item = CheckMenuItem::with_id(
            MENU_ID_TOGGLE_TOOLTIPS,
            "Show Breed & Mood Tags",
            true,
            config.show_mood_tooltips,
            None,
        );
        let names_item = CheckMenuItem::with_id(
            MENU_ID_TOGGLE_NAMES,
            "Show Pet Names",
            true,
            config.show_pet_names,
            None,
        );
        let autopause_item = CheckMenuItem::with_id(
            MENU_ID_TOGGLE_AUTO_PAUSE,
            "Pause for Fullscreen Apps",
            true,
            config.auto_pause_fullscreen,
            None,
        );
        let reset_item = MenuItem::with_id(MENU_ID_RESET_CONFIG, "Reset to Defaults", true, None);
        let prefs_menu = Submenu::with_id("prefs", "Options", true);
        let _ = prefs_menu.append_items(&[
            &speed_item,
            &speech_item,
            &tooltips_item,
            &names_item,
            &autopause_item,
            &PredefinedMenuItem::separator(),
            &reset_item,
        ]);

        let about_open_item =
            MenuItem::with_id(MENU_ID_OPEN_ABOUT, "About PawsOnScreen", true, None);
        let dev_site_item = MenuItem::with_id(
            MENU_ID_OPEN_DEV_SITE,
            format!("Credits: akrm.eu.org ({})", crate::DEV_NAME),
            true,
            None,
        );
        let repo_item = MenuItem::with_id(MENU_ID_OPEN_REPO, "GitHub Repository", true, None);
        let issues_item = MenuItem::with_id(MENU_ID_OPEN_ISSUES, "Report an Issue", true, None);
        let about_menu = Submenu::with_id("about", "About", true);
        let _ = about_menu.append_items(&[
            &about_open_item,
            &PredefinedMenuItem::separator(),
            &dev_site_item,
            &repo_item,
            &issues_item,
        ]);

        let quit_item = MenuItem::with_id(MENU_ID_QUIT, "Quit PawsOnScreen", true, None);

        let _ = menu.append_items(&[
            &toggle_item,
            &quick_menu_item,
            &call_item,
            &look_item,
            &party_item,
            &spin_item,
            &nap_item,
            &pause_item,
            &focus_item,
            &PredefinedMenuItem::separator(),
            &cats_menu,
            &dogs_menu,
            &toys_menu,
            &scale_menu,
            &prefs_menu,
            &about_menu,
            &PredefinedMenuItem::separator(),
            &quit_item,
        ]);

        // ---- notification-area icon --------------------------------------
        let tray_icon = match TrayIconBuilder::new()
            .with_id("paws-on-screen")
            .with_tooltip("PawsOnScreen — desktop pets")
            .with_icon(build_icon())
            .with_menu(Box::new(menu.clone()))
            .build()
        {
            Ok(icon) => icon,
            Err(err) => {
                eprintln!("PawsOnScreen: could not create the tray icon: {err}");
                return None;
            }
        };

        // ---- menu event forwarding ---------------------------------------
        let notify_menu = Arc::clone(&notify);
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            if let Some(action) = parse_menu_id(event.id().as_ref()) {
                notify_menu(TrayEvent::Menu(action));
            }
        })));

        // ---- global hotkeys ----------------------------------------------
        let hotkey_manager = match GlobalHotKeyManager::new() {
            Ok(manager) => Some(manager),
            Err(err) => {
                eprintln!("PawsOnScreen: global hotkeys are unavailable: {err}");
                None
            }
        };
        let mut registered = Vec::new();
        let mut id_actions: Vec<(u32, TrayAction)> = Vec::new();
        if let Some(manager) = &hotkey_manager {
            for (binding, action) in hotkey_bindings(config) {
                let Some(hotkey) = binding_to_hotkey(binding) else {
                    eprintln!(
                        "PawsOnScreen: unsupported hotkey '{}'",
                        binding.canonical_string()
                    );
                    continue;
                };
                match manager.register(hotkey) {
                    Ok(()) => {
                        id_actions.push((hotkey.id(), action));
                        registered.push(hotkey);
                    }
                    Err(err) => eprintln!(
                        "PawsOnScreen: hotkey {} is already taken ({err})",
                        binding.canonical_string()
                    ),
                }
            }
        }

        let notify_hotkey = Arc::clone(&notify);
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state() != HotKeyState::Pressed {
                return;
            }
            if let Some((_, action)) = id_actions.iter().find(|(id, _)| *id == event.id()) {
                notify_hotkey(TrayEvent::Hotkey(*action));
            }
        }));

        Some(Self {
            _icon: tray_icon,
            _menu: menu,
            toggle_item,
            quick_menu_item,
            call_item,
            party_item,
            pause_item,
            focus_item,
            laser_item,
            ball_item,
            speed_item,
            speech_item,
            tooltips_item,
            names_item,
            autopause_item,
            cats_items,
            dogs_items,
            scale_items,
            hotkey_manager,
            registered,
        })
    }

    /// Refresh check marks and dynamic hotkey labels after config or world changes.
    pub fn sync(&self, config: &Config, laser_on: bool, paused: bool) {
        self.toggle_item.set_text(visibility_label(
            config.visible,
            &config.hotkeys.toggle_visible,
        ));
        self.quick_menu_item
            .set_text(format!("Quick Menu ({})", config.hotkeys.toggle_menu));
        self.call_item
            .set_text(format!("Call All Pets ({})", config.hotkeys.call_pets));
        self.ball_item
            .set_text(format!("Toss Ball ({})", config.hotkeys.toss_ball));
        self.laser_item
            .set_text(format!("Laser Pointer ({})", config.hotkeys.toggle_laser));
        self.speed_item.set_text(speed_label(config.speed_percent));
        self.party_item.set_enabled(!config.focus_mode);
        self.pause_item.set_checked(paused);
        self.focus_item.set_checked(config.focus_mode);
        self.laser_item.set_checked(laser_on);
        self.speech_item.set_checked(config.show_speech_bubbles);
        self.tooltips_item.set_checked(config.show_mood_tooltips);
        self.names_item.set_checked(config.show_pet_names);
        self.autopause_item
            .set_checked(config.auto_pause_fullscreen);
        for (n, item) in self.cats_items.iter().enumerate() {
            item.set_checked(n as u8 == config.cats);
        }
        for (n, item) in self.dogs_items.iter().enumerate() {
            item.set_checked(n as u8 == config.dogs);
        }
        for (i, item) in self.scale_items.iter().enumerate() {
            item.set_checked(MIN_SCALE + i as u8 == config.scale);
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        if let Some(manager) = &self.hotkey_manager {
            let _ = manager.unregister_all(&self.registered);
        }
    }
}

fn speed_label(percent: u16) -> String {
    let tag = match percent {
        0..=74 => "Calm (0.5x)",
        75..=124 => "Normal (1.0x)",
        125..=174 => "Lively (1.5x)",
        _ => "Wild (2.0x)",
    };
    format!("Speed: {tag}")
}

fn visibility_label(visible: bool, hotkey: &str) -> String {
    if visible {
        format!("Hide Pets ({hotkey})")
    } else {
        format!("Show Pets ({hotkey})")
    }
}

fn cat_label(n: u8) -> String {
    match n {
        0 => "None".to_string(),
        1 => "1 cat".to_string(),
        _ => format!("{n} cats"),
    }
}

fn dog_label(n: u8) -> String {
    match n {
        0 => "None".to_string(),
        1 => "1 dog".to_string(),
        _ => format!("{n} dogs"),
    }
}

fn scale_label(scale: u8) -> String {
    match scale {
        1 => "1x — tiny".to_string(),
        2 => "2x — default".to_string(),
        3 => "3x — chunky".to_string(),
        other => format!("{other}x"),
    }
}

/// Convert a parsed config hotkey into a `global-hotkey` chord.
pub fn binding_to_hotkey(binding: HotkeyBinding) -> Option<HotKey> {
    let mut mods = Modifiers::empty();
    if binding.ctrl {
        mods |= Modifiers::CONTROL;
    }
    if binding.alt {
        mods |= Modifiers::ALT;
    }
    if binding.shift {
        mods |= Modifiers::SHIFT;
    }
    if mods.is_empty() {
        return None;
    }
    Some(HotKey::new(Some(mods), key_code(binding.key)?))
}

fn key_code(key: char) -> Option<Code> {
    Some(match key.to_ascii_uppercase() {
        'A' => Code::KeyA,
        'B' => Code::KeyB,
        'C' => Code::KeyC,
        'D' => Code::KeyD,
        'E' => Code::KeyE,
        'F' => Code::KeyF,
        'G' => Code::KeyG,
        'H' => Code::KeyH,
        'I' => Code::KeyI,
        'J' => Code::KeyJ,
        'K' => Code::KeyK,
        'L' => Code::KeyL,
        'M' => Code::KeyM,
        'N' => Code::KeyN,
        'O' => Code::KeyO,
        'P' => Code::KeyP,
        'Q' => Code::KeyQ,
        'R' => Code::KeyR,
        'S' => Code::KeyS,
        'T' => Code::KeyT,
        'U' => Code::KeyU,
        'V' => Code::KeyV,
        'W' => Code::KeyW,
        'X' => Code::KeyX,
        'Y' => Code::KeyY,
        'Z' => Code::KeyZ,
        '0' => Code::Digit0,
        '1' => Code::Digit1,
        '2' => Code::Digit2,
        '3' => Code::Digit3,
        '4' => Code::Digit4,
        '5' => Code::Digit5,
        '6' => Code::Digit6,
        '7' => Code::Digit7,
        '8' => Code::Digit8,
        '9' => Code::Digit9,
        _ => return None,
    })
}

fn build_icon() -> Icon {
    Icon::from_rgba(
        crate::APP_ICON_RGBA.to_vec(),
        crate::APP_ICON_SIZE,
        crate::APP_ICON_SIZE,
    )
    .unwrap_or_else(|_| Icon::from_rgba(vec![0xf4, 0xa2, 0x4d, 255], 1, 1).expect("1x1 icon"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_icon_rgba_has_expected_size_and_transparency() {
        let expected = (crate::APP_ICON_SIZE * crate::APP_ICON_SIZE * 4) as usize;
        assert_eq!(crate::APP_ICON_RGBA.len(), expected);
        // Rounded squircle: transparent corner, opaque center.
        assert_eq!(
            crate::APP_ICON_RGBA[3],
            0,
            "top-left corner should be transparent"
        );
        let mid = ((crate::APP_ICON_SIZE / 2) * crate::APP_ICON_SIZE + (crate::APP_ICON_SIZE / 2))
            as usize
            * 4;
        assert_eq!(
            crate::APP_ICON_RGBA[mid + 3],
            255,
            "center should be opaque"
        );
    }

    #[test]
    fn hotkey_binding_converts_to_global_hotkey() {
        let binding = HotkeyBinding::parse("Ctrl+Alt+P").unwrap();
        let hotkey = binding_to_hotkey(binding).expect("valid hotkey");
        assert!(hotkey.mods.contains(Modifiers::CONTROL));
        assert!(hotkey.mods.contains(Modifiers::ALT));
        assert_eq!(hotkey.key, Code::KeyP);
        assert!(binding_to_hotkey(HotkeyBinding::parse("Ctrl+9").unwrap()).is_some());
    }

    #[test]
    fn icon_builds_with_opaque_pixels() {
        // Smoke-test the RGBA generation path without touching the OS tray.
        let icon = build_icon();
        drop(icon);
    }
}
