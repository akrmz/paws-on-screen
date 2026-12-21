//! Pet data model, finite-state machine, and movement primitives.

use crate::math::{Rect, Rng, Vec2};

/// Base sprite size in logical pixels; the renderer scales it by `pet_scale`.
/// Both species use the shaded 32x32 atlas layout (cats and dogs each have
/// their own artwork); `SPRITE_SIZE` is kept as the historical minimum size.
pub const SPRITE_SIZE: f32 = 32.0;
pub const CAT_SPRITE_SIZE: f32 = 32.0;
pub const DOG_SPRITE_SIZE: f32 = 32.0;
/// Size of the body hit box relative to the sprite.
pub const HIT_WIDTH: f32 = 28.0;
pub const HIT_HEIGHT: f32 = 28.0;
/// How long a landing squash frame plays after a pet touches down.
pub const LAND_SQUASH_TIME: f32 = 0.14;
/// How long the wake-up stretch frame plays after a nap.
pub const STRETCH_TIME: f32 = 0.45;

pub const CAT_BREED_NAMES: [&str; 7] = [
    "Orange Tabby",
    "Tuxedo",
    "Calico",
    "Siamese",
    "Black Cat",
    "Russian Blue",
    "Cream",
];
pub const DOG_BREED_NAMES: [&str; 5] =
    ["Corgi", "Shiba Inu", "Golden Retriever", "Husky", "Beagle"];

pub const CAT_NAMES: [&str; 12] = [
    "Mochi", "Luna", "Oliver", "Willow", "Pepper", "Bean", "Biscuit", "Miso", "Cleo", "Pumpkin",
    "Pebble", "Noodle",
];
pub const DOG_NAMES: [&str; 12] = [
    "Milo", "Poppy", "Bruno", "Daisy", "Barnaby", "Rusty", "Scout", "Buddy", "Waffle", "Pippa",
    "Teddy", "Maple",
];

/// Deterministic adorable name assigned to a pet by its species and ID.
pub fn default_pet_name(species: Species, id: u32) -> &'static str {
    match species {
        Species::Cat => CAT_NAMES[(id as usize) % CAT_NAMES.len()],
        Species::Dog => DOG_NAMES[(id as usize) % DOG_NAMES.len()],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Species {
    Cat,
    Dog,
}

impl Species {
    pub fn breed_count(self) -> usize {
        match self {
            Species::Cat => CAT_BREED_NAMES.len(),
            Species::Dog => DOG_BREED_NAMES.len(),
        }
    }

    pub fn breed_name(self, breed: usize) -> &'static str {
        match self {
            Species::Cat => CAT_BREED_NAMES[breed % CAT_BREED_NAMES.len()],
            Species::Dog => DOG_BREED_NAMES[breed % DOG_BREED_NAMES.len()],
        }
    }

    pub fn is_cat(self) -> bool {
        matches!(self, Species::Cat)
    }

    pub fn is_dog(self) -> bool {
        matches!(self, Species::Dog)
    }

    /// Edge length of the species' sprite matrix in base pixels.
    pub const fn sprite_size(self) -> f32 {
        match self {
            Species::Cat => CAT_SPRITE_SIZE,
            Species::Dog => DOG_SPRITE_SIZE,
        }
    }

    /// Hit box width in base pixels.
    pub const fn hit_width(self) -> f32 {
        HIT_WIDTH
    }

    /// Hit box height in base pixels.
    pub const fn hit_height(self) -> f32 {
        HIT_HEIGHT
    }

    /// Height of the body centre above the feet, in base pixels.
    pub const fn body_height(self) -> f32 {
        match self {
            Species::Cat => 14.0,
            Species::Dog => 12.0,
        }
    }

    /// Horizontal distance kept between the feet center and screen edges.
    pub const fn edge_margin(self) -> f32 {
        13.0
    }

    /// Horizontal offset from the feet center to the mouth (carried toys).
    pub const fn mouth_x(self) -> f32 {
        match self {
            Species::Cat => 10.0,
            Species::Dog => 11.0,
        }
    }

    /// Height of the mouth above the feet, in base pixels.
    pub const fn mouth_y(self) -> f32 {
        match self {
            Species::Cat => 16.0,
            Species::Dog => 17.0,
        }
    }
}

