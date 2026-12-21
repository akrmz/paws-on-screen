//! Comprehensive behavioral tests exercising pure-Rust simulation, rendering,
//! UI, font, config, math, and tray logic to verify edge cases and maximize
//! real code coverage.

use paws_on_screen::config::{Config, HotkeyBinding, HotkeyConfig, SPEED_PRESETS};
use paws_on_screen::math::{Rect, Rng, Vec2};
use paws_on_screen::platform::{CursorSample, ScreenMetrics, WindowRect};
use paws_on_screen::render::canvas::Canvas;
use paws_on_screen::render::{font, merge_damage, sprites, ui, Renderer, MAX_PARTICLES};
use paws_on_screen::sim::critter::{Critter, CritterKind};
use paws_on_screen::sim::pet::{
    default_pet_name, random_quip, Emote, Personality, Pet, PetState, Species, SpeechContext,
    Surface,
};
use paws_on_screen::sim::toy::{Toy, ToyKind};
use paws_on_screen::sim::{CursorInput, Perch, World, FIXED_DT};
use paws_on_screen::tray::{
    hotkey_bindings, menu_id_for_cats, menu_id_for_dogs, menu_id_for_scale, parse_menu_id,
    TrayAction,
};
use paws_on_screen::{PixelMode, TRANSPARENT_KEY_RGB};

#[test]
fn math_vec2_rect_rng_edge_cases() {
    let mut a = Vec2::new(3.0, 4.0);
    assert_eq!(a.length(), 5.0);
    assert_eq!(a.length_sq(), 25.0);
    a += Vec2::new(1.0, 2.0);
    a -= Vec2::new(1.0, 2.0);
    assert_eq!(-a, Vec2::new(-3.0, -4.0));
    assert_eq!((a * 2.0) / 2.0, a);
    assert_eq!(
        Vec2::ZERO.normalized_or(Vec2::new(1.0, 0.0)),
        Vec2::new(1.0, 0.0)
    );
    assert!((Vec2::new(3.0, 4.0).normalized_or(Vec2::ZERO).length() - 1.0).abs() < 1e-4);
    assert!((Vec2::new(100.0, 0.0).clamp_length(10.0).length() - 10.0).abs() < 1e-4);
    assert_eq!(Vec2::new(1.0, 0.0).clamp_length(10.0), Vec2::new(1.0, 0.0));
    assert_eq!(
        Vec2::new(0.0, 0.0).lerp(Vec2::new(10.0, 20.0), 0.5),
        Vec2::new(5.0, 10.0)
    );

    let empty = Rect::new(0, 0, 0, 5);
    assert!(empty.is_empty());
    let r = Rect::from_center(Vec2::new(50.0, 50.0), 20, 10);
    assert_eq!(r.x, 40);
    assert_eq!(r.y, 45);
    assert_eq!(r.right(), 60);
    assert_eq!(r.bottom(), 55);
    assert!(r.contains_rect(&Rect::new(42, 46, 5, 5)));
    assert!(!r.contains_rect(&Rect::new(0, 0, 5, 5)));
    assert_eq!(empty.union(&r), r);
    assert_eq!(r.union(&empty), r);
    assert!(r.inflate(2, 2).intersects(&Rect::new(59, 54, 4, 4)));
    assert_eq!(Rect::new(200, 200, 10, 10).clamp_to_screen(100, 100), None);
    assert_eq!(
        Rect::new(-5, -5, 20, 20).clamp_to_screen(100, 100),
        Some(Rect::new(0, 0, 15, 15))
    );

    let mut rng = Rng::new(0);
    assert!(rng.chance(1.0));
    assert!(!rng.chance(0.0));
    assert_eq!(rng.index(1), 0);
    assert_eq!(rng.range(7.0, 3.0), 7.0);
    assert_eq!(rng.range_i32(5, 2), 5);
    let s = rng.sign();
    assert!(s == 1.0 || s == -1.0);
    for _ in 0..20 {
        let v = rng.range(5.0, 10.0);
        assert!((5.0..=10.0).contains(&v));
        let iv = rng.range_i32(1, 3);
        assert!((1..=3).contains(&iv));
    }
}

