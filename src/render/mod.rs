//! Software renderer: composes the simulated world onto a 32-bit pixel frame
//! that the native overlay presents.
//!
//! Two pixel encodings are supported via [`PixelMode`]:
//! * [`PixelMode::ColorKey`] (Windows `LWA_COLORKEY`): empty pixels hold
//!   [`TRANSPARENT_KEY_RGB`] and opaque pixels hold `0x00RRGGBB`.
//! * [`PixelMode::Alpha`] (Linux Wayland/X11 & macOS Core Graphics): empty
//!   pixels are `0x0000_0000` (truly transparent — never a black box!) and
//!   opaque pixels carry `0xFF00_0000` (premultiplied ARGB).

pub mod canvas;
pub mod font;
pub mod patterns;
pub mod sprites;
pub mod ui;

use crate::config::Config;
use crate::math::{Rect, Rng, Vec2};
use crate::render::canvas::Canvas;
use crate::render::sprites::SmallSprite;
use crate::render::ui::QuickMenu;
use crate::sim::{Critter, CritterKind, Pet, SimEvent, SimEventKind, Toy, World};
use crate::PixelMode;

/// Hard cap on live cosmetic particles; the oldest are recycled first.
pub const MAX_PARTICLES: usize = 96;

/// Dog sprite matrix edge in logical pixels (32x32 atlas with 3D shading).
const DOG_SPRITE_PX: i32 = 32;
/// Cat sprite matrix edge in logical pixels (32x32 atlas with 3D shading).
const CAT_SPRITE_PX: i32 = 32;
/// Colour of the dithered contact shadow drawn under every pet.
const SHADOW_RGB: u32 = 0x0024_1f27;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleKind {
    Heart,
    Dust,
    Sparkle,
    Crumb,
    Zzz,
}

/// A short-lived cosmetic particle spawned from a simulation event.
#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub kind: ParticleKind,
    pub pos: Vec2,
    pub vel: Vec2,
    pub age: f32,
    pub life: f32,
    /// Pixels per second squared; negative values float upwards.
    pub gravity: f32,
    pub variant: u8,
}

impl Particle {
    /// Normalized age in `[0, 1]`.
    pub fn progress(&self) -> f32 {
        if self.life <= 0.0 {
            1.0
        } else {
            (self.age / self.life).clamp(0.0, 1.0)
        }
    }

    pub fn is_alive(&self) -> bool {
        self.age < self.life
    }

    fn sprite(&self) -> &'static SmallSprite {
        match self.kind {
            ParticleKind::Heart => &sprites::HEART,
            ParticleKind::Dust => {
                if self.variant & 1 == 0 {
                    &sprites::DUST_A
                } else {
                    &sprites::DUST_B
                }
            }
            ParticleKind::Sparkle => &sprites::SPARKLE,
            ParticleKind::Crumb => &sprites::CRUMB,
            ParticleKind::Zzz => &sprites::Z_PARTICLE,
        }
    }
}

/// Precomputed dithered contact shadow cells `(dx, row)` relative to the feet
/// center (ellipse rx=9.5, ry=2.2 centred 2.4 px above the feet, 4 rows tall,
/// solid core + mirror-symmetric checker fringe). Eliminates per-frame `sqrt()`.
const SHADOW_CELLS: [(i32, i32); 44] = [
    (-7, -4), (-5, -4), (-4, -4), (-3, -4), (-2, -4), (-1, -4), (0, -4), (1, -4), (2, -4), (3, -4), (4, -4), (6, -4),
    (-8, -3), (-6, -3), (-5, -3), (-4, -3), (-3, -3), (-2, -3), (-1, -3), (0, -3), (1, -3), (2, -3), (3, -3), (4, -3), (5, -3), (7, -3),
    (-9, -2), (-7, -2), (-5, -2), (-4, -2), (-3, -2), (-2, -2), (-1, -2), (0, -2), (1, -2), (2, -2), (3, -2), (4, -2), (6, -2), (8, -2),
    (-4, -1), (-2, -1), (1, -1), (3, -1),
];

/// Owns the framebuffer and the cosmetic particle pool.
pub struct Renderer {
    width: u32,
    height: u32,
    mode: PixelMode,
    frame: Vec<u32>,
    particles: Vec<Particle>,
    rng: Rng,
    order: Vec<usize>,
    /// Reusable event buffer drained from `World` with zero per-frame allocations.
    event_scratch: Vec<SimEvent>,
    /// Reusable previous-dirty buffer swapped each frame.
    prev_dirty: Vec<Rect>,
    /// Bounding boxes of everything drawn into `frame` this frame. Pixels
    /// outside them are guaranteed to hold the transparent clear pixel.
    dirty: Vec<Rect>,
}

impl Renderer {
    pub fn new(width: u32, height: u32) -> Self {
        Self::with_mode(width, height, PixelMode::platform_default())
    }

