//! The living desktop world: pets, critters, toys, cursor interactions and
//! social play. This module is completely OS-agnostic and deterministic for a
//! given seed, which keeps it straightforward to unit-test.

use crate::math::{Rng, Vec2};
use crate::sim::critter::{Critter, CritterKind, MAX_CRITTERS};
use crate::sim::pet::{
    random_quip, Emote, JumpArc, Personality, Pet, PetState, Species, SpeechContext, Surface,
    GRAVITY, LAND_SQUASH_TIME, STRETCH_TIME,
};
use crate::sim::toy::{Toy, ToyKind};

pub const FIXED_DT: f32 = 1.0 / 60.0;
pub const MAX_TOYS: usize = 14;
pub const MAX_BALLS: usize = 6;

/// Global cursor sample handed to the simulation each fixed step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CursorInput {
    pub pos: Vec2,
    pub left_down: bool,
    pub inside: bool,
}

impl CursorInput {
    pub fn hidden() -> Self {
        Self::default()
    }
}

/// A walkable top edge of an application window, in overlay-local pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Perch {
    pub hwnd: u64,
    pub x0: f32,
    pub x1: f32,
    pub y: f32,
}

impl Perch {
    pub fn width(&self) -> f32 {
        (self.x1 - self.x0).max(0.0)
    }
}

/// Visual events emitted by the simulation and consumed by the particle system.
#[derive(Clone, Debug, PartialEq)]
pub enum SimEventKind {
    Hearts { count: u8 },
    Poof,
    Dust { count: u8 },
    Sparkle,
    Crumbs { count: u8 },
    Zzz,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SimEvent {
    pub kind: SimEventKind,
    pub pos: Vec2,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CursorState {
    pub pos: Vec2,
    pub prev: Vec2,
    pub velocity: Vec2,
    pub speed: f32,
    pub down: bool,
    pub prev_down: bool,
    pub inside: bool,
    pub valid: bool,
    /// Seconds since the cursor last moved noticeably.
    pub idle_time: f32,
    /// Accumulated rapid-wiggle energy; decays over time.
    pub wiggle: f32,
}

#[derive(Clone, Debug)]
struct SocialAction {
    kind: SocialKind,
    a: usize,
    b: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SocialKind {
    SharedNap,
    CatTag,
    DogInvite,
    DogBounce,
    Groom,
}

pub struct World {
    pub width: f32,
    pub height: f32,
    pub floor_y: f32,
    pub time: f32,
    pub rng: Rng,
    pub pets: Vec<Pet>,
    pub critters: Vec<Critter>,
    pub toys: Vec<Toy>,
    pub perches: Vec<Perch>,
    pub focus_mode: bool,
    pub evening: bool,
    pub pet_scale: u8,
    pub laser_on: bool,
    pub cursor: CursorState,
    pub dragging: Option<u32>,
    /// Toy currently grabbed & carried by the user's cursor.
    pub dragging_toy: Option<u32>,
    /// Whether pets display short comic speech bubbles when reacting or chatting.
    pub show_speech_bubbles: bool,
    /// Local hour of day (0..=23) for morning / late-night personality quips.
    pub hour: u8,
    /// Lifetime count of balls/toys tossed or flung by the user (persisted).
    pub total_throws: u32,
    /// Lifetime count of pets stroked / double-clicked (persisted).
    pub total_pats: u32,
    events: Vec<SimEvent>,
    next_pet_id: u32,
    next_toy_id: u32,
    next_critter_id: u32,
    spawn_counter: u32,
    critter_timer: f32,
    social_timer: f32,
    balls_thrown: u32,
}

impl World {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        width: f32,
        height: f32,
        floor_y: f32,
        scale: u8,
        focus_mode: bool,
        evening: bool,
        seed: u64,
    ) -> Self {
        let width = width.max(320.0);
        let height = height.max(240.0);
        let floor_y = floor_y.clamp(120.0, height);
        Self {
            width,
            height,
            floor_y,
            time: 0.0,
            rng: Rng::new(seed),
            pets: Vec::new(),
            critters: Vec::new(),
            toys: Vec::new(),
            perches: Vec::new(),
            focus_mode,
            evening,
            pet_scale: scale.clamp(1, 3),
            laser_on: false,
            cursor: CursorState::default(),
            dragging: None,
            dragging_toy: None,
            show_speech_bubbles: true,
            hour: 12,
            total_throws: 0,
            total_pats: 0,
            events: Vec::new(),
            next_pet_id: 1,
            next_toy_id: 1,
            next_critter_id: 1,
            spawn_counter: 0,
            critter_timer: 1.6,
            social_timer: 1.4,
            balls_thrown: 0,
        }
    }

    // ---------------------------------------------------------------------
    // Public control API
    // ---------------------------------------------------------------------

    pub fn scale_f(&self) -> f32 {
        self.pet_scale.clamp(1, 3) as f32
    }

    pub fn drain_events(&mut self) -> Vec<SimEvent> {
        std::mem::take(&mut self.events)
    }

    /// Move pending events into a caller-owned scratch buffer (zero allocation per frame).
    pub fn drain_events_into(&mut self, out: &mut Vec<SimEvent>) {
        out.clear();
        out.append(&mut self.events);
    }

    /// Helper to emit a species-appropriate speech bubble when enabled.
    fn say_pet(&mut self, pet: &mut Pet, ctx: SpeechContext, duration: f32, force: bool) {
        if !self.show_speech_bubbles {
            return;
        }
        if !force && pet.chat_cooldown > 0.0 {
            return;
        }
        let text = random_quip(pet.species, ctx, &mut self.rng);
        pet.say(text, duration);
        pet.chat_cooldown = if force { 1.4 } else { self.rng.range(3.5, 6.0) };
    }

    /// "Look at Me!" command: every awake pet turns right toward `at`, pops up
    /// excitedly with a cute emote, and says something directly to the user!
    pub fn look_at_me(&mut self, at: Vec2) {
        let s = self.scale_f();
        let n = self.pets.len();
        for i in 0..n {
            let mut pet = self.pets[i].clone();
            if pet.is_dragged() || pet.peek_timer > 0.0 {
                continue;
            }
            if pet.state == PetState::Sleep && !self.focus_mode {
                pet.stretch_timer = STRETCH_TIME * 0.65;
            }
            pet.set_facing_from_dx(at.x - pet.pos.x);
            pet.head_turn = if at.x >= pet.pos.x { 1 } else { -1 };
            pet.look_at_me_timer = self.rng.range(2.4, 3.4);
            pet.target = None;
            pet.target_toy = None;
            pet.target_critter = None;
            pet.target_pet = None;
            if !self.focus_mode && !pet.is_airborne() && pet.jump.is_none() {
                if pet.species.is_dog() && self.rng.chance(0.55) {
                    pet.go(PetState::PlayBow, 1.1);
                } else {
                    pet.go(PetState::Sit, 2.2);
                }
            }
            pet.show_emote(
                if self.rng.chance(0.5) {
                    Emote::Heart
                } else {
                    Emote::Exclaim
                },
                1.4,
            );
            self.say_pet(&mut pet, SpeechContext::LookAtMe, 2.4, true);
            pet.next_think = self.time + self.rng.range(2.2, 3.2);
            let center = pet.body_center(self.pet_scale);
            self.emit(SimEventKind::Sparkle, center + Vec2::new(0.0, -8.0 * s));
            self.pets[i] = pet;
        }
    }

    /// Pop and remove a single toy under `pos` (right-click interaction).
    pub fn remove_toy_at(&mut self, pos: Vec2) -> bool {
        let Some(idx) = self.toy_at(pos) else {
            return false;
        };
        let toy = self.toys.remove(idx);
        if self.dragging_toy == Some(toy.id) {
            self.dragging_toy = None;
        }
        self.emit(SimEventKind::Poof, toy.pos);
        self.emit(SimEventKind::Sparkle, toy.pos);

        // Nearby pets who were eyeing or carrying that toy react adorably!
        let n = self.pets.len();
        let mut reacted = 0;
        for i in 0..n {
            let mut pet = self.pets[i].clone();
            let involved = pet.target_toy == Some(toy.id)
                || pet.carried_toy == Some(toy.id)
                || pet.body_center(self.pet_scale).distance(toy.pos) < 160.0;
            if pet.target_toy == Some(toy.id) {
                pet.target_toy = None;
                pet.target = None;
            }
            if pet.carried_toy == Some(toy.id) {
                pet.carried_toy = None;
            }
            if involved && reacted < 2 && !pet.is_dragged() && pet.state != PetState::Sleep {
                pet.set_facing_from_dx(toy.pos.x - pet.pos.x);
                pet.show_emote(Emote::Question, 1.3);
                self.say_pet(&mut pet, SpeechContext::BallGone, 1.9, true);
                pet.next_think = self.time + 0.9;
                reacted += 1;
            }
            self.pets[i] = pet;
        }
        true
    }

    /// Remove every toy currently on screen with a burst of sparkles & poofs.
    pub fn clear_toys(&mut self) -> usize {
        self.dragging_toy = None;
        let removed = std::mem::take(&mut self.toys);
        let count = removed.len();
        for t in &removed {
            self.emit(SimEventKind::Poof, t.pos);
        }
        if count == 0 {
            return 0;
        }
        let n = self.pets.len();
        let mut spoke = false;
        for i in 0..n {
            let mut pet = self.pets[i].clone();
            let had_toy = pet.target_toy.take().is_some() || pet.carried_toy.take().is_some();
            if had_toy && !pet.is_dragged() && pet.state != PetState::Sleep {
                pet.target = None;
                pet.go(PetState::Idle, 0.4);
                pet.show_emote(Emote::Question, 1.2);
                if !spoke {
                    self.say_pet(&mut pet, SpeechContext::BallGone, 1.9, true);
                    spoke = true;
                }
            }
            self.pets[i] = pet;
        }
        count
    }

    /// Summon awake pets to trot/gallop playfully toward `target`.
    pub fn call_pets_to(&mut self, target: Vec2) {
        if self.focus_mode {
            return;
        }
        let s = self.scale_f();
        let spread = 24.0 * s;
        let n = self.pets.len();
        for idx in 0..n {
            let mut pet = self.pets[idx].clone();
            if pet.is_dragged() || pet.is_airborne() || pet.peek_timer > 0.0 {
                continue;
            }
            if pet.state == PetState::Sleep {
                pet.stretch_timer = STRETCH_TIME * 0.7;
            }
            let side = if idx % 2 == 0 { -1.0 } else { 1.0 };
            let offset = side * ((idx as f32 / 2.0).floor() * spread);
            let m = pet.edge_margin() * s;
            let dest_x = (target.x + offset).clamp(m, (self.width - m).max(m));
            pet.target = Some(Vec2::new(dest_x, self.floor_y));
            pet.target_toy = None;
            pet.target_critter = None;
            pet.target_pet = None;
            pet.set_facing_from_dx(dest_x - pet.pos.x);
            pet.go(PetState::Run, 4.0);
            pet.show_emote(Emote::Exclaim, 0.9);
            if idx < 2 || self.rng.chance(0.4) {
                self.say_pet(&mut pet, SpeechContext::LookAtMe, 1.9, idx == 0);
            }
            pet.next_think = self.time + 2.5;
            self.pets[idx] = pet;
        }
    }

    /// Spin trick: every awake pet does a silly rapid spin with dizzy quips & sparkles!
    pub fn spin_all_pets(&mut self) {
        let s = self.scale_f();
        let n = self.pets.len();
        for i in 0..n {
            let mut pet = self.pets[i].clone();
            if pet.is_dragged() || pet.peek_timer > 0.0 {
                continue;
            }
            if pet.state == PetState::Sleep && !self.focus_mode {
                pet.stretch_timer = 0.0;
            }
            pet.spin_timer = self.rng.range(0.85, 1.25);
            pet.show_emote(Emote::Bolt, 1.1);
            self.say_pet(&mut pet, SpeechContext::Spin, 1.8, true);
            let center = pet.body_center(self.pet_scale);
            self.emit(SimEventKind::Sparkle, center + Vec2::new(0.0, -6.0 * s));
            self.pets[i] = pet;
        }
    }

    /// Nap Time!: dramatic synchronized group flop into a cozy nap.
    pub fn nap_all_pets(&mut self) {
        let n = self.pets.len();
        for i in 0..n {
            let mut pet = self.pets[i].clone();
            if pet.is_dragged() || pet.is_airborne() || pet.jump.is_some() || pet.peek_timer > 0.0 {
                continue;
            }
            pet.spin_timer = 0.0;
            pet.faceplant_timer = 0.35;
            let d = self.rng.range(8.0, 14.0);
            self.put_to_sleep(&mut pet, d);
            if i < 2 || self.rng.chance(0.5) {
                self.say_pet(&mut pet, SpeechContext::Nap, 2.0, true);
            }
            self.pets[i] = pet;
        }
    }

    /// Handle a double-click near a pet: joyful little hop, heart emote, speech and sparkles.
    /// Clicking the same pet 5 times fast triggers the hilarious MEGA BOING combo Easter egg!
    pub fn double_click_pet(&mut self, pos: Vec2) -> bool {
        let Some(idx) = self.pet_at(pos) else {
            return false;
        };
        let s = self.scale_f();
        let mut pet = self.pets[idx].clone();
        if pet.is_dragged() {
            return false;
        }
        pet.combo_clicks = if pet.combo_timer > 0.0 {
            pet.combo_clicks.saturating_add(1)
        } else {
            1
        };
        pet.combo_timer = 1.6;
        let is_combo = pet.combo_clicks >= 3; // 3 double-clicks or rapid taps = MEGA BOING!
        if is_combo {
            pet.combo_clicks = 0;
            pet.combo_timer = 0.0;
            pet.spin_timer = 1.1;
        }

        let hop = (if is_combo { 46.0 } else { 28.0 }) * s;
        let pet_id = pet.id;
        let center = pet.body_center(self.pet_scale);
        let start = pet.pos;
        if matches!(pet.surface, Surface::Floor | Surface::Perch(_)) {
            let dur = if is_combo { 0.52 } else { 0.36 };
            pet.jump = Some(JumpArc::new(start, start, start.y - hop, dur, pet.surface));
            pet.go(PetState::Jump, dur);
        } else {
            pet.go(PetState::PlayBow, 0.5);
        }
        pet.show_emote(Emote::Heart, 1.4);
        self.say_pet(
            &mut pet,
            if is_combo {
                SpeechContext::Combo
            } else {
                SpeechContext::Petted
            },
            2.1,
            true,
        );
        pet.next_think = self.time + 1.2;
        self.pets[idx] = pet;
        self.total_pats = self.total_pats.saturating_add(1);
        self.dragging = self.dragging.filter(|&id| id != pet_id);
        self.emit(
            SimEventKind::Hearts {
                count: if is_combo { 6 } else { 3 },
            },
            center,
        );
        self.emit(SimEventKind::Sparkle, center);
        if is_combo {
            self.emit(SimEventKind::Dust { count: 4 }, start);
            self.emit(
                SimEventKind::Sparkle,
                center + Vec2::new(-10.0 * s, -8.0 * s),
            );
            self.emit(
                SimEventKind::Sparkle,
                center + Vec2::new(10.0 * s, -8.0 * s),
            );
        }
        true
    }

    /// Party mode: wake everyone up, trigger playful zoomies with sparkles,
    /// and toss a joyful shower of yarn/tennis balls.
    pub fn trigger_party(&mut self) {
        if self.focus_mode {
            return;
        }
        let s = self.scale_f();
        for i in 0..3 {
            let x = self.width * (0.25 + 0.25 * i as f32);
            let y = (self.floor_y - 120.0 * s).max(60.0);
            if i % 2 == 0 {
                self.toss_yarn(Vec2::new(x, y));
            } else {
                self.toss_tennis(Vec2::new(x, y));
            }
        }
        let n = self.pets.len();
        let mut sparkles = Vec::new();
        for i in 0..n {
            let mut pet = self.pets[i].clone();
            if pet.is_dragged() || pet.is_airborne() || pet.peek_timer > 0.0 {
                continue;
            }
            if pet.state == PetState::Sleep {
                pet.stretch_timer = STRETCH_TIME * 0.6;
            }
            let tx = self
                .rng
                .range(48.0 * s, (self.width - 48.0 * s).max(49.0 * s));
            pet.target = Some(Vec2::new(tx, self.floor_y));
            pet.set_facing_from_dx(tx - pet.pos.x);
            pet.go(PetState::Run, self.rng.range(2.8, 4.5));
            pet.show_emote(Emote::Bolt, 1.2);
            if i < 3 || self.rng.chance(0.5) {
                self.say_pet(&mut pet, SpeechContext::Party, 2.2, true);
            }
            sparkles.push(pet.body_center(self.pet_scale));
            self.pets[i] = pet;
        }
        for pos in sparkles {
            self.emit(SimEventKind::Sparkle, pos);
        }
    }

    /// Concise human-readable mood label for hover tooltips.
    pub fn pet_mood_label(pet: &Pet) -> &'static str {
        if pet.look_at_me_timer > 0.0 {
            return "Looking!";
        }
        match pet.state {
            PetState::Sleep => "Napping",
            PetState::Petted => "Happy",
            PetState::Eat => "Munching",
            PetState::Stalk => "Stalking",
            PetState::Pounce => "Pouncing!",
            PetState::Run => "Zoomies!",
            PetState::PlayBow => "Playful",
            PetState::Dragged => "Weee!",
            PetState::Jump | PetState::Fall => "Flying",
            PetState::Sit => {
                if matches!(pet.surface, Surface::Perch(_)) {
                    "Perching"
                } else {
                    "Chilling"
                }
            }
            PetState::Walk => "Exploring",
            PetState::Idle => {
                if matches!(pet.surface, Surface::Perch(_)) {
                    "Perching"
                } else {
                    "Relaxing"
                }
            }
        }
    }

    fn emit(&mut self, kind: SimEventKind, pos: Vec2) {
        self.events.push(SimEvent { kind, pos });
    }

    pub fn set_scale(&mut self, scale: u8) {
        self.pet_scale = scale.clamp(1, 3);
    }

    /// Update screen bounds, e.g. after a display change.
    pub fn resize(&mut self, width: f32, height: f32, floor_y: f32) {
        self.width = width.max(320.0);
        self.height = height.max(240.0);
        self.floor_y = floor_y.clamp(120.0, self.height);
        let s = self.scale_f();
        for pet in &mut self.pets {
            let m = pet.edge_margin() * s;
            pet.pos.x = pet.pos.x.clamp(m, (self.width - m).max(m));
            match pet.surface {
                Surface::Floor => pet.pos.y = self.floor_y,
                Surface::Perch(_) => {}
                Surface::Air => pet.pos.y = pet.pos.y.min(self.floor_y),
            }
        }
        for toy in &mut self.toys {
            toy.pos.x = toy.pos.x.clamp(toy.radius, self.width - toy.radius);
            toy.pos.y = toy.pos.y.min(self.floor_y - toy.radius);
        }
    }

    /// Replace the current window perches. Pets validate their surface on the
    /// next step, so moved/closed windows make them hop down under gravity.
    pub fn set_perches(&mut self, perches: Vec<Perch>) {
        let s = self.scale_f();
        self.perches = perches
            .into_iter()
            .filter_map(|mut p| {
                p.x0 = p.x0.clamp(0.0, self.width);
                p.x1 = p.x1.clamp(0.0, self.width);
                p.y = p.y.clamp(20.0, self.floor_y - 24.0);
                if p.x1 - p.x0 >= 60.0 * s {
                    Some(p)
                } else {
                    None
                }
            })
            .take(12)
            .collect();
    }

    /// Reset transient cursor state after resuming from hidden/fullscreen.
    pub fn reset_cursor(&mut self) {
        self.cursor = CursorState::default();
    }

    /// Synchronize the cast with the requested cat/dog counts. Extras leave with
    /// a poof; newcomers arrive with a poof (cats may peek in from screen edges).
    pub fn sync_population(&mut self, cats: u8, dogs: u8) {
        let cats = (cats as usize).min(12);
        let dogs = (dogs as usize).min(12);
        let mut have_cats = self.pets.iter().filter(|p| p.species.is_cat()).count();
        let mut have_dogs = self.pets.iter().filter(|p| p.species.is_dog()).count();

        // Despawn extras, newest first, preferring non-dragged pets.
        for species in [Species::Cat, Species::Dog] {
            let (want, have) = if species.is_cat() {
                (cats, &mut have_cats)
            } else {
                (dogs, &mut have_dogs)
            };
            while *have > want {
                let idx = self
                    .pets
                    .iter()
                    .rposition(|p| p.species == species && self.dragging != Some(p.id))
                    .or_else(|| self.pets.iter().rposition(|p| p.species == species));
                let Some(idx) = idx else { break };
                let pet = self.pets.remove(idx);
                if self.dragging == Some(pet.id) {
                    self.dragging = None;
                }
                self.emit(SimEventKind::Poof, pet.body_center(self.pet_scale));
                *have -= 1;
            }
        }

        // Spawn newcomers.
        for _ in 0..cats.saturating_sub(have_cats) {
            self.spawn_pet(Species::Cat, !self.pets.is_empty());
        }
        for _ in 0..dogs.saturating_sub(have_dogs) {
            self.spawn_pet(Species::Dog, false);
        }
    }

    fn spawn_pet(&mut self, species: Species, allow_edge_entry: bool) {
        let s = self.scale_f();
        let breed = ((self.spawn_counter as usize) + self.rng.index(species.breed_count()))
            % species.breed_count();
        self.spawn_counter = self.spawn_counter.wrapping_add(1);
        let personality = Personality::random(species, &mut self.rng);
        let id = self.next_pet_id;
        self.next_pet_id += 1;

        let margin = 46.0 * s;
        let edge_entry = species.is_cat() && allow_edge_entry && self.rng.chance(0.65);
        let (pos, facing, peek_timer, peek_side) = if edge_entry {
            let side = if self.rng.chance(0.5) { -1 } else { 1 };
            let x = if side < 0 {
                -4.0 * s
            } else {
                self.width + 4.0 * s
            };
            (
                Vec2::new(x, self.floor_y),
                -side as i8,
                self.rng.range(1.2, 2.0),
                side as i8,
            )
        } else {
            let x = self
                .rng
                .range(margin, (self.width - margin).max(margin + 1.0));
            let facing = if self.rng.chance(0.5) { 1 } else { -1 };
            (Vec2::new(x, self.floor_y), facing, 0.0, 0)
        };

        let mut pet = Pet::new(id, species, breed, pos, facing, personality);
        pet.next_think = self.time + self.rng.range(0.9, 1.8);
        pet.peek_timer = peek_timer;
        pet.peek_side = peek_side;
        if pet.peek_timer > 0.0 {
            pet.state = PetState::Sit;
            pet.state_duration = peek_timer;
            pet.show_emote(Emote::Question, 1.2);
            if self.show_speech_bubbles {
                pet.say("Soon...", 1.6);
            }
        }
        if self.focus_mode {
            pet.force_state(PetState::Sleep, self.rng.range(8.0, 12.0));
            pet.peek_timer = 0.0;
            pet.peek_side = 0;
            pet.pos.x = pos.x.clamp(margin, (self.width - margin).max(margin + 1.0));
            pet.show_emote(Emote::Zzz, 1.4);
        }
        self.emit(SimEventKind::Poof, pet.body_center(self.pet_scale));
        self.pets.push(pet);
    }

    pub fn toggle_laser(&mut self) {
        if !self.laser_on && self.focus_mode {
            return;
        }
        self.laser_on = !self.laser_on;
        if !self.laser_on {
            for pet in &mut self.pets {
                if pet.species.is_cat()
                    && matches!(pet.state, PetState::Stalk | PetState::Run)
                    && pet.target_critter.is_none()
                    && pet.target_toy.is_none()
                    && pet.target_pet.is_none()
                {
                    pet.target = None;
                    pet.go(PetState::Idle, 0.25);
                    pet.show_emote(Emote::Question, 0.9);
                    pet.next_think = self.time + self.rng.range(0.4, 1.0);
                }
            }
        }
    }

    pub fn set_laser(&mut self, on: bool) {
        if self.laser_on != on {
            self.toggle_laser();
        }
    }

    /// Focus mode: clear distractions and put everyone down for a calm nap.
    pub fn set_focus_mode(&mut self, enabled: bool) {
        if self.focus_mode == enabled {
            return;
        }
        self.focus_mode = enabled;
        if enabled {
            self.laser_on = false;
            self.cancel_drag();
            let critters = std::mem::take(&mut self.critters);
            for c in critters {
                self.emit(SimEventKind::Poof, c.pos);
            }
            let toys = std::mem::take(&mut self.toys);
            for t in toys {
                self.emit(SimEventKind::Poof, t.pos);
            }
            let n = self.pets.len();
            for i in 0..n {
                let mut pet = self.pets[i].clone();
                pet.target = None;
                pet.target_pet = None;
                pet.target_toy = None;
                pet.target_critter = None;
                pet.vel = Vec2::ZERO;
                pet.pounce_goal = None;
                if pet.peek_timer > 0.0 {
                    let s = self.scale_f();
                    let inside_x = if pet.peek_side < 0 {
                        28.0 * s
                    } else {
                        self.width - 28.0 * s
                    };
                    pet.pos.x = inside_x.clamp(28.0 * s, (self.width - 28.0 * s).max(28.0 * s));
                    pet.peek_timer = 0.0;
                    pet.peek_side = 0;
                    pet.jump = None;
                    pet.surface = Surface::Floor;
                }
                if !pet.is_dragged() && !pet.is_airborne() && pet.jump.is_none() {
                    let duration = self.rng.range(9.0, 13.0);
                    self.put_to_sleep(&mut pet, duration);
                }
                self.pets[i] = pet;
            }
        } else {
            self.critter_timer = 2.0;
            self.social_timer = 1.5;
            for pet in &mut self.pets {
                if pet.state == PetState::Sleep {
                    pet.state_time = 0.0;
                    pet.state_duration = self.rng.range(0.8, 2.2);
                }
            }
        }
    }

    pub fn toss_ball_auto(&mut self, at: Vec2) {
        let cats = self.pets.iter().filter(|p| p.species.is_cat()).count();
        let dogs = self.pets.iter().filter(|p| p.species.is_dog()).count();
        self.balls_thrown = self.balls_thrown.wrapping_add(1);
        if dogs > 0 && cats == 0 {
            self.toss_tennis(at);
        } else if cats > 0 && dogs == 0 {
            self.toss_yarn(at);
        } else if self.balls_thrown.is_multiple_of(2) {
            self.toss_tennis(at);
        } else {
            self.toss_yarn(at);
        }
    }

    fn ball_origin(&self, at: Vec2) -> Vec2 {
        let s = self.scale_f();
        Vec2::new(
            at.x.clamp(36.0 * s, (self.width - 36.0 * s).max(36.0 * s)),
            at.y.clamp(60.0 * s, (self.floor_y - 50.0 * s).max(60.0 * s)),
        )
    }

    fn trim_balls(&mut self) {
        while self.toys.iter().filter(|t| t.is_ball()).count() >= MAX_BALLS {
            let Some(idx) = self
                .toys
                .iter()
                .position(|t| t.is_ball() && t.held_by.is_none())
            else {
                break;
            };
            let toy = self.toys.remove(idx);
            for pet in &mut self.pets {
                if pet.target_toy == Some(toy.id) {
                    pet.target_toy = None;
                }
            }
        }
    }

    pub fn toss_yarn(&mut self, at: Vec2) {
        if self.focus_mode {
            return;
        }
        self.trim_balls();
        let s = self.scale_f();
        let pos = self.ball_origin(at);
        let vel = Vec2::new(
            self.rng.range(-170.0, 170.0),
            self.rng.range(-430.0, -280.0),
        );
        let id = self.next_toy_id;
        self.next_toy_id += 1;
        self.toys
            .push(Toy::new_ball(id, ToyKind::Yarn, pos, vel, s as u8));
        self.emit(SimEventKind::Sparkle, pos);
    }

    pub fn toss_tennis(&mut self, at: Vec2) {
        if self.focus_mode {
            return;
        }
        self.trim_balls();
        let s = self.scale_f();
        let pos = self.ball_origin(at);
        let vel = Vec2::new(
            self.rng.range(-190.0, 190.0),
            self.rng.range(-450.0, -300.0),
        );
        let id = self.next_toy_id;
        self.next_toy_id += 1;
        self.toys
            .push(Toy::new_ball(id, ToyKind::Tennis, pos, vel, s as u8));
        self.emit(SimEventKind::Sparkle, pos);
    }

    /// Drop a fish treat for cats and/or a bone for dogs near `at`.
    pub fn drop_treats(&mut self, at: Vec2) {
        if self.focus_mode {
            return;
        }
        let s = self.scale_f();
        let has_cats = self.pets.iter().any(|p| p.species.is_cat());
        let has_dogs = self.pets.iter().any(|p| p.species.is_dog());
        if !has_cats && !has_dogs {
            return;
        }
        let base_x = at.x.clamp(40.0 * s, (self.width - 40.0 * s).max(40.0 * s));
        let y = (at.y - 18.0 * s).clamp(50.0, (self.floor_y - 26.0 * s).max(50.0));
        let mut kinds = Vec::new();
        if has_cats && has_dogs {
            kinds.push((ToyKind::TreatFish, -18.0 * s));
            kinds.push((ToyKind::TreatBone, 18.0 * s));
        } else if has_cats {
            kinds.push((ToyKind::TreatFish, 0.0));
        } else {
            kinds.push((ToyKind::TreatBone, 0.0));
        }
        for (kind, dx) in kinds {
            let id = self.next_toy_id;
            self.next_toy_id += 1;
            let x = (base_x + dx).clamp(20.0 * s, (self.width - 20.0 * s).max(20.0 * s));
            let pos = Vec2::new(x, y);
            let vel = Vec2::new(self.rng.range(-25.0, 25.0), 20.0);
            self.toys.push(Toy::new_treat(id, kind, pos, vel, s as u8));
            self.emit(SimEventKind::Sparkle, pos);
        }
        while self.toys.len() > MAX_TOYS {
            let Some(idx) = self
                .toys
                .iter()
                .position(|t| t.held_by.is_none() && t.kind.is_treat())
                .or_else(|| self.toys.iter().position(|t| t.held_by.is_none()))
            else {
                break;
            };
            let toy = self.toys.remove(idx);
            for pet in &mut self.pets {
                if pet.target_toy == Some(toy.id) {
                    pet.target_toy = None;
                }
            }
        }
    }

    /// Release any active pet or toy drag immediately (used before hiding or pausing).
    pub fn cancel_drag(&mut self) {
        if let Some(id) = self.dragging.take() {
            if let Some(idx) = self.pets.iter().position(|p| p.id == id) {
                let mut pet = self.pets[idx].clone();
                self.release_dragged_pet(&mut pet);
                self.pets[idx] = pet;
            }
        }
        if let Some(tid) = self.dragging_toy.take() {
            if let Some(toy) = self.toys.iter_mut().find(|t| t.id == tid) {
                toy.was_airborne = true;
            }
        }
    }

    // ---------------------------------------------------------------------
    // Hit testing (used for click-through toggling and pickup)
    // ---------------------------------------------------------------------

    pub fn pet_at(&self, pos: Vec2) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (i, pet) in self.pets.iter().enumerate() {
            if pet.hit_rect(self.pet_scale).contains(pos) {
                let d = pet.body_center(self.pet_scale).distance_sq(pos);
                if best.is_none_or(|(_, bd)| d < bd) {
                    best = Some((i, d));
                }
            }
        }
        best.map(|(i, _)| i)
    }