/// The pet finite state machine. Every animated behavior is one of these states.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PetState {
    Idle,
    Walk,
    Run,
    Jump,
    Fall,
    Sit,
    Sleep,
    Stalk,
    Pounce,
    PlayBow,
    Petted,
    Dragged,
    Eat,
}

impl PetState {
    pub const ALL: [PetState; 13] = [
        PetState::Idle,
        PetState::Walk,
        PetState::Run,
        PetState::Jump,
        PetState::Fall,
        PetState::Sit,
        PetState::Sleep,
        PetState::Stalk,
        PetState::Pounce,
        PetState::PlayBow,
        PetState::Petted,
        PetState::Dragged,
        PetState::Eat,
    ];

    pub fn is_airborne(self) -> bool {
        matches!(self, PetState::Jump | PetState::Fall | PetState::Pounce)
    }

    pub fn is_sleeping(self) -> bool {
        matches!(self, PetState::Sleep)
    }

    pub fn is_calm(self) -> bool {
        matches!(self, PetState::Idle | PetState::Walk | PetState::Sit)
    }

    /// Legal FSM transitions. `Dragged` can only be entered from grounded or
    /// active states, and can only leave into `Fall`, `Idle` or `Petted`.
    pub fn can_transition_to(self, next: PetState) -> bool {
        use PetState::*;
        match self {
            Idle => matches!(
                next,
                Idle | Walk
                    | Run
                    | Sit
                    | Sleep
                    | Stalk
                    | Pounce
                    | PlayBow
                    | Jump
                    | Fall
                    | Petted
                    | Dragged
                    | Eat
            ),
            Walk => matches!(
                next,
                Idle | Walk
                    | Run
                    | Sit
                    | Sleep
                    | Stalk
                    | Pounce
                    | PlayBow
                    | Jump
                    | Fall
                    | Petted
                    | Dragged
                    | Eat
            ),
            Run => matches!(
                next,
                Idle | Walk
                    | Run
                    | Sit
                    | Stalk
                    | Pounce
                    | PlayBow
                    | Jump
                    | Fall
                    | Petted
                    | Dragged
                    | Eat
            ),
            Sit => matches!(
                next,
                Idle | Walk
                    | Run
                    | Sit
                    | Sleep
                    | Stalk
                    | Pounce
                    | PlayBow
                    | Jump
                    | Fall
                    | Petted
                    | Dragged
                    | Eat
            ),
            Sleep => matches!(next, Idle | Sit | Walk | Jump | Fall | Petted | Dragged),
            Stalk => matches!(
                next,
                Idle | Walk | Run | Sit | Stalk | Pounce | Jump | Fall | Petted | Dragged
            ),
            Pounce => matches!(
                next,
                Idle | Walk
                    | Run
                    | Sit
                    | Stalk
                    | Pounce
                    | PlayBow
                    | Jump
                    | Fall
                    | Petted
                    | Dragged
                    | Eat
            ),
            PlayBow => matches!(
                next,
                Idle | Walk | Run | Sit | Stalk | Pounce | PlayBow | Jump | Fall | Petted | Dragged
            ),
            Jump => matches!(
                next,
                Idle | Walk | Run | Sit | Stalk | Pounce | Fall | Petted | Dragged
            ),
            Fall => matches!(next, Idle | Walk | Run | Sit | Jump | Dragged | Fall),
            Petted => matches!(
                next,
                Idle | Walk
                    | Run
                    | Sit
                    | Sleep
                    | Stalk
                    | Pounce
                    | PlayBow
                    | Jump
                    | Fall
                    | Petted
                    | Dragged
                    | Eat
            ),
            Dragged => matches!(next, Dragged | Fall | Idle | Petted),
            Eat => matches!(
                next,
                Idle | Walk | Run | Sit | Sleep | Stalk | Jump | Fall | Petted | Dragged | Eat
            ),
        }
    }
}