    pub fn with_mode(width: u32, height: u32, mode: PixelMode) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        let clear = mode.clear_pixel();
        Self {
            width,
            height,
            mode,
            frame: vec![clear; width as usize * height as usize],
            particles: Vec::with_capacity(MAX_PARTICLES),
            rng: Rng::new(0x5041_5753_0BAD_F00D),
            order: Vec::with_capacity(24),
            event_scratch: Vec::with_capacity(16),
            prev_dirty: Vec::with_capacity(32),
            dirty: Vec::with_capacity(32),
        }
    }

    pub fn mode(&self) -> PixelMode {
        self.mode
    }

    pub fn clear_pixel(&self) -> u32 {
        self.mode.clear_pixel()
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// The last composed frame (`width * height` pixels).
    pub fn frame(&self) -> &[u32] {
        &self.frame
    }

    pub fn particles(&self) -> &[Particle] {
        &self.particles
    }

    pub fn clear_particles(&mut self) {
        self.particles.clear();
    }

    /// Bounding boxes of the pixels drawn by the most recent render call
    /// (one per visible item). The native loop blits only these regions.
    pub fn dirty_rects(&self) -> &[Rect] {
        &self.dirty
    }

    /// Union of [`Renderer::dirty_rects`], or `None` when the frame is empty.
    pub fn dirty_bounds(&self) -> Option<Rect> {
        let mut bounds: Option<Rect> = None;
        for rect in &self.dirty {
            bounds = Some(match bounds {
                Some(existing) => existing.union(rect),
                None => *rect,
            });
        }
        bounds
    }

    /// Resize the framebuffer, e.g. after a display or DPI change.
    pub fn resize(&mut self, width: u32, height: u32) {
        let width = width.max(1);
        let height = height.max(1);
        if width == self.width && height == self.height {
            return;
        }
        let clear = self.mode.clear_pixel();
        self.width = width;
        self.height = height;
        self.frame.resize(width as usize * height as usize, clear);
        self.frame.fill(clear);
        self.dirty.clear();
        self.prev_dirty.clear();
    }

    /// Advance cosmetic particles and compose the current world into `frame`.
    pub fn render_world(&mut self, world: &mut World, dt: f32) {
        self.render_world_with_ui(world, dt, None, None, None);
    }

    /// Compose the world plus optional floating quick menu and hover mood tooltip.
    pub fn render_world_with_ui(
        &mut self,
        world: &mut World,
        dt: f32,
        menu: Option<&mut QuickMenu>,
        config: Option<&Config>,
        tooltip: Option<(&str, i32, i32)>,
    ) {
        let dt = dt.clamp(0.0, 0.1);
        let scale = world.pet_scale.clamp(1, 3);
        let mut events = std::mem::take(&mut self.event_scratch);
        world.drain_events_into(&mut events);
        for ev in &events {
            self.spawn_event(ev, scale);
        }
        events.clear();
        self.event_scratch = events;
        self.step_particles(dt);
        self.compose(world, menu, config, tooltip);
    }

    fn step_particles(&mut self, dt: f32) {
        if dt > 0.0 {
            for p in &mut self.particles {
                p.age += dt;
                if p.gravity != 0.0 {
                    p.vel.y += p.gravity * dt;
                }
                p.pos += p.vel * dt;
            }
        }
        self.particles.retain(|p| p.is_alive());
        if self.particles.len() > MAX_PARTICLES {
            let excess = self.particles.len() - MAX_PARTICLES;
            self.particles.drain(0..excess);
        }
    }

    fn push_particle(&mut self, particle: Particle) {
        if self.particles.len() >= MAX_PARTICLES {
            self.particles.remove(0);
        }
        self.particles.push(particle);
    }

    fn spawn_event(&mut self, ev: &SimEvent, scale: u8) {
        let s = scale.max(1) as f32;
        match &ev.kind {
            SimEventKind::Hearts { count } => {
                for i in 0..(*count).min(6) {
                    let jitter =
                        Vec2::new(self.rng.range(-5.0, 5.0) * s, self.rng.range(-3.0, 3.0) * s);
                    let vx = self.rng.range(-14.0, 14.0);
                    let vy = self.rng.range(-44.0, -26.0);
                    let life = self.rng.range(0.85, 1.25);
                    self.push_particle(Particle {
                        kind: ParticleKind::Heart,
                        pos: ev.pos + jitter,
                        vel: Vec2::new(vx, vy),
                        age: 0.0,
                        life,
                        gravity: -10.0,
                        variant: i,
                    });
                }
            }
            SimEventKind::Poof => {
                for i in 0..6 {
                    let angle = i as f32 / 6.0 * std::f32::consts::TAU + self.rng.range(-0.3, 0.3);
                    let speed = self.rng.range(26.0, 48.0) * (0.6 + 0.4 * s);
                    let dir = Vec2::new(angle.cos(), angle.sin() * 0.7);
                    let life = self.rng.range(0.3, 0.5);
                    self.push_particle(Particle {
                        kind: ParticleKind::Dust,
                        pos: ev.pos + dir * (6.0 * s),
                        vel: dir * speed,
                        age: 0.0,
                        life,
                        gravity: -12.0,
                        variant: i as u8,
                    });
                }
                for _ in 0..2 {
                    let ox = self.rng.range(-10.0, 10.0) * s;
                    let oy = self.rng.range(-10.0, 6.0) * s;
                    let vx = self.rng.range(-8.0, 8.0);
                    let vy = self.rng.range(-24.0, -8.0);
                    let life = self.rng.range(0.3, 0.5);
                    self.push_particle(Particle {
                        kind: ParticleKind::Sparkle,
                        pos: ev.pos + Vec2::new(ox, oy),
                        vel: Vec2::new(vx, vy),
                        age: 0.0,
                        life,
                        gravity: 0.0,
                        variant: 0,
                    });
                }
            }
            SimEventKind::Dust { count } => {
                for i in 0..(*count).min(5) {
                    let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                    let ox = side * self.rng.range(3.0, 9.0) * s;
                    let oy = self.rng.range(-3.0, 0.0) * s;
                    let vx = side * self.rng.range(8.0, 26.0);
                    let vy = self.rng.range(-16.0, -4.0);
                    let life = self.rng.range(0.28, 0.46);
                    self.push_particle(Particle {
                        kind: ParticleKind::Dust,
                        pos: ev.pos + Vec2::new(ox, oy),
                        vel: Vec2::new(vx, vy),
                        age: 0.0,
                        life,
                        gravity: 14.0,
                        variant: i,
                    });
                }
            }
            SimEventKind::Sparkle => {
                for i in 0..3 {
                    let angle = self.rng.range(0.0, std::f32::consts::TAU);
                    let radius = self.rng.range(2.0, 9.0) * s * 0.6;
                    let vy = -self.rng.range(6.0, 18.0);
                    let life = self.rng.range(0.32, 0.55);
                    self.push_particle(Particle {
                        kind: ParticleKind::Sparkle,
                        pos: ev.pos + Vec2::new(angle.cos() * radius, angle.sin() * radius),
                        vel: Vec2::new(angle.cos() * 6.0, vy),
                        age: 0.0,
                        life,
                        gravity: 0.0,
                        variant: i as u8,
                    });
                }
            }
            SimEventKind::Crumbs { count } => {
                for _ in 0..(*count).min(6) {
                    let ox = self.rng.range(-5.0, 5.0) * s;
                    let oy = self.rng.range(-4.0, 2.0) * s;
                    let vx = self.rng.range(-30.0, 30.0);
                    let vy = self.rng.range(-64.0, -22.0);
                    let life = self.rng.range(0.45, 0.8);
                    self.push_particle(Particle {
                        kind: ParticleKind::Crumb,
                        pos: ev.pos + Vec2::new(ox, oy),
                        vel: Vec2::new(vx, vy),
                        age: 0.0,
                        life,
                        gravity: 340.0,
                        variant: 0,
                    });
                }
            }
            SimEventKind::Zzz => {
                let vx = self.rng.range(4.0, 9.0);
                let vy = self.rng.range(-16.0, -11.0);
                let life = self.rng.range(1.2, 1.6);
                self.push_particle(Particle {
                    kind: ParticleKind::Zzz,
                    pos: ev.pos,
                    vel: Vec2::new(vx, vy),
                    age: 0.0,
                    life,
                    gravity: 0.0,
                    variant: 0,
                });
            }
        }
    }

    fn compose(
        &mut self,
        world: &World,
        menu: Option<&mut QuickMenu>,
        config: Option<&Config>,
        tooltip: Option<(&str, i32, i32)>,
    ) {
        let width = self.width;
        let height = self.height;
        let mode = self.mode;
        let clear = mode.clear_pixel();
        let expected = width as usize * height as usize;
        let mut frame = std::mem::take(&mut self.frame);
        let mut previous = std::mem::take(&mut self.dirty);
        let mut dirty = std::mem::take(&mut self.prev_dirty);
        dirty.clear();
        if frame.len() != expected {
            frame.resize(expected, clear);
            frame.fill(clear);
            previous.clear();
        }

        let scale = world.pet_scale.clamp(1, 3);
        let time = world.time;

        // Reuse the ordering buffer to avoid a per-frame allocation.
        let mut order = std::mem::take(&mut self.order);
        order.clear();
        order.extend(0..world.pets.len());
        let pets = &world.pets;
        order.sort_by(|&a, &b| pets[a].pos.y.total_cmp(&pets[b].pos.y));

        {
            let mut canvas = Canvas::with_mode(&mut frame, width, height, mode);
            // Only the boxes drawn last frame can hold stale pixels; clear
            // just those and leave the rest of the frame transparent.
            for prev in &previous {
                if let Some(clipped) = prev.clamp_to_screen(width as i32, height as i32) {
                    canvas.fill_rect(clipped, clear);
                }
            }

            // Loose toys sit on the desktop layer; pets and critters draw over them.
            for toy in &world.toys {
                if toy.alive && !toy.is_held() {
                    dirty.push(draw_toy(&mut canvas, toy, scale, time));
                }
            }
            for critter in &world.critters {
                if critter.alive {
                    dirty.push(draw_critter(&mut canvas, critter, scale, time));
                }
            }
            for &idx in &order {
                if let Some(rect) = draw_pet(&mut canvas, &pets[idx], scale, time) {
                    dirty.push(rect);
                }
            }
            // Toys carried in a mouth sit above the carrier.
            for toy in &world.toys {
                if toy.alive && toy.is_held() {
                    dirty.push(draw_toy(&mut canvas, toy, scale, time));
                }
            }
            if let Some(rect) = draw_laser(&mut canvas, world, scale) {
                dirty.push(rect);
            }
            for particle in &self.particles {
                if let Some(rect) = draw_particle(&mut canvas, particle, scale) {
                    dirty.push(rect);
                }
            }
            if let Some((text, ax, ty)) = tooltip {
                dirty.push(ui::draw_tooltip(&mut canvas, text, ax, ty));
            }
            if let (Some(menu), Some(cfg)) = (menu, config) {
                if let Some(rect) = menu.draw(&mut canvas, cfg, world.laser_on) {
                    dirty.push(rect);
                }
            }
        }

        self.order = order;
        self.frame = frame;
        self.prev_dirty = previous;
        self.dirty = dirty;
    }
}

