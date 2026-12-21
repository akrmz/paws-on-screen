//! Lightweight 2D toys: yarn balls, tennis balls, and fish/bone treats.

use crate::math::{Rect, Vec2};
use crate::sim::pet::Species;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToyKind {
    Yarn,
    Tennis,
    TreatFish,
    TreatBone,
}

impl ToyKind {
    pub fn is_ball(self) -> bool {
        matches!(self, ToyKind::Yarn | ToyKind::Tennis)
    }

    pub fn is_treat(self) -> bool {
        matches!(self, ToyKind::TreatFish | ToyKind::TreatBone)
    }

    pub fn is_yarn(self) -> bool {
        matches!(self, ToyKind::Yarn)
    }

    pub fn is_tennis(self) -> bool {
        matches!(self, ToyKind::Tennis)
    }

    /// Whether `species` wants to eat this treat.
    pub fn matches_diet(self, species: Species) -> bool {
        matches!(
            (self, species),
            (ToyKind::TreatFish, Species::Cat) | (ToyKind::TreatBone, Species::Dog)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToyStep {
    /// The toy bounced off the floor or a wall this step.
    pub bounced: bool,
    /// A falling treat just settled on the floor.
    pub landed: bool,
}

#[derive(Clone, Debug)]
pub struct Toy {
    pub id: u32,
    pub kind: ToyKind,
    /// Center position.
    pub pos: Vec2,
    pub vel: Vec2,
    pub radius: f32,
    pub age: f32,
    pub life: f32,
    pub alive: bool,
    /// Pet currently carrying this toy in its mouth.
    pub held_by: Option<u32>,
    pub spin: f32,
    pub was_airborne: bool,
}

const BALL_GRAVITY: f32 = 1500.0;
const TREAT_GRAVITY: f32 = 1000.0;
const RESTITUTION: f32 = 0.56;
const WALL_RESTITUTION: f32 = 0.62;
const FLOOR_FRICTION: f32 = 2.6;

impl Toy {
    pub fn new_ball(id: u32, kind: ToyKind, pos: Vec2, vel: Vec2, scale: u8) -> Self {
        let radius = 4.2 * scale.max(1) as f32;
        Self {
            id,
            kind,
            pos,
            vel,
            radius,
            age: 0.0,
            life: 26.0,
            alive: true,
            held_by: None,
            spin: 0.0,
            was_airborne: true,
        }
    }

    pub fn new_treat(id: u32, kind: ToyKind, pos: Vec2, vel: Vec2, scale: u8) -> Self {
        let radius = 4.5 * scale.max(1) as f32;
        Self {
            id,
            kind,
            pos,
            vel,
            radius,
            age: 0.0,
            life: 24.0,
            alive: true,
            held_by: None,
            spin: 0.0,
            was_airborne: true,
        }
    }

    pub fn is_ball(&self) -> bool {
        self.kind.is_ball()
    }

    pub fn is_held(&self) -> bool {
        self.held_by.is_some()
    }

    /// Advance free physics. Carried toys are positioned by the simulation and
    /// should not be passed to this method.
    pub fn update(&mut self, dt: f32, world_width: f32, floor_y: f32) -> ToyStep {
        let mut step = ToyStep {
            bounced: false,
            landed: false,
        };
        if !self.alive || self.held_by.is_some() {
            return step;
        }
        self.age += dt;
        if self.age >= self.life {
            self.alive = false;
            return step;
        }
        let gravity = if self.is_ball() {
            BALL_GRAVITY
        } else {
            TREAT_GRAVITY
        };
        self.vel.y += gravity * dt;
        self.pos += self.vel * dt;
        self.spin += self.vel.x * dt * 0.12;

        // Side walls.
        if self.pos.x < self.radius {
            self.pos.x = self.radius;
            if self.vel.x < 0.0 {
                self.vel.x = -self.vel.x * WALL_RESTITUTION;
                if self.is_ball() {
                    step.bounced = true;
                }
            }
        } else if self.pos.x > world_width - self.radius {
            self.pos.x = world_width - self.radius;
            if self.vel.x > 0.0 {
                self.vel.x = -self.vel.x * WALL_RESTITUTION;
                if self.is_ball() {
                    step.bounced = true;
                }
            }
        }
        // Ceiling: keep tossed toys on-screen.
        if self.pos.y < self.radius + 24.0 {
            self.pos.y = self.radius + 24.0;
            if self.vel.y < 0.0 {
                self.vel.y = -self.vel.y * 0.45;
            }
        }

        let rest_y = floor_y - self.radius;
        if self.pos.y >= rest_y {
            self.pos.y = rest_y;
            if self.is_ball() {
                if self.vel.y > 55.0 {
                    self.vel.y = -self.vel.y * RESTITUTION;
                    self.vel.x *= 0.86;
                    step.bounced = true;
                } else {
                    self.vel.y = 0.0;
                    // Rolling friction only applies on the floor.
                    let damping = (-FLOOR_FRICTION * dt).exp();
                    self.vel.x *= damping;
                    if self.vel.x.abs() < 4.0 {
                        self.vel.x = 0.0;
                    }
                    if self.was_airborne {
                        step.bounced = true;
                    }
                }
                self.was_airborne = self.pos.y < rest_y - 0.5 || self.vel.y < 0.0;
            } else {
                // Treats settle immediately with a tiny bounce.
                if self.was_airborne {
                    self.vel.y = -self.vel.y * 0.25;
                    if self.vel.y.abs() < 35.0 {
                        self.vel.y = 0.0;
                        self.vel.x = 0.0;
                        self.was_airborne = false;
                        step.landed = true;
                    }
                } else {
                    self.vel = Vec2::ZERO;
                }
            }
        } else {
            self.was_airborne = true;
        }

        // Clamp crazy impulses from excited pets.
        let max_speed = 520.0;
        if self.vel.length() > max_speed {
            self.vel = self.vel.clamp_length(max_speed);
        }
        step
    }

    /// Give the toy a kick (bat, dog drop, etc.) while clamping speed.
    pub fn impulse(&mut self, dv: Vec2) {
        if self.is_held() {
            return;
        }
        self.vel = (self.vel + dv).clamp_length(520.0);
        if self.is_ball() {
            self.was_airborne = true;
        }
    }

    /// Bounding box used for cursor capture and rendering culling.
    pub fn hit_rect(&self, scale: u8) -> Rect {
        let s = scale.max(1) as f32;
        let w = ((if self.is_ball() { 11.0 } else { 13.0 }) * s).round() as i32;
        let h = ((if self.is_ball() { 11.0 } else { 9.0 }) * s).round() as i32;
        Rect::from_center(self.pos, w, h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ball_bounces_on_floor_and_stays_in_bounds() {
        let mut ball = Toy::new_ball(
            1,
            ToyKind::Tennis,
            Vec2::new(400.0, 500.0),
            Vec2::new(300.0, 100.0),
            2,
        );
        let mut bounced = false;
        for _ in 0..600 {
            let step = ball.update(1.0 / 60.0, 800.0, 600.0);
            bounced |= step.bounced;
            assert!(ball.pos.x >= ball.radius - 1e-3 && ball.pos.x <= 800.0 - ball.radius + 1e-3);
            assert!(ball.pos.y <= 600.0 - ball.radius + 1e-3);
        }
        assert!(bounced, "ball should bounce at least once");
        // After 10 seconds the ball should be resting or very slow on the floor.
        assert!(
            ball.vel.length() < 40.0,
            "ball should settle: {:?}",
            ball.vel
        );
        assert!((ball.pos.y - (600.0 - ball.radius)).abs() < 0.5);
    }

    #[test]
    fn ball_clamps_extreme_impulses() {
        let mut ball = Toy::new_ball(1, ToyKind::Yarn, Vec2::new(400.0, 500.0), Vec2::ZERO, 2);
        for _ in 0..20 {
            ball.impulse(Vec2::new(500.0, -400.0));
            assert!(ball.vel.length() <= 520.0 + 1e-3);
        }
    }

    #[test]
    fn treat_falls_and_lands_on_taskbar() {
        let mut treat = Toy::new_treat(
            2,
            ToyKind::TreatFish,
            Vec2::new(300.0, 400.0),
            Vec2::new(0.0, 20.0),
            2,
        );
        let mut landed = false;
        for _ in 0..300 {
            let step = treat.update(1.0 / 60.0, 800.0, 600.0);
            landed |= step.landed;
        }
        assert!(landed);
        assert_eq!(treat.vel, Vec2::ZERO);
        assert!((treat.pos.y - (600.0 - treat.radius)).abs() < 0.01);
        assert!(treat.alive);
    }

    #[test]
    fn held_toys_are_not_simulated() {
        let mut ball = Toy::new_ball(
            1,
            ToyKind::Tennis,
            Vec2::new(100.0, 100.0),
            Vec2::new(50.0, 0.0),
            2,
        );
        ball.held_by = Some(7);
        let before = ball.pos;
        let step = ball.update(1.0 / 60.0, 800.0, 600.0);
        assert_eq!(ball.pos, before);
        assert!(!step.bounced);
    }

    #[test]
    fn toys_expire_after_lifetime() {
        let mut treat = Toy::new_treat(
            2,
            ToyKind::TreatBone,
            Vec2::new(300.0, 590.0),
            Vec2::ZERO,
            2,
        );
        treat.life = 0.25;
        for _ in 0..30 {
            treat.update(1.0 / 60.0, 800.0, 600.0);
        }
        assert!(!treat.alive);
    }

    #[test]
    fn treat_diets_match_species() {
        assert!(ToyKind::TreatFish.matches_diet(Species::Cat));
        assert!(!ToyKind::TreatFish.matches_diet(Species::Dog));
        assert!(ToyKind::TreatBone.matches_diet(Species::Dog));
        assert!(!ToyKind::TreatBone.matches_diet(Species::Cat));
        assert!(!ToyKind::Yarn.is_treat());
    }
}