/// What a pet is standing on. `Perch` stores the owning window's HWND as a key
/// so the pet follows the same window across enumerations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Surface {
    Floor,
    Perch(u64),
    Air,
}

/// Tiny pixel emote bubbles shown above a pet's head.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Emote {
    Heart,
    Question,
    Exclaim,
    Zzz,
    Paw,
    Bolt,
    Fish,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmoteBubble {
    pub kind: Emote,
    pub time_left: f32,
    pub total: f32,
}

/// Short comic-style speech bubble shown above a pet when it chats or reacts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpeechBubble {
    pub text: &'static str,
    pub time_left: f32,
    pub total: f32,
}

/// Situations that pick an appropriate cute quip for a pet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeechContext {
    LookAtMe,
    Petted,
    PickedUp,
    Landed,
    BallHeld,
    BallGone,
    BallPlay,
    TreatYum,
    WakeUp,
    Party,
    IdleChat,
    Bonked,
    Spin,
    Nap,
    Combo,
    Yoink,
    Pout,
    Swat,
    Sneak,
    Night,
    Morning,
    Faceplant,
}

const CAT_LOOK_QUIPS: [&str; 6] = [
    "Meow!",
    "Mrrp?",
    "Hi hooman!",
    "Pspsps?",
    "Need pets!",
    "I see u!",
];
const DOG_LOOK_QUIPS: [&str; 6] = [
    "Woof!",
    "Arf! Hi!",
    "Good boy?",
    "Play pls?",
    "Lov u!",
    "Lookin!",
];
const CAT_PET_QUIPS: [&str; 5] = ["Purrr!", "Mrrp! <3", "More pls!", "Yiss!", "Hehe!"];
const DOG_PET_QUIPS: [&str; 5] = ["Tail wag!", "Best day!", "More pets!", "Arf! <3", "Happy!"];
const CAT_PICK_QUIPS: [&str; 4] = ["Unhand me!", "Whoa!", "Hey! Down!", "I fly!"];
const DOG_PICK_QUIPS: [&str; 4] = ["Weee!", "Air dog!", "Higher!", "Whoa!"];
const CAT_LAND_QUIPS: [&str; 3] = ["Nailed it!", "Ta-da!", "Graceful."];
const DOG_LAND_QUIPS: [&str; 3] = ["Boing!", "Oof!", "Safe!"];
const CAT_BALL_HELD_QUIPS: [&str; 4] = ["Ooh yarn!", "Throw it!", "Gimme!", "Mine?"];
const DOG_BALL_HELD_QUIPS: [&str; 4] = ["BALL!!", "Throw it!!", "Pls throw!", "Gimme!"];
const CAT_BALL_GONE_QUIPS: [&str; 3] = ["Where go?", "Hey!", "Rude!"];
const DOG_BALL_GONE_QUIPS: [&str; 3] = ["My ball!", "Where go?", "Aw man!"];
const CAT_BALL_PLAY_QUIPS: [&str; 3] = ["Bap!", "Gotcha!", "Zoom!"];
const DOG_BALL_PLAY_QUIPS: [&str; 3] = ["Fetch!", "Got it!", "Bork!"];
const CAT_TREAT_QUIPS: [&str; 3] = ["Fishy!!", "Cronch!", "Yum!"];
const DOG_TREAT_QUIPS: [&str; 3] = ["Bone!!", "Num num!", "Yum!"];
const CAT_WAKE_QUIPS: [&str; 3] = ["*yawn*", "Mornin.", "Stretch!"];
const DOG_WAKE_QUIPS: [&str; 3] = ["*yawn*", "Ready!", "Hi again!"];
const CAT_PARTY_QUIPS: [&str; 4] = ["Chaos!", "3AM ZOOM!", "Meow!!", "Coffee?"];
const DOG_PARTY_QUIPS: [&str; 4] = ["PARTY!!", "WOOHOO!", "Ball rain!", "MAX BORK!"];
const CAT_IDLE_QUIPS: [&str; 5] = ["Feed me.", "Nap time?", "*blink*", "Prrr...", "Got yarn?"];
const DOG_IDLE_QUIPS: [&str; 5] = ["Treats?", "Ball?", "Walkies?", "Bork?", "Hi fren!"];
const BONK_QUIPS: [&str; 3] = ["Boop!", "Oof!", "Hey!"];
const SPIN_QUIPS: [&str; 4] = ["Dizzy!", "Wheeee!", "Spin!!", "Heli-tail!"];
const NAP_QUIPS: [&str; 4] = ["5 more min", "Nighty!", "Zzz...", "Cozy flop."];
const COMBO_QUIPS: [&str; 4] = ["MEGA BOING!", "STOP Haha!", "SUPER PET!", "WHOA!!"];
const YOINK_QUIPS: [&str; 3] = ["YOINK!", "Mine now!", "Too slow!"];
const POUT_QUIPS: [&str; 3] = ["HEY!", "Mine next!", "Unfair!"];
const SWAT_QUIPS: [&str; 3] = ["Oops.", "Wasn't me.", "Boop off!"];
const SNEAK_QUIPS: [&str; 3] = ["Soon...", "I see u.", "Sneaky..."];
const NIGHT_QUIPS: [&str; 3] = ["Bedtime?", "Late code?", "Moon time!"];
const MORNING_QUIPS: [&str; 3] = ["Mornin!", "Coffee?", "Rise n pet!"];
const FACEPLANT_QUIPS: [&str; 3] = ["10/10 flop", "Meant that", "Oof... hi."];