/// Merge overlapping (or nearly touching) damage rectangles in place so the
/// presenter issues as few blits as possible. Kept O(n^2); the list holds at
/// most a few dozen small boxes.
pub fn merge_damage(rects: &mut Vec<Rect>) {
    rects.retain(|r| !r.is_empty());
    let mut i = 0;
    while i < rects.len() {
        let mut j = i + 1;
        while j < rects.len() {
            if rects[i].inflate(2, 2).intersects(&rects[j]) {
                rects[i] = rects[i].union(&rects[j]);
                rects.swap_remove(j);
                // The union may now touch boxes merged earlier; rescan from i.
                j = i + 1;
            } else {
                j += 1;
            }
        }
        i += 1;
    }
}

fn sprite_size(sprite: &SmallSprite) -> (i32, i32) {
    let w = sprite.rows.first().map_or(0, |r| r.len()) as i32;
    let h = sprite.rows.len() as i32;
    (w, h)
}

/// Top-left corner of a sprite centered on `center`.
fn centered_origin(sprite: &SmallSprite, center: Vec2, scale: i32) -> (i32, i32, i32, i32) {
    let (w, h) = sprite_size(sprite);
    let scale = scale.max(1);
    let x = center.x.round() as i32 - (w * scale) / 2;
    let y = center.y.round() as i32 - (h * scale) / 2;
    (x, y, w * scale, h * scale)
}

