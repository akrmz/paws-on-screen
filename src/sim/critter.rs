//! Ambient critters: buzzing flies, butterflies, and evening fireflies.

use crate::math::{Rng, Vec2};

pub const MAX_CRITTERS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CritterKind {
    Fly,
    Butterfly,
    Firefly,
}

impl CritterKind {
    pub fn is_catchable(self) -> bool {
        matches!(self, CritterKind::Fly)
    }

    pub fn hit_radius(self) -> f32 {
        match self {
            CritterKind::Fly => 7.0,
            CritterKind::Butterfly => 11.0,
            CritterKind::Firefly => 9.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Critter {
    pub id: u32,
    pub kind: CritterKind,
    pub pos: Vec2,
    /// Base drift velocity; sinusoidal terms are layered on top while updating.
    pub vel: Vec2,
    pub phase: f32,
    pub phase_speed: f32,
    pub wobble: f32,
    pub wobble_speed: f32,
    pub age: f32,
    pub life: f32,
    /// Palette variant for butterflies / fireflies.
    pub variant: u8,
    pub alive: bool,
}

impl Critter {
    pub fn new(id: u32, kind: CritterKind, pos: Vec2, bounds: Vec2, rng: &mut Rng) -> Self {
        let angle = rng.range(0.0, std::f32::consts::TAU);
        let (speed, life, wobble, phase_speed, wobble_speed) = match kind {
            CritterKind::Fly => (
                rng.range(70.0, 125.0),
                rng.range(12.0, 22.0),
                rng.range(35.0, 70.0),
                rng.range(7.0, 12.0),
                rng.range(6.0, 11.0),
            ),
            CritterKind::Butterfly => (
                rng.range(34.0, 58.0),
                rng.range(18.0, 30.0),
                rng.range(22.0, 40.0),
                rng.range(5.0, 8.0),
                rng.range(4.0, 7.0),
            ),
            CritterKind::Firefly => (
                rng.range(10.0, 22.0),
                rng.range(14.0, 26.0),
                rng.range(10.0, 22.0),
                rng.range(1.5, 3.0),
                rng.range(1.2, 2.5),
            ),
        };
        let mut vel = Vec2::new(angle.cos() * speed, angle.sin() * speed * 0.6);
        // Butterflies and fireflies tend to drift upward/outward gently at first.
        if matches!(kind, CritterKind::Butterfly | CritterKind::Firefly) {
            vel.y = -vel.y.abs().max(4.0);
        }
        let _ = bounds;
        Self {
            id,
            kind,
            pos,
            vel,
            phase: rng.range(0.0, std::f32::consts::TAU),
            phase_speed,
            wobble,
            wobble_speed,
            age: 0.0,
            life,
            variant: (rng.next_u32() % 4) as u8,
            alive: true,
        }
    }

    /// Advance the critter. `limit` is `(width, max_y)` in overlay-local pixels.
    /// Returns true when the critter bounced off a boundary.
    pub fn update(&mut self, dt: f32, limit: Vec2) -> bool {
        if !self.alive {
            return false;
        }
        self.age += dt;
        if self.age >= self.life {
            self.alive = false;
            return false;
        }
        self.phase += self.phase_speed * dt;
        let perp = Vec2::new(-self.vel.y, self.vel.x).normalized_or(Vec2::new(0.0, 1.0));
        let wobble = (self.phase * 0.9).sin() * self.wobble
            + (self.phase * 2.3 + 1.7).sin() * self.wobble * 0.35;
        let mut step = self.vel + perp * wobble;
        if self.kind == CritterKind::Firefly {
            // Lazy figure-eight drift.
            step.x += (self.phase * 0.6).cos() * 9.0;
            step.y += (self.phase * 0.8).sin() * 5.0;
        }
        self.pos += step * dt;

        let margin_x = 14.0;
        let top = 34.0;
        let bottom = (limit.y - 6.0).max(top + 20.0);
        let mut bounced = false;
        if self.pos.x < margin_x {
            self.pos.x = margin_x;
            self.vel.x = self.vel.x.abs();
            bounced = true;
        } else if self.pos.x > limit.x - margin_x {
            self.pos.x = limit.x - margin_x;
            self.vel.x = -self.vel.x.abs();
            bounced = true;
        }
        if self.pos.y < top {
            self.pos.y = top;
            self.vel.y = self.vel.y.abs() * 0.8;
            bounced = true;
        } else if self.pos.y > bottom {
            self.pos.y = bottom;
            self.vel.y = -self.vel.y.abs() * 0.8;
            bounced = true;
        }
        bounced
    }

    /// Predict a short time ahead; useful for stalking and pouncing.
    pub fn predicted_pos(&self, seconds: f32) -> Vec2 {
        self.pos + self.vel * seconds
    }

    /// Startled butterflies flutter away faster for a moment.
    pub fn startle(&mut self, away_from: Vec2, rng: &mut Rng) {
        let dir = (self.pos - away_from).normalized_or(Vec2::new(rng.sign(), -1.0));
        self.vel += dir * 70.0;
        let speed = self.vel.length();
        if speed > 140.0 {
            self.vel = self.vel * (140.0 / speed);
        }
        self.vel.y = self.vel.y.min(-20.0);
        self.phase_speed = (self.phase_speed + 2.0).min(12.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn critters_stay_inside_bounds() {
        let mut rng = Rng::new(9);
        let limit = Vec2::new(800.0, 600.0);
        for kind in [
            CritterKind::Fly,
            CritterKind::Butterfly,
            CritterKind::Firefly,
        ] {
            for i in 0..20 {
                let mut c = Critter::new(i, kind, Vec2::new(400.0, 300.0), limit, &mut rng);
                c.life = 1000.0;
                for _ in 0..2000 {
                    c.update(1.0 / 30.0, limit);
                    assert!(c.alive);
                    assert!(
                        c.pos.x >= 14.0 - 1e-3 && c.pos.x <= 800.0 - 14.0 + 1e-3,
                        "{kind:?} x={}",
                        c.pos.x
                    );
                    assert!(
                        c.pos.y >= 34.0 - 1e-3 && c.pos.y <= 594.0 + 1e-3,
                        "{kind:?} y={}",
                        c.pos.y
                    );
                }
            }
        }
    }

    #[test]
    fn critters_expire_after_their_lifetime() {
        let mut rng = Rng::new(3);
        let mut c = Critter::new(
            1,
            CritterKind::Fly,
            Vec2::new(100.0, 100.0),
            Vec2::new(800.0, 600.0),
            &mut rng,
        );
        c.life = 0.5;
        for _ in 0..40 {
            c.update(1.0 / 60.0, Vec2::new(800.0, 600.0));
        }
        assert!(!c.alive);
    }

    #[test]
    fn butterflies_startle_away_from_the_dog() {
        let mut rng = Rng::new(5);
        let mut b = Critter::new(
            1,
            CritterKind::Butterfly,
            Vec2::new(200.0, 200.0),
            Vec2::new(800.0, 600.0),
            &mut rng,
        );
        b.vel = Vec2::new(10.0, 0.0);
        b.startle(Vec2::new(180.0, 210.0), &mut rng);
        assert!(
            b.vel.x > 20.0,
            "butterfly should fly away from the dog: {:?}",
            b.vel
        );
        assert!(b.vel.y <= -20.0);
    }
}