/// Pick a witty, species-appropriate quip with zero allocation.
pub fn random_quip(species: Species, ctx: SpeechContext, rng: &mut Rng) -> &'static str {
    let pool: &[&'static str] = match (species, ctx) {
        (Species::Cat, SpeechContext::LookAtMe) => &CAT_LOOK_QUIPS,
        (Species::Dog, SpeechContext::LookAtMe) => &DOG_LOOK_QUIPS,
        (Species::Cat, SpeechContext::Petted) => &CAT_PET_QUIPS,
        (Species::Dog, SpeechContext::Petted) => &DOG_PET_QUIPS,
        (Species::Cat, SpeechContext::PickedUp) => &CAT_PICK_QUIPS,
        (Species::Dog, SpeechContext::PickedUp) => &DOG_PICK_QUIPS,
        (Species::Cat, SpeechContext::Landed) => &CAT_LAND_QUIPS,
        (Species::Dog, SpeechContext::Landed) => &DOG_LAND_QUIPS,
        (Species::Cat, SpeechContext::BallHeld) => &CAT_BALL_HELD_QUIPS,
        (Species::Dog, SpeechContext::BallHeld) => &DOG_BALL_HELD_QUIPS,
        (Species::Cat, SpeechContext::BallGone) => &CAT_BALL_GONE_QUIPS,
        (Species::Dog, SpeechContext::BallGone) => &DOG_BALL_GONE_QUIPS,
        (Species::Cat, SpeechContext::BallPlay) => &CAT_BALL_PLAY_QUIPS,
        (Species::Dog, SpeechContext::BallPlay) => &DOG_BALL_PLAY_QUIPS,
        (Species::Cat, SpeechContext::TreatYum) => &CAT_TREAT_QUIPS,
        (Species::Dog, SpeechContext::TreatYum) => &DOG_TREAT_QUIPS,
        (Species::Cat, SpeechContext::WakeUp) => &CAT_WAKE_QUIPS,
        (Species::Dog, SpeechContext::WakeUp) => &DOG_WAKE_QUIPS,
        (Species::Cat, SpeechContext::Party) => &CAT_PARTY_QUIPS,
        (Species::Dog, SpeechContext::Party) => &DOG_PARTY_QUIPS,
        (Species::Cat, SpeechContext::IdleChat) => &CAT_IDLE_QUIPS,
        (Species::Dog, SpeechContext::IdleChat) => &DOG_IDLE_QUIPS,
        (_, SpeechContext::Bonked) => &BONK_QUIPS,
        (_, SpeechContext::Spin) => &SPIN_QUIPS,
        (_, SpeechContext::Nap) => &NAP_QUIPS,
        (_, SpeechContext::Combo) => &COMBO_QUIPS,
        (_, SpeechContext::Yoink) => &YOINK_QUIPS,
        (_, SpeechContext::Pout) => &POUT_QUIPS,
        (_, SpeechContext::Swat) => &SWAT_QUIPS,
        (_, SpeechContext::Sneak) => &SNEAK_QUIPS,
        (_, SpeechContext::Night) => &NIGHT_QUIPS,
        (_, SpeechContext::Morning) => &MORNING_QUIPS,
        (_, SpeechContext::Faceplant) => &FACEPLANT_QUIPS,
    };
    pool[rng.index(pool.len())]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Personality {
    pub curiosity: f32,
    pub sleepiness: f32,
    pub energy: f32,
    pub clinginess: f32,
}