fn blit_centered(canvas: &mut Canvas, sprite: &SmallSprite, center: Vec2, scale: i32, flip_x: bool) -> Rect {
    let (x, y, w, h) = centered_origin(sprite, center, scale);
    canvas.blit_indexed(sprite.rows, &sprite.lookup, x, y, scale.max(1), flip_x);
    Rect::new(x, y, w, h)
}

fn draw_pet(canvas: &mut Canvas, pet: &Pet, scale: u8, time: f32) -> Option<Rect> {
    let s = scale.max(1) as i32;
    let size = match pet.species {
        crate::sim::Species::Cat => CAT_SPRITE_PX,
        crate::sim::Species::Dog => DOG_SPRITE_PX,
    };
    let frame = sprites::pet_frame(pet);
    let pattern = sprites::pet_pattern(pet.species, frame);
    let palette = sprites::pet_palette(pet.species, pet.breed);

    // `pet.pos` is the feet center: the 32x32 sprite matrix is centered on X
    // and bottom-aligned on Y, matching `hit_rect`.
    let cx = pet.pos.x.round() as i32;
    let feet = pet.pos.y.round() as i32;
    // Lively micro-motion offsets keep every gait and idle feeling alive.
    let (bob_x, bob_y) = pet_motion_offset(pet, s, time);
    let x = cx - (size * s) / 2 + bob_x;
    let y = feet - size * s + bob_y;
    // Contact shadow stays anchored firmly to the ground even during hops.
    draw_pet_shadow(canvas, cx, feet, s);
    let outline_rgb = palette[b'o' as usize];
    canvas.blit_outlined(pattern, palette, outline_rgb, x, y, s, pet.facing < 0);
    let mut dirty = Rect::new(x, y, size * s, size * s).union(&Rect::new(cx - (size * s) / 2, feet - size * s, size * s, size * s));

    let Some(bubble) = pet.emote else {
        return Some(dirty);
    };
    if bubble.time_left <= 0.0 || bubble.total <= 0.0 {
        return Some(dirty);
    }
    let sprite = sprites::emote_sprite(bubble.kind);
    let (w, h) = sprite_size(sprite);
    let elapsed = (1.0 - bubble.time_left / bubble.total).clamp(0.0, 1.0);
    // A quick pop-in on spawn plus a gentle bob keeps bubbles alive.
    let pop = if elapsed < 0.18 { -2 } else { 0 };
    let bob = ((time * 4.5 + pet.id as f32 * 1.7).sin() * 1.2).round() as i32;
    let max_x = (canvas.width - w * s - 2).max(2);
    let max_y = (canvas.height - h * s - 2).max(2);
    let ex = (cx - (w * s) / 2).clamp(2, max_x);
    let ey = (feet - size * s - h * s - 2 + bob + pop).clamp(2, max_y);
    // Blink out over the final 0.15 s so the bubble vanishes softly.
    let blink = bubble.time_left < 0.15 && ((bubble.time_left * 24.0) as i32) % 2 == 0;
    if !blink {
        canvas.blit_indexed(sprite.rows, &sprite.lookup, ex, ey, s, false);
        dirty = dirty.union(&Rect::new(ex, ey, w * s, h * s));
    }
    Some(dirty)
}