    /// Hit-test any alive toy (including a ball currently carried in a pet's mouth,
    /// so the user can playfully snatch it back!).
    pub fn toy_at(&self, pos: Vec2) -> Option<usize> {
        self.toys
            .iter()
            .position(|t| t.alive && t.hit_rect(self.pet_scale).inflate(3, 3).contains(pos))
    }

    /// Whether the overlay must capture the pointer at `pos`. When false the
    /// window stays 100% click-through.
    pub fn wants_pointer_capture(&self, pos: Vec2) -> bool {
        if self.dragging.is_some() || self.dragging_toy.is_some() {
            return true;
        }
        if self.laser_on {
            // Laser mode only reads the global cursor; never block desktop clicks.
            return false;
        }
        self.pet_at(pos).is_some() || self.toy_at(pos).is_some()
    }

    /// True when nothing needs a 30 FPS cadence (all pets napping, nothing moving).
    pub fn is_quiet(&self) -> bool {
        if self.laser_on || !self.critters.is_empty() || self.dragging_toy.is_some() {
            return false;
        }
        if self
            .toys
            .iter()
            .any(|t| t.alive && (t.vel.length() > 2.0 || t.held_by.is_some()))
        {
            return false;
        }
        self.pets.iter().all(|p| {
            p.state == PetState::Sleep
                && p.peek_timer <= 0.0
                && p.speech.is_none()
                && p.look_at_me_timer <= 0.0
                && p.spin_timer <= 0.0
                && p.faceplant_timer <= 0.0
        })
    }

    pub fn sleeping_pet_count(&self) -> usize {
        self.pets
            .iter()
            .filter(|p| p.state == PetState::Sleep)
            .count()
    }

    // ---------------------------------------------------------------------
    // Main update
    // ---------------------------------------------------------------------