#[test]
fn config_hotkey_and_platform_helpers() {
    let mut cfg = Config {
        hotkeys: HotkeyConfig {
            toggle_visible: "bad".into(),
            toggle_laser: "bad".into(),
            toss_ball: "bad".into(),
            call_pets: "bad".into(),
            toggle_menu: "bad".into(),
        },
        ..Config::default()
    };
    cfg.validate();
    assert_eq!(
        cfg.hotkeys.binding_toggle_visible().canonical_string(),
        "Ctrl+Alt+P"
    );
    assert_eq!(
        cfg.hotkeys.binding_toggle_laser().canonical_string(),
        "Ctrl+Alt+L"
    );
    assert_eq!(
        cfg.hotkeys.binding_toss_ball().canonical_string(),
        "Ctrl+Alt+B"
    );
    assert_eq!(
        cfg.hotkeys.binding_call_pets().canonical_string(),
        "Ctrl+Alt+C"
    );
    assert_eq!(
        cfg.hotkeys.binding_toggle_menu().canonical_string(),
        "Ctrl+Alt+M"
    );
    assert!((cfg.speed_factor() - 1.0).abs() < 1e-4);

    // Cycle through all speed presets and wrap back to the first.
    let mut p = SPEED_PRESETS[0];
    for _ in 0..SPEED_PRESETS.len() {
        cfg.speed_percent = p;
        p = cfg.next_speed_preset();
    }
    assert_eq!(p, SPEED_PRESETS[0]);

    // Parse & canonicalize hotkey edge cases.
    let b = HotkeyBinding::parse("Ctrl + Shift + Alt + Win + k").unwrap();
    assert_eq!(b.canonical_string(), "Ctrl+Alt+Shift+K");
    assert_eq!(HotkeyBinding::parse("Ctrl+A+B"), None);
    assert_eq!(HotkeyBinding::parse("Ctrl+@"), None);
    assert_eq!(HotkeyBinding::parse(""), None);

    // Save + load round-trip on disk + non-regular directory rejection.
    let dir = std::env::temp_dir().join(format!("paws-cov-cfg-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("config.toml");
    cfg.total_throws = 15;
    cfg.total_pats = 22;
    cfg.save_to(&path).expect("save_to");
    let loaded = Config::load_from(&path);
    assert_eq!(loaded.total_throws, 15);
    assert_eq!(loaded.total_pats, 22);
    assert_eq!(Config::load_from(&dir), Config::default());
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir(&dir);

    // Platform value types.
    let m = ScreenMetrics::from_rects((10, 20, 810, 620), (10, 20, 810, 580));
    assert_eq!(m.center(), (400, 300));
    let wr = WindowRect {
        hwnd: 1,
        x: 10,
        y: 20,
        width: 100,
        height: 50,
    };
    assert_eq!(wr.right(), 110);
    assert_eq!(wr.bottom(), 70);
    assert!(!CursorSample::none().inside);

    // Tray helpers.
    assert_eq!(
        parse_menu_id(&menu_id_for_cats(3)),
        Some(TrayAction::SetCats(3))
    );
    assert_eq!(
        parse_menu_id(&menu_id_for_dogs(2)),
        Some(TrayAction::SetDogs(2))
    );
    assert_eq!(
        parse_menu_id(&menu_id_for_scale(2)),
        Some(TrayAction::SetScale(2))
    );
    assert_eq!(hotkey_bindings(&cfg).len(), 5);
}

#[test]
fn pet_critter_and_toy_apis_and_all_speech_contexts() {
    let mut rng = Rng::new(123);
    for species in [Species::Cat, Species::Dog] {
        assert_eq!(species.is_cat(), matches!(species, Species::Cat));
        assert_eq!(species.is_dog(), matches!(species, Species::Dog));
        for b in 0..species.breed_count() {
            assert!(!species.breed_name(b).is_empty());
        }
        assert!(!default_pet_name(species, 0).is_empty());
        assert!(species.body_height() > 0.0 && species.mouth_x() > 0.0 && species.mouth_y() > 0.0);
        for ctx in [
            SpeechContext::LookAtMe,
            SpeechContext::Petted,
            SpeechContext::PickedUp,
            SpeechContext::Landed,
            SpeechContext::BallHeld,
            SpeechContext::BallGone,
            SpeechContext::BallPlay,
            SpeechContext::TreatYum,
            SpeechContext::WakeUp,
            SpeechContext::Party,
            SpeechContext::IdleChat,
            SpeechContext::Bonked,
            SpeechContext::Spin,
            SpeechContext::Nap,
            SpeechContext::Combo,
            SpeechContext::Yoink,
            SpeechContext::Pout,
            SpeechContext::Swat,
            SpeechContext::Sneak,
            SpeechContext::Night,
            SpeechContext::Morning,
            SpeechContext::Faceplant,
        ] {
            assert!(!random_quip(species, ctx, &mut rng).is_empty());
        }
    }

    let mut pet = Pet::new(
        1,
        Species::Cat,
        0,
        Vec2::new(100.0, 400.0),
        1,
        Personality::random(Species::Cat, &mut rng),
    );
    pet.set_facing_from_dx(-5.0);
    assert_eq!(pet.facing, -1);
    pet.set_facing_from_dx(5.0);
    assert_eq!(pet.facing, 1);
    pet.force_state(PetState::Sleep, 3.0);
    assert!(pet.state.is_sleeping());
    pet.force_state(PetState::Jump, 0.5);
    assert!(pet.is_airborne());
    assert!(PetState::Idle.is_calm());
    pet.say("Hi!", 1.0);
    pet.clear_speech();
    assert!(pet.speech.is_none());

    // Critters: wall bounces, prediction, hit radius, catchable flags.
    for kind in [
        CritterKind::Fly,
        CritterKind::Butterfly,
        CritterKind::Firefly,
    ] {
        assert!(kind.hit_radius() > 0.0);
        assert_eq!(kind.is_catchable(), kind == CritterKind::Fly);
        let mut c = Critter::new(
            1,
            kind,
            Vec2::new(5.0, 10.0),
            Vec2::new(300.0, 300.0),
            &mut rng,
        );
        c.vel = Vec2::new(-200.0, -200.0);
        let _ = c.predicted_pos(0.1);
        assert!(c.update(0.2, Vec2::new(300.0, 300.0)));
        c.pos = Vec2::new(295.0, 298.0);
        c.vel = Vec2::new(200.0, 200.0);
        assert!(c.update(0.2, Vec2::new(300.0, 300.0)));
    }

    // Toys: side walls, ceiling, rolling settle, hit_rect.
    let mut yarn = Toy::new_ball(
        1,
        ToyKind::Yarn,
        Vec2::new(2.0, 10.0),
        Vec2::new(-300.0, -400.0),
        2,
    );
    assert!(yarn.kind.is_yarn() && !yarn.kind.is_tennis());
    let step = yarn.update(0.05, 400.0, 300.0);
    assert!(step.bounced);
    yarn.pos = Vec2::new(399.0, 20.0);
    yarn.vel = Vec2::new(300.0, 0.0);
    assert!(yarn.update(0.05, 400.0, 300.0).bounced);
    assert!(!yarn.hit_rect(2).is_empty());
    let mut tennis = Toy::new_ball(
        2,
        ToyKind::Tennis,
        Vec2::new(100.0, 290.0),
        Vec2::new(2.0, 0.0),
        2,
    );
    assert!(tennis.kind.is_tennis());
    tennis.impulse(Vec2::new(50.0, -50.0));
    tennis.held_by = Some(9);
    let before = tennis.vel;
    tennis.impulse(Vec2::new(100.0, 0.0));
    assert_eq!(tennis.vel, before);
}

#[test]
fn world_long_run_covers_social_perches_bonks_stealing_and_moods() {
    let mut world = World::new(900.0, 600.0, 560.0, 2, false, true, 4242);
    world.sync_population(4, 3);
    world.set_perches(vec![
        Perch {
            hwnd: 1,
            x0: 80.0,
            x1: 380.0,
            y: 280.0,
        },
        Perch {
            hwnd: 2,
            x0: 460.0,
            x1: 820.0,
            y: 340.0,
        },
        Perch {
            hwnd: 3,
            x0: 10.0,
            x1: 20.0,
            y: 200.0,
        }, // filtered out (too narrow)
    ]);
    assert_eq!(world.perches.len(), 2);

    // Put one cat on a perch, toss lots of balls (triggers trim_balls + race/YOINK) and treats.
    world.pets[0].peek_timer = 0.0;
    world.pets[0].surface = Surface::Perch(1);
    world.pets[0].pos = Vec2::new(220.0, 280.0);
    for i in 0..8 {
        world.toss_ball_auto(Vec2::new(150.0 + i as f32 * 80.0, 420.0));
    }
    world.drop_treats(Vec2::new(450.0, 420.0));
    world.drop_treats(Vec2::new(500.0, 420.0));

    // Exercise fast ball bonking a pet.
    world.toys[0].pos = world.pets[1].body_center(2);
    world.toys[0].vel = Vec2::new(420.0, 0.0);

    // Late-night & morning hours for time-of-day quips.
    for hour in [2u8, 8u8, 14u8] {
        world.hour = hour;
        for step in 0..150 {
            let x = 200.0 + (step as f32 * 5.0) % 500.0;
            world.update(
                FIXED_DT,
                CursorInput {
                    pos: Vec2::new(x, 420.0),
                    left_down: false,
                    inside: true,
                },
            );
        }
    }

    // Wake a sleeping pet with a fast cursor swipe.
    world.pets[0].force_state(PetState::Sleep, 10.0);
    world.pets[0].pos = Vec2::new(300.0, 560.0);
    world.pets[0].surface = Surface::Floor;
    world.update(
        FIXED_DT,
        CursorInput {
            pos: Vec2::new(280.0, 540.0),
            left_down: false,
            inside: true,
        },
    );
    world.update(
        FIXED_DT,
        CursorInput {
            pos: Vec2::new(310.0, 540.0),
            left_down: false,
            inside: true,
        },
    );

    // Snatch a ball out of a dog's mouth!
    let dog_idx = world.pets.iter().position(|p| p.species.is_dog()).unwrap();
    let dog_id = world.pets[dog_idx].id;
    world.toss_tennis(Vec2::new(400.0, 500.0));
    let tid = world.toys.last().unwrap().id;
    world.toys.last_mut().unwrap().held_by = Some(dog_id);
    world.toys.last_mut().unwrap().pos = world.pets[dog_idx].body_center(2);
    world.pets[dog_idx].carried_toy = Some(tid);
    let snatch_pos = world.toys.last().unwrap().pos;
    world.update(
        FIXED_DT,
        CursorInput {
            pos: snatch_pos,
            left_down: false,
            inside: true,
        },
    );
    world.update(
        FIXED_DT,
        CursorInput {
            pos: snatch_pos,
            left_down: true,
            inside: true,
        },
    );
    world.cancel_drag();

    // Remove a held toy and a loose toy, miss removal, then clear remaining toys.
    world.toss_yarn(Vec2::new(120.0, 480.0));
    let loose_pos = world.toys.last().unwrap().pos;
    assert!(world.remove_toy_at(loose_pos));
    assert!(!world.remove_toy_at(Vec2::new(1.0, 1.0)));
    world.toss_tennis(Vec2::new(350.0, 500.0));
    let held_id = world.toys.last().unwrap().id;
    world.toys.last_mut().unwrap().held_by = Some(dog_id);
    world.toys.last_mut().unwrap().pos = Vec2::new(350.0, 500.0);
    world.pets[dog_idx].carried_toy = Some(held_id);
    assert!(world.remove_toy_at(Vec2::new(350.0, 500.0)));
    assert!(world.pets[dog_idx].carried_toy.is_none());

    // Tricks, focus toggle, pointer capture, quiet check, scale, resize.
    world.spin_all_pets();
    assert!(world.pets.iter().any(|p| p.spin_timer > 0.0));
    world.nap_all_pets();
    assert!(world.sleeping_pet_count() > 0);
    world.trigger_party();
    world.call_pets_to(Vec2::new(400.0, 520.0));
    world.look_at_me(Vec2::new(400.0, 480.0));
    world.set_scale(3);
    assert_eq!(world.pet_scale, 3);
    world.resize(640.0, 480.0, 440.0);
    assert!(!world.is_quiet());
    let _ = world.wants_pointer_capture(world.pets[0].body_center(3));
    assert!(world.clear_toys() > 0);

    // Check cats-only / dogs-only toss_ball_auto, drop_treats, toggle_laser.
    let mut cats_only = World::new(640.0, 480.0, 450.0, 2, false, false, 1);
    cats_only.sync_population(1, 0);
    cats_only.toss_ball_auto(Vec2::new(300.0, 300.0));
    cats_only.drop_treats(Vec2::new(300.0, 300.0));
    cats_only.toggle_laser();
    assert!(cats_only.laser_on);
    cats_only.toggle_laser();
    assert!(!cats_only.laser_on);
    cats_only.set_focus_mode(true);
    assert!(cats_only.focus_mode);
    cats_only.set_focus_mode(false);
    assert!(!cats_only.focus_mode);

    let mut dogs_only = World::new(640.0, 480.0, 450.0, 2, false, false, 2);
    dogs_only.sync_population(0, 1);
    dogs_only.toss_ball_auto(Vec2::new(300.0, 300.0));
    dogs_only.drop_treats(Vec2::new(300.0, 300.0));
    dogs_only.set_laser(true);
    dogs_only.set_laser(false);
    dogs_only.reset_cursor();
    let mut evs = Vec::new();
    dogs_only.drain_events_into(&mut evs);

    // Exercise pet_mood_label for every state & Perch.
    for state in PetState::ALL {
        let mut p = world.pets[0].clone();
        p.look_at_me_timer = 0.0;
        p.state = state;
        p.surface = Surface::Floor;
        assert!(!World::pet_mood_label(&p).is_empty());
        p.surface = Surface::Perch(1);
        assert!(!World::pet_mood_label(&p).is_empty());
    }
    let _ = world.drain_events();
    assert!(!world.pets.is_empty());
}

#[test]
fn canvas_clipping_and_damage_merge_paths() {
    let lookup = paws_on_screen::render::canvas::lookup_from(|ch| match ch {
        b'o' => Some(0x0011_1111),
        b'x' => Some(0x00AA_5522),
        _ => None,
    });
    let small_pat = [".o.", "oxo", ".o."];
    // Pattern larger than 32x32 exercises the fallback non-stack-mask path in blit_outlined.
    let big_row = "x".repeat(34);
    let big_pat: Vec<&str> = (0..34).map(|_| big_row.as_str()).collect();

    for mode in [PixelMode::ColorKey, PixelMode::Alpha] {
        let mut px = vec![mode.clear_pixel(); 160 * 120];
        let mut c = Canvas::with_mode(&mut px, 160, 120, mode);
        let red = c.encode(0xFF0000);
        let green = c.encode(0x00FF00);
        let blue = c.encode(0x0000FF);
        let orange = c.encode(0xE8933A);
        let white = c.encode(0xFFFFFF);

        c.fill(mode.clear_pixel());
        c.stroke_rect(Rect::new(0, 0, 0, 0), red); // empty early return
        c.stroke_rect(Rect::new(2, 2, 1, 1), red);
        c.stroke_rect(Rect::new(5, 5, 2, 2), green);
        c.stroke_rect(Rect::new(10, 10, 20, 15), blue);
        c.fill_rect_alpha(Rect::new(30, 10, 10, 10), 0x112233, 0);
        c.fill_rect_alpha(Rect::new(30, 25, 10, 10), 0x112233, 128);
        c.fill_rect_alpha(Rect::new(30, 40, 10, 10), 0x112233, 255);
        c.fill_circle(80.0, 60.0, 0.0, orange); // early return
        c.fill_circle(80.0, 60.0, 8.0, orange);
        c.fill_circle(158.0, 2.0, 6.0, orange); // clipped circle
        c.put_pixel(-5, -5, white);
        c.hline(0, 10, -1, white); // clipped hline
        c.hline(20, 10, 5, white); // empty hline

        // blit_indexed: empty, offscreen, unclipped 1x/2x, clipped negative/right-edge, flipped.
        c.blit_indexed(&[], &lookup, 0, 0, 1, false);
        c.blit_indexed(&small_pat, &lookup, -50, -50, 2, false);
        c.blit_indexed(&small_pat, &lookup, 10, 10, 1, false);
        c.blit_indexed(&small_pat, &lookup, 14, 10, 2, true);
        c.blit_indexed(&small_pat, &lookup, -1, 10, 2, false);
        c.blit_indexed(&small_pat, &lookup, 158, 118, 2, true);

        // blit_outlined: empty, offscreen, 1x, 2x, clipped, and >32x32 fallback.
        c.blit_outlined(&[], &lookup, 0x0011_1111, 0, 0, 1, false);
        c.blit_outlined(&small_pat, &lookup, 0x0011_1111, 500, 500, 1, false);
        c.blit_outlined(&small_pat, &lookup, 0x0011_1111, 40, 10, 1, false);
        c.blit_outlined(&small_pat, &lookup, 0x0011_1111, -1, -1, 2, true);
        c.blit_outlined(&big_pat, &lookup, 0x0011_1111, 140, 100, 1, false);

        // Render every ASCII glyph + special symbols at scales 1 and 2.
        let ascii: String = (32u8..=126u8).map(|b| b as char).collect();
        font::draw_text(&mut c, &ascii, 2, 70, 1, white);
        font::draw_text(&mut c, "·×\u{2603}", 2, 90, 2, white);
    }

    // merge_damage: empty, non-overlapping, adjacent, and transitive merges.
    let mut rects = vec![
        Rect::new(0, 0, 0, 5),
        Rect::new(0, 0, 10, 10),
        Rect::new(20, 0, 10, 10),
        Rect::new(11, 0, 8, 10), // bridges first two!
        Rect::new(100, 100, 5, 5),
    ];
    merge_damage(&mut rects);
    assert_eq!(rects.len(), 2);
}

#[test]
fn sprites_renderer_and_quick_menu_full_paths() {
    let mut rng = Rng::new(7);
    for species in [Species::Cat, Species::Dog] {
        for breed in 0..species.breed_count() {
            let _ = sprites::pet_palette(species, breed);
        }
        let mut p = Pet::new(
            1,
            species,
            0,
            Vec2::ZERO,
            1,
            Personality::random(species, &mut rng),
        );
        for state in PetState::ALL {
            p.state = state;
            p.state_time = 0.2;
            let frame = sprites::pet_frame(&p);
            let _ = sprites::pet_pattern(species, frame);
        }
    }
    for e in [
        Emote::Heart,
        Emote::Question,
        Emote::Exclaim,
        Emote::Zzz,
        Emote::Paw,
        Emote::Bolt,
        Emote::Fish,
    ] {
        let _ = sprites::emote_sprite(e);
    }
    for t in [
        ToyKind::Yarn,
        ToyKind::Tennis,
        ToyKind::TreatFish,
        ToyKind::TreatBone,
    ] {
        let _ = sprites::toy_sprite(t);
    }
    for k in [
        CritterKind::Fly,
        CritterKind::Butterfly,
        CritterKind::Firefly,
    ] {
        let _ = sprites::critter_sprite(k, 1, 0.0);
        let _ = sprites::critter_sprite(k, 2, 0.5);
    }

    // Exercise both Alpha and ColorKey Renderer passes with all pet visual modifiers.
    for mode in [PixelMode::Alpha, PixelMode::ColorKey] {
        let mut world = World::new(640.0, 480.0, 440.0, 2, false, true, 11);
        world.sync_population(4, 3);
        world.set_laser(true);
        world.cursor.valid = true;
        world.cursor.inside = true;
        world.cursor.pos = Vec2::new(200.0, 300.0);
        world.toss_yarn(Vec2::new(240.0, 380.0));
        world.dragging_toy = Some(world.toys[0].id);
        world.critters.push(Critter::new(
            1,
            CritterKind::Firefly,
            Vec2::new(180.0, 200.0),
            Vec2::new(640.0, 440.0),
            &mut rng,
        ));
        world.critters.push(Critter::new(
            2,
            CritterKind::Butterfly,
            Vec2::new(220.0, 180.0),
            Vec2::new(640.0, 440.0),
            &mut rng,
        ));

        // Cover every pet_motion_offset branch + speech/emote pop-in & blink-out.
        world.pets[0].spin_timer = 0.5;
        world.pets[0].say("Spin!", 1.0);
        world.pets[1].faceplant_timer = 0.4;
        world.pets[1].show_emote(Emote::Heart, 0.10);
        world.pets[2].land_timer = 0.1;
        world.pets[2].say("Boop!", 0.12); // blink-out
        world.pets[3].stretch_timer = 0.2;
        world.pets[3].show_emote(Emote::Paw, 0.0); // expired emote
        world.pets[4].look_at_me_timer = 1.0;
        world.pets[4].state = PetState::PlayBow;
        world.pets[5].state = PetState::Dragged;
        world.pets[5].vel = Vec2::new(150.0, 0.0);
        world.pets[6].state = PetState::Stalk;
        world.pets[6].state_time = 0.6;

        let mut renderer = Renderer::with_mode(640, 480, mode);
        assert_eq!(renderer.mode(), mode);
        assert_eq!(renderer.clear_pixel(), mode.clear_pixel());

        // Trigger real particle events and step until particles overflow MAX_PARTICLES and expire.
        world.trigger_party();
        world.nap_all_pets();
        world.drop_treats(Vec2::new(200.0, 420.0));
        for _ in 0..35 {
            world.pets[0].pos = Vec2::new(200.0, 440.0);
            world.double_click_pet(world.pets[0].body_center(2));
            renderer.render_world_with_ui(
                &mut world,
                0.08,
                None,
                None,
                Some(("Mochi · Happy", 200, 380)),
            );
        }
        assert!(renderer.particles().len() <= MAX_PARTICLES);
        assert!(renderer.dirty_bounds().is_some());

        renderer.resize(640, 480); // no-op branch
        renderer.resize(320, 240);
        renderer.clear_particles();
        assert!(renderer.particles().is_empty());

        // QuickMenu: all speed labels, hover states (normal, active, danger), tab switching, clicks.
        let mut menu = ui::QuickMenu::new();
        assert_eq!(
            menu.handle_click(Vec2::new(10.0, 10.0)),
            ui::MenuClick::None
        );
        for speed in SPEED_PRESETS {
            let cfg = Config {
                focus_mode: speed == 50,
                speed_percent: speed,
                show_speech_bubbles: speed >= 100,
                show_mood_tooltips: speed >= 150,
                ..Config::default()
            };
            menu.open_tab_at(ui::MenuTab::Pets, Vec2::new(100.0, 300.0), 320, 240, 220);
            let r = menu.rect;
            // Hover over close button (danger), then Quit (danger), then normal area.
            menu.update_hover(Vec2::new((r.right() - 15) as f32, (r.y + 14) as f32));
            renderer.render_world_with_ui(&mut world, 0.0, Some(&mut menu), Some(&cfg), None);
            menu.update_hover(Vec2::new((r.right() - 40) as f32, (r.bottom() - 16) as f32));
            renderer.render_world_with_ui(&mut world, 0.0, Some(&mut menu), Some(&cfg), None);
        }
        let cfg = Config::default();
        let r = menu.rect;
        // Click About tab by geometry.
        assert_eq!(
            menu.handle_click(Vec2::new((r.right() - 40) as f32, (r.y + 39) as f32)),
            ui::MenuClick::SwitchTab(ui::MenuTab::About)
        );
        // Hover featured akrm.eu.org active button and draw About tab.
        menu.update_hover(Vec2::new((r.x + 60) as f32, (r.y + 162) as f32));
        renderer.render_world_with_ui(&mut world, 0.0, Some(&mut menu), Some(&cfg), None);
        assert_eq!(
            menu.handle_click(Vec2::new((r.x + 60) as f32, (r.y + 162) as f32)),
            ui::MenuClick::Action(TrayAction::OpenDevSite)
        );
        // Clicking empty interior area returns None.
        assert_eq!(
            menu.handle_click(Vec2::new((r.x + 10) as f32, (r.y + 10) as f32)),
            ui::MenuClick::None
        );
        // Clicking close button closes menu.
        assert_eq!(
            menu.handle_click(Vec2::new((r.right() - 15) as f32, (r.y + 14) as f32)),
            ui::MenuClick::Close
        );
        assert!(!menu.contains(Vec2::new(100.0, 100.0)));
    }

    assert_eq!(PixelMode::ColorKey.clear_pixel(), TRANSPARENT_KEY_RGB);
}

#[test]
fn world_edge_peek_evening_critters_social_and_pounce() {
    // Evening mode spawns fireflies, flies, and butterflies; edge-peeking cats hop onto the floor.
    let mut world = World::new(800.0, 600.0, 560.0, 2, true, true, 9001);
    world.sync_population(4, 3);
    world.pets[0].peek_timer = 0.02;
    world.pets[0].peek_side = -1;
    world.pets[1].peek_timer = 0.02;
    world.pets[1].peek_side = 1;
    world.set_perches(vec![Perch {
        hwnd: 10,
        x0: 120.0,
        x1: 500.0,
        y: 360.0,
    }]);

    // Cluster pets tightly so Groom, SharedNap, CatTag, DogBounce, and DogInvite fire naturally.
    for (i, pet) in world.pets.iter_mut().enumerate() {
        pet.surface = Surface::Floor;
        pet.pos = Vec2::new(280.0 + (i as f32) * 18.0, 560.0);
        pet.social_cooldown = 0.0;
        if i == 2 {
            pet.force_state(PetState::Sleep, 12.0);
        } else {
            pet.force_state(PetState::Idle, 1.0);
        }
        pet.peek_timer = if i < 2 { 0.02 } else { 0.0 };
    }

    // Place a catchable fly right in front of a cat and run several simulated seconds.
    world.critters.push(Critter::new(
        99,
        CritterKind::Fly,
        Vec2::new(340.0, 520.0),
        Vec2::new(800.0, 554.0),
        &mut world.rng,
    ));

    // Also test a daytime spawner wave alongside evening wave.
    let mut day_world = World::new(800.0, 600.0, 560.0, 1, false, true, 7777);
    day_world.sync_population(2, 2);

    for step in 0..420 {
        // Nudge cursor subtly so pets stay engaged.
        let cx = 260.0 + ((step as f32 * 7.0) % 300.0);
        let input = CursorInput {
            pos: Vec2::new(cx, 500.0),
            left_down: false,
            inside: true,
        };
        world.update(FIXED_DT, input);
        if step < 200 {
            day_world.update(FIXED_DT, input);
        }
    }

    // Edge-peeking cats must have finished peeking and hopped inside bounds.
    assert_eq!(world.pets[0].peek_timer, 0.0);
    assert_eq!(world.pets[1].peek_timer, 0.0);
    assert!(world.pets[0].pos.x >= 0.0 && world.pets[0].pos.x <= 800.0);
    assert!(!world.critters.is_empty() || !day_world.critters.is_empty());

    // Simulate a sudden window drop underneath a jumping/perched cat to verify safe recovery.
    world.pets[0].surface = Surface::Perch(10);
    world.pets[0].pos = Vec2::new(300.0, 360.0);
    world.set_perches(Vec::new());
    for _ in 0..60 {
        world.update(
            FIXED_DT,
            CursorInput {
                pos: Vec2::new(400.0, 300.0),
                left_down: false,
                inside: false,
            },
        );
    }
    assert_eq!(world.pets[0].surface, Surface::Floor);
    assert!((world.pets[0].pos.y - 560.0).abs() < 2.0);
}