/// Subtle, lively per-state micro-motion offsets `(dx, dy)` in screen pixels.
/// Keeps gaits bouncy and expressive (trot hop, gallop arc, happy pet wiggle,
/// stalking tremor, pendulum sway while dragged) without altering physics.
fn pet_motion_offset(pet: &Pet, scale: i32, time: f32) -> (i32, i32) {
    use crate::sim::PetState;
    if pet.land_timer > 0.0 || pet.stretch_timer > 0.0 {
        return (0, 0);
    }
    let s = scale.max(1);
    match pet.state {
        PetState::Walk => {
            let phase = (pet.state_time * if pet.species.is_dog() { 9.0 } else { 8.0 }) as usize % 4;
            if phase == 1 || phase == 3 {
                (0, -s)
            } else {
                (0, 0)
            }
        }
        PetState::Run => {
            let phase = (pet.state_time * if pet.species.is_dog() { 14.0 } else { 12.0 }) as usize % 4;
            if phase == 1 || phase == 2 {
                (0, -2 * s)
            } else {
                (0, 0)
            }
        }
        PetState::Petted => {
            let wiggle = ((time * 9.0 + pet.id as f32).sin() * 0.6).round() as i32;
            (wiggle * s, 0)
        }
        PetState::Stalk => {
            let tense = if pet.state_time > 0.35 {
                ((time * 24.0 + pet.id as f32).sin() * 0.6).round() as i32
            } else {
                0
            };
            (tense * s, 0)
        }
        PetState::PlayBow => {
            let bounce = if ((time * 7.0 + pet.id as f32).sin()) > 0.35 { -s } else { 0 };
            (0, bounce)
        }
        PetState::Dragged => {
            let sway = (-pet.vel.x * 0.015).clamp(-3.0, 3.0).round() as i32;
            let bob = ((time * 8.0 + pet.id as f32).sin() * 0.7).round() as i32;
            (sway * s, bob * s)
        }
        PetState::Idle if pet.species.is_dog() => {
            // Excited happy dog bounce every few seconds.
            let cycle = (time * 1.4 + pet.id as f32 * 0.9) % 4.0;
            if cycle > 3.72 { (0, -s) } else { (0, 0) }
        }
        _ => (0, 0),
    }
}

/// Dithered contact shadow under a pet, using the precomputed `SHADOW_CELLS`
/// ellipse so rendering pays zero floating-point square roots per frame.
fn draw_pet_shadow(canvas: &mut Canvas, cx: i32, feet: i32, s: i32) {
    let color = canvas.encode(SHADOW_RGB);
    for &(dx, row) in &SHADOW_CELLS {
        canvas.fill_rect(Rect::new(cx + dx * s, feet + row * s, s, s), color);
    }
}

fn draw_toy(canvas: &mut Canvas, toy: &Toy, scale: u8, time: f32) -> Rect {
    let s = scale.max(1) as i32;
    let sprite = sprites::toy_sprite(toy.kind);
    // Rolling balls get a tiny wobble; resting treats stay still.
    let wobble = if toy.kind.is_ball() && toy.vel.length_sq() > 40.0 {
        ((time * 14.0 + toy.id as f32).sin()).round()
    } else {
        0.0
    };
    blit_centered(
        canvas,
        sprite,
        Vec2::new(toy.pos.x, toy.pos.y + wobble),
        s,
        false,
    )
}

fn draw_critter(canvas: &mut Canvas, critter: &Critter, scale: u8, time: f32) -> Rect {
    let s = scale.max(1) as i32;
    let anim = time + critter.phase;
    let sprite = sprites::critter_sprite(critter.kind, critter.variant, anim);

    let mut dirty = Rect::default();
    if critter.kind == CritterKind::Firefly && ((anim * 3.0) as i32) % 2 == 0 {
        // Four dim pixels around the lantern suggest a soft halo without alpha.
        let cx = critter.pos.x.round() as i32;
        let cy = critter.pos.y.round() as i32;
        let r = 2 * s;
        let glow = canvas.encode(0x005a_6b2e);
        for (dx, dy) in [(-r, 0), (r, 0), (0, -r), (0, r)] {
            canvas.put_pixel(cx + dx, cy + dy, glow);
        }
        dirty = Rect::new(cx - r, cy - r, r * 2 + 1, r * 2 + 1);
    }

    let flip = critter.kind == CritterKind::Butterfly && critter.vel.x < 0.0;
    dirty.union(&blit_centered(canvas, &sprite, critter.pos, s, flip))
}

fn draw_laser(canvas: &mut Canvas, world: &World, scale: u8) -> Option<Rect> {
    if !world.laser_on || !world.cursor.valid || !world.cursor.inside {
        return None;
    }
    let s = scale.max(1) as f32;
    let pulse = (world.time * 7.0).sin() * 0.5 + 0.5;
    let cx = world.cursor.pos.x;
    let cy = world.cursor.pos.y;
    let r = (2.6 + pulse * 0.9) * (0.55 + 0.45 * s);
    let outer = r + 0.8 * s;
    canvas.fill_circle(cx, cy, outer, canvas.encode(0x00b0_1c1c));
    canvas.fill_circle(cx, cy, r, canvas.encode(0x00ff_3830));
    canvas.fill_circle(cx, cy, r * 0.45, canvas.encode(0x00ff_d8c8));
    let box_r = outer.ceil() as i32 + 1;
    let x = cx.round() as i32 - box_r;
    let y = cy.round() as i32 - box_r;
    Some(Rect::new(x, y, box_r * 2 + 1, box_r * 2 + 1))
}