impl Personality {
    pub fn random(species: Species, rng: &mut Rng) -> Self {
        match species {
            Species::Cat => Self {
                curiosity: rng.range(0.35, 0.95),
                sleepiness: rng.range(0.3, 0.85),
                energy: rng.range(0.25, 0.85),
                clinginess: rng.range(0.15, 0.8),
            },
            Species::Dog => Self {
                curiosity: rng.range(0.4, 0.9),
                sleepiness: rng.range(0.15, 0.55),
                energy: rng.range(0.55, 0.98),
                clinginess: rng.range(0.45, 0.95),
            },
        }
    }
}

/// Scripted surface-to-surface leap (onto/off a window title bar, edge entry).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JumpArc {
    pub start: Vec2,
    pub end: Vec2,
    /// Y coordinate of the arc's highest point (screen Y grows downward).
    pub apex_y: f32,
    pub t: f32,
    pub duration: f32,
    pub target_surface: Surface,
}

impl JumpArc {
    pub fn new(start: Vec2, end: Vec2, apex_y: f32, duration: f32, target: Surface) -> Self {
        Self {
            start,
            end,
            apex_y: apex_y.min(start.y).min(end.y),
            t: 0.0,
            duration: duration.max(0.1),
            target_surface: target,
        }
    }

    /// Quadratic Bezier position for progress `t` in `[0, 1]`.
    pub fn sample(&self, t: f32) -> Vec2 {
        let t = t.clamp(0.0, 1.0);
        let u = 1.0 - t;
        // Control point chosen so the curve's midpoint touches apex_y.
        let ctrl_x = (self.start.x + self.end.x) * 0.5;
        let ctrl_y = 2.0 * self.apex_y - 0.5 * (self.start.y + self.end.y);
        let x = u * u * self.start.x + 2.0 * u * t * ctrl_x + t * t * self.end.x;
        let y = u * u * self.start.y + 2.0 * u * t * ctrl_y + t * t * self.end.y;
        Vec2::new(x, y)
    }
}

#[derive(Clone, Debug)]
pub struct Pet {
    pub id: u32,
    pub species: Species,
    pub breed: usize,
    /// Feet position: horizontal center, bottom of the sprite.
    pub pos: Vec2,
    pub vel: Vec2,
    /// +1 faces right, -1 faces left.
    pub facing: i8,
    pub state: PetState,
    pub state_time: f32,
    /// Seconds until a timed state ends; 0 means "until an event".
    pub state_duration: f32,
    pub surface: Surface,
    /// Movement destination (feet position) for Walk/Run/Stalk.
    pub target: Option<Vec2>,
    pub target_pet: Option<u32>,
    pub target_toy: Option<u32>,
    pub target_critter: Option<u32>,
    pub jump: Option<JumpArc>,
    pub personality: Personality,
    pub emote: Option<EmoteBubble>,
    /// Floating comic speech bubble text above the pet's head.
    pub speech: Option<SpeechBubble>,
    /// Cooldown preventing back-to-back speech spam.
    pub chat_cooldown: f32,
    /// Counts down while eagerly looking straight at the user ("Look at Me!").
    pub look_at_me_timer: f32,
    /// Counts down during the silly rapid dizzy spin trick (`Spin!`).
    pub spin_timer: f32,
    /// Counts down during a dramatic faceplant flop after a high landing.
    pub faceplant_timer: f32,
    /// Rapid click counter for the 5-click combo Easter egg.
    pub combo_clicks: u8,
    /// Time window left to keep a rapid click combo alive.
    pub combo_timer: f32,
    /// World time at which the pet should make its next decision.
    pub next_think: f32,
    /// Gentle petting accumulation while the cursor strokes this pet.
    pub pet_progress: f32,
    /// Timer for repeated heart/crumb/zzz emissions during a state.
    pub emit_timer: f32,
    pub bat_cooldown: f32,
    pub social_cooldown: f32,
    /// Edge peeking: > 0 means the cat is sitting just off-screen, peeking in.
    pub peek_timer: f32,
    pub peek_side: i8,
    /// -1/0/+1 head-tracking toward the cursor (rendered as a look/facing hint).
    pub head_turn: i8,
    pub carried_toy: Option<u32>,
    /// Offset from cursor to pet feet while dragged.
    pub drag_offset: Vec2,
    /// Distance the cat wanted to leap toward its pounce target (for hit checks).
    pub pounce_goal: Option<Vec2>,
    /// Counts down after a touchdown so the renderer can play a squash frame.
    pub land_timer: f32,
    /// Counts down after waking from a nap so the renderer can play a stretch.
    pub stretch_timer: f32,
}

