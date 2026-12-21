//! Lightweight performance smoke benchmark (run with `cargo test --release --test perf_smoke -- --nocapture`).

use std::time::Instant;

use paws_on_screen::render::Renderer;
use paws_on_screen::sim::{CursorInput, World, FIXED_DT};
use paws_on_screen::PixelMode;

#[test]
fn render_perf_smoke_1080p() {
    let mut world = World::new(1920.0, 1080.0, 1032.0, 2, false, false, 99);
    world.sync_population(2, 1);
    for p in &mut world.pets {
        p.peek_timer = 0.0;
    }
    world.trigger_party();

    let mut renderer = Renderer::with_mode(1920, 1080, PixelMode::Alpha);
    // Warm up
    renderer.render_world(&mut world, FIXED_DT);

    let frames = 60u32;
    let start = Instant::now();
    for _ in 0..frames {
        world.update(FIXED_DT, CursorInput::hidden());
        renderer.render_world(&mut world, FIXED_DT);
    }
    let elapsed = start.elapsed();
    let avg_ms = elapsed.as_secs_f64() * 1000.0 / frames as f64;
    println!("1080p active party (3 pets + balls): {avg_ms:.3} ms/frame over {frames} frames");
    // Generous ceiling so debug CI never flakes, while catching O(N^2)/full-screen regressions.
    assert!(
        avg_ms < 50.0,
        "frame time regressed severely: {avg_ms:.3} ms"
    );
}

#[test]
fn render_perf_smoke_24_pets_stress() {
    let mut world = World::new(1920.0, 1080.0, 1032.0, 2, false, false, 77);
    world.sync_population(12, 12);
    for p in &mut world.pets {
        p.peek_timer = 0.0;
    }
    world.trigger_party();

    let mut renderer = Renderer::with_mode(1920, 1080, PixelMode::Alpha);
    renderer.render_world(&mut world, FIXED_DT);

    let frames = 30u32;
    let start = Instant::now();
    for _ in 0..frames {
        world.update(FIXED_DT, CursorInput::hidden());
        renderer.render_world(&mut world, FIXED_DT);
    }
    let avg_ms = start.elapsed().as_secs_f64() * 1000.0 / frames as f64;
    println!("1080p max stress (24 pets + balls): {avg_ms:.3} ms/frame over {frames} frames");
    assert!(
        avg_ms < 120.0,
        "24-pet stress frame time regressed: {avg_ms:.3} ms"
    );
}