    pub fn update(&mut self, dt: f32, input: CursorInput) {
        if dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.05);
        self.time += dt;
        self.update_cursor(dt, input);
        self.validate_surfaces();
        self.update_drag();
        if self.focus_mode {
            self.maintain_focus();
        } else {
            self.update_critter_spawner(dt);
        }
        self.update_toys(dt);
        self.update_critters(dt);
        let n = self.pets.len();
        for i in 0..n {
            let mut pet = self.pets[i].clone();
            self.step_pet(&mut pet, dt);
            self.pets[i] = pet;
        }
        if !self.focus_mode {
            self.update_social(dt);
        }
        self.separate_pets();
        self.cleanup();
        self.cursor.prev_down = self.cursor.down;
    }

    fn update_cursor(&mut self, dt: f32, input: CursorInput) {
        let inside = input.inside;
        let pos = if inside {
            Vec2::new(
                input.pos.x.clamp(0.0, self.width - 0.01),
                input.pos.y.clamp(0.0, self.height - 0.01),
            )
        } else {
            self.cursor.pos
        };
        if !self.cursor.valid {
            self.cursor.valid = true;
            self.cursor.prev = pos;
            self.cursor.pos = pos;
            self.cursor.velocity = Vec2::ZERO;
            self.cursor.speed = 0.0;
            self.cursor.inside = inside;
            self.cursor.down = input.left_down && inside;
            // Do not swallow a genuine click that lands on the very first cursor
            // sample (common on Wayland / WSLg where input arrives on entry).
            self.cursor.prev_down = false;
            self.cursor.idle_time = 0.0;
            self.cursor.wiggle = 0.0;
            return;
        }
        self.cursor.prev = self.cursor.pos;
        self.cursor.pos = pos;
        self.cursor.inside = inside;
        let was_down = self.cursor.down;
        self.cursor.down = input.left_down && inside;
        let _ = was_down;
        if inside {
            let raw_vel = (pos - self.cursor.prev) / dt;
            self.cursor.velocity = self.cursor.velocity.lerp(raw_vel, 0.5);
            self.cursor.speed = raw_vel.length();
            if self.cursor.speed > 420.0 {
                self.cursor.wiggle = (self.cursor.wiggle + dt * 2.6).min(2.0);
                self.cursor.idle_time = 0.0;
            } else {
                self.cursor.wiggle = (self.cursor.wiggle - dt * 1.1).max(0.0);
                if self.cursor.speed > 35.0 {
                    self.cursor.idle_time = 0.0;
                } else {
                    self.cursor.idle_time += dt;
                }
            }
        } else {
            self.cursor.velocity = Vec2::ZERO;
            self.cursor.speed = 0.0;
            self.cursor.wiggle = (self.cursor.wiggle - dt).max(0.0);
            self.cursor.idle_time += dt;
        }
    }

    fn validate_surfaces(&mut self) {
        let s = self.scale_f();
        let width = self.width;
        let floor_y = self.floor_y;
        let perches = &self.perches;
        for pet in &mut self.pets {
            if pet.is_dragged() {
                continue;
            }
            match pet.surface {
                Surface::Perch(id) => {
                    let perch = perches.iter().find(|p| p.hwnd == id).copied();
                    let invalid = match perch {
                        None => true,
                        Some(p) => {
                            (pet.pos.y - p.y).abs() > 2.5
                                || pet.pos.x < p.x0 - 7.0 * s
                                || pet.pos.x > p.x1 + 7.0 * s
                        }
                    };
                    if invalid {
                        pet.surface = Surface::Air;
                        pet.jump = None;
                        pet.vel = Vec2::new(pet.facing as f32 * 24.0, 0.0);
                        pet.target = None;
                        pet.target_pet = None;
                        pet.target_toy = None;
                        pet.target_critter = None;
                        pet.pounce_goal = None;
                        pet.go(PetState::Fall, 0.0);
                        pet.show_emote(Emote::Question, 1.4);
                    } else if let Some(p) = perch {
                        pet.pos.y = p.y;
                        pet.pos.x = pet
                            .pos
                            .x
                            .clamp(p.x0 + 6.0 * s, (p.x1 - 6.0 * s).max(p.x0 + 6.0 * s));
                    }
                }
                Surface::Floor => {
                    let m = pet.edge_margin() * s;
                    pet.pos.y = floor_y;
                    pet.pos.x = pet.pos.x.clamp(m, (width - m).max(m));
                }
                Surface::Air => {}
            }
        }
    }

    fn update_drag(&mut self) {
        let press_edge = self.cursor.inside && self.cursor.down && !self.cursor.prev_down;
        if press_edge && !self.laser_on && self.dragging.is_none() && self.dragging_toy.is_none() {
            // Prefer grabbing a toy if clicked directly (even out of a pet's mouth!),
            // otherwise grab the pet.
            if let Some(tidx) = self.toy_at(self.cursor.pos) {
                self.begin_drag_toy(tidx);
            } else if let Some(idx) = self.pet_at(self.cursor.pos) {
                self.begin_drag(idx);
            }
        }

        // ---- active toy drag & fling -------------------------------------
        if let Some(tid) = self.dragging_toy {
            let Some(tidx) = self.toys.iter().position(|t| t.id == tid && t.alive) else {
                self.dragging_toy = None;
                return;
            };
            if !self.cursor.down {
                self.dragging_toy = None;
                let throw_vel = (self.cursor.velocity * 0.72).clamp_length(520.0);
                let toy = &mut self.toys[tidx];
                toy.vel = throw_vel;
                toy.was_airborne = true;
                if throw_vel.length() > 40.0 {
                    self.total_throws = self.total_throws.saturating_add(1);
                }
                let pos = toy.pos;
                self.emit(SimEventKind::Sparkle, pos);
                return;
            }
            let r = self.toys[tidx].radius;
            let new_pos = Vec2::new(
                self.cursor.pos.x.clamp(r, (self.width - r).max(r)),
                self.cursor
                    .pos
                    .y
                    .clamp(r + 12.0, (self.floor_y - r).max(r + 12.0)),
            );
            let dx = new_pos.x - self.toys[tidx].pos.x;
            let toy = &mut self.toys[tidx];
            toy.pos = new_pos;
            toy.vel = self.cursor.velocity * 0.25;
            toy.spin += dx * 0.14;
            toy.age = 0.0; // Never expire while the user is actively holding it!
            toy.was_airborne = true;

            // Nearby awake pets watch the held ball eagerly!
            let is_ball = toy.is_ball();
            if is_ball {
                let n = self.pets.len();
                for i in 0..n {
                    let mut pet = self.pets[i].clone();
                    if pet.is_dragged() || pet.state == PetState::Sleep || pet.is_airborne() {
                        continue;
                    }
                    let dist = pet.body_center(self.pet_scale).distance(new_pos);
                    if dist < 340.0 {
                        pet.set_facing_from_dx(new_pos.x - pet.pos.x);
                        pet.head_turn = if new_pos.x >= pet.pos.x { 1 } else { -1 };
                        if pet.speech.is_none() && self.rng.chance(0.015) {
                            self.say_pet(&mut pet, SpeechContext::BallHeld, 1.8, false);
                        }
                        self.pets[i] = pet;
                    }
                }
            }
            return;
        }

        // ---- active pet drag ---------------------------------------------
        let Some(id) = self.dragging else { return };
        let Some(idx) = self.pets.iter().position(|p| p.id == id) else {
            self.dragging = None;
            return;
        };
        if !self.cursor.down {
            self.dragging = None;
            let mut pet = self.pets[idx].clone();
            self.release_dragged_pet(&mut pet);
            self.pets[idx] = pet;
            return;
        }
        let s = self.scale_f();
        let offset = self.pets[idx].drag_offset;
        let margin = self.pets[idx].edge_margin() * s;
        let top = (self.pets[idx].sprite_size() + 2.0) * s;
        let new_x = (self.cursor.pos.x + offset.x).clamp(margin, (self.width - margin).max(margin));
        let new_y = (self.cursor.pos.y + offset.y).clamp(top, self.floor_y);
        let dx = new_x - self.pets[idx].pos.x;
        let pet = &mut self.pets[idx];
        pet.set_facing_from_dx(dx);
        pet.vel = Vec2::new(pet.vel.x * 0.65 + (dx * 18.0) * 0.35, 0.0);
        pet.pos = Vec2::new(new_x, new_y);
        pet.state = PetState::Dragged;
    }

    fn begin_drag_toy(&mut self, tidx: usize) {
        let tid = self.toys[tidx].id;
        let prev_holder = self.toys[tidx].held_by.take();
        self.toys[tidx].age = 0.0;
        self.toys[tidx].vel = Vec2::ZERO;
        self.toys[tidx].was_airborne = true;
        let tpos = self.toys[tidx].pos;
        self.dragging_toy = Some(tid);
        self.emit(SimEventKind::Sparkle, tpos);

        // If snatched from a pet's mouth, the pet acts surprised and begs for a throw!
        if let Some(hid) = prev_holder {
            if let Some(idx) = self.pets.iter().position(|p| p.id == hid) {
                let mut pet = self.pets[idx].clone();
                pet.carried_toy = None;
                pet.target_toy = None;
                pet.go(PetState::PlayBow, 1.0);
                pet.show_emote(Emote::Exclaim, 1.1);
                self.say_pet(&mut pet, SpeechContext::BallHeld, 2.0, true);
                self.pets[idx] = pet;
            }
        } else if self.toys[tidx].is_ball() {
            // Wake up the interest of the closest awake pet!
            let closest = self
                .pets
                .iter()
                .enumerate()
                .filter(|(_, p)| !p.is_dragged() && p.state != PetState::Sleep)
                .min_by(|(_, a), (_, b)| {
                    a.body_center(self.pet_scale)
                        .distance_sq(tpos)
                        .total_cmp(&b.body_center(self.pet_scale).distance_sq(tpos))
                })
                .map(|(i, _)| i);
            if let Some(idx) = closest {
                let mut pet = self.pets[idx].clone();
                pet.set_facing_from_dx(tpos.x - pet.pos.x);
                pet.show_emote(Emote::Exclaim, 1.0);
                self.say_pet(&mut pet, SpeechContext::BallHeld, 1.8, false);
                self.pets[idx] = pet;
            }
        }
    }

    fn begin_drag(&mut self, idx: usize) {
        let s = self.scale_f();
        let mut pet = self.pets[idx].clone();
        if let Some(tid) = pet.carried_toy.take() {
            if let Some(toy) = self.toys.iter_mut().find(|t| t.id == tid) {
                toy.held_by = None;
                toy.vel = Vec2::new(pet.facing as f32 * 50.0, -60.0);
                toy.was_airborne = true;
            }
        }
        pet.target = None;
        pet.target_pet = None;
        pet.target_toy = None;
        pet.target_critter = None;
        pet.jump = None;
        pet.pounce_goal = None;
        pet.peek_timer = 0.0;
        pet.peek_side = 0;
        pet.look_at_me_timer = 0.0;
        pet.vel = Vec2::ZERO;
        let raw = pet.pos - self.cursor.pos;
        pet.drag_offset = Vec2::new(
            raw.x.clamp(-13.0 * s, 13.0 * s),
            raw.y.clamp(-(pet.sprite_size() - 2.0) * s, -2.0 * s),
        );
        pet.go(PetState::Dragged, 0.0);
        pet.surface = Surface::Air;
        pet.show_emote(Emote::Question, 1.0);
        self.say_pet(&mut pet, SpeechContext::PickedUp, 1.7, true);
        self.pets[idx] = pet;
        self.dragging = Some(self.pets[idx].id);
    }

    fn release_dragged_pet(&mut self, pet: &mut Pet) {
        let (land_y, landing) = self.landing_surface_below(pet.pos.x, pet.pos.y - 0.5);
        pet.vel = Vec2::new(
            (self.cursor.velocity.x * 0.35).clamp(-220.0, 220.0),
            (self.cursor.velocity.y * 0.25).clamp(-240.0, 0.0),
        );
        if pet.pos.y >= land_y - 1.0 && pet.vel.y >= -40.0 {
            pet.pos.y = land_y;
            pet.surface = landing;
            pet.vel = Vec2::ZERO;
            pet.land_timer = LAND_SQUASH_TIME;
            pet.go(PetState::Idle, 0.5);
            pet.next_think = self.time + self.rng.range(0.4, 0.9);
            self.emit(SimEventKind::Dust { count: 2 }, pet.pos);
            self.say_pet(pet, SpeechContext::Landed, 1.5, false);
            if self.focus_mode {
                self.put_to_sleep(pet, 9.0);
            }
        } else {
            pet.surface = Surface::Air;
            pet.jump = None;
            pet.go(PetState::Fall, 0.0);
        }
    }

    /// Closest surface at or below `from_y` under column `x`.
    fn landing_surface_below(&self, x: f32, from_y: f32) -> (f32, Surface) {
        let s = self.scale_f();
        let mut best_y = self.floor_y;
        let mut best = Surface::Floor;
        for p in &self.perches {
            if x >= p.x0 - 2.0 * s && x <= p.x1 + 2.0 * s && p.y >= from_y - 1.0 && p.y < best_y {
                best_y = p.y;
                best = Surface::Perch(p.hwnd);
            }
        }
        (best_y, best)
    }

    fn maintain_focus(&mut self) {
        let n = self.pets.len();
        for i in 0..n {
            let mut pet = self.pets[i].clone();
            if pet.is_dragged() {
                self.pets[i] = pet;
                continue;
            }
            if pet.peek_timer > 0.0 {
                let s = self.scale_f();
                let x = if pet.peek_side < 0 {
                    28.0 * s
                } else {
                    self.width - 28.0 * s
                };
                pet.pos.x = x.clamp(28.0 * s, (self.width - 28.0 * s).max(28.0 * s));
                pet.pos.y = self.floor_y;
                pet.surface = Surface::Floor;
                pet.peek_timer = 0.0;
                pet.peek_side = 0;
                self.put_to_sleep(&mut pet, 9.0);
            } else if pet.state == PetState::Sleep {
                if pet.state_duration < 6.0 {
                    pet.state_time = 0.0;
                    pet.state_duration = self.rng.range(7.0, 11.0);
                }
            } else if !pet.is_airborne() && pet.jump.is_none() && pet.state != PetState::Petted {
                let duration = self.rng.range(8.0, 12.0);
                self.put_to_sleep(&mut pet, duration);
            }
            self.pets[i] = pet;
        }
    }

    fn update_critter_spawner(&mut self, dt: f32) {
        if self.critters.len() >= MAX_CRITTERS {
            return;
        }
        self.critter_timer -= dt;
        if self.critter_timer > 0.0 {
            return;
        }
        self.critter_timer = self.rng.range(2.2, 4.8);
        let roll = self.rng.next_f32();
        let kind = if self.evening {
            if roll < 0.45 {
                CritterKind::Firefly
            } else if roll < 0.78 {
                CritterKind::Fly
            } else {
                CritterKind::Butterfly
            }
        } else if roll < 0.62 {
            CritterKind::Fly
        } else {
            CritterKind::Butterfly
        };
        let s = self.scale_f();
        let pos = match kind {
            CritterKind::Fly => {
                if self.rng.chance(0.5) {
                    let side = if self.rng.chance(0.5) { -1.0 } else { 1.0 };
                    Vec2::new(
                        if side < 0.0 { 20.0 } else { self.width - 20.0 },
                        self.rng.range(
                            self.height * 0.16,
                            (self.floor_y - 70.0 * s).max(self.height * 0.2),
                        ),
                    )
                } else {
                    Vec2::new(
                        self.rng.range(40.0, (self.width - 40.0).max(41.0)),
                        self.rng.range(
                            self.height * 0.16,
                            (self.floor_y - 90.0 * s).max(self.height * 0.2),
                        ),
                    )
                }
            }
            CritterKind::Butterfly => Vec2::new(
                self.rng.range(40.0, (self.width - 40.0).max(41.0)),
                self.rng.range(
                    self.height * 0.14,
                    (self.floor_y - 140.0 * s).max(self.height * 0.2),
                ),
            ),
            CritterKind::Firefly => Vec2::new(
                self.rng.range(40.0, (self.width - 40.0).max(41.0)),
                self.rng.range(
                    self.height * 0.35,
                    (self.floor_y - 50.0 * s).max(self.height * 0.4),
                ),
            ),
        };
        let id = self.next_critter_id;
        self.next_critter_id += 1;
        let limit = Vec2::new(self.width, self.floor_y - 6.0);
        self.critters
            .push(Critter::new(id, kind, pos, limit, &mut self.rng));
    }

    fn update_critters(&mut self, dt: f32) {
        let limit = Vec2::new(self.width, self.floor_y - 6.0);
        for c in &mut self.critters {
            c.update(dt, limit);
        }
    }

    fn update_toys(&mut self, dt: f32) {
        let width = self.width;
        let floor_y = self.floor_y;
        let s = self.scale_f();
        let dragged = self.dragging_toy;
        let mut bonks: Vec<(usize, Vec2)> = Vec::new();
        for toy in &mut self.toys {
            if !toy.alive || dragged == Some(toy.id) {
                continue;
            }
            if let Some(holder) = toy.held_by {
                if let Some(pet) = self.pets.iter().find(|p| p.id == holder) {
                    let f = pet.facing as f32;
                    toy.pos = Vec2::new(
                        pet.pos.x + f * pet.species.mouth_x() * s,
                        pet.pos.y - pet.species.mouth_y() * s,
                    );
                    continue;
                }
                toy.held_by = None;
                toy.was_airborne = true;
            }
            let step = toy.update(dt, width, floor_y);
            if step.bounced && toy.is_ball() {
                self.events.push(SimEvent {
                    kind: SimEventKind::Dust { count: 2 },
                    pos: toy.pos,
                });
            }
            if step.landed {
                self.events.push(SimEvent {
                    kind: SimEventKind::Dust { count: 2 },
                    pos: toy.pos,
                });
            }

            // Fast-moving balls gently bonk pets for a hilarious playful reaction!
            if toy.is_ball() && toy.vel.length_sq() > 260.0 * 260.0 {
                for (pi, pet) in self.pets.iter().enumerate() {
                    if pet.is_dragged() || pet.is_airborne() {
                        continue;
                    }
                    let center = pet.body_center(self.pet_scale);
                    if center.distance(toy.pos) < 13.0 * s + toy.radius {
                        let away = (toy.pos - center).normalized_or(Vec2::new(0.0, -1.0));
                        toy.vel = Vec2::new(away.x * 180.0, -180.0);
                        toy.was_airborne = true;
                        bonks.push((pi, toy.pos));
                        break;
                    }
                }
            }
        }
        for (pi, pos) in bonks {
            let mut pet = self.pets[pi].clone();
            pet.show_emote(Emote::Exclaim, 1.0);
            if pet.state != PetState::Sleep {
                self.say_pet(&mut pet, SpeechContext::Bonked, 1.4, true);
                let hop = 16.0 * s;
                let start = pet.pos;
                if matches!(pet.surface, Surface::Floor | Surface::Perch(_)) {
                    pet.jump = Some(JumpArc::new(start, start, start.y - hop, 0.28, pet.surface));
                    pet.go(PetState::Jump, 0.28);
                }
            }
            self.emit(SimEventKind::Sparkle, pos);
            self.pets[pi] = pet;
        }
    }

    fn cleanup(&mut self) {
        // Toys whose lifetime ran out poof; consumed treats are already gone.
        let expired: Vec<Vec2> = self
            .toys
            .iter()
            .filter(|t| !t.alive && t.age >= t.life)
            .map(|t| t.pos)
            .collect();
        for pos in expired {
            self.emit(SimEventKind::Poof, pos);
        }
        self.toys.retain(|t| t.alive);
        self.critters.retain(|c| c.alive);
        // Zero-allocation orphan cleanup (toy list is capped at MAX_TOYS = 14).
        for i in 0..self.toys.len() {
            if let Some(holder) = self.toys[i].held_by {
                let tid = self.toys[i].id;
                let still_carried = self
                    .pets
                    .iter()
                    .any(|p| p.id == holder && p.carried_toy == Some(tid));
                if !still_carried {
                    self.toys[i].held_by = None;
                    self.toys[i].was_airborne = true;
                }
            }
        }
        for pet in &mut self.pets {
            if let Some(tid) = pet.target_toy {
                if !self.toys.iter().any(|t| t.id == tid) {
                    pet.target_toy = None;
                }
            }
            if let Some(tid) = pet.carried_toy {
                if !self.toys.iter().any(|t| t.id == tid) {
                    pet.carried_toy = None;
                }
            }
        }
        let _ = self.next_pet_id;
    }

    // ---------------------------------------------------------------------
    // Per-pet step
    // ---------------------------------------------------------------------

    fn step_pet(&mut self, pet: &mut Pet, dt: f32) {
        let s = self.scale_f();
        pet.state_time += dt;
        if let Some(e) = pet.emote.as_mut() {
            e.time_left -= dt;
            if e.time_left <= 0.0 {
                pet.emote = None;
            }
        }
        if let Some(sp) = pet.speech.as_mut() {
            sp.time_left -= dt;
            if sp.time_left <= 0.0 {
                pet.speech = None;
            }
        }
        pet.chat_cooldown = (pet.chat_cooldown - dt).max(0.0);
        pet.look_at_me_timer = (pet.look_at_me_timer - dt).max(0.0);
        pet.spin_timer = (pet.spin_timer - dt).max(0.0);
        pet.faceplant_timer = (pet.faceplant_timer - dt).max(0.0);
        if pet.combo_timer > 0.0 {
            pet.combo_timer = (pet.combo_timer - dt).max(0.0);
            if pet.combo_timer == 0.0 {
                pet.combo_clicks = 0;
            }
        }
        pet.bat_cooldown = (pet.bat_cooldown - dt).max(0.0);
        pet.social_cooldown = (pet.social_cooldown - dt).max(0.0);
        pet.emit_timer -= dt;
        pet.land_timer = (pet.land_timer - dt).max(0.0);
        pet.stretch_timer = (pet.stretch_timer - dt).max(0.0);

        if pet.is_dragged() {
            return;
        }

        // Subtle cursor tracking: turn toward a nearby moving cursor when calm.
        let cursor_recent = self.cursor.inside && self.cursor.idle_time < 1.4;
        let dx_cursor = self.cursor.pos.x - pet.pos.x;
        pet.head_turn =
            if cursor_recent && dx_cursor.abs() > 8.0 && dx_cursor.abs() < 250.0 + 50.0 * s {
                if dx_cursor > 0.0 {
                    1
                } else {
                    -1
                }
            } else {
                0
            };
        if cursor_recent
            && pet.state.is_calm()
            && (dx_cursor * pet.facing as f32) < -26.0 * s
            && dx_cursor.abs() < 270.0 + 50.0 * s
        {
            pet.facing = -pet.facing;
        }

        // Edge-peeking cats sit just off-screen, then hop in.
        if pet.peek_timer > 0.0 {
            pet.peek_timer -= dt;
            if pet.peek_timer <= 0.0 {
                pet.peek_timer = 0.0;
                let side = pet.peek_side;
                pet.peek_side = 0;
                let end_x = if side < 0 {
                    27.0 * s
                } else {
                    self.width - 27.0 * s
                };
                let end = Vec2::new(
                    end_x.clamp(27.0 * s, (self.width - 27.0 * s).max(27.0 * s)),
                    self.floor_y,
                );
                let apex = self.floor_y - pet.sprite_size() * s;
                self.start_jump_arc(pet, end, Surface::Floor, apex, 0.55);
                pet.show_emote(Emote::Heart, 0.9);
            }
            return;
        }

        // Scripted jump arcs (perch hops, drop-offs, edge entry).
        if pet.state == PetState::Jump {
            if let Some(mut arc) = pet.jump {
                arc.t = (arc.t + dt / arc.duration).min(1.0);
                let p = arc.sample(arc.t);
                pet.set_facing_from_dx(p.x - pet.pos.x);
                pet.pos = p;
                if arc.t >= 1.0 {
                    let target = arc.target_surface;
                    let valid = match target {
                        Surface::Perch(id) => self.perches.iter().any(|p| {
                            p.hwnd == id
                                && (p.y - arc.end.y).abs() < 3.5
                                && arc.end.x >= p.x0 - 8.0 * s
                                && arc.end.x <= p.x1 + 8.0 * s
                        }),
                        Surface::Floor => true,
                        Surface::Air => false,
                    };
                    pet.jump = None;
                    if valid {
                        pet.surface = target;
                        pet.pos = arc.end;
                        pet.land_timer = LAND_SQUASH_TIME;
                        pet.go(PetState::Idle, 0.45);
                        pet.next_think = self.time + self.rng.range(0.45, 1.05);
                        self.emit(SimEventKind::Dust { count: 3 }, pet.pos);
                        if self.focus_mode {
                            self.put_to_sleep(pet, 9.0);
                        }
                    } else {
                        pet.surface = Surface::Air;
                        pet.go(PetState::Fall, 0.0);
                    }
                } else {
                    pet.jump = Some(arc);
                }
                return;
            }
        }

        // Ballistic airborne states (Pounce, Fall, ballistic Jump).
        if pet.state.is_airborne() {
            self.step_airborne(pet, dt);
            return;
        }

        self.snap_to_surface(pet);

        // Petting check runs before state logic so any calm pet can be stroked.
        if pet.state != PetState::Petted {
            self.check_petting(pet, dt);
            if pet.state == PetState::Petted {
                return;
            }
        }

        // Focus mode keeps everyone napping except briefly while petted/eating.
        if self.focus_mode {
            match pet.state {
                PetState::Petted => {
                    self.step_petted(pet, dt);
                    return;
                }
                PetState::Eat => {
                    self.step_eating(pet, dt);
                    return;
                }
                PetState::Sleep => {
                    if pet.state_duration < 6.0 {
                        pet.state_time = 0.0;
                        pet.state_duration = self.rng.range(7.0, 11.0);
                    }
                    self.emit_sleep_zzz(pet);
                    return;
                }
                _ => {
                    let duration = self.rng.range(8.0, 12.0);
                    self.put_to_sleep(pet, duration);
                    return;
                }
            }
        }

        // Laser pointer overrides cat decisions; dogs keep being playful and
        // glance curiously toward the pulsing red dot.
        if self.laser_on && self.cursor.inside {
            if pet.species.is_cat() {
                self.step_laser_cat(pet, dt);
                return;
            }
            if pet.state.is_calm() {
                pet.set_facing_from_dx(self.cursor.pos.x - pet.pos.x);
                pet.head_turn = if self.cursor.pos.x >= pet.pos.x {
                    1
                } else {
                    -1
                };
            }
        }

        match pet.state {
            PetState::Sleep => self.step_sleep(pet, dt),
            PetState::Petted => self.step_petted(pet, dt),
            PetState::Eat => self.step_eating(pet, dt),
            PetState::PlayBow => self.step_playbow(pet, dt),
            PetState::Stalk => {
                if !self.maybe_take_opportunity(pet) {
                    self.step_stalk(pet, dt);
                }
            }
            PetState::Sit => {
                if !self.maybe_take_opportunity(pet) && pet.state_finished() {
                    pet.go(PetState::Idle, 0.0);
                    pet.next_think = self.time + self.rng.range(0.25, 0.8);
                }
            }
            PetState::Walk => self.step_walk(pet, dt),
            PetState::Run => self.step_run(pet, dt),
            PetState::Idle => {
                if self.maybe_take_opportunity(pet) {
                    return;
                }
                let wiggle = pet.species.is_cat()
                    && self.cursor.inside
                    && self.cursor.wiggle > 0.4
                    && self.cursor.pos.distance(pet.body_center(self.pet_scale)) < 135.0 + 35.0 * s;
                if wiggle {
                    pet.target = Some(self.cursor.pos);
                    pet.target_pet = None;
                    pet.target_toy = None;
                    pet.target_critter = None;
                    pet.go(PetState::Stalk, 0.55);
                    pet.show_emote(Emote::Exclaim, 0.9);
                    self.cursor.wiggle = (self.cursor.wiggle - 0.35).max(0.0);
                } else if pet.state_finished() || self.time >= pet.next_think {
                    self.think(pet);
                }
            }
            _ => {}
        }
    }

    fn snap_to_surface(&self, pet: &mut Pet) {
        let s = self.scale_f();
        match pet.surface {
            Surface::Floor => {
                let m = pet.edge_margin() * s;
                pet.pos.y = self.floor_y;
                pet.pos.x = pet.pos.x.clamp(m, (self.width - m).max(m));
            }
            Surface::Perch(id) => {
                if let Some(p) = self.perches.iter().find(|p| p.hwnd == id) {
                    pet.pos.y = p.y;
                    pet.pos.x = pet
                        .pos
                        .x
                        .clamp(p.x0 + 8.0 * s, (p.x1 - 8.0 * s).max(p.x0 + 8.0 * s));
                }
            }
            Surface::Air => {}
        }
    }

    fn check_petting(&mut self, pet: &mut Pet, dt: f32) {
        if self.laser_on || !self.cursor.inside || self.cursor.down || self.dragging.is_some() {
            pet.pet_progress = (pet.pet_progress - dt * 2.0).max(0.0);
            return;
        }
        let gentle = (14.0..=360.0).contains(&self.cursor.speed);
        if gentle && pet.hit_rect(self.pet_scale).contains(self.cursor.pos) {
            pet.pet_progress += dt;
            if pet.pet_progress >= 0.26 {
                let s = self.scale_f();
                pet.pet_progress = 0.0;
                pet.target = None;
                pet.target_pet = None;
                pet.target_toy = None;
                pet.target_critter = None;
                pet.jump = None;
                pet.pounce_goal = None;
                pet.vel = Vec2::ZERO;
                pet.go(PetState::Petted, 2.6);
                pet.emit_timer = 0.0;
                pet.show_emote(Emote::Heart, 1.2);
                self.total_pats = self.total_pats.saturating_add(1);
                self.say_pet(pet, SpeechContext::Petted, 1.9, false);
                self.emit(
                    SimEventKind::Hearts { count: 2 },
                    pet.pos + Vec2::new(0.0, -(pet.sprite_size() + 2.0) * s),
                );
            }
        } else {
            pet.pet_progress = (pet.pet_progress - dt * 1.5).max(0.0);
        }
    }

    fn step_sleep(&mut self, pet: &mut Pet, dt: f32) {
        let _ = dt;
        // Fast cursor swipe right over a napping pet gently stirs them awake!
        if !self.focus_mode
            && self.cursor.inside
            && self.cursor.speed > 520.0
            && pet.hit_rect(self.pet_scale).contains(self.cursor.pos)
        {
            pet.stretch_timer = STRETCH_TIME * 0.6;
            pet.go(PetState::Sit, 1.4);
            pet.show_emote(Emote::Question, 1.0);
            self.say_pet(pet, SpeechContext::WakeUp, 1.8, false);
            pet.next_think = self.time + 1.2;
            return;
        }
        self.emit_sleep_zzz(pet);
        if pet.state_finished() {
            pet.stretch_timer = STRETCH_TIME;
            pet.go(PetState::Idle, 0.0);
            if self.rng.chance(0.45) {
                self.say_pet(pet, SpeechContext::WakeUp, 1.7, false);
            }
            pet.next_think = self.time + self.rng.range(0.2, 0.7);
        }
    }

    fn emit_sleep_zzz(&mut self, pet: &mut Pet) {
        if pet.emit_timer <= 0.0 {
            let s = self.scale_f();
            pet.emit_timer = self.rng.range(1.3, 1.9);
            pet.show_emote(Emote::Zzz, 1.5);
            self.emit(
                SimEventKind::Zzz,
                pet.pos + Vec2::new(pet.facing as f32 * 9.0 * s, -(pet.sprite_size() + 2.0) * s),
            );
        }
    }

    fn put_to_sleep(&mut self, pet: &mut Pet, duration: f32) {
        if pet.is_dragged() || pet.is_airborne() || pet.jump.is_some() {
            return;
        }
        pet.target = None;
        pet.target_pet = None;
        pet.target_toy = None;
        pet.target_critter = None;
        pet.pounce_goal = None;
        pet.vel = Vec2::ZERO;
        pet.go(PetState::Sleep, duration.max(2.0));
        pet.emit_timer = self.rng.range(0.4, 0.9);
        pet.show_emote(Emote::Zzz, 1.4);
    }

    fn step_petted(&mut self, pet: &mut Pet, dt: f32) {
        let s = self.scale_f();
        let _ = dt;
        // Lean into the hand: keep facing the cursor while it strokes us.
        if self.cursor.inside {
            pet.set_facing_from_dx(self.cursor.pos.x - pet.pos.x);
        }
        if pet.emit_timer <= 0.0 {
            pet.emit_timer = 0.42;
            pet.show_emote(Emote::Heart, 0.9);
            let jitter = self.rng.range(-8.0, 8.0);
            self.emit(
                SimEventKind::Hearts { count: 1 },
                pet.pos + Vec2::new(jitter * s, -(pet.sprite_size() + 3.0) * s),
            );
        }
        // Keep purring while the user keeps stroking gently.
        if self.cursor.inside
            && !self.cursor.down
            && (14.0..=360.0).contains(&self.cursor.speed)
            && pet.hit_rect(self.pet_scale).contains(self.cursor.pos)
        {
            pet.state_duration = pet.state_duration.max(0.7);
        }
        if pet.state_finished() {
            if self.focus_mode {
                self.put_to_sleep(pet, 9.0);
            } else {
                pet.go(PetState::Sit, 1.0);
                pet.next_think = self.time + 1.1;
            }
        }
    }

    fn step_eating(&mut self, pet: &mut Pet, dt: f32) {
        let _ = dt;
        let s = self.scale_f();
        if pet.emit_timer <= 0.0 {
            pet.emit_timer = 0.48;
            self.emit(
                SimEventKind::Crumbs { count: 2 },
                pet.pos + Vec2::new(pet.facing as f32 * 8.0 * s, -4.0 * s),
            );
        }
        if pet.state_finished() {
            let duration = self.rng.range(6.5, 10.0);
            self.put_to_sleep(pet, duration);
            pet.show_emote(Emote::Heart, 1.4);
        }
    }

    fn step_playbow(&mut self, pet: &mut Pet, dt: f32) {
        let _ = dt;
        if !pet.state_finished() {
            return;
        }
        if let Some(tid) = pet.target_pet {
            let accepted = self
                .pets
                .iter()
                .find(|p| p.id == tid)
                .is_some_and(|p| p.state == PetState::Run && !p.is_dragged());
            if accepted {
                pet.go(PetState::Run, 2.5);
                pet.target_pet = Some(tid);
                pet.show_emote(Emote::Bolt, 1.1);
            } else {
                pet.target_pet = None;
                pet.go(PetState::Idle, 0.45);
                pet.show_emote(Emote::Question, 1.4);
                pet.next_think = self.time + 0.9;
            }
        } else {
            pet.go(PetState::Idle, 0.3);
        }
    }

    fn step_laser_cat(&mut self, pet: &mut Pet, dt: f32) {
        let s = self.scale_f();
        let target = self.cursor.pos;
        let pounce_range = 52.0 + 16.0 * s;

        // Cats on a window hop down to chase the red dot.
        if matches!(pet.surface, Surface::Perch(_))
            && !pet.is_airborne()
            && pet.jump.is_none()
            && pet.state != PetState::Petted
            && pet.state != PetState::Eat
        {
            let tx = target
                .x
                .clamp(36.0 * s, (self.width - 36.0 * s).max(36.0 * s));
            pet.target = None;
            pet.target_pet = None;
            pet.target_toy = None;
            pet.target_critter = None;
            self.start_jump_arc(
                pet,
                Vec2::new(tx, self.floor_y),
                Surface::Floor,
                pet.pos.y - 46.0 * s,
                0.55,
            );
            pet.show_emote(Emote::Bolt, 0.9);
            return;
        }

        match pet.state {
            PetState::Idle
            | PetState::Sit
            | PetState::Walk
            | PetState::Sleep
            | PetState::PlayBow
            | PetState::Run => {
                pet.target_pet = None;
                pet.target_toy = None;
                pet.target_critter = None;
                let dist = pet.body_center(self.pet_scale).distance(target);
                if dist > pounce_range {
                    if pet.state != PetState::Run {
                        pet.go(PetState::Run, 0.0);
                        pet.show_emote(Emote::Bolt, 0.8);
                    }
                    pet.target = Some(target);
                    let speed = self.run_speed();
                    let dx = target.x - pet.pos.x;
                    pet.set_facing_from_dx(dx);
                    let step = dx.signum() * speed.min(dx.abs() / dt.max(0.001) * dt);
                    pet.pos.x += step;
                    self.clamp_pet_x(pet);
                    if pet.body_center(self.pet_scale).distance(target) <= pounce_range {
                        pet.target = Some(target);
                        pet.go(PetState::Stalk, self.rng.range(0.22, 0.34));
                        pet.show_emote(Emote::Exclaim, 0.7);
                    }
                } else {
                    pet.target = Some(target);
                    pet.go(PetState::Stalk, self.rng.range(0.26, 0.4));
                    pet.show_emote(Emote::Exclaim, 0.75);
                }
            }
            PetState::Stalk => {
                pet.target = Some(target);
                let dist = pet.body_center(self.pet_scale).distance(target);
                if dist > pounce_range + 34.0 {
                    pet.go(PetState::Run, 0.0);
                    pet.target = Some(target);
                } else if pet.state_finished() {
                    self.start_pounce(pet, target);
                }
            }
            PetState::Jump | PetState::Fall | PetState::Pounce => {}
            PetState::Petted => self.step_petted(pet, dt),
            PetState::Eat => self.step_eating(pet, dt),
            PetState::Dragged => {}
        }
    }

    fn clamp_pet_x(&self, pet: &mut Pet) {
        let s = self.scale_f();
        match pet.surface {
            Surface::Floor | Surface::Air => {
                let m = pet.edge_margin() * s;
                pet.pos.x = pet.pos.x.clamp(m, (self.width - m).max(m));
            }
            Surface::Perch(id) => {
                if let Some(p) = self.perches.iter().find(|p| p.hwnd == id) {
                    pet.pos.x = pet
                        .pos
                        .x
                        .clamp(p.x0 + 8.0 * s, (p.x1 - 8.0 * s).max(p.x0 + 8.0 * s));
                }
            }
        }
    }

    // ---------------------------------------------------------------------
    // Grounded behaviors
    // ---------------------------------------------------------------------

    /// React immediately to toys/treats when idle, sitting, or walking.
    fn maybe_take_opportunity(&mut self, pet: &mut Pet) -> bool {
        if self.focus_mode
            || (self.laser_on && pet.species.is_cat())
            || self.dragging == Some(pet.id)
        {
            return false;
        }
        let s = self.scale_f();
        if !matches!(pet.state, PetState::Idle | PetState::Sit | PetState::Walk) {
            return false;
        }
        if pet.target_toy.is_some() || pet.target_critter.is_some() || pet.target_pet.is_some() {
            return false;
        }

        // Treats first: cats love fish, dogs love bones.
        if let Some((id, _pos, _dist)) = self.nearest_toy(pet, |t| {
            t.alive && !t.is_held() && t.kind.is_treat() && t.kind.matches_diet(pet.species)
        }) {
            pet.target_toy = Some(id);
            pet.target = None;
            pet.target_pet = None;
            pet.target_critter = None;
            pet.go(PetState::Run, 5.5);
            pet.show_emote(
                if pet.species.is_cat() {
                    Emote::Fish
                } else {
                    Emote::Paw
                },
                1.2,
            );
            return true;
        }

        // Dogs fetch tennis balls wherever they are.
        if pet.species.is_dog() {
            if let Some((id, _pos, _dist)) =
                self.nearest_toy(pet, |t| t.alive && !t.is_held() && t.kind.is_tennis())
            {
                pet.target_toy = Some(id);
                pet.target = None;
                pet.target_pet = None;
                pet.target_critter = None;
                pet.go(PetState::Run, 5.5);
                pet.show_emote(Emote::Bolt, 1.0);
                return true;
            }
        }

        // Cats bat at yarn within a playful radius.
        if pet.species.is_cat() && pet.bat_cooldown <= 0.0 {
            let radius = 300.0 + 40.0 * s;
            if let Some((id, pos, dist)) =
                self.nearest_toy(pet, |t| t.alive && !t.is_held() && t.kind.is_yarn())
            {
                if dist <= radius {
                    pet.target_toy = Some(id);
                    pet.target = Some(pos);
                    pet.target_pet = None;
                    pet.target_critter = None;
                    if dist > 76.0 * s {
                        pet.go(PetState::Run, 4.0);
                    } else {
                        pet.go(PetState::Walk, 3.0);
                    }
                    pet.show_emote(Emote::Paw, 1.0);
                    return true;
                }
            }
        }
        false
    }

    /// Nearest toy matching `pred` by distance from the pet's body center.
    fn nearest_toy<F>(&self, pet: &Pet, pred: F) -> Option<(u32, Vec2, f32)>
    where
        F: Fn(&Toy) -> bool,
    {
        let center = pet.body_center(self.pet_scale);
        let mut best: Option<(u32, Vec2, f32)> = None;
        for t in &self.toys {
            if pred(t) {
                let d = center.distance(t.pos);
                if best.is_none_or(|(_, _, bd)| d < bd) {
                    best = Some((t.id, t.pos, d));
                }
            }
        }
        best
    }

    fn nearest_critter<F>(
        &self,
        pet: &Pet,
        pred: F,
        max_dist: f32,
        max_dy: Option<f32>,
    ) -> Option<(u32, Vec2, CritterKind)>
    where
        F: Fn(CritterKind) -> bool,
    {
        let center = pet.body_center(self.pet_scale);
        let mut best: Option<(u32, Vec2, CritterKind, f32)> = None;
        for c in &self.critters {
            if !c.alive || !pred(c.kind) {
                continue;
            }
            if let Some(limit) = max_dy {
                if (c.pos.y - center.y).abs() > limit {
                    continue;
                }
            }
            let d = center.distance(c.pos);
            if d <= max_dist && best.is_none_or(|(_, _, _, bd)| d < bd) {
                best = Some((c.id, c.pos, c.kind, d));
            }
        }
        best.map(|(id, pos, kind, _)| (id, pos, kind))
    }

    fn think(&mut self, pet: &mut Pet) {
        let s = self.scale_f();
        pet.next_think = self.time + self.rng.range(0.7, 1.8);
        pet.target = None;
        pet.target_pet = None;
        pet.target_toy = None;
        pet.target_critter = None;

        if self.focus_mode {
            self.put_to_sleep(pet, 9.0);
            return;
        }
        if self.laser_on && self.cursor.inside && pet.species.is_cat() {
            return;
        }

        // 1. Critter hunting.
        if pet.species.is_cat() {
            if let Some((cid, pos, _kind)) = self.nearest_critter(
                pet,
                |k| matches!(k, CritterKind::Fly | CritterKind::Firefly),
                235.0 + 45.0 * s,
                Some(150.0 + 30.0 * s),
            ) {
                if self.rng.chance(0.55 + pet.personality.curiosity * 0.35) {
                    pet.target_critter = Some(cid);
                    pet.target = Some(pos);
                    let dist = pet.body_center(self.pet_scale).distance(pos);
                    if dist < 62.0 + 12.0 * s {
                        pet.go(PetState::Stalk, self.rng.range(0.38, 0.62));
                    } else {
                        pet.go(PetState::Run, 4.2);
                    }
                    pet.show_emote(Emote::Exclaim, 0.9);
                    return;
                }
            }
        } else if let Some((cid, pos, _kind)) =
            self.nearest_critter(pet, |k| k == CritterKind::Butterfly, 430.0 + 50.0 * s, None)
        {
            if self.rng.chance(0.68) {
                pet.target_critter = Some(cid);
                pet.target = Some(pos);
                pet.go(PetState::Run, 4.4);
                pet.show_emote(Emote::Bolt, 1.0);
                return;
            }
        }

        // 2. Perch life: cats jump up, lounge, patrol, and eventually hop down.
        if pet.species.is_cat() {
            if matches!(pet.surface, Surface::Floor)
                && !self.perches.is_empty()
                && self.rng.chance(0.28 + pet.personality.curiosity * 0.22)
                && self.start_jump_to_perch(pet)
            {
                return;
            }
            if matches!(pet.surface, Surface::Perch(_)) {
                let roll = self.rng.next_f32();
                if roll < 0.20 {
                    self.start_jump_down(pet);
                    return;
                }
                if roll < 0.36 {
                    // Mischievous cat bats imaginary crumbs off the window edge!
                    self.emit(
                        SimEventKind::Crumbs { count: 3 },
                        pet.pos + Vec2::new(pet.facing as f32 * 8.0 * s, -2.0 * s),
                    );
                    pet.show_emote(Emote::Paw, 1.0);
                    self.say_pet(pet, SpeechContext::Swat, 1.8, false);
                    pet.next_think = self.time + self.rng.range(1.2, 2.2);
                    return;
                }
                if roll < 0.62 {
                    let d = self.rng.range(8.0, 16.0);
                    self.put_to_sleep(pet, d);
                    return;
                }
                pet.target = Some(self.random_walk_target(pet));
                pet.go(PetState::Walk, self.rng.range(2.0, 4.5));
                return;
            }
        }

        // 3. Clingy pets like to hang out near a recently moving cursor.
        if self.cursor.inside
            && self.cursor.idle_time < 2.5
            && self.rng.chance(0.18 + pet.personality.clinginess * 0.25)
        {
            let tx = (self.cursor.pos.x + self.rng.range(-42.0, 42.0))
                .clamp(30.0 * s, (self.width - 30.0 * s).max(30.0 * s));
            pet.target = Some(self.target_on_surface(pet, tx));
            pet.go(PetState::Walk, self.rng.range(2.0, 4.0));
            return;
        }

        // 4. Cat nap.
        if self.rng.chance(pet.personality.sleepiness * 0.55) {
            let d = self.rng.range(7.0, 18.0);
            self.put_to_sleep(pet, d);
            return;
        }

        // 5. Zoomies.
        if self.rng.chance(pet.personality.energy * 0.35)
            && !matches!(pet.surface, Surface::Perch(_))
        {
            pet.go(PetState::Run, self.rng.range(1.8, 3.6));
            pet.target = Some(self.random_walk_target(pet));
            pet.show_emote(Emote::Bolt, 1.0);
            return;
        }

        // 6. Default: sit, glance around curiously, chat occasionally, hop, or stroll.
        let roll = self.rng.next_f32();
        if roll < 0.28 {
            pet.go(PetState::Sit, self.rng.range(1.5, 4.5));
        } else if roll < 0.44 {
            // Curious look-around (turn to inspect the desktop).
            pet.facing = -pet.facing;
            if self.rng.chance(0.4) {
                pet.show_emote(Emote::Question, 0.9);
            }
            if self.rng.chance(0.22) {
                let ctx = if self.hour >= 23 || self.hour < 5 {
                    SpeechContext::Night
                } else if (6..10).contains(&self.hour) {
                    SpeechContext::Morning
                } else {
                    SpeechContext::IdleChat
                };
                self.say_pet(pet, ctx, 2.2, false);
            }
            pet.next_think = self.time + self.rng.range(0.6, 1.3);
        } else if roll < 0.56 && matches!(pet.surface, Surface::Floor) {
            // Joyful little hop on the spot!
            let start = pet.pos;
            let hop = (if pet.species.is_dog() { 20.0 } else { 16.0 }) * s;
            pet.jump = Some(JumpArc::new(start, start, start.y - hop, 0.34, pet.surface));
            pet.go(PetState::Jump, 0.34);
            pet.next_think = self.time + self.rng.range(0.8, 1.5);
        } else {
            pet.target = Some(self.random_walk_target(pet));
            pet.go(PetState::Walk, self.rng.range(2.5, 6.0));
        }
    }

    fn target_on_surface(&self, pet: &Pet, x: f32) -> Vec2 {
        let s = self.scale_f();
        match pet.surface {
            Surface::Perch(id) => {
                if let Some(p) = self.perches.iter().find(|p| p.hwnd == id) {
                    let lo = p.x0 + 12.0 * s;
                    let hi = (p.x1 - 12.0 * s).max(lo);
                    return Vec2::new(x.clamp(lo, hi), p.y);
                }
                Vec2::new(x, self.floor_y)
            }
            _ => Vec2::new(x, self.floor_y),
        }
    }

    fn random_walk_target(&mut self, pet: &Pet) -> Vec2 {
        let s = self.scale_f();
        let margin = 24.0 * s;
        let x = self
            .rng
            .range(margin, (self.width - margin).max(margin + 1.0));
        self.target_on_surface(pet, x)
    }

    fn start_jump_arc(
        &mut self,
        pet: &mut Pet,
        end: Vec2,
        target_surface: Surface,
        apex_y: f32,
        duration: f32,
    ) {
        let start = pet.pos;
        pet.target = None;
        pet.target_pet = None;
        pet.target_toy = None;
        pet.target_critter = None;
        pet.pounce_goal = None;
        pet.vel = Vec2::ZERO;
        pet.jump = Some(JumpArc::new(start, end, apex_y, duration, target_surface));
        pet.surface = Surface::Air;
        pet.go(PetState::Jump, 0.0);
        pet.set_facing_from_dx(end.x - start.x);
        self.emit(SimEventKind::Dust { count: 2 }, start);
    }

    fn start_jump_to_perch(&mut self, pet: &mut Pet) -> bool {
        let s = self.scale_f();
        let candidates: Vec<Perch> = self
            .perches
            .iter()
            .copied()
            .filter(|p| p.width() >= 72.0 * s && p.y < self.floor_y - 52.0 * s && p.y > 28.0)
            .collect();
        if candidates.is_empty() {
            return false;
        }
        // Prefer perches within a comfortable horizontal leap.
        let near: Vec<Perch> = candidates
            .iter()
            .copied()
            .filter(|p| {
                let lo = p.x0 + 14.0 * s;
                let hi = (p.x1 - 14.0 * s).max(lo);
                (pet.pos.x - lo).abs() < 560.0 || (pet.pos.x - hi).abs() < 560.0
            })
            .collect();
        let pool = if near.is_empty() { candidates } else { near };
        let perch = pool[self.rng.index(pool.len())];
        let lo = perch.x0 + 16.0 * s;
        let hi = (perch.x1 - 16.0 * s).max(lo);
        let tx = self.rng.range(lo, hi.max(lo + 1.0)).clamp(lo, hi);
        let end = Vec2::new(tx, perch.y);
        let diff = (pet.pos.y - perch.y).max(0.0);
        let lift = pet.sprite_size() + 4.0;
        let apex = perch.y - (lift + diff * 0.06).clamp(lift, lift + 36.0);
        let duration = (0.55 + diff * 0.00045).clamp(0.55, 0.95);
        self.start_jump_arc(pet, end, Surface::Perch(perch.hwnd), apex, duration);
        pet.show_emote(Emote::Bolt, 0.8);
        true
    }

    fn start_jump_down(&mut self, pet: &mut Pet) {
        let s = self.scale_f();
        let margin = 30.0 * s;
        let tx = self
            .rng
            .range(margin, (self.width - margin).max(margin + 1.0));
        let apex = pet.pos.y - (pet.sprite_size() + 22.0) * s;
        let end = Vec2::new(tx, self.floor_y);
        self.start_jump_arc(pet, end, Surface::Floor, apex, 0.62);
        pet.show_emote(Emote::Bolt, 0.8);
    }

    fn step_stalk(&mut self, pet: &mut Pet, dt: f32) {
        let s = self.scale_f();
        // Refresh moving targets.
        if let Some(cid) = pet.target_critter {
            if let Some(c) = self.critters.iter().find(|c| c.id == cid && c.alive) {
                pet.target = Some(c.predicted_pos(0.1));
            } else {
                pet.target_critter = None;
                pet.target = None;
                pet.go(PetState::Idle, 0.25);
                pet.next_think = self.time + 0.3;
                return;
            }
        } else if let Some(tid) = pet.target_toy {
            if let Some(t) = self
                .toys
                .iter()
                .find(|t| t.id == tid && t.alive && !t.is_held())
            {
                pet.target = Some(t.pos);
            } else {
                pet.target_toy = None;
                pet.target = None;
                pet.go(PetState::Idle, 0.25);
                pet.next_think = self.time + 0.3;
                return;
            }
        }
        let Some(target) = pet.target else {
            pet.go(PetState::Idle, 0.25);
            pet.next_think = self.time + 0.35;
            return;
        };
        let center = pet.body_center(self.pet_scale);
        let dx = target.x - pet.pos.x;
        pet.set_facing_from_dx(dx);
        let dist = center.distance(target);
        // Toy stalking creeps closer; fly/laser stalking wiggles in place.
        if pet.target_toy.is_some() && dist > 46.0 * s {
            let step = (self.walk_speed() * 0.9 * dt).min(dx.abs());
            pet.pos.x += dx.signum() * step;
            self.clamp_pet_x(pet);
        }
        if pet.state_finished() {
            if dist <= 155.0 * s {
                self.start_pounce(pet, target);
            } else {
                pet.target = None;
                pet.go(PetState::Idle, 0.25);
                pet.next_think = self.time + 0.2;
            }
        }
    }

    fn step_walk(&mut self, pet: &mut Pet, dt: f32) {
        if self.maybe_take_opportunity(pet) {
            return;
        }
        if self.step_toy_interest(pet, dt) {
            return;
        }
        let s = self.scale_f();
        if pet.target.is_none() {
            pet.target = Some(self.random_walk_target(pet));
        }
        let Some(target) = pet.target else {
            pet.go(PetState::Idle, 0.2);
            return;
        };
        let dx = target.x - pet.pos.x;
        // Organic ease-in / ease-out walking cadence instead of flat sliding.
        let ease_in = (pet.state_time / 0.18).clamp(0.45, 1.0);
        let ease_out = (dx.abs() / (18.0 * s)).clamp(0.55, 1.0);
        let step = self.walk_speed() * ease_in * ease_out * dt;
        if dx.abs() <= step.max(2.0) {
            pet.pos.x = target.x;
            self.clamp_pet_x(pet);
            pet.target = None;
            pet.go(PetState::Idle, 0.0);
            pet.next_think = self.time + self.rng.range(0.35, 1.1);
            return;
        }
        pet.set_facing_from_dx(dx);
        pet.pos.x += dx.signum() * step;
        self.clamp_pet_x(pet);
        if pet.state_finished() {
            pet.target = None;
            pet.go(PetState::Idle, 0.0);
            pet.next_think = self.time + self.rng.range(0.3, 0.9);
        }
    }

    fn step_run(&mut self, pet: &mut Pet, dt: f32) {
        if self.step_toy_interest(pet, dt) {
            return;
        }

        // Chase a critter (cat -> fly/firefly, dog -> butterfly).
        if let Some(cid) = pet.target_critter {
            let critter = self
                .critters
                .iter()
                .find(|c| c.id == cid && c.alive)
                .cloned();
            let Some(c) = critter else {
                pet.target_critter = None;
                pet.target = None;
                pet.go(PetState::Idle, 0.25);
                pet.next_think = self.time + 0.35;
                return;
            };
            let s = self.scale_f();
            let dx = c.pos.x - pet.pos.x;
            pet.set_facing_from_dx(dx);
            let step = (self.run_speed() * dt).min(dx.abs());
            pet.pos.x += dx.signum() * step;
            self.clamp_pet_x(pet);
            let center = pet.body_center(self.pet_scale);
            let dist = center.distance(c.pos);
            if pet.species.is_dog() {
                if dist < 38.0 * s + 6.0 && pet.state_time > 0.22 {
                    self.start_pounce(pet, c.pos);
                    return;
                }
            } else if dist < 52.0 * s + 12.0 || pet.state_time > 1.25 {
                pet.target = Some(c.predicted_pos(0.12));
                pet.go(PetState::Stalk, self.rng.range(0.3, 0.5));
                return;
            }
            if pet.state_finished() {
                pet.target_critter = None;
                pet.target = None;
                pet.go(PetState::Idle, 0.3);
                pet.next_think = self.time + 0.6;
            }
            return;
        }

        // Dog trots the tennis ball back near the cursor.
        if pet.carried_toy.is_some() {
            let s = self.scale_f();
            let target_x = if self.cursor.inside {
                self.cursor
                    .pos
                    .x
                    .clamp(36.0 * s, (self.width - 36.0 * s).max(36.0 * s))
            } else {
                pet.pos.x
            };
            let dx = target_x - pet.pos.x;
            pet.set_facing_from_dx(dx);
            let step = (self.run_speed() * 0.92 * dt).min(dx.abs());
            pet.pos.x += dx.signum() * step;
            self.clamp_pet_x(pet);
            if dx.abs() <= 48.0 + 10.0 * s || pet.state_finished() {
                self.drop_carried_toy(pet);
            }
            return;
        }

        // Play chase toward another pet.
        if let Some(tid) = pet.target_pet {
            let other = self
                .pets
                .iter()
                .find(|p| p.id == tid && !p.is_dragged())
                .map(|p| (p.pos, p.body_center(self.pet_scale), p.surface, p.state));
            let Some((other_pos, other_center, other_surface, other_state)) = other else {
                pet.target_pet = None;
                pet.target = None;
                pet.go(PetState::Idle, 0.3);
                return;
            };
            let s = self.scale_f();
            let dx = other_pos.x - pet.pos.x;
            pet.set_facing_from_dx(dx);
            let step = (self.run_speed() * 1.04 * dt).min(dx.abs());
            pet.pos.x += dx.signum() * step;
            self.clamp_pet_x(pet);
            let same_surface = pet.surface == other_surface;
            if same_surface
                && dx.abs() < 30.0 * s
                && pet.state_time > 0.18
                && matches!(
                    other_state,
                    PetState::Run | PetState::Walk | PetState::Idle | PetState::Sit
                )
            {
                self.start_pounce(pet, other_center);
                return;
            }
            if pet.state_finished() {
                pet.target_pet = None;
                pet.target = None;
                pet.go(PetState::Idle, 0.35);
                pet.next_think = self.time + self.rng.range(0.4, 0.9);
            }
            return;
        }

        // Zoomies / generic destination run.
        let s = self.scale_f();
        if pet.target.is_none() {
            pet.target = Some(self.random_walk_target(pet));
        }
        let Some(target) = pet.target else {
            pet.go(PetState::Idle, 0.25);
            return;
        };
        let dx = target.x - pet.pos.x;
        let was_facing = pet.facing;
        pet.set_facing_from_dx(dx);
        // Kick up a tiny dust puff when reversing sharply or sprinting hard.
        if pet.emit_timer <= 0.0 || was_facing != pet.facing {
            pet.emit_timer = self.rng.range(0.18, 0.28);
            self.emit(
                SimEventKind::Dust { count: 1 },
                pet.pos + Vec2::new(-pet.facing as f32 * 8.0 * s, -s),
            );
        }
        let ease_in = (pet.state_time / 0.14).clamp(0.55, 1.0);
        let step = (self.run_speed() * ease_in * dt).min(dx.abs());
        pet.pos.x += dx.signum() * step;
        self.clamp_pet_x(pet);
        if dx.abs() <= 8.0 {
            if pet.state_duration > 0.0 && pet.state_time < pet.state_duration {
                // Playful reversal dust burst before sprinting the other way.
                pet.target = Some(self.random_walk_target(pet));
                self.emit(SimEventKind::Dust { count: 2 }, pet.pos);
            } else {
                pet.target = None;
                pet.go(PetState::Idle, 0.4);
                pet.next_think = self.time + self.rng.range(0.4, 1.0);
            }
        }
        if pet.state_finished() {
            pet.target = None;
            pet.go(PetState::Idle, 0.4);
            pet.next_think = self.time + self.rng.range(0.4, 1.0);
        }
    }

    /// Handles Run/Walk states that are pursuing a toy. Returns true if the
    /// tick was consumed by toy behavior.
    fn step_toy_interest(&mut self, pet: &mut Pet, dt: f32) -> bool {
        let Some(tid) = pet.target_toy else {
            return false;
        };
        let Some(toy) = self.toys.iter().find(|t| t.id == tid).cloned() else {
            pet.target_toy = None;
            pet.target = None;
            pet.go(PetState::Idle, 0.2);
            pet.next_think = self.time + 0.25;
            return true;
        };
        if !toy.alive || toy.is_held() {
            pet.target_toy = None;
            pet.target = None;
            pet.go(PetState::Idle, 0.2);
            pet.next_think = self.time + 0.25;
            return true;
        }
        let s = self.scale_f();

        // Any pet on a perch hops down to reach a floor toy.
        if matches!(pet.surface, Surface::Perch(_)) && !pet.is_airborne() {
            let tx = toy
                .pos
                .x
                .clamp(36.0 * s, (self.width - 36.0 * s).max(36.0 * s));
            self.start_jump_arc(
                pet,
                Vec2::new(tx, self.floor_y),
                Surface::Floor,
                pet.pos.y - 44.0 * s,
                0.55,
            );
            return true;
        }

        if toy.kind.is_treat() {
            if !toy.kind.matches_diet(pet.species) {
                pet.target_toy = None;
                return false;
            }
            if pet.state != PetState::Run {
                pet.target = Some(Vec2::new(toy.pos.x, self.floor_y));
                pet.go(PetState::Run, 5.5);
                return true;
            }
            let dx = toy.pos.x - pet.pos.x;
            pet.set_facing_from_dx(dx);
            let step = (self.run_speed() * dt).min(dx.abs());
            pet.pos.x += dx.signum() * step;
            self.clamp_pet_x(pet);
            let center = pet.body_center(self.pet_scale);
            if dx.abs() <= 18.0 * s + toy.radius
                && (toy.pos.y - (self.floor_y - toy.radius)).abs() < 12.0 * s
                || center.distance(toy.pos) <= 20.0 * s + toy.radius
            {
                if let Some(t) = self.toys.iter_mut().find(|t| t.id == tid) {
                    t.alive = false;
                }
                pet.target_toy = None;
                pet.target = None;
                pet.go(PetState::Eat, 2.2);
                pet.emit_timer = 0.25;
                pet.show_emote(
                    if pet.species.is_cat() {
                        Emote::Fish
                    } else {
                        Emote::Paw
                    },
                    1.8,
                );
                self.say_pet(pet, SpeechContext::TreatYum, 1.9, false);
                self.emit(
                    SimEventKind::Crumbs { count: 4 },
                    Vec2::new(
                        pet.pos.x + pet.facing as f32 * 8.0 * s,
                        self.floor_y - 4.0 * s,
                    ),
                );
                self.emit(
                    SimEventKind::Hearts { count: 1 },
                    pet.pos + Vec2::new(0.0, -(pet.sprite_size() + 2.0) * s),
                );
            } else if pet.state_finished() {
                pet.target_toy = None;
                pet.target = None;
                pet.go(PetState::Idle, 0.3);
                pet.next_think = self.time + 0.4;
            }
            return true;
        }

        if toy.kind.is_tennis() {
            if pet.species.is_cat() {
                pet.target_toy = None;
                return false;
            }
            if pet.carried_toy.is_some() {
                pet.target_toy = None;
                return false;
            }
            if pet.state != PetState::Run {
                pet.target = Some(Vec2::new(toy.pos.x, self.floor_y));
                pet.go(PetState::Run, 5.5);
                return true;
            }
            let dx = toy.pos.x - pet.pos.x;
            pet.set_facing_from_dx(dx);
            let step = (self.run_speed() * dt).min(dx.abs());
            pet.pos.x += dx.signum() * step;
            self.clamp_pet_x(pet);
            let center = pet.body_center(self.pet_scale);
            if center.distance(toy.pos) <= 20.0 * s + toy.radius {
                if let Some(t) = self.toys.iter_mut().find(|t| t.id == tid) {
                    t.held_by = Some(pet.id);
                }
                pet.carried_toy = Some(tid);
                pet.target_toy = None;
                pet.target = None;
                pet.go(PetState::Run, 4.8);
                pet.show_emote(Emote::Bolt, 1.1);
                // If another pet was racing for this exact ball, YOINK! vs HEY!
                let mut stole = false;
                let n = self.pets.len();
                for i in 0..n {
                    if self.pets[i].id != pet.id && self.pets[i].target_toy == Some(tid) {
                        let mut loser = self.pets[i].clone();
                        loser.target_toy = None;
                        loser.show_emote(Emote::Exclaim, 1.1);
                        self.say_pet(&mut loser, SpeechContext::Pout, 1.8, true);
                        self.pets[i] = loser;
                        stole = true;
                    }
                }
                self.say_pet(
                    pet,
                    if stole {
                        SpeechContext::Yoink
                    } else {
                        SpeechContext::BallPlay
                    },
                    1.6,
                    stole,
                );
                self.emit(
                    SimEventKind::Hearts { count: 1 },
                    pet.pos + Vec2::new(0.0, -(pet.sprite_size() + 4.0) * s),
                );
            } else if pet.state_finished() {
                pet.target_toy = None;
                pet.target = None;
                pet.go(PetState::Idle, 0.3);
                pet.next_think = self.time + 0.4;
            }
            return true;
        }

        if toy.kind.is_yarn() {
            if pet.species.is_dog() {
                pet.target_toy = None;
                return false;
            }
            if pet.bat_cooldown > 0.0 {
                pet.target_toy = None;
                pet.target = None;
                pet.go(PetState::Idle, 0.35);
                pet.next_think = self.time + 0.35;
                return true;
            }
            if pet.state == PetState::Idle || pet.state == PetState::Sit {
                pet.target = Some(toy.pos);
                if pet.body_center(self.pet_scale).distance(toy.pos) > 72.0 * s {
                    pet.go(PetState::Run, 4.0);
                } else {
                    pet.go(PetState::Walk, 3.0);
                }
                return true;
            }
            let dx = toy.pos.x - pet.pos.x;
            pet.set_facing_from_dx(dx);
            let speed = if pet.state == PetState::Run {
                self.run_speed()
            } else {
                self.walk_speed()
            };
            let step = (speed * dt).min(dx.abs());
            pet.pos.x += dx.signum() * step;
            self.clamp_pet_x(pet);
            let center = pet.body_center(self.pet_scale);
            if center.distance(toy.pos) <= 27.0 * s + toy.radius {
                // Bat the yarn ball and hop after it.
                let dir = (toy.pos - center).normalized_or(Vec2::new(pet.facing as f32, -0.4));
                let push = Vec2::new(
                    dir.x * 235.0 + self.rng.range(-30.0, 30.0),
                    -155.0 - self.rng.range(0.0, 45.0),
                );
                if let Some(t) = self.toys.iter_mut().find(|t| t.id == tid) {
                    t.impulse(push);
                    t.was_airborne = true;
                }
                pet.bat_cooldown = 0.85;
                pet.show_emote(Emote::Paw, 1.0);
                self.emit(SimEventKind::Sparkle, toy.pos);
                self.emit(SimEventKind::Dust { count: 2 }, toy.pos);
                pet.target_toy = Some(tid);
                let goal = Vec2::new(
                    toy.pos.x + dir.x * 34.0,
                    toy.pos.y - pet.species.body_height() * s,
                );
                self.start_pounce(pet, goal);
                return true;
            }
            if pet.state_finished() {
                pet.target_toy = None;
                pet.target = None;
                pet.go(PetState::Idle, 0.3);
                pet.next_think = self.time + 0.4;
            }
            return true;
        }
        false
    }

    fn drop_carried_toy(&mut self, pet: &mut Pet) {
        let s = self.scale_f();
        let Some(tid) = pet.carried_toy.take() else {
            return;
        };
        let pet_center = pet.body_center(self.pet_scale);
        let target_x = if self.cursor.inside {
            self.cursor
                .pos
                .x
                .clamp(30.0 * s, (self.width - 30.0 * s).max(30.0 * s))
        } else {
            pet.pos.x
        };
        if let Some(t) = self.toys.iter_mut().find(|t| t.id == tid) {
            t.held_by = None;
            t.pos = Vec2::new(
                pet.pos.x + pet.facing as f32 * pet.species.mouth_x() * s,
                pet.pos.y - (pet.species.mouth_y() - 2.0) * s,
            );
            t.vel = Vec2::new(((target_x - pet.pos.x) * 0.8).clamp(-85.0, 85.0), -95.0);
            t.was_airborne = true;
            t.life += 6.0;
        }
        pet.target = None;
        pet.go(PetState::Sit, 1.6);
        pet.show_emote(Emote::Heart, 1.6);
        self.emit(
            SimEventKind::Hearts { count: 2 },
            pet_center + Vec2::new(0.0, -16.0 * s),
        );
    }

    // ---------------------------------------------------------------------
    // Airborne physics & pouncing
    // ---------------------------------------------------------------------

    fn start_pounce(&mut self, pet: &mut Pet, target: Vec2) {
        let s = self.scale_f();
        // Pounces are athletic but bounded: at most ~160px horizontally and
        // ~150px upward from the pet's feet.
        let tx = target
            .x
            .clamp(pet.pos.x - 160.0 * s, pet.pos.x + 160.0 * s)
            .clamp(12.0 * s, (self.width - 12.0 * s).max(12.0 * s));
        let body_h = pet.species.body_height();
        let ty = (target.y + body_h * s)
            .max(pet.pos.y - 150.0 * s)
            .min(self.floor_y);
        let duration = 0.46;
        let vx = (tx - pet.pos.x) / duration;
        let vy = ((ty - pet.pos.y) / duration) - 0.5 * GRAVITY * duration;
        pet.vel = Vec2::new(vx, vy);
        pet.surface = Surface::Air;
        pet.jump = None;
        pet.pounce_goal = Some(Vec2::new(tx, ty - body_h * s));
        pet.go(PetState::Pounce, 2.2);
        pet.set_facing_from_dx(tx - pet.pos.x);
    }

    fn step_airborne(&mut self, pet: &mut Pet, dt: f32) {
        let s = self.scale_f();
        let prev_y = pet.pos.y;
        pet.vel.y += GRAVITY * dt;
        pet.pos += pet.vel * dt;
        if pet.vel.x.abs() > 2.0 {
            pet.set_facing_from_dx(pet.vel.x);
        }
        pet.pos.x = pet
            .pos
            .x
            .clamp(8.0 * s, (self.width - 8.0 * s).max(8.0 * s));

        let (land_y, landing) = self.landing_surface_below(pet.pos.x, prev_y);
        if pet.pos.y >= land_y {
            pet.pos.y = land_y;
            let m = pet.edge_margin() * s;
            pet.pos.x = pet.pos.x.clamp(m, (self.width - m).max(m));
            pet.surface = landing;
            pet.vel = Vec2::ZERO;
            pet.jump = None;
            pet.land_timer = LAND_SQUASH_TIME;
            match pet.state {
                PetState::Pounce => self.finish_pounce(pet),
                PetState::Fall => {
                    // Always play the landing squash + stretch!
                    pet.stretch_timer = LAND_SQUASH_TIME + STRETCH_TIME;
                    // On high floor drops, occasionally trigger a silly dramatic faceplant.
                    let faceplant = matches!(landing, Surface::Floor)
                        && (pet.id.wrapping_add((self.time * 10.0) as u32)).is_multiple_of(3);
                    // Stay happily perched when placed on a window, or pause briefly
                    // after a dramatic faceplant to recover dignity.
                    let pause = if matches!(landing, Surface::Perch(_)) {
                        self.rng.range(1.4, 2.2)
                    } else if faceplant {
                        self.rng.range(1.1, 1.6)
                    } else {
                        self.rng.range(0.6, 1.1)
                    };
                    if faceplant {
                        pet.faceplant_timer = 0.65;
                        pet.go(PetState::Idle, pause);
                        pet.show_emote(Emote::Exclaim, 0.9);
                        self.say_pet(pet, SpeechContext::Faceplant, 1.9, true);
                    } else {
                        pet.go(PetState::Idle, pause);
                        self.say_pet(pet, SpeechContext::Landed, 1.5, false);
                    }
                    pet.next_think = self.time + pause;
                    self.emit(SimEventKind::Dust { count: 3 }, pet.pos);
                    if matches!(landing, Surface::Perch(_)) {
                        pet.show_emote(Emote::Heart, 0.9);
                    }
                    if self.focus_mode {
                        self.put_to_sleep(pet, 9.0);
                    }
                }
                PetState::Jump => {
                    pet.go(PetState::Idle, 0.3);
                    pet.next_think = self.time + self.rng.range(0.3, 0.8);
                    self.emit(SimEventKind::Dust { count: 2 }, pet.pos);
                    if self.focus_mode {
                        self.put_to_sleep(pet, 9.0);
                    }
                }
                _ => pet.go(PetState::Idle, 0.25),
            }
        } else if pet.pos.y > self.floor_y + 400.0 {
            // Defensive fallback; should be unreachable because floor is always below.
            pet.pos.y = self.floor_y;
            pet.surface = Surface::Floor;
            pet.vel = Vec2::ZERO;
            pet.jump = None;
            pet.go(PetState::Idle, 0.3);
        }
    }

    fn finish_pounce(&mut self, pet: &mut Pet) {
        let s = self.scale_f();
        let center = pet.body_center(self.pet_scale);

        // 1. Did the cat catch a fly?
        if let Some(cid) = pet.target_critter {
            let critter = self
                .critters
                .iter()
                .position(|c| c.id == cid && c.alive)
                .map(|i| (i, self.critters[i].kind, self.critters[i].pos));
            pet.target_critter = None;
            if let Some((idx, kind, cpos)) = critter {
                if center.distance(cpos) <= kind.hit_radius() + 15.0 * s {
                    if kind.is_catchable() {
                        self.critters[idx].alive = false;
                        self.emit(SimEventKind::Sparkle, cpos);
                        self.emit(
                            SimEventKind::Hearts { count: 2 },
                            pet.pos + Vec2::new(0.0, -(pet.sprite_size() + 4.0) * s),
                        );
                        pet.target = None;
                        pet.target_pet = None;
                        pet.target_toy = None;
                        pet.go(PetState::Sit, 1.8);
                        pet.next_think = self.time + 2.0;
                        pet.show_emote(Emote::Heart, 1.8);
                        return;
                    }
                    // Butterflies and fireflies flutter away; it was just play.
                    if kind == CritterKind::Butterfly {
                        let rng = &mut self.rng;
                        self.critters[idx].startle(center, rng);
                    }
                    self.emit(SimEventKind::Sparkle, cpos);
                    pet.target = None;
                    pet.target_pet = None;
                    pet.target_toy = None;
                    pet.go(PetState::Idle, 0.35);
                    pet.next_think = self.time + self.rng.range(0.45, 1.0);
                    pet.show_emote(Emote::Paw, 0.9);
                    return;
                }
            }
        }

        // 2. Playful tag on another pet.
        if let Some(tid) = pet.target_pet {
            pet.target_pet = None;
            pet.target = None;
            let mut other_center = None;
            let mut tagged = false;
            let other_x = self.pets.iter().find(|p| p.id == tid).map(|p| p.pos.x);
            let away_x = other_x.map(|ox| self.flee_x(ox, pet.pos.x));
            if let Some(other) = self.pets.iter_mut().find(|p| p.id == tid) {
                if !other.is_dragged() {
                    let oc = other.body_center(self.pet_scale);
                    other_center = Some(oc);
                    if center.distance(oc) <= 46.0 * s {
                        tagged = true;
                    }
                    if !other.is_airborne()
                        && matches!(
                            other.state,
                            PetState::Idle
                                | PetState::Sit
                                | PetState::Walk
                                | PetState::PlayBow
                                | PetState::Petted
                        )
                    {
                        if let Some(ax) = away_x {
                            other.target = Some(Vec2::new(ax, other.pos.y));
                        }
                        other.target_pet = None;
                        other.target_toy = None;
                        other.target_critter = None;
                        other.go(PetState::Run, 1.5);
                        other.social_cooldown = 3.0;
                        other.show_emote(Emote::Exclaim, 1.0);
                    }
                }
            }
            if tagged {
                let pos = other_center.unwrap_or(pet.pos);
                self.emit(
                    SimEventKind::Hearts { count: 1 },
                    pos + Vec2::new(0.0, -(pet.sprite_size() + 4.0) * s),
                );
            }
            pet.go(PetState::Idle, 0.6);
            pet.next_think = self.time + self.rng.range(0.65, 1.2);
            pet.social_cooldown = 3.0;
            pet.show_emote(Emote::Heart, 1.1);
            return;
        }

        // 3. Yarn bat: keep chasing the ball if it still exists.
        if let Some(tid) = pet.target_toy {
            let still_exists = self
                .toys
                .iter()
                .any(|t| t.id == tid && t.alive && !t.is_held());
            if !still_exists {
                pet.target_toy = None;
            }
            pet.target = None;
            pet.go(PetState::Idle, 0.16);
            pet.next_think = self.time + 0.1;
            return;
        }

        // 4. Laser or cursor pounce.
        if self.laser_on && self.cursor.inside && pet.species.is_cat() {
            if center.distance(self.cursor.pos) <= 22.0 * s {
                self.emit(SimEventKind::Sparkle, self.cursor.pos);
                self.emit(
                    SimEventKind::Hearts { count: 1 },
                    pet.pos + Vec2::new(0.0, -(pet.sprite_size() + 4.0) * s),
                );
                pet.show_emote(Emote::Paw, 0.8);
            }
            pet.target = None;
            pet.go(PetState::Idle, 0.2);
            pet.next_think = self.time + 0.1;
            return;
        }

        // 5. Free pounce (cursor wiggle or swat): sparkle when close to the goal.
        if let Some(goal) = pet.pounce_goal.take() {
            if center.distance(goal) <= 26.0 * s {
                self.emit(SimEventKind::Sparkle, goal);
                pet.show_emote(Emote::Heart, 0.9);
            }
        }
        pet.target = None;
        pet.go(PetState::Idle, 0.45);
        pet.next_think = self.time + self.rng.range(0.3, 0.8);
    }

    fn flee_x(&mut self, from_x: f32, threat_x: f32) -> f32 {
        let s = self.scale_f();
        let go_left = if (from_x - threat_x).abs() < 12.0 {
            self.rng.chance(0.5)
        } else {
            from_x > threat_x
        };
        let margin = 34.0 * s;
        let jitter = self.rng.range(0.0, 70.0 * s);
        if go_left {
            (from_x - (150.0 * s + jitter)).clamp(margin, self.width - margin)
        } else {
            (from_x + 150.0 * s + jitter).clamp(margin, self.width - margin)
        }
    }

    // ---------------------------------------------------------------------
    // Inter-pet social AI
    // ---------------------------------------------------------------------

    fn update_social(&mut self, dt: f32) {
        self.social_timer -= dt;
        if self.social_timer > 0.0 || self.pets.len() < 2 {
            return;
        }
        self.social_timer = self.rng.range(0.55, 0.95);
        let s = self.scale_f();
        let n = self.pets.len();
        let mut actions: Vec<SocialAction> = Vec::new();

        for i in 0..n {
            let a = &self.pets[i];
            if a.social_cooldown > 0.0
                || !matches!(a.state, PetState::Idle | PetState::Sit | PetState::Walk)
            {
                continue;
            }
            // Nearest eligible partner.
            let mut nearest: Option<(usize, f32)> = None;
            for (j, b) in self.pets.iter().enumerate().take(n) {
                if i == j {
                    continue;
                }
                if b.is_dragged() || b.is_airborne() {
                    continue;
                }
                let d = a.pos.distance(b.pos);
                if nearest.is_none_or(|(_, bd)| d < bd) {
                    nearest = Some((j, d));
                }
            }
            let Some((j, dist)) = nearest else { continue };
            let b = &self.pets[j];
            if dist > 150.0 * s {
                continue;
            }
            let same_surface = a.surface == b.surface;

            // Grooming: a calm pet settles next to a calm neighbour for a
            // cuddle and a few hearts, whatever the species mix.
            if same_surface
                && b.state.is_calm()
                && dist < 140.0 * s
                && self.rng.chance(0.10 + a.personality.clinginess * 0.18)
            {
                actions.push(SocialAction {
                    kind: SocialKind::Groom,
                    a: i,
                    b: j,
                });
                continue;
            }

            if a.species.is_dog() {
                // Bounce around a napping cat.
                if b.species.is_cat()
                    && b.state == PetState::Sleep
                    && same_surface
                    && dist < 105.0 * s
                    && a.personality.energy > 0.45
                    && self.rng.chance(0.42)
                {
                    actions.push(SocialAction {
                        kind: SocialKind::DogBounce,
                        a: i,
                        b: j,
                    });
                    continue;
                }
                // Play bow invitation to another awake pet.
                if same_surface
                    && b.state.is_calm()
                    && self.rng.chance(0.32 + a.personality.energy * 0.26)
                {
                    actions.push(SocialAction {
                        kind: SocialKind::DogInvite,
                        a: i,
                        b: j,
                    });
                }
            } else if same_surface && b.state.is_calm() {
                // Cat-initiated play: pounce-tag, or a shared nap with another cat.
                if b.species.is_cat() && dist < 96.0 * s {
                    if self.rng.chance(0.24 + a.personality.sleepiness * 0.16) {
                        actions.push(SocialAction {
                            kind: SocialKind::SharedNap,
                            a: i,
                            b: j,
                        });
                    } else if self.rng.chance(0.45) {
                        actions.push(SocialAction {
                            kind: SocialKind::CatTag,
                            a: i,
                            b: j,
                        });
                    }
                } else if b.species.is_dog() && self.rng.chance(0.22) {
                    actions.push(SocialAction {
                        kind: SocialKind::CatTag,
                        a: i,
                        b: j,
                    });
                }
            }
        }

        for action in actions {
            self.apply_social(action);
        }
    }

    fn apply_social(&mut self, action: SocialAction) {
        let s = self.scale_f();
        let (i, j) = (action.a, action.b);
        if i >= self.pets.len() || j >= self.pets.len() {
            return;
        }
        // Re-validate, because an earlier action this tick may have changed them.
        let (a_ok, b_ok) = match action.kind {
            SocialKind::SharedNap => (
                matches!(
                    self.pets[i].state,
                    PetState::Idle | PetState::Sit | PetState::Walk
                ) && matches!(
                    self.pets[j].state,
                    PetState::Idle | PetState::Sit | PetState::Walk
                ),
                self.pets[i].surface == self.pets[j].surface,
            ),
            SocialKind::CatTag | SocialKind::DogInvite | SocialKind::Groom => (
                matches!(
                    self.pets[i].state,
                    PetState::Idle | PetState::Sit | PetState::Walk
                ),
                matches!(
                    self.pets[j].state,
                    PetState::Idle | PetState::Sit | PetState::Walk
                ),
            ),
            SocialKind::DogBounce => (
                matches!(
                    self.pets[i].state,
                    PetState::Idle | PetState::Sit | PetState::Walk
                ),
                self.pets[j].state == PetState::Sleep,
            ),
        };
        if !a_ok || !b_ok {
            return;
        }
        // Must be on the same surface for physical play.
        if self.pets[i].surface != self.pets[j].surface {
            return;
        }

        match action.kind {
            SocialKind::SharedNap => {
                let mut a = self.pets[i].clone();
                let mut b = self.pets[j].clone();
                let dir = if a.pos.x <= b.pos.x { 1.0 } else { -1.0 };
                let gap = 21.0 * s;
                let mid = (a.pos.x + b.pos.x) * 0.5;
                a.pos.x = mid - dir * gap * 0.5;
                b.pos.x = mid + dir * gap * 0.5;
                self.clamp_pet_x(&mut a);
                self.clamp_pet_x(&mut b);
                if (a.pos.x - b.pos.x).abs() < 14.0 * s {
                    return;
                }
                a.facing = if a.pos.x <= b.pos.x { 1 } else { -1 };
                b.facing = -a.facing;
                let duration = self.rng.range(9.0, 15.0);
                for pet in [&mut a, &mut b] {
                    pet.target = None;
                    pet.target_pet = None;
                    pet.target_toy = None;
                    pet.target_critter = None;
                    pet.social_cooldown = self.time + 8.0;
                    self.put_to_sleep(pet, duration);
                    pet.show_emote(Emote::Heart, 1.5);
                }
                let mid_pos = Vec2::new(mid, a.pos.y - (a.sprite_size() + 2.0) * s);
                self.pets[i] = a;
                self.pets[j] = b;
                self.emit(SimEventKind::Hearts { count: 2 }, mid_pos);
            }
            SocialKind::CatTag => {
                let a_id = self.pets[i].id;
                let b_id = self.pets[j].id;
                let a_pos = self.pets[i].pos;
                let b_pos = self.pets[j].pos;
                let flee = self.flee_x(b_pos.x, a_pos.x);
                {
                    let a = &mut self.pets[i];
                    a.target_pet = Some(b_id);
                    a.target = Some(b_pos);
                    a.target_toy = None;
                    a.target_critter = None;
                    a.go(PetState::Run, 2.2);
                    a.social_cooldown = self.time + 4.5;
                    a.show_emote(Emote::Bolt, 1.0);
                }
                {
                    let b = &mut self.pets[j];
                    b.target_pet = None;
                    b.target = Some(Vec2::new(flee, b.pos.y));
                    b.target_toy = None;
                    b.target_critter = None;
                    b.go(PetState::Run, 2.0);
                    b.social_cooldown = self.time + 4.5;
                    b.show_emote(Emote::Exclaim, 1.0);
                }
                let _ = a_id;
            }
            SocialKind::DogInvite => {
                let a_id = self.pets[i].id;
                let b_species = self.pets[j].species;
                let accepted = if b_species.is_dog() {
                    true
                } else {
                    let sleepiness = self.pets[j].personality.sleepiness;
                    self.rng
                        .chance((0.72 - sleepiness * 0.35).clamp(0.25, 0.85))
                };
                let a_pos = self.pets[i].pos;
                let b_pos = self.pets[j].pos;
                let b_id = self.pets[j].id;
                {
                    let a = &mut self.pets[i];
                    a.target_pet = Some(b_id);
                    a.target = None;
                    a.target_toy = None;
                    a.target_critter = None;
                    a.go(PetState::PlayBow, 0.9);
                    a.social_cooldown = self.time + 4.5;
                    a.show_emote(Emote::Heart, 1.1);
                }
                if accepted {
                    let flee = self.flee_x(b_pos.x, a_pos.x);
                    let b = &mut self.pets[j];
                    b.target_pet = None;
                    b.target = Some(Vec2::new(flee, b.pos.y));
                    b.target_toy = None;
                    b.target_critter = None;
                    b.go(PetState::Run, 2.3);
                    b.social_cooldown = self.time + 4.5;
                    b.show_emote(Emote::Exclaim, 1.0);
                } else {
                    let b = &mut self.pets[j];
                    b.social_cooldown = self.time + 2.0;
                    b.show_emote(Emote::Question, 1.2);
                }
                let _ = a_id;
            }
            SocialKind::Groom => {
                let mut a = self.pets[i].clone();
                let mut b = self.pets[j].clone();
                let dir = if a.pos.x <= b.pos.x { 1.0 } else { -1.0 };
                let gap = 22.0 * s;
                a.pos.x = b.pos.x - dir * gap;
                self.clamp_pet_x(&mut a);
                if (a.pos.x - b.pos.x).abs() < 14.0 * s {
                    return;
                }
                a.facing = dir as i8;
                b.facing = -a.facing;
                a.target = None;
                a.target_pet = None;
                a.target_toy = None;
                a.target_critter = None;
                b.target = None;
                b.target_pet = None;
                b.target_toy = None;
                b.target_critter = None;
                let duration = self.rng.range(2.6, 4.2);
                a.go(PetState::Sit, duration);
                a.social_cooldown = self.time + 6.0;
                a.show_emote(Emote::Heart, 1.4);
                b.go(PetState::Sit, duration + 0.4);
                b.social_cooldown = self.time + 6.0;
                b.show_emote(Emote::Heart, 1.4);
                let mid_pos = Vec2::new(
                    (a.pos.x + b.pos.x) * 0.5,
                    a.pos.y - (a.sprite_size() + 2.0) * s,
                );
                self.pets[i] = a;
                self.pets[j] = b;
                self.emit(SimEventKind::Hearts { count: 2 }, mid_pos);
            }
            SocialKind::DogBounce => {
                let b_pos = self.pets[j].pos;
                let side = if self.pets[i].pos.x <= b_pos.x {
                    -1.0
                } else {
                    1.0
                };
                let target = Vec2::new(
                    (b_pos.x + side * 44.0 * s)
                        .clamp(20.0 * s, (self.width - 20.0 * s).max(20.0 * s)),
                    b_pos.y - 6.0 * s,
                );
                let mut a = self.pets[i].clone();
                a.target_pet = None;
                a.target_toy = None;
                a.target_critter = None;
                a.social_cooldown = self.time + 3.2;
                a.show_emote(Emote::Bolt, 1.1);
                self.start_pounce(&mut a, target);
                self.pets[i] = a;
                let swat = self.rng.chance(0.38);
                if swat {
                    let dog_center = target + Vec2::new(0.0, -8.0 * s);
                    let b = &mut self.pets[j];
                    b.social_cooldown = self.time + 2.0;
                    b.go(PetState::Idle, 0.05);
                    b.target = Some(dog_center);
                    b.target_pet = None;
                    b.target_toy = None;
                    b.target_critter = None;
                    b.go(PetState::Stalk, 0.24);
                    b.show_emote(Emote::Exclaim, 1.0);
                }
            }
        }
    }

    /// Softly separate grounded pets so they never stack completely.
    fn separate_pets(&mut self) {
        let s = self.scale_f();
        let min_dist = 16.0 * s;
        let n = self.pets.len();
        for i in 0..n {
            for j in (i + 1)..n {
                if self.pets[i].is_dragged()
                    || self.pets[j].is_dragged()
                    || self.pets[i].is_airborne()
                    || self.pets[j].is_airborne()
                {
                    continue;
                }
                if self.pets[i].surface != self.pets[j].surface
                    || self.pets[i].peek_timer > 0.0
                    || self.pets[j].peek_timer > 0.0
                {
                    continue;
                }
                let dx = self.pets[j].pos.x - self.pets[i].pos.x;
                let overlap = min_dist - dx.abs();
                if overlap <= 0.0 {
                    continue;
                }
                let dir = if dx >= 0.0 { 1.0 } else { -1.0 };
                let half = overlap * 0.5;
                let i_sleeping = self.pets[i].state == PetState::Sleep;
                let j_sleeping = self.pets[j].state == PetState::Sleep;
                if i_sleeping && j_sleeping {
                    // Shared naps may cuddle; only nudge if fully overlapping.
                    if dx.abs() < 8.0 * s {
                        let mut a = self.pets[i].clone();
                        a.pos.x -= dir * 5.0 * s;
                        self.clamp_pet_x(&mut a);
                        self.pets[i] = a;
                    }
                    continue;
                }
                if !i_sleeping {
                    let mut a = self.pets[i].clone();
                    a.pos.x -= dir * if j_sleeping { overlap } else { half };
                    self.clamp_pet_x(&mut a);
                    self.pets[i] = a;
                }
                if !j_sleeping {
                    let mut b = self.pets[j].clone();
                    b.pos.x += dir * if i_sleeping { overlap } else { half };
                    self.clamp_pet_x(&mut b);
                    self.pets[j] = b;
                }
            }
        }
    }

    fn walk_speed(&self) -> f32 {
        34.0 + 15.0 * self.scale_f()
    }

    fn run_speed(&self) -> f32 {
        120.0 + 40.0 * self.scale_f()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_world(cats: u8, dogs: u8) -> World {
        let mut w = World::new(900.0, 620.0, 580.0, 2, false, false, 12345);
        w.sync_population(cats, dogs);
        w
    }

    fn cursor_at(x: f32, y: f32, down: bool) -> CursorInput {
        CursorInput {
            pos: Vec2::new(x, y),
            left_down: down,
            inside: true,
        }
    }

    fn run_for(w: &mut World, seconds: f32, input: CursorInput) {
        let steps = (seconds / FIXED_DT).round() as usize;
        for _ in 0..steps {
            w.update(FIXED_DT, input);
        }
    }

    #[test]
    fn sync_population_spawns_and_despawns_with_poofs() {
        let mut w = World::new(900.0, 620.0, 580.0, 2, false, false, 7);
        w.sync_population(2, 1);
        assert_eq!(w.pets.iter().filter(|p| p.species.is_cat()).count(), 2);
        assert_eq!(w.pets.iter().filter(|p| p.species.is_dog()).count(), 1);
        let events = w.drain_events();
        assert_eq!(
            events
                .iter()
                .filter(|e| e.kind == SimEventKind::Poof)
                .count(),
            3
        );

        // Breed variety: cats should not all share the same palette index with this seed.
        w.sync_population(5, 3);
        assert_eq!(w.pets.len(), 8);
        let cat_breeds: std::collections::HashSet<usize> = w
            .pets
            .iter()
            .filter(|p| p.species.is_cat())
            .map(|p| p.breed)
            .collect();
        assert!(cat_breeds.len() >= 2, "cats should have varied breeds");

        w.sync_population(0, 0);
        assert!(w.pets.is_empty());
        let events = w.drain_events();
        assert!(
            events
                .iter()
                .filter(|e| e.kind == SimEventKind::Poof)
                .count()
                >= 8
        );
    }

    #[test]
    fn counts_are_clamped_to_twelve_per_species() {
        let mut w = World::new(1920.0, 1080.0, 1040.0, 1, false, false, 3);
        w.sync_population(50, 50);
        assert_eq!(w.pets.iter().filter(|p| p.species.is_cat()).count(), 12);
        assert_eq!(w.pets.iter().filter(|p| p.species.is_dog()).count(), 12);
    }

    #[test]
    fn hit_testing_scales_and_respects_held_state() {
        let mut w = test_world(1, 0);
        let cat = &mut w.pets[0];
        cat.pos = Vec2::new(200.0, 580.0);
        cat.state = PetState::Idle;
        cat.peek_timer = 0.0;
        let center = cat.body_center(2);
        assert_eq!(w.pet_at(center), Some(0));
        assert!(w.wants_pointer_capture(center));
        assert!(!w.wants_pointer_capture(Vec2::new(600.0, 100.0)));

        w.laser_on = true;
        assert!(
            !w.wants_pointer_capture(center),
            "laser mode never captures clicks"
        );
        w.laser_on = false;

        w.toss_yarn(center);
        let toy_center = w.toys[0].pos;
        assert!(w.toy_at(toy_center).is_some());
        assert!(w.wants_pointer_capture(toy_center));
    }

    #[test]
    fn drag_and_drop_onto_a_window_perch() {
        let mut w = test_world(1, 0);
        w.set_perches(vec![Perch {
            hwnd: 42,
            x0: 300.0,
            x1: 640.0,
            y: 300.0,
        }]);
        let cat = &mut w.pets[0];
        cat.pos = Vec2::new(120.0, 580.0);
        cat.surface = Surface::Floor;
        cat.state = PetState::Idle;
        cat.peek_timer = 0.0;
        cat.next_think = 100.0;
        let center = cat.body_center(2);

        // Hover, press, drag above the window, then release.
        w.update(FIXED_DT, cursor_at(center.x, center.y, false));
        w.update(FIXED_DT, cursor_at(center.x, center.y, true));
        assert_eq!(w.dragging, Some(w.pets[0].id));
        assert_eq!(w.pets[0].state, PetState::Dragged);
        run_for(&mut w, 0.2, cursor_at(center.x, center.y, true));
        let offset = w.pets[0].drag_offset;
        let target_cursor = Vec2::new(460.0, 180.0);
        run_for(
            &mut w,
            0.35,
            cursor_at(target_cursor.x, target_cursor.y, true),
        );
        assert!((w.pets[0].pos.x - (target_cursor.x + offset.x)).abs() < 4.0);
        w.update(FIXED_DT, cursor_at(target_cursor.x, target_cursor.y, false));
        assert_eq!(w.dragging, None);
        assert_eq!(w.pets[0].state, PetState::Fall);

        // Let gravity do its thing.
        run_for(
            &mut w,
            1.5,
            cursor_at(target_cursor.x, target_cursor.y, false),
        );
        let cat = &w.pets[0];
        assert_eq!(
            cat.surface,
            Surface::Perch(42),
            "cat should land on the window top"
        );
        assert!((cat.pos.y - 300.0).abs() < 0.01);
        assert!(cat.pos.x >= 300.0 && cat.pos.x <= 640.0);
    }

    #[test]
    fn dropped_pet_without_a_window_lands_on_the_floor() {
        let mut w = test_world(1, 0);
        let cat = &mut w.pets[0];
        cat.pos = Vec2::new(450.0, 580.0);
        cat.state = PetState::Idle;
        cat.next_think = 100.0;
        let center = cat.body_center(2);
        w.update(FIXED_DT, cursor_at(center.x, center.y, false));
        w.update(FIXED_DT, cursor_at(center.x, center.y, true));
        run_for(&mut w, 0.3, cursor_at(450.0, 120.0, true));
        w.update(FIXED_DT, cursor_at(450.0, 120.0, false));
        run_for(&mut w, 1.5, cursor_at(450.0, 120.0, false));
        let cat = &w.pets[0];
        assert_eq!(cat.surface, Surface::Floor);
        assert!((cat.pos.y - 580.0).abs() < 0.01);
        assert!(!cat.is_airborne() && cat.state != PetState::Dragged);
        assert!(matches!(
            cat.state,
            PetState::Idle | PetState::Walk | PetState::Run | PetState::Sit | PetState::Sleep
        ));
    }

    #[test]
    fn removing_a_perch_makes_the_cat_fall_down() {
        let mut w = test_world(1, 0);
        w.set_perches(vec![Perch {
            hwnd: 7,
            x0: 200.0,
            x1: 600.0,
            y: 280.0,
        }]);
        {
            let cat = &mut w.pets[0];
            cat.pos = Vec2::new(400.0, 280.0);
            cat.surface = Surface::Perch(7);
            cat.state = PetState::Sleep;
            cat.state_duration = 30.0;
            cat.next_think = 100.0;
        }
        // The window closes: its perch disappears.
        w.set_perches(Vec::new());
        w.update(FIXED_DT, CursorInput::hidden());
        assert_eq!(w.pets[0].state, PetState::Fall);
        run_for(&mut w, 1.5, CursorInput::hidden());
        assert_eq!(w.pets[0].surface, Surface::Floor);
        assert!((w.pets[0].pos.y - 580.0).abs() < 0.01);
    }

    #[test]
    fn moving_a_window_vertically_makes_the_cat_hop_down() {
        let mut w = test_world(1, 0);
        let perch = Perch {
            hwnd: 9,
            x0: 200.0,
            x1: 600.0,
            y: 280.0,
        };
        w.set_perches(vec![perch]);
        {
            let cat = &mut w.pets[0];
            cat.pos = Vec2::new(400.0, 280.0);
            cat.surface = Surface::Perch(9);
            cat.state = PetState::Sit;
            cat.state_duration = 30.0;
            cat.next_think = 100.0;
        }
        w.set_perches(vec![Perch { y: 250.0, ..perch }]);
        w.update(FIXED_DT, CursorInput::hidden());
        assert_eq!(w.pets[0].state, PetState::Fall);
        run_for(&mut w, 1.5, CursorInput::hidden());
        assert_eq!(w.pets[0].surface, Surface::Floor);
    }

    #[test]
    fn gentle_stroking_pets_the_cat_and_spawns_hearts() {
        let mut w = test_world(1, 0);
        {
            let cat = &mut w.pets[0];
            cat.pos = Vec2::new(300.0, 580.0);
            cat.surface = Surface::Floor;
            cat.state = PetState::Idle;
            cat.state_duration = 30.0;
            cat.next_think = 100.0;
        }
        let center = w.pets[0].body_center(2);
        w.update(FIXED_DT, cursor_at(center.x, center.y, false));
        w.drain_events();
        let mut petted = false;
        for i in 0..40 {
            // Gentle 48 px/s horizontal stroke, bouncing smoothly inside the body.
            let phase = (i as f32 * 0.8) % 32.0;
            let offset = if phase < 16.0 {
                -8.0 + phase
            } else {
                24.0 - phase
            };
            let p = Vec2::new(center.x + offset, center.y);
            w.update(FIXED_DT, cursor_at(p.x, p.y, false));
            if w.pets[0].state == PetState::Petted {
                petted = true;
                break;
            }
        }
        assert!(petted, "cat should enter Petted after gentle stroking");
        assert_eq!(w.pets[0].emote.map(|e| e.kind), Some(Emote::Heart));
        run_for(&mut w, 0.8, cursor_at(center.x, center.y, false));
        let events = w.drain_events();
        assert!(
            events
                .iter()
                .any(|e| matches!(e.kind, SimEventKind::Hearts { .. })),
            "petting should emit floating hearts"
        );
    }

    #[test]
    fn cursor_wiggle_triggers_stalking_then_pouncing() {
        let mut w = test_world(1, 0);
        {
            let cat = &mut w.pets[0];
            cat.pos = Vec2::new(300.0, 580.0);
            cat.state = PetState::Idle;
            cat.state_duration = 30.0;
            cat.next_think = 100.0;
        }
        let center = w.pets[0].body_center(2);
        let mut saw_stalk = false;
        let mut saw_pounce = false;
        for i in 0..120 {
            // Fast wiggle: 68px per frame (~4000px/s), flipping sides every frame.
            let x = if i % 2 == 0 {
                center.x - 34.0
            } else {
                center.x + 34.0
            };
            w.update(FIXED_DT, cursor_at(x, center.y, false));
            if w.pets[0].state == PetState::Stalk {
                saw_stalk = true;
            }
            if w.pets[0].state == PetState::Pounce {
                saw_pounce = true;
            }
            if saw_stalk && saw_pounce {
                break;
            }
        }
        assert!(saw_stalk, "rapid wiggle should trigger stalking");
        assert!(saw_pounce, "stalking should lead to a pounce");
    }

    #[test]
    fn laser_pointer_makes_cats_chase_and_pounce() {
        let mut w = test_world(1, 0);
        {
            let cat = &mut w.pets[0];
            cat.pos = Vec2::new(120.0, 580.0);
            cat.state = PetState::Idle;
            cat.state_duration = 30.0;
            cat.next_think = 100.0;
        }
        w.toggle_laser();
        assert!(w.laser_on);
        let target = Vec2::new(620.0, 560.0);
        let mut saw_run = false;
        let mut saw_pounce = false;
        for _ in 0..180 {
            w.update(FIXED_DT, cursor_at(target.x, target.y, false));
            saw_run |= w.pets[0].state == PetState::Run;
            saw_pounce |= w.pets[0].state == PetState::Pounce;
        }
        assert!(saw_run, "cat should sprint after the laser");
        assert!(saw_pounce, "cat should pounce at the laser");
        assert!(
            w.pets[0].pos.x > 480.0,
            "cat should have chased toward the dot"
        );
        w.toggle_laser();
        assert!(!w.laser_on);
    }

    #[test]
    fn focus_mode_clears_toys_critters_and_puts_pets_to_sleep() {
        let mut w = test_world(2, 1);
        w.toggle_laser();
        w.toss_yarn(Vec2::new(400.0, 300.0));
        w.drop_treats(Vec2::new(500.0, 400.0));
        run_for(&mut w, 3.0, CursorInput::hidden());
        w.set_focus_mode(true);
        assert!(w.critters.is_empty());
        assert!(w.toys.is_empty());
        assert!(!w.laser_on);
        run_for(&mut w, 1.0, CursorInput::hidden());
        assert!(
            w.pets.iter().all(|p| p.state == PetState::Sleep),
            "everyone should nap in focus mode"
        );
        run_for(&mut w, 8.0, CursorInput::hidden());
        assert!(
            w.critters.is_empty(),
            "no critters should spawn in focus mode"
        );
        assert!(w.toys.is_empty());
        assert!(w.is_quiet());

        w.set_focus_mode(false);
        run_for(&mut w, 12.0, CursorInput::hidden());
        // Focus mode off: pets wake up and the critter spawner can run again.
        assert!(w.pets.iter().any(|p| p.state != PetState::Sleep));
    }

    #[test]
    fn treats_are_eaten_and_make_pets_sleepy() {
        let mut w = test_world(1, 0);
        {
            let cat = &mut w.pets[0];
            cat.pos = Vec2::new(200.0, 580.0);
            cat.state = PetState::Idle;
            cat.state_duration = 30.0;
            cat.next_think = 100.0;
        }
        w.drop_treats(Vec2::new(500.0, 300.0));
        assert_eq!(w.toys.len(), 1);
        assert_eq!(w.toys[0].kind, ToyKind::TreatFish);
        let mut saw_eat = false;
        for _ in 0..600 {
            w.update(FIXED_DT, CursorInput::hidden());
            saw_eat |= w.pets[0].state == PetState::Eat;
        }
        assert!(saw_eat, "cat should scamper over and eat the fish treat");
        assert!(w.toys.is_empty(), "treat should be consumed");
        assert_eq!(
            w.pets[0].state,
            PetState::Sleep,
            "a treat makes pets extra cozy"
        );
    }

    #[test]
    fn cats_bat_yarn_balls() {
        let mut w = test_world(1, 0);
        {
            let cat = &mut w.pets[0];
            cat.pos = Vec2::new(240.0, 580.0);
            cat.state = PetState::Idle;
            cat.state_duration = 30.0;
            cat.next_think = 100.0;
        }
        w.toss_yarn(Vec2::new(340.0, 500.0));
        let mut saw_bat = false;
        for _ in 0..420 {
            w.update(FIXED_DT, CursorInput::hidden());
            if w.pets[0].bat_cooldown > 0.0 {
                saw_bat = true;
                break;
            }
        }
        assert!(saw_bat, "cat should reach and bat the yarn ball");
        let ball = &w.toys[0];
        assert!(
            ball.vel.length() > 30.0,
            "yarn ball should be knocked around: {:?}",
            ball.vel
        );
    }

    #[test]
    fn dogs_fetch_tennis_balls_back_near_the_cursor() {
        let mut w = test_world(0, 1);
        {
            let dog = &mut w.pets[0];
            dog.pos = Vec2::new(200.0, 580.0);
            dog.state = PetState::Idle;
            dog.state_duration = 30.0;
            dog.next_think = 100.0;
        }
        w.toss_tennis(Vec2::new(650.0, 480.0));
        let cursor = cursor_at(300.0, 560.0, false);
        let mut saw_carry = false;
        let mut dropped_near_cursor = false;
        for _ in 0..600 {
            w.update(FIXED_DT, cursor);
            if w.pets[0].carried_toy.is_some() {
                saw_carry = true;
            }
            if saw_carry && w.pets[0].carried_toy.is_none() && w.pets[0].state == PetState::Sit {
                dropped_near_cursor = (w.pets[0].pos.x - 300.0).abs() < 80.0;
                break;
            }
        }
        assert!(saw_carry, "dog should pick up the tennis ball");
        assert!(
            dropped_near_cursor,
            "dog should trot the ball back near the cursor"
        );
    }

    #[test]
    fn petting_still_works_in_focus_mode_and_returns_to_sleep() {
        let mut w = test_world(1, 0);
        w.set_focus_mode(true);
        run_for(&mut w, 0.5, CursorInput::hidden());
        assert_eq!(w.pets[0].state, PetState::Sleep);
        let center = w.pets[0].body_center(2);
        w.update(FIXED_DT, cursor_at(center.x, center.y, false));
        let mut petted = false;
        for i in 0..50 {
            let phase = (i as f32 * 0.8) % 32.0;
            let offset = if phase < 16.0 {
                -8.0 + phase
            } else {
                24.0 - phase
            };
            w.update(FIXED_DT, cursor_at(center.x + offset, center.y, false));
            if w.pets[0].state == PetState::Petted {
                petted = true;
                break;
            }
        }
        assert!(petted);
        run_for(&mut w, 3.5, cursor_at(center.x + 80.0, center.y, false));
        assert_eq!(w.pets[0].state, PetState::Sleep);
    }

    #[test]
    fn simulation_is_deterministic_for_a_fixed_seed() {
        let run = || {
            let mut w = World::new(900.0, 620.0, 580.0, 2, false, false, 999);
            w.sync_population(3, 2);
            w.toss_yarn(Vec2::new(450.0, 300.0));
            w.toss_tennis(Vec2::new(500.0, 300.0));
            for i in 0..600 {
                let x = 300.0 + (i as f32 * 0.05).sin() * 120.0;
                w.update(FIXED_DT, cursor_at(x, 520.0, false));
            }
            w.pets
                .iter()
                .map(|p| {
                    (
                        p.id,
                        p.state,
                        (p.pos.x * 100.0).round() as i32,
                        (p.pos.y * 100.0).round() as i32,
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(run(), run());
    }
    #[test]
    fn grooming_social_sits_two_pets_together_with_hearts() {
        let mut w = test_world(1, 1);
        {
            let cat = &mut w.pets[0];
            cat.pos = Vec2::new(300.0, 580.0);
            cat.surface = Surface::Floor;
            cat.state = PetState::Idle;
            cat.next_think = 100.0;
        }
        {
            let dog = &mut w.pets[1];
            dog.pos = Vec2::new(340.0, 580.0);
            dog.surface = Surface::Floor;
            dog.state = PetState::Idle;
            dog.next_think = 100.0;
        }
        w.drain_events();
        w.apply_social(SocialAction {
            kind: SocialKind::Groom,
            a: 0,
            b: 1,
        });
        assert_eq!(w.pets[0].state, PetState::Sit);
        assert_eq!(w.pets[1].state, PetState::Sit);
        assert!(
            w.pets[0].pos.x < w.pets[1].pos.x,
            "groomer sits beside partner"
        );
        assert_eq!(w.pets[0].facing, 1);
        assert_eq!(w.pets[1].facing, -1);
        assert!(((w.pets[1].pos.x - w.pets[0].pos.x) - 22.0 * 2.0).abs() < 1.0);
        let events = w.drain_events();
        assert!(
            events
                .iter()
                .any(|e| matches!(e.kind, SimEventKind::Hearts { .. })),
            "grooming should float hearts"
        );
    }

    #[test]
    fn waking_from_a_nap_stretches_and_fall_landing_squashes_then_stretches() {
        let mut w = test_world(1, 0);
        {
            let cat = &mut w.pets[0];
            cat.pos = Vec2::new(300.0, 580.0);
            cat.surface = Surface::Floor;
            cat.state = PetState::Sleep;
            cat.state_time = 0.0;
            cat.state_duration = 0.2;
            cat.next_think = 100.0;
        }
        run_for(&mut w, 0.3, CursorInput::hidden());
        assert_eq!(w.pets[0].state, PetState::Idle);
        assert!(
            w.pets[0].stretch_timer > 0.0,
            "waking up should queue a stretch"
        );

        {
            let cat = &mut w.pets[0];
            cat.pos = Vec2::new(300.0, 300.0);
            cat.surface = Surface::Air;
            cat.vel = Vec2::ZERO;
            cat.state = PetState::Fall;
            cat.state_time = 0.0;
            cat.state_duration = 0.0;
            cat.stretch_timer = 0.0;
            cat.land_timer = 0.0;
        }
        let mut saw_land = false;
        for _ in 0..60 {
            w.update(FIXED_DT, CursorInput::hidden());
            if w.pets[0].land_timer > 0.0 {
                saw_land = true;
                break;
            }
        }
        assert!(saw_land, "falling should trigger the landing squash timer");
        assert!(
            w.pets[0].stretch_timer > 0.0,
            "landing from a fall should queue a stretch"
        );
    }

    #[test]
    fn call_pets_and_double_click_trigger_reactions() {
        let mut w = test_world(2, 1);
        for (i, pet) in w.pets.iter_mut().enumerate() {
            pet.pos = Vec2::new(80.0 + i as f32 * 60.0, w.floor_y);
            pet.peek_timer = 0.0;
            pet.peek_side = 0;
        }
        w.call_pets_to(Vec2::new(600.0, w.floor_y));
        assert!(w.pets.iter().all(|p| p.state == PetState::Run));

        let pet_pos = w.pets[0].body_center(w.pet_scale);
        w.pets[0].surface = Surface::Floor;
        assert!(w.double_click_pet(pet_pos));
        assert_eq!(w.pets[0].state, PetState::Jump);
        assert_eq!(w.pets[0].emote.unwrap().kind, Emote::Heart);
        assert_eq!(World::pet_mood_label(&w.pets[0]), "Flying");
    }

    #[test]
    fn party_mode_wakes_pets_and_tosses_balls() {
        let mut w = test_world(2, 1);
        for p in &mut w.pets {
            p.peek_timer = 0.0;
            p.force_state(PetState::Sleep, 10.0);
        }
        w.trigger_party();
        assert!(w.toys.len() >= 3, "party should toss multiple balls");
        assert!(w.pets.iter().all(|p| p.state == PetState::Run));
    }

    #[test]
    fn user_can_grab_carry_fling_and_remove_balls() {
        let mut w = test_world(1, 1);
        for p in &mut w.pets {
            p.peek_timer = 0.0;
            p.pos = Vec2::new(260.0, w.floor_y);
        }
        w.toss_tennis(Vec2::new(300.0, w.floor_y - 60.0));
        let toy_id = w.toys[0].id;
        // First sample initializes the cursor before pressing.
        w.update(
            FIXED_DT,
            CursorInput {
                pos: w.toys[0].pos,
                left_down: false,
                inside: true,
            },
        );
        let start = w.toys[0].pos;
        // Press directly on the ball to grab & carry it.
        w.update(
            FIXED_DT,
            CursorInput {
                pos: start,
                left_down: true,
                inside: true,
            },
        );
        assert_eq!(w.dragging_toy, Some(toy_id));
        assert!(w.wants_pointer_capture(Vec2::new(0.0, 0.0)));

        // Carry it across the screen, then release to fling.
        let carried_pos = start + Vec2::new(90.0, -40.0);
        w.update(
            FIXED_DT,
            CursorInput {
                pos: carried_pos,
                left_down: true,
                inside: true,
            },
        );
        assert!((w.toys[0].pos.x - carried_pos.x).abs() < 1.0);
        w.update(
            FIXED_DT,
            CursorInput {
                pos: carried_pos,
                left_down: false,
                inside: true,
            },
        );
        assert!(w.dragging_toy.is_none());
        assert!(
            w.toys[0].vel.x > 50.0,
            "releasing while moving should fling the ball"
        );

        // Right-clicking removes the toy and makes the nearby pet react.
        let remove_at = w.toys[0].pos;
        assert!(w.remove_toy_at(remove_at));
        assert!(w.toys.is_empty());
        assert!(w.pets.iter().any(|p| p.speech.is_some()));
    }

    #[test]
    fn look_at_me_turns_pets_and_makes_them_speak_and_clear_toys_works() {
        let mut w = test_world(1, 1);
        for p in &mut w.pets {
            p.peek_timer = 0.0;
            p.pos = Vec2::new(150.0, w.floor_y);
            p.facing = -1;
        }
        w.look_at_me(Vec2::new(600.0, w.floor_y - 40.0));
        assert!(w.pets.iter().all(|p| p.facing == 1));
        assert!(w.pets.iter().all(|p| p.speech.is_some()));
        assert!(w
            .pets
            .iter()
            .all(|p| World::pet_mood_label(p) == "Looking!"));

        w.toss_yarn(Vec2::new(300.0, 300.0));
        w.toss_tennis(Vec2::new(340.0, 300.0));
        assert_eq!(w.clear_toys(), 2);
        assert!(w.toys.is_empty());
    }

    #[test]
    fn laser_off_resets_chasing_cats_and_linux_input_regions_never_deadlock() {
        let mut w = test_world(1, 1);
        for p in &mut w.pets {
            p.peek_timer = 0.0;
        }
        w.toggle_laser();
        assert!(w.laser_on);

        // Simulate cat running toward the laser dot (no toy/critter/pet target).
        w.pets[0].force_state(PetState::Run, 0.0);
        w.pets[0].target = Some(Vec2::new(700.0, w.floor_y));
        // Pure Wayland with laser ON MUST keep full-screen input so cursor moves.
        let mut rects = Vec::new();
        crate::compute_linux_input_regions(
            &mut rects,
            800,
            600,
            false,
            false,
            true,
            false,
            &w.pets,
            &w.toys,
            w.pet_scale,
        );
        assert_eq!(rects, vec![crate::math::Rect::new(0, 0, 800, 600)]);

        // Quick Menu open MUST win even when laser is ON on X11/XWayland.
        crate::compute_linux_input_regions(
            &mut rects,
            800,
            600,
            true,
            false,
            true,
            true,
            &w.pets,
            &w.toys,
            w.pet_scale,
        );
        assert_eq!(rects, vec![crate::math::Rect::new(0, 0, 800, 600)]);

        // X11/XWayland with laser ON and menu closed keeps pet/toy hit boxes.
        crate::compute_linux_input_regions(
            &mut rects,
            800,
            600,
            false,
            false,
            true,
            true,
            &w.pets,
            &w.toys,
            w.pet_scale,
        );
        assert_eq!(rects.len(), w.pets.len());

        // Turning laser OFF resets the chasing cat back to Idle cleanly.
        w.toggle_laser();
        assert!(!w.laser_on);
        assert_eq!(w.pets[0].state, PetState::Idle);
    }
}