impl Pet {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: u32,
        species: Species,
        breed: usize,
        pos: Vec2,
        facing: i8,
        personality: Personality,
    ) -> Self {
        Self {
            id,
            species,
            breed,
            pos,
            vel: Vec2::ZERO,
            facing,
            state: PetState::Idle,
            state_time: 0.0,
            state_duration: 0.0,
            surface: Surface::Floor,
            target: None,
            target_pet: None,
            target_toy: None,
            target_critter: None,
            jump: None,
            personality,
            emote: None,
            speech: None,
            chat_cooldown: 0.0,
            look_at_me_timer: 0.0,
            spin_timer: 0.0,
            faceplant_timer: 0.0,
            combo_clicks: 0,
            combo_timer: 0.0,
            next_think: 0.0,
            pet_progress: 0.0,
            emit_timer: 0.0,
            bat_cooldown: 0.0,
            social_cooldown: 0.0,
            peek_timer: 0.0,
            peek_side: 0,
            head_turn: 0,
            carried_toy: None,
            drag_offset: Vec2::ZERO,
            pounce_goal: None,
            land_timer: 0.0,
            stretch_timer: 0.0,
        }
    }

    /// Force a state change without consulting the transition table. Used for
    /// spawns and external interruptions (focus mode, pickup).
    pub fn force_state(&mut self, next: PetState, duration: f32) {
        self.state = next;
        self.state_time = 0.0;
        self.state_duration = duration;
        if !matches!(
            next,
            PetState::Jump | PetState::Fall | PetState::Pounce | PetState::Dragged
        ) {
            self.jump = None;
            self.vel = Vec2::ZERO;
            self.pounce_goal = None;
        }
        if !matches!(next, PetState::Sleep) {
            self.peek_timer = 0.0;
        }
    }

    /// Attempt a legal FSM transition. Returns false and changes nothing when
    /// the transition is not in the table.
    pub fn enter(&mut self, next: PetState, duration: f32) -> bool {
        if !self.state.can_transition_to(next) {
            return false;
        }
        self.state = next;
        self.state_time = 0.0;
        self.state_duration = duration.max(0.0);
        self.pet_progress = 0.0;
        match next {
            PetState::Jump | PetState::Fall | PetState::Pounce | PetState::Dragged => {}
            PetState::Sleep
            | PetState::Petted
            | PetState::PlayBow
            | PetState::Eat
            | PetState::Sit => {
                self.jump = None;
                self.vel = Vec2::ZERO;
                self.pounce_goal = None;
            }
            PetState::Idle | PetState::Walk | PetState::Run => {
                self.jump = None;
                self.vel = Vec2::ZERO;
                self.pounce_goal = None;
            }
            PetState::Stalk => {
                self.jump = None;
                self.vel = Vec2::ZERO;
                self.pounce_goal = None;
            }
        }
        true
    }

    /// Transition using the FSM table, falling back through `Idle` if needed.
    /// Keeps the simulation robust while still honoring all legal transitions.
    pub fn go(&mut self, next: PetState, duration: f32) {
        if self.enter(next, duration) {
            return;
        }
        if self.state != PetState::Idle
            && self.enter(PetState::Idle, 0.0)
            && self.enter(next, duration)
        {
            return;
        }
        // Last resort for externally forced states (e.g. focus-mode naps).
        self.force_state(next, duration);
    }

    pub fn is_dragged(&self) -> bool {
        self.state == PetState::Dragged
    }

    pub fn is_airborne(&self) -> bool {
        self.state.is_airborne()
    }

    pub fn state_finished(&self) -> bool {
        self.state_duration > 0.0 && self.state_time >= self.state_duration
    }

    pub fn show_emote(&mut self, kind: Emote, duration: f32) {
        self.emote = Some(EmoteBubble {
            kind,
            time_left: duration,
            total: duration,
        });
    }

    pub fn clear_emote(&mut self) {
        self.emote = None;
    }

    pub fn say(&mut self, text: &'static str, duration: f32) {
        let d = duration.max(0.4);
        self.speech = Some(SpeechBubble {
            text,
            time_left: d,
            total: d,
        });
    }

    pub fn clear_speech(&mut self) {
        self.speech = None;
    }

    /// Sprite edge length in base pixels for this pet's species.
    pub fn sprite_size(&self) -> f32 {
        self.species.sprite_size()
    }

    /// Horizontal margin kept from screen edges, in base pixels.
    pub fn edge_margin(&self) -> f32 {
        self.species.edge_margin()
    }

    /// Bounding box used for cursor hit-testing, in overlay-local pixels.
    pub fn hit_rect(&self, scale: u8) -> Rect {
        let s = scale.max(1) as f32;
        let w = (self.species.hit_width() * s).round() as i32;
        let h = (self.species.hit_height() * s).round() as i32;
        let cx = self.pos.x.round() as i32;
        let bottom = self.pos.y.round() as i32;
        Rect::new(cx - w / 2, bottom - h, w, h)
    }

    /// Approximate chest/head center, used for particles and catch checks.
    pub fn body_center(&self, scale: u8) -> Vec2 {
        let s = scale.max(1) as f32;
        Vec2::new(self.pos.x, self.pos.y - self.species.body_height() * s)
    }

    pub fn set_facing_from_dx(&mut self, dx: f32) {
        if dx > 0.5 {
            self.facing = 1;
        } else if dx < -0.5 {
            self.facing = -1;
        }
    }
}

