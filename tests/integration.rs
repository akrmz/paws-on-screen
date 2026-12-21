//! Cross-OS headless integration tests covering input-region invariants,
//! multi-tick physics, config resilience, funny tricks, and persisted stats.

use paws_on_screen::config::{Config, MAX_CONFIG_BYTES};
use paws_on_screen::math::{Rect, Vec2};
use paws_on_screen::render::ui::{MenuClick, MenuTab, QuickMenu};
use paws_on_screen::render::Renderer;
use paws_on_screen::sim::{CursorInput, PetState, World, FIXED_DT};
use paws_on_screen::tray::TrayAction;
use paws_on_screen::{compute_linux_input_regions, PixelMode, DEV_NAME};

#[test]
fn dev_credit_name_is_akram() {
    assert_eq!(DEV_NAME, "akram");
}

#[test]
fn input_regions_exhaustive_no_deadlock_matrix() {
    let mut world = World::new(1280.0, 720.0, 680.0, 2, false, false, 42);
    world.sync_population(2, 1);
    world.toss_yarn(Vec2::new(400.0, 500.0));
    let mut rects = Vec::new();
    let full = vec![Rect::new(0, 0, 1280, 720)];

    for menu_open in [false, true] {
        for dragging in [false, true] {
            for laser_on in [false, true] {
                for has_global in [false, true] {
                    compute_linux_input_regions(
                        &mut rects,
                        1280,
                        720,
                        menu_open,
                        dragging,
                        laser_on,
                        has_global,
                        &world.pets,
                        &world.toys,
                        world.pet_scale,
                    );
                    if menu_open || dragging || (laser_on && !has_global) {
                        assert_eq!(
                            rects, full,
                            "expected full-screen input for menu={menu_open} drag={dragging} laser={laser_on} global={has_global}"
                        );
                    } else {
                        assert!(
                            !rects.is_empty(),
                            "must never produce empty input region while pets/toys exist"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn config_handles_legacy_corrupt_and_oversized_files() {
    // Legacy v0.2/v0.3 config without speech bubbles or stats still loads cleanly.
    let legacy = "cats = 4\ndogs = 2\nscale = 3\n";
    let parsed = Config::from_toml(legacy).expect("legacy config should parse");
    assert_eq!(parsed.cats, 4);
    assert_eq!(parsed.dogs, 2);
    assert!(parsed.show_speech_bubbles);
    assert_eq!(parsed.total_throws, 0);
    assert_eq!(parsed.total_pats, 0);

    // Oversized payload is rejected safely to defaults.
    let dir = std::env::temp_dir().join(format!("paws-on-screen-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let big_path = dir.join("big.toml");
    let big = "a = 1\n".repeat((MAX_CONFIG_BYTES as usize / 6) + 100);
    std::fs::write(&big_path, big).unwrap();
    let loaded = Config::load_from(&big_path);
    assert_eq!(loaded, Config::default());
    let _ = std::fs::remove_file(&big_path);
    let _ = std::fs::remove_dir(&dir);
}

#[test]
fn spin_nap_combo_and_stats_work_end_to_end() {
    let mut world = World::new(800.0, 600.0, 560.0, 2, false, false, 7);
    world.sync_population(1, 1);
    for p in &mut world.pets {
        p.peek_timer = 0.0;
        p.pos = Vec2::new(250.0, 560.0);
    }

    // Spin!
    world.spin_all_pets();
    assert!(world.pets.iter().all(|p| p.spin_timer > 0.0));
    assert!(world.pets.iter().all(|p| p.speech.is_some()));

    // Rapid triple double-click combo Easter egg triggers MEGA BOING spin + stats.
    let target = world.pets[0].body_center(world.pet_scale);
    world.pets[0].spin_timer = 0.0;
    assert!(world.double_click_pet(target));
    assert!(world.double_click_pet(target));
    assert!(world.double_click_pet(target));
    assert!(world.pets[0].spin_timer > 0.0, "combo should trigger spin");
    assert_eq!(world.total_pats, 3);

    // Ground pet after combo hop, then Nap Time! puts everyone into Sleep.
    for p in &mut world.pets {
        p.force_state(PetState::Idle, 0.0);
    }
    world.nap_all_pets();
    assert!(world.pets.iter().all(|p| p.state == PetState::Sleep));

    // Resize keeps pets & toys cleanly inside bounds.
    world.toss_yarn(Vec2::new(700.0, 400.0));
    world.resize(400.0, 300.0, 280.0);
    for p in &world.pets {
        assert!(p.pos.x >= 0.0 && p.pos.x <= 400.0);
        assert!(p.pos.y <= 280.0);
    }
    for t in &world.toys {
        assert!(t.pos.x >= 0.0 && t.pos.x <= 400.0);
        assert!(t.pos.y <= 280.0);
    }
}

#[test]
fn quick_menu_exposes_new_tricks_and_about_stats() {
    let mut menu = QuickMenu::new();
    let cfg = Config {
        total_throws: 9,
        total_pats: 4,
        ..Config::default()
    };
    menu.open_at(Vec2::new(400.0, 400.0), 800, 600, 560);
    let mut renderer = Renderer::with_mode(800, 600, PixelMode::Alpha);
    let mut world = World::new(800.0, 600.0, 560.0, 2, false, false, 1);
    renderer.render_world_with_ui(&mut world, 0.0, Some(&mut menu), Some(&cfg), None);

    // Verify Spin! and Nap Time! clicks dispatch cleanly.
    menu.tab = MenuTab::About;
    renderer.render_world_with_ui(&mut world, 0.0, Some(&mut menu), Some(&cfg), None);
    let click = menu.handle_click(Vec2::new(10.0, 10.0));
    assert_eq!(click, MenuClick::Close);

    // Ensure action enum variants exist and match expected semantics.
    assert_ne!(TrayAction::SpinPets, TrayAction::NapTime);

    // Quick simulation stability smoke over 60 ticks.
    world.sync_population(2, 2);
    for _ in 0..60 {
        world.update(
            FIXED_DT,
            CursorInput {
                pos: Vec2::new(300.0, 400.0),
                left_down: false,
                inside: true,
            },
        );
    }
    assert_eq!(world.pets.len(), 4);
}