fn draw_particle(canvas: &mut Canvas, particle: &Particle, scale: u8) -> Option<Rect> {
    let progress = particle.progress();
    // Fade-out is faked with a quick blink during the last fifth of the life.
    if progress > 0.8 && ((particle.age * 22.0) as u32 + particle.variant as u32).is_multiple_of(2) {
        return None;
    }
    let s = scale.max(1) as i32;
    // Fresh hearts pop one pixel larger for a beat.
    let grow = match particle.kind {
        ParticleKind::Heart if progress < 0.15 => 1,
        _ => 0,
    };
    Some(blit_centered(canvas, particle.sprite(), particle.pos, s + grow, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{Emote, Personality, PetState, Species, FIXED_DT};
    use crate::TRANSPARENT_KEY_RGB;

    const W: u32 = 320;
    const H: u32 = 240;

    fn world_with_pet(breed: usize, pos: Vec2, facing: i8) -> (World, Renderer) {
        let mut world = World::new(W as f32, H as f32, 220.0, 1, false, false, 7);
        let personality = Personality::random(Species::Cat, &mut world.rng);
        world.pets.push(Pet::new(1, Species::Cat, breed, pos, facing, personality));
        let renderer = Renderer::with_mode(W, H, PixelMode::ColorKey);
        (world, renderer)
    }

    fn painted_pixels(renderer: &Renderer) -> usize {
        renderer
            .frame()
            .iter()
            .filter(|&&p| p != TRANSPARENT_KEY_RGB)
            .count()
    }

    #[test]
    fn empty_world_renders_fully_transparent() {
        let mut world = World::new(W as f32, H as f32, 220.0, 1, false, false, 1);
        let mut renderer = Renderer::with_mode(W, H, PixelMode::ColorKey);
        renderer.render_world(&mut world, 1.0 / 30.0);
        assert_eq!(renderer.frame().len(), (W * H) as usize);
        assert!(renderer.frame().iter().all(|&p| p == TRANSPARENT_KEY_RGB));
        assert!(renderer.particles().is_empty());
    }

    #[test]
    fn alpha_mode_clears_to_zero_and_marks_pet_pixels_opaque() {
        let mut world = World::new(W as f32, H as f32, 220.0, 1, false, false, 7);
        let personality = Personality::random(Species::Cat, &mut world.rng);
        world.pets.push(Pet::new(
            1,
            Species::Cat,
            0,
            Vec2::new(160.0, 220.0),
            1,
            personality,
        ));
        let mut renderer = Renderer::with_mode(W, H, PixelMode::Alpha);
        renderer.render_world(&mut world, 0.0);
        assert_eq!(renderer.frame()[0], 0x0000_0000, "background must be fully transparent zero");
        let opaque = renderer
            .frame()
            .iter()
            .filter(|&&p| (p >> 24) == 0xFF)
            .count();
        assert!(opaque > 80, "expected opaque cat pixels in Alpha mode, got {opaque}");
        let invalid = renderer
            .frame()
            .iter()
            .filter(|&&p| (p >> 24) == 0 && (p & 0x00FF_FFFF) != 0)
            .count();
        assert_eq!(invalid, 0, "no pixel may have alpha=0 with non-zero RGB (black halo bug)");
    }

    #[test]
    fn pet_is_drawn_inside_its_hit_area_and_corners_stay_clear() {
        let (mut world, mut renderer) = world_with_pet(0, Vec2::new(160.0, 220.0), 1);
        renderer.render_world(&mut world, 1.0 / 30.0);

        let painted = painted_pixels(&renderer);
        assert!(painted > 80, "expected a visible cat, got {painted} pixels");
        assert_eq!(renderer.frame()[0], TRANSPARENT_KEY_RGB);
        assert_eq!(renderer.frame()[(W - 1) as usize], TRANSPARENT_KEY_RGB);

        let rect = world.pets[0].hit_rect(world.pet_scale).inflate(4, 4);
        let mut outside = 0;
        for y in 0..H as i32 {
            for x in 0..W as i32 {
                let idx = (y as u32 * W + x as u32) as usize;
                if renderer.frame()[idx] != TRANSPARENT_KEY_RGB && !rect.contains(Vec2::new(x as f32, y as f32)) {
                    outside += 1;
                }
            }
        }
        assert_eq!(outside, 0, "sprite pixels leaked outside the pet's bounds");
    }

    #[test]
    fn facing_left_mirrors_the_sprite() {
        let (mut world, mut renderer) = world_with_pet(0, Vec2::new(160.0, 220.0), 1);
        renderer.render_world(&mut world, 0.0);
        let right = renderer.frame().to_vec();

        world.pets[0].facing = -1;
        renderer.render_world(&mut world, 0.0);
        let left = renderer.frame();

        assert_ne!(right, left, "mirrored sprite should differ for an asymmetric cat");
        // The 32x32 cat matrix at x = 144..176 mirrors around its own width.
        let top = 220 - CAT_SPRITE_PX;
        for y in top..220 {
            for px in 144..176 {
                let idx_a = (y as u32 * W + px as u32) as usize;
                let mirrored = 144 + 31 - (px - 144);
                let idx_b = (y as u32 * W + mirrored as u32) as usize;
                assert_eq!(right[idx_a], left[idx_b], "mismatch at ({px}, {y})");
            }
        }
    }

    #[test]
    fn emote_bubble_adds_pixels_above_the_head() {
        let (mut world, mut renderer) = world_with_pet(0, Vec2::new(160.0, 160.0), 1);
        renderer.render_world(&mut world, 0.0);
        let without = painted_pixels(&renderer);

        world.pets[0].show_emote(Emote::Heart, 1.0);
        renderer.clear_particles();
        renderer.render_world(&mut world, 0.0);
        let with = painted_pixels(&renderer);

        assert!(with > without, "emote bubble should add pixels ({without} -> {with})");
        // The bubble lives above the 32px cat sprite: rows 160-32-9 .. 160-32.
        let mut bubble_pixels = 0;
        for y in (160 - CAT_SPRITE_PX - 9)..(160 - CAT_SPRITE_PX) {
            for x in 140..180 {
                if renderer.frame()[y as usize * W as usize + x as usize] != TRANSPARENT_KEY_RGB {
                    bubble_pixels += 1;
                }
            }
        }
        assert!(bubble_pixels > 10, "expected bubble pixels above the head, got {bubble_pixels}");
    }

    #[test]
    fn laser_dot_marks_the_cursor_position() {
        let mut world = World::new(W as f32, H as f32, 220.0, 1, false, false, 1);
        world.laser_on = true;
        world.cursor.valid = true;
        world.cursor.inside = true;
        world.cursor.pos = Vec2::new(100.0, 100.0);
        let mut renderer = Renderer::with_mode(W, H, PixelMode::ColorKey);
        renderer.render_world(&mut world, 0.0);
        let idx = 100usize * W as usize + 100usize;
        assert_ne!(renderer.frame()[idx], TRANSPARENT_KEY_RGB);
        assert!(painted_pixels(&renderer) > 10);

        world.laser_on = false;
        renderer.render_world(&mut world, 0.0);
        assert_eq!(renderer.frame()[idx], TRANSPARENT_KEY_RGB);
    }

    #[test]
    fn simulation_events_spawn_particles_that_expire_and_stay_capped() {
        let mut world = World::new(W as f32, H as f32, 220.0, 1, false, false, 3);
        world.sync_population(2, 1); // newcomers arrive with poofs
        let mut renderer = Renderer::with_mode(W, H, PixelMode::ColorKey);
        renderer.render_world(&mut world, 1.0 / 30.0);
        assert!(!renderer.particles().is_empty(), "poof events should spawn dust");

        // Without further simulation steps no new events arrive, so the pool drains.
        for _ in 0..140 {
            renderer.render_world(&mut world, 0.1);
        }
        assert!(renderer.particles().is_empty(), "particles should expire");

        // The pool never exceeds its cap even under a flood of events.
        for _ in 0..(MAX_PARTICLES * 3) {
            renderer.push_particle(Particle {
                kind: ParticleKind::Dust,
                pos: Vec2::new(10.0, 10.0),
                vel: Vec2::ZERO,
                age: 0.0,
                life: 1.0,
                gravity: 0.0,
                variant: 0,
            });
        }
        assert_eq!(renderer.particles().len(), MAX_PARTICLES);
    }

    #[test]
    fn quiet_world_still_steps_particles_and_resize_rebuilds_frame() {
        let (mut world, mut renderer) = world_with_pet(1, Vec2::new(100.0, 80.0), -1);
        renderer.resize(200, 100);
        assert_eq!(renderer.width(), 200);
        assert_eq!(renderer.height(), 100);
        assert_eq!(renderer.frame().len(), 20_000);
        renderer.render_world(&mut world, FIXED_DT);
        assert_eq!(renderer.frame().len(), 20_000);
        assert!(painted_pixels(&renderer) > 0, "cat should still be visible after resize");

        // Zero-size requests are clamped to a 1x1 buffer.
        renderer.resize(0, 0);
        assert_eq!((renderer.width(), renderer.height()), (1, 1));
        assert_eq!(renderer.frame().len(), 1);
    }

    #[test]
    fn dirty_rects_track_drawn_area_and_clear_when_empty() {
        let mut world = World::new(W as f32, H as f32, 220.0, 1, false, false, 1);
        let mut renderer = Renderer::with_mode(W, H, PixelMode::ColorKey);
        renderer.render_world(&mut world, 0.0);
        assert!(renderer.dirty_rects().is_empty(), "empty world has no dirty area");
        assert_eq!(renderer.dirty_bounds(), None);

        let personality = Personality::random(Species::Cat, &mut world.rng);
        world.pets.push(Pet::new(1, Species::Cat, 0, Vec2::new(160.0, 120.0), 1, personality));
        renderer.render_world(&mut world, 0.0);
        let dirty = renderer.dirty_bounds().expect("cat should mark a dirty rect");
        assert_eq!(renderer.dirty_rects().len(), 1, "one cat yields one box");
        assert!(dirty.w <= CAT_SPRITE_PX && dirty.h <= CAT_SPRITE_PX, "dirty rect {dirty:?} should hug the sprite");
        assert!(dirty.contains(Vec2::new(160.0, 119.0)));
        // Everything outside the dirty rects is still the transparent key.
        for y in 0..H as i32 {
            for x in 0..W as i32 {
                if !dirty.contains(Vec2::new(x as f32, y as f32)) {
                    assert_eq!(renderer.frame()[(y as u32 * W + x as u32) as usize], TRANSPARENT_KEY_RGB);
                }
            }
        }

        // Removing the cat clears its old pixels and leaves nothing dirty.
        world.pets.clear();
        renderer.render_world(&mut world, 0.0);
        assert!(renderer.dirty_rects().is_empty());
        assert!(renderer.frame().iter().all(|&p| p == TRANSPARENT_KEY_RGB));
    }

    #[test]
    fn merge_damage_combines_overlapping_boxes_only() {
        let mut rects = vec![
            Rect::new(10, 10, 20, 20),
            Rect::new(100, 10, 20, 20),
            Rect::new(25, 15, 20, 20),
            Rect::new(0, 0, 0, 0),
        ];
        merge_damage(&mut rects);
        assert_eq!(rects.len(), 2);
        assert!(rects.contains(&Rect::new(10, 10, 35, 25)));
        assert!(rects.contains(&Rect::new(100, 10, 20, 20)));
    }

    #[test]
    fn sprite_edge_constants_match_species_sizes() {
        assert_eq!(CAT_SPRITE_PX as f32, Species::Cat.sprite_size());
        assert_eq!(DOG_SPRITE_PX as f32, Species::Dog.sprite_size());
    }

    #[test]
    fn ground_shadow_anchors_each_pet_and_stays_inside_its_dirty_box() {
        let (mut world, mut renderer) = world_with_pet(0, Vec2::new(160.0, 220.0), 1);
        renderer.render_world(&mut world, 0.0);
        // Shadow fringe pixel: one row above the feet, 3 px left of center
        // (under the belly between the paws, clear of the crisp paw outline).
        assert!(
            renderer.frame()[217usize * W as usize..220usize * W as usize].contains(&SHADOW_RGB),
            "expected ground shadow pixels beneath the cat"
        );
        // The shadow never extends past the sprite's dirty rect.
        let dirty = renderer.dirty_bounds().unwrap();
        for y in 0..H as i32 {
            for x in 0..W as i32 {
                let p = renderer.frame()[(y as u32 * W + x as u32) as usize];
                if p == SHADOW_RGB {
                    assert!(dirty.contains(Vec2::new(x as f32, y as f32)));
                }
            }
        }
        // A dog gets the same shadow treatment under its 32px sprite.
        let mut world = World::new(W as f32, H as f32, 220.0, 1, false, false, 3);
        let personality = Personality::random(Species::Dog, &mut world.rng);
        world.pets.push(Pet::new(1, Species::Dog, 0, Vec2::new(160.0, 220.0), 1, personality));
        let mut renderer = Renderer::with_mode(W, H, PixelMode::ColorKey);
        renderer.render_world(&mut world, 0.0);
        let dog_has_shadow = (216usize..220usize).any(|y| {
            (150usize..170usize)
                .any(|x| renderer.frame()[y * W as usize + x] == SHADOW_RGB)
        });
        assert!(dog_has_shadow, "expected ground shadow pixels beneath the dog");
    }

    #[test]
    fn pet_state_selects_a_rendered_frame() {
        let (mut world, mut renderer) = world_with_pet(2, Vec2::new(160.0, 220.0), 1);
        world.pets[0].state = PetState::Sleep;
        renderer.render_world(&mut world, 0.0);
        let sleeping = renderer.frame().to_vec();
        world.pets[0].state = PetState::Sit;
        renderer.render_world(&mut world, 0.0);
        assert_ne!(sleeping, renderer.frame());
    }

    #[test]
    fn pet_outline_seals_edges_for_white_backgrounds_and_dog_has_no_face_holes() {
        // Every dog frame's muzzle/head rows (8..20) must have zero isolated '.' holes.
        for (fi, frame) in pat_dog_frames().iter().enumerate() {
            for r in 8..20 {
                let b = frame[r].as_bytes();
                for c in 1..b.len() - 1 {
                    if b[c] == b'.' {
                        let left_solid = b[c - 1] != b'.';
                        let right_solid = b[c + 1] != b'.';
                        assert!(
                            !(left_solid && right_solid && matches!(b[c - 1], b'w' | b'l' | b'b' | b'd')),
                            "dog frame {fi} row {r} col {c} has an interior hole"
                        );
                    }
                }
            }
        }
        // Check a Calico cat rendered in Alpha mode gets a crisp dark ink outline.
        let (mut world, _) = world_with_pet(2, Vec2::new(160.0, 220.0), 1);
        let mut renderer = Renderer::with_mode(W, H, PixelMode::Alpha);
        renderer.render_world(&mut world, 0.0);
        let outline_argb = PixelMode::Alpha.opaque(sprites::pet_palette(Species::Cat, 2)[b'o' as usize]);
        let outline_px = renderer.frame().iter().filter(|&&p| p == outline_argb).count();
        assert!(outline_px > 120, "expected bold dark outline pixels, got {outline_px}");
    }

    fn pat_dog_frames() -> &'static [&'static [&'static str]; patterns::DOG_FRAME_COUNT] {
        &patterns::DOG_FRAMES
    }

    #[test]
    fn pet_motion_offset_animates_gaits_and_drag_sway() {
        let mut rng = Rng::new(1);
        let mut pet = Pet::new(
            1,
            Species::Dog,
            0,
            Vec2::new(100.0, 200.0),
            1,
            Personality::random(Species::Dog, &mut rng),
        );
        pet.state = PetState::Run;
        pet.state_time = 1.5 / 14.0;
        assert!(pet_motion_offset(&pet, 2, 0.0).1 < 0, "gallop mid-stride should lift upward");

        pet.state = PetState::Dragged;
        pet.vel = Vec2::new(180.0, 0.0);
        assert!(pet_motion_offset(&pet, 2, 0.0).0 < 0, "dragged pet should trail behind motion");
    }
}