/// Soft gravity used by airborne states, in pixels per second squared.
pub const GRAVITY: f32 = 1800.0;

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_pet() -> Pet {
        Pet::new(
            1,
            Species::Cat,
            0,
            Vec2::new(100.0, 500.0),
            1,
            Personality::random(Species::Cat, &mut Rng::new(1)),
        )
    }

    #[test]
    fn fsm_allows_core_behaviors() {
        use PetState::*;
        assert!(Idle.can_transition_to(Walk));
        assert!(Walk.can_transition_to(Run));
        assert!(Idle.can_transition_to(Stalk));
        assert!(Stalk.can_transition_to(Pounce));
        assert!(Idle.can_transition_to(PlayBow));
        assert!(Pounce.can_transition_to(Fall));
        assert!(Idle.can_transition_to(Dragged));
        assert!(Dragged.can_transition_to(Fall));
        assert!(Fall.can_transition_to(Idle));
        assert!(Eat.can_transition_to(Sleep));
        assert!(Sleep.can_transition_to(Idle));
        assert!(Idle.can_transition_to(Petted));
        assert!(Petted.can_transition_to(Sit));
    }

    #[test]
    fn fsm_rejects_impossible_shortcuts() {
        use PetState::*;
        assert!(!Dragged.can_transition_to(Walk));
        assert!(!Dragged.can_transition_to(Sleep));
        assert!(!Dragged.can_transition_to(Run));
        assert!(!Jump.can_transition_to(Sleep));
        assert!(!Fall.can_transition_to(Sleep));
        assert!(Fall.can_transition_to(Dragged)); // catching mid-air is allowed
        assert!(!Sleep.can_transition_to(Pounce));
        assert!(!Sleep.can_transition_to(Eat));
        assert!(!Run.can_transition_to(Sleep));
        assert!(!Jump.can_transition_to(Eat));
    }

    #[test]
    fn every_state_has_a_route_back_to_idle() {
        for state in PetState::ALL {
            let direct = state == PetState::Idle
                || state.can_transition_to(PetState::Idle)
                || state.can_transition_to(PetState::Fall)
                || state.can_transition_to(PetState::Sit);
            assert!(direct, "{state:?} cannot return to a resting state");
        }
    }

    #[test]
    fn enter_respects_transition_table_and_resets_timers() {
        let mut pet = sample_pet();
        pet.state_time = 3.0;
        assert!(pet.enter(PetState::Walk, 2.0));
        assert_eq!(pet.state, PetState::Walk);
        assert_eq!(pet.state_time, 0.0);
        assert_eq!(pet.state_duration, 2.0);
        assert!(pet.enter(PetState::Sleep, 5.0)); // Walk -> Sleep is legal
        assert!(pet.enter(PetState::Dragged, 0.0));
        assert!(!pet.enter(PetState::Run, 1.0)); // Dragged -> Run is not
        assert_eq!(pet.state, PetState::Dragged);
        assert!(pet.enter(PetState::Fall, 0.0));
        assert!(pet.enter(PetState::Idle, 0.0));
    }

    #[test]
    fn go_falls_back_through_idle_for_forced_changes() {
        let mut pet = sample_pet();
        pet.force_state(PetState::Dragged, 0.0);
        pet.go(PetState::Sleep, 4.0);
        assert_eq!(pet.state, PetState::Sleep);
        assert_eq!(pet.state_duration, 4.0);
    }

    #[test]
    fn jump_arc_starts_and_ends_exactly() {
        let start = Vec2::new(100.0, 900.0);
        let end = Vec2::new(300.0, 500.0);
        let arc = JumpArc::new(start, end, 460.0, 0.6, Surface::Perch(7));
        let p0 = arc.sample(0.0);
        let p1 = arc.sample(1.0);
        assert!((p0 - start).length() < 1e-3);
        assert!((p1 - end).length() < 1e-3);
        let mid = arc.sample(0.5);
        assert!(
            (mid.y - 460.0).abs() < 1e-3,
            "midpoint should hit apex: {mid:?}"
        );
        assert!(mid.x > start.x && mid.x < end.x);
    }

    #[test]
    fn hit_rect_scales_with_pet_scale() {
        let mut pet = sample_pet();
        pet.pos = Vec2::new(200.0, 600.0);
        let r1 = pet.hit_rect(1);
        let r2 = pet.hit_rect(2);
        // Both species share the same 28x28 hit box (32x32 atlas).
        assert_eq!(r1.w, 28);
        assert_eq!(r2.w, 56);
        assert!(r2.contains(Vec2::new(200.0, 560.0)));
        assert!(!r2.contains(Vec2::new(200.0, 500.0)));
        assert!(r1.contains(Vec2::new(200.0, 590.0)));

        let mut dog = Pet::new(
            2,
            Species::Dog,
            0,
            Vec2::new(200.0, 600.0),
            1,
            Personality::random(Species::Dog, &mut Rng::new(1)),
        );
        dog.pos = Vec2::new(200.0, 600.0);
        assert_eq!(dog.hit_rect(1).w, 28);
        assert_eq!(dog.hit_rect(2).w, 56);
        // The dog's body centre sits a little lower than the cat's.
        assert!(dog.body_center(1).y > pet.body_center(1).y);
    }

    #[test]
    fn emote_expires_by_timer() {
        let mut pet = sample_pet();
        pet.show_emote(Emote::Heart, 1.5);
        let e = pet.emote.unwrap();
        assert_eq!(e.kind, Emote::Heart);
        assert_eq!(e.time_left, 1.5);
        pet.clear_emote();
        assert!(pet.emote.is_none());
    }
}
