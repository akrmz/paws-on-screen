//! Sprite atlas: palette lookup tables (with runtime palette swapping for
//! breeds), frame selection for pet states, and the small sprites used for
//! critters, toys, emotes and particles.
//!
//! Every sprite is an indexed ASCII matrix (see `patterns.rs`). A 256-entry
//! `Lookup` table maps role characters to `0x00RRGGBB` colors; `0` means
//! "skip pixel". Swapping a breed is therefore just picking another table.

use super::patterns as pat;
use crate::sim::{CritterKind, Emote, Pet, PetState, Species, ToyKind};

pub type Lookup = [u32; 256];

/// Dog frame slots (32x32 atlas, 27 frames — same slot layout as cats,
/// with dog artwork: rounded upright ear, long muzzle, bushy upright tail).
pub const DOG_IDLE_A: usize = 0;
pub const DOG_IDLE_B: usize = 1;
pub const DOG_WALK_1: usize = 2;
pub const DOG_WALK_2: usize = 3;
pub const DOG_WALK_3: usize = 4;
pub const DOG_WALK_4: usize = 5;
pub const DOG_RUN_1: usize = 6;
pub const DOG_RUN_2: usize = 7;
pub const DOG_RUN_3: usize = 8;
pub const DOG_RUN_4: usize = 9;
pub const DOG_JUMP: usize = 10;
pub const DOG_FALL: usize = 11;
pub const DOG_POUNCE: usize = 12;
pub const DOG_PLAY: usize = 13;
pub const DOG_SIT_A: usize = 14;
pub const DOG_SIT_B: usize = 15;
pub const DOG_SLEEP_A: usize = 16;
pub const DOG_SLEEP_B: usize = 17;
pub const DOG_STALK_A: usize = 18;
pub const DOG_STALK_B: usize = 19;
pub const DOG_PETTED_A: usize = 20;
pub const DOG_PETTED_B: usize = 21;
pub const DOG_DRAGGED_A: usize = 22;
pub const DOG_DRAGGED_B: usize = 23;
pub const DOG_EAT_A: usize = 24;
pub const DOG_EAT_B: usize = 25;
pub const DOG_LAND: usize = 26;

/// Cat frame slots (32x32 atlas, 27 frames). Cycles are contiguous so
/// `base + phase % count` picks the right frame.
pub const CAT_IDLE_A: usize = 0;
pub const CAT_IDLE_B: usize = 1;
pub const CAT_WALK_1: usize = 2;
pub const CAT_WALK_2: usize = 3;
pub const CAT_WALK_3: usize = 4;
pub const CAT_WALK_4: usize = 5;
pub const CAT_RUN_1: usize = 6;
pub const CAT_RUN_2: usize = 7;
pub const CAT_RUN_3: usize = 8;
pub const CAT_RUN_4: usize = 9;
pub const CAT_JUMP: usize = 10;
pub const CAT_FALL: usize = 11;
pub const CAT_POUNCE: usize = 12;
pub const CAT_PLAY: usize = 13;
pub const CAT_SIT_A: usize = 14;
pub const CAT_SIT_B: usize = 15;
pub const CAT_SLEEP_A: usize = 16;
pub const CAT_SLEEP_B: usize = 17;
pub const CAT_STALK_A: usize = 18;
pub const CAT_STALK_B: usize = 19;
pub const CAT_PETTED_A: usize = 20;
pub const CAT_PETTED_B: usize = 21;
pub const CAT_DRAGGED_A: usize = 22;
pub const CAT_DRAGGED_B: usize = 23;
pub const CAT_EAT_A: usize = 24;
pub const CAT_EAT_B: usize = 25;
pub const CAT_LAND: usize = 26;

/// Build a lookup table from `(role char, color)` pairs at compile time.
const fn make(roles: &[(u8, u32)]) -> Lookup {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < roles.len() {
        table[roles[i].0 as usize] = roles[i].1;
        i += 1;
    }
    table
}

/// Copy `base` and override individual roles (compile-time palette swap).
const fn over(base: &Lookup, roles: &[(u8, u32)]) -> Lookup {
    let mut table = *base;
    let mut i = 0;
    while i < roles.len() {
        table[roles[i].0 as usize] = roles[i].1;
        i += 1;
    }
    table
}

// ---------------------------------------------------------------------------
// Cat breed palettes
// ---------------------------------------------------------------------------

/// Orange Tabby (the reference palette; every role is defined here).
///
/// 3D shading roles: `t` rim highlight, `d` lit fur, `b` base fur, `s` shade,
/// `k` deep shadow, `f` marking/stripe, `a` dark marking, `i` iris.
const CAT_TABBY: Lookup = make(&[
    (b'o', 0x2e1b12),
    (b'k', 0x8f4a1c),
    (b's', 0xc26a26),
    (b'b', 0xe8933a),
    (b'd', 0xf4b05a),
    (b't', 0xffd28a),
    (b'f', 0xd97c2e),
    (b'a', 0xb85a1f),
    (b'l', 0xfbe3b4),
    (b'w', 0xfff7ea),
    (b'p', 0xf4a6a0),
    (b'u', 0xf7a78f),
    (b'e', 0x1a120e),
    (b'i', 0x9bd45a),
    (b'h', 0xffffff),
    (b'c', 0x3fa7a3),
    (b'r', 0xe86a6a),
    (b'n', 0xe08a7e),
    (b'y', 0xffd23f),
]);

const CAT_TUXEDO: Lookup = over(
    &CAT_TABBY,
    &[
        (b'o', 0x0c0c12),
        (b'k', 0x101018),
        (b's', 0x1e1f29),
        (b'b', 0x2b2c38),
        (b'd', 0x3a3b4a),
        (b't', 0x55566a),
        (b'f', 0x33344a),
        (b'a', 0x3a3b4a),
        (b'l', 0xf4f1ea),
        (b'w', 0xffffff),
        (b'p', 0xf2a0a8),
        (b'u', 0xf2a0a8),
        (b'e', 0x101018),
        (b'i', 0x9bd45a),
        (b'h', 0xffffff),
        (b'c', 0xd94a4a),
        (b'r', 0xe86a6a),
        (b'n', 0xf2a0a8),
    ],
);

const CAT_CALICO: Lookup = over(
    &CAT_TABBY,
    &[
        (b'o', 0x3a2a20),
        (b'k', 0xb8a890),
        (b's', 0xe0d2be),
        (b'b', 0xf7f1e6),
        (b'd', 0xfffaf2),
        (b't', 0xffffff),
        (b'f', 0xe08a3a),
        (b'a', 0x33292a),
        (b'l', 0xffffff),
        (b'w', 0xffffff),
        (b'p', 0xf4a6a0),
        (b'u', 0xf4a6a0),
        (b'e', 0x1a120e),
        (b'i', 0xe8a63c),
        (b'h', 0xffffff),
        (b'r', 0xe86a6a),
        (b'n', 0xe89a8a),
    ],
);

const CAT_SIAMESE: Lookup = over(
    &CAT_TABBY,
    &[
        (b'o', 0x4a3a30),
        (b'k', 0xb09a78),
        (b's', 0xd9c4a4),
        (b'b', 0xf0e2c8),
        (b'd', 0xfaf0de),
        (b't', 0xfffaf0),
        (b'f', 0x8a6a52),
        (b'a', 0x5a4438),
        (b'l', 0xf7ecd8),
        (b'w', 0xfffaf0),
        (b'p', 0x6a5142),
        (b'u', 0x8a6a52),
        (b'e', 0x1a120e),
        (b'i', 0x3f8fe0),
        (b'h', 0xffffff),
        (b'r', 0xe89a9a),
        (b'n', 0x6a5142),
    ],
);

const CAT_BLACK: Lookup = over(
    &CAT_TABBY,
    &[
        (b'o', 0x161620),
        (b'k', 0x1b1b26),
        (b's', 0x262634),
        (b'b', 0x323242),
        (b'd', 0x45455a),
        (b't', 0x6c6c8a),
        (b'f', 0x282838),
        (b'a', 0x282838),
        (b'l', 0x424256),
        (b'w', 0x64647c),
        (b'p', 0x5c4654),
        (b'u', 0x5c4654),
        (b'e', 0x161214),
        (b'i', 0xffcc3d),
        (b'h', 0xfff8cf),
        (b'c', 0xe04f4f),
        (b'r', 0xe86a6a),
        (b'n', 0x6b5663),
    ],
);

const CAT_RUSSIAN_BLUE: Lookup = over(
    &CAT_TABBY,
    &[
        (b'o', 0x252d3a),
        (b'k', 0x465368),
        (b's', 0x627289),
        (b'b', 0x7e90a8),
        (b'd', 0x9cb0c8),
        (b't', 0xc8d8ea),
        (b'f', 0x6c7f98),
        (b'a', 0x56667c),
        (b'l', 0xb8c8da),
        (b'w', 0xe4eef6),
        (b'p', 0xc898a2),
        (b'u', 0xc898a2),
        (b'e', 0x181c20),
        (b'i', 0x54d482),
        (b'h', 0xffffff),
        (b'c', 0xd98a3f),
        (b'r', 0xe87a7a),
        (b'n', 0x7a6a78),
    ],
);

const CAT_CREAM: Lookup = over(
    &CAT_TABBY,
    &[
        (b'o', 0x4a3828),
        (b'k', 0xb99d76),
        (b's', 0xd3b991),
        (b'b', 0xefdcb8),
        (b'd', 0xfaebd0),
        (b't', 0xfff8ea),
        (b'f', 0xe2c79d),
        (b'a', 0xc7a778),
        (b'l', 0xfff5e4),
        (b'w', 0xfffcf4),
        (b'p', 0xf2a6a0),
        (b'u', 0xf2a6a0),
        (b'e', 0x1a120e),
        (b'i', 0x4892dc),
        (b'h', 0xffffff),
        (b'c', 0x5a8cd8),
        (b'r', 0xe86a6a),
        (b'n', 0xe29288),
    ],
);

static CAT_PALETTES: [Lookup; 7] = [
    CAT_TABBY,
    CAT_TUXEDO,
    CAT_CALICO,
    CAT_SIAMESE,
    CAT_BLACK,
    CAT_RUSSIAN_BLUE,
    CAT_CREAM,
];

// ---------------------------------------------------------------------------
// Dog breed palettes (dedicated 32x32 dog atlas; every role defined in CORGI)
// Every breed overrides its full 3D shading ramp (o, k, s, b, d, t, f, a) so
// highlights and shadows stay harmonious across all screens.
// ---------------------------------------------------------------------------

/// Corgi (reference dog palette; defines every role).
const DOG_CORGI: Lookup = make(&[
    (b'o', 0x3a2418),
    (b'k', 0x9b5a22),
    (b's', 0xbe7330),
    (b'b', 0xd98a3f),
    (b'd', 0xeba85e),
    (b't', 0xffd9a8),
    (b'f', 0xe8a45a),
    (b'l', 0xfff4e2),
    (b'w', 0xfff8ee),
    (b'p', 0xf2a58e),
    (b'e', 0x2b1d16),
    (b'i', 0x6a4a2a),
    (b'h', 0xffffff),
    (b'a', 0xb86624),
    (b'c', 0x3fa7a3),
    (b'r', 0xe86a6a),
    (b'n', 0x4a2c22),
    (b'u', 0xf2a58e),
    (b'y', 0xffd23f),
]);

const DOG_SHIBA: Lookup = over(
    &DOG_CORGI,
    &[
        (b'o', 0x3a2214),
        (b'k', 0x904318),
        (b's', 0xb85824),
        (b'b', 0xd9722f),
        (b'a', 0xb2521e),
        (b'd', 0xec9658),
        (b't', 0xffcfa0),
        (b'f', 0xe38444),
        (b'l', 0xfbe7c8),
        (b'w', 0xfff3e0),
        (b'p', 0xf7d9b0),
        (b'u', 0xf7d9b0),
        (b'c', 0x4a7cc8),
        (b'e', 0x231712),
        (b'i', 0x5c3c22),
        (b'n', 0x2e1c14),
    ],
);

/// Golden Retriever: `p`/`u` map to fur colors so the ears read as floppy.
const DOG_GOLDEN: Lookup = over(
    &DOG_CORGI,
    &[
        (b'o', 0x4a3018),
        (b'k', 0xa67426),
        (b's', 0xc99236),
        (b'b', 0xe8b04a),
        (b'a', 0xbf882e),
        (b'd', 0xf5ca6e),
        (b't', 0xffe8a8),
        (b'f', 0xe8b654),
        (b'l', 0xf9e2ae),
        (b'w', 0xfff5d8),
        (b'p', 0xc99236),
        (b'u', 0xc99236),
        (b'c', 0xd94a4a),
        (b'e', 0x2c1e12),
        (b'i', 0x5a3a1e),
        (b'n', 0x3b2618),
    ],
);

const DOG_HUSKY: Lookup = over(
    &DOG_CORGI,
    &[
        (b'o', 0x1e2630),
        (b'k', 0x4d5866),
        (b's', 0x6c7786),
        (b'b', 0x8c96a3),
        (b'a', 0x5c6674),
        (b'd', 0xacb6c4),
        (b't', 0xdce4ee),
        (b'f', 0x7b8696),
        (b'l', 0xf4f6f9),
        (b'w', 0xffffff),
        (b'p', 0x5c6674),
        (b'u', 0x8c96a3),
        (b'c', 0xd94a5a),
        (b'e', 0x1a202c),
        (b'i', 0x5ab8f0),
        (b'n', 0x232a33),
    ],
);

const DOG_BEAGLE: Lookup = over(
    &DOG_CORGI,
    &[
        (b'o', 0x2d201a),
        (b'k', 0x6c4224),
        (b's', 0x8c5832),
        (b'b', 0xb07244),
        (b'a', 0x382d28),
        (b'd', 0xc98c5c),
        (b't', 0xeac098),
        (b'f', 0x9c6438),
        (b'l', 0xfaf2e6),
        (b'w', 0xffffff),
        (b'p', 0x8c5832),
        (b'u', 0x754726),
        (b'c', 0x3f9a6e),
        (b'e', 0x221814),
        (b'i', 0x5a3a22),
        (b'n', 0x261a16),
    ],
);

static DOG_PALETTES: [Lookup; 5] = [DOG_CORGI, DOG_SHIBA, DOG_GOLDEN, DOG_HUSKY, DOG_BEAGLE];

/// Lookup table for a pet's species and breed (wraps on out-of-range breeds).
pub fn pet_palette(species: Species, breed: usize) -> &'static Lookup {
    match species {
        Species::Cat => {
            let table = &CAT_PALETTES;
            &table[breed % table.len()]
        }
        Species::Dog => {
            let table = &DOG_PALETTES;
            &table[breed % table.len()]
        }
    }
}

/// Raw ASCII pattern matrix for a species and frame index.
pub fn pet_pattern(species: Species, frame: usize) -> &'static [&'static str] {
    let frames: &[&[&str]] = match species {
        Species::Cat => &pat::CAT_FRAMES,
        Species::Dog => &pat::DOG_FRAMES,
    };
    frames[frame.min(frames.len() - 1)]
}

/// Pick the animation frame for the current pet state. `pet.state_time`
/// drives every cycle, so the renderer stays stateless.
pub fn pet_frame(pet: &Pet) -> usize {
    match pet.species {
        Species::Cat => cat_frame(pet),
        Species::Dog => dog_frame(pet),
    }
}

fn cat_frame(pet: &Pet) -> usize {
    // A short squash frame right after touching down sells the weight.
    if pet.land_timer > 0.0
        && matches!(pet.state, PetState::Idle | PetState::Walk | PetState::Sit)
    {
        return CAT_LAND;
    }
    // Wake-up stretch or shake-off: a big play-bow stretch before moving on.
    if pet.stretch_timer > 0.0
        && matches!(pet.state, PetState::Idle | PetState::Walk | PetState::Sit)
    {
        return CAT_PLAY;
    }
    match pet.state {
        PetState::Idle => {
            if ((pet.state_time * 1.1) as usize).is_multiple_of(2) {
                CAT_IDLE_A
            } else {
                CAT_IDLE_B
            }
        }
        PetState::Walk => CAT_WALK_1 + (pet.state_time * 8.0) as usize % 4,
        PetState::Run => CAT_RUN_1 + (pet.state_time * 12.0) as usize % 4,
        PetState::Jump => CAT_JUMP,
        PetState::Fall => CAT_FALL,
        PetState::Pounce => CAT_POUNCE,
        PetState::PlayBow => CAT_PLAY,
        PetState::Sit => {
            if ((pet.state_time * 0.9) as usize).is_multiple_of(2) {
                CAT_SIT_A
            } else {
                CAT_SIT_B
            }
        }
        PetState::Sleep => {
            if ((pet.state_time * 0.8) as usize).is_multiple_of(2) {
                CAT_SLEEP_A
            } else {
                CAT_SLEEP_B
            }
        }
        PetState::Stalk => {
            if ((pet.state_time * 5.0) as usize).is_multiple_of(2) {
                CAT_STALK_A
            } else {
                CAT_STALK_B
            }
        }
        PetState::Petted => {
            if ((pet.state_time * 3.0) as usize).is_multiple_of(2) {
                CAT_PETTED_A
            } else {
                CAT_PETTED_B
            }
        }
        PetState::Dragged => {
            if ((pet.state_time * 4.0) as usize).is_multiple_of(2) {
                CAT_DRAGGED_A
            } else {
                CAT_DRAGGED_B
            }
        }
        PetState::Eat => {
            if ((pet.state_time * 5.0) as usize).is_multiple_of(2) {
                CAT_EAT_A
            } else {
                CAT_EAT_B
            }
        }
    }
}

fn dog_frame(pet: &Pet) -> usize {
    // Dogs use the same landing squash and richer cycles as cats, but with
    // bouncier cadence (faster tail-wag idle, quicker trot and gallop).
    if pet.land_timer > 0.0
        && matches!(pet.state, PetState::Idle | PetState::Walk | PetState::Sit)
    {
        return DOG_LAND;
    }
    if pet.stretch_timer > 0.0
        && matches!(pet.state, PetState::Idle | PetState::Walk | PetState::Sit)
    {
        return DOG_PLAY;
    }
    match pet.state {
        PetState::Idle => {
            if ((pet.state_time * 1.6) as usize).is_multiple_of(2) {
                DOG_IDLE_A
            } else {
                DOG_IDLE_B
            }
        }
        PetState::Walk => DOG_WALK_1 + (pet.state_time * 9.0) as usize % 4,
        PetState::Run => DOG_RUN_1 + (pet.state_time * 14.0) as usize % 4,
        PetState::Jump => DOG_JUMP,
        PetState::Fall => DOG_FALL,
        PetState::Pounce => DOG_POUNCE,
        PetState::PlayBow => DOG_PLAY,
        PetState::Sit => {
            if ((pet.state_time * 1.0) as usize).is_multiple_of(2) {
                DOG_SIT_A
            } else {
                DOG_SIT_B
            }
        }
        PetState::Sleep => {
            if ((pet.state_time * 0.8) as usize).is_multiple_of(2) {
                DOG_SLEEP_A
            } else {
                DOG_SLEEP_B
            }
        }
        PetState::Stalk => {
            if ((pet.state_time * 5.0) as usize).is_multiple_of(2) {
                DOG_STALK_A
            } else {
                DOG_STALK_B
            }
        }
        PetState::Petted => {
            if ((pet.state_time * 3.5) as usize).is_multiple_of(2) {
                DOG_PETTED_A
            } else {
                DOG_PETTED_B
            }
        }
        PetState::Dragged => {
            if ((pet.state_time * 4.0) as usize).is_multiple_of(2) {
                DOG_DRAGGED_A
            } else {
                DOG_DRAGGED_B
            }
        }
        PetState::Eat => {
            if ((pet.state_time * 5.5) as usize).is_multiple_of(2) {
                DOG_EAT_A
            } else {
                DOG_EAT_B
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Small sprites (critters, toys, emotes, particles)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct SmallSprite {
    pub rows: &'static [&'static str],
    pub lookup: Lookup,
}

const fn small(rows: &'static [&'static str], roles: &[(u8, u32)]) -> SmallSprite {
    SmallSprite {
        rows,
        lookup: make(roles),
    }
}

const FLY_ROLES: &[(u8, u32)] = &[(b'k', 0x2b2d42), (b'w', 0xcfe8ff), (b'r', 0xff5a5a)];
pub static FLY_A: SmallSprite = small(pat::FLY_A, FLY_ROLES);
pub static FLY_B: SmallSprite = small(pat::FLY_B, FLY_ROLES);

const FIREFLY_ROLES: &[(u8, u32)] = &[(b'k', 0x3a3d2a), (b'g', 0xd8f56a), (b'G', 0xfdffd0)];
pub static FIREFLY_A: SmallSprite = small(pat::FIREFLY_A, FIREFLY_ROLES);
pub static FIREFLY_B: SmallSprite = small(pat::FIREFLY_B, FIREFLY_ROLES);

/// Butterfly wing palettes: blue, orange, pink, yellow.
const BUTTERFLY_PALETTES: [Lookup; 4] = [
    make(&[(b'a', 0x5aa9ff), (b'b', 0xbfe0ff), (b'k', 0x2b2d42)]),
    make(&[(b'a', 0xff9a3c), (b'b', 0xffd9a0), (b'k', 0x2b2d42)]),
    make(&[(b'a', 0xff7fb0), (b'b', 0xffd0e0), (b'k', 0x2b2d42)]),
    make(&[(b'a', 0xffe066), (b'b', 0xfff6c0), (b'k', 0x2b2d42)]),
];

/// Returns the open or folded wing frame for a butterfly variant.
pub fn butterfly(variant: u8, open: bool) -> SmallSprite {
    let lookup = BUTTERFLY_PALETTES[variant as usize % BUTTERFLY_PALETTES.len()];
    SmallSprite {
        rows: if open { pat::BUTTERFLY_A } else { pat::BUTTERFLY_B },
        lookup,
    }
}

pub static YARN: SmallSprite = small(
    pat::YARN,
    &[(b'o', 0x5a1f33), (b'm', 0xe0567a), (b'd', 0xb03a5e), (b'l', 0xf58aa6)],
);
pub static TENNIS: SmallSprite = small(
    pat::TENNIS,
    &[(b'o', 0x3f4a1c), (b'm', 0xc8e03c), (b'd', 0xa4c22c), (b'w', 0xffffff)],
);
pub static FISH: SmallSprite = small(
    pat::FISH,
    &[
        (b'o', 0x1f2a3a),
        (b'm', 0x7fb7d9),
        (b'l', 0xd9eef8),
        (b'd', 0x4a86ad),
        (b'e', 0x101820),
        (b'h', 0xffffff),
    ],
);
pub static BONE: SmallSprite = small(pat::BONE, &[(b'o', 0x4a3a2a), (b'w', 0xf5ecd8), (b'l', 0xffffff)]);

pub static HEART: SmallSprite = small(pat::HEART, &[(b'r', 0xff5a7a), (b'p', 0xffc2cf)]);
pub static DUST_A: SmallSprite = small(pat::DUST_A, &[(b'l', 0xf0ece4), (b'w', 0xd8d2c8)]);
pub static DUST_B: SmallSprite = small(pat::DUST_B, &[(b'l', 0xf0ece4), (b'w', 0xd8d2c8)]);
pub static SPARKLE: SmallSprite = small(pat::SPARKLE, &[(b'y', 0xffe066), (b'w', 0xffffff)]);
pub static CRUMB: SmallSprite = small(pat::CRUMB, &[(b'd', 0x9a6a3a)]);
pub static Z_PARTICLE: SmallSprite = small(pat::Z_PARTICLE, &[(b'z', 0xcfeeff)]);

pub static EMOTE_HEART: SmallSprite =
    small(pat::EMOTE_HEART, &[(b'o', 0x7a1f33), (b'r', 0xff4f6d), (b'p', 0xffc2cf)]);
pub static EMOTE_QUESTION: SmallSprite =
    small(pat::EMOTE_QUESTION, &[(b'o', 0x1c3a66), (b'b', 0x4a9eff)]);
pub static EMOTE_EXCLAIM: SmallSprite =
    small(pat::EMOTE_EXCLAIM, &[(b'o', 0x6b1f1f), (b'r', 0xff5a4a)]);
pub static EMOTE_ZZZ: SmallSprite = small(pat::EMOTE_ZZZ, &[(b'z', 0xbfe4ff)]);
pub static EMOTE_PAW: SmallSprite = small(pat::EMOTE_PAW, &[(b'p', 0xff8fa3)]);
pub static EMOTE_BOLT: SmallSprite = small(pat::EMOTE_BOLT, &[(b'o', 0x7a5200), (b'y', 0xffd23f)]);

/// Emote bubble glyph for the simulation's `Emote` enum.
pub fn emote_sprite(kind: Emote) -> &'static SmallSprite {
    match kind {
        Emote::Heart => &EMOTE_HEART,
        Emote::Question => &EMOTE_QUESTION,
        Emote::Exclaim => &EMOTE_EXCLAIM,
        Emote::Zzz => &EMOTE_ZZZ,
        Emote::Paw => &EMOTE_PAW,
        Emote::Bolt => &EMOTE_BOLT,
        Emote::Fish => &FISH,
    }
}

/// Sprite for a toy kind.
pub fn toy_sprite(kind: ToyKind) -> &'static SmallSprite {
    match kind {
        ToyKind::Yarn => &YARN,
        ToyKind::Tennis => &TENNIS,
        ToyKind::TreatFish => &FISH,
        ToyKind::TreatBone => &BONE,
    }
}

/// Sprite for a critter; `anim` is a free-running time value.
pub fn critter_sprite(kind: CritterKind, variant: u8, anim: f32) -> SmallSprite {
    match kind {
        CritterKind::Fly => {
            if ((anim * 22.0) as usize).is_multiple_of(2) {
                FLY_A
            } else {
                FLY_B
            }
        }
        CritterKind::Butterfly => butterfly(variant, !((anim * 9.0) as usize).is_multiple_of(3)),
        CritterKind::Firefly => {
            if ((anim * 3.0) as usize).is_multiple_of(2) {
                FIREFLY_A
            } else {
                FIREFLY_B
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::critter::Critter;
    use crate::sim::pet::Personality;
    use crate::math::{Rng, Vec2};

    fn species_atlas(species: Species) -> (usize, usize) {
        match species {
            Species::Cat => (pat::CAT_FRAME_COUNT, pat::CAT_FRAME_ROWS),
            Species::Dog => (pat::DOG_FRAME_COUNT, pat::DOG_FRAME_ROWS),
        }
    }

    #[test]
    fn pet_patterns_are_rectangular_per_species() {
        for species in [Species::Cat, Species::Dog] {
            let (count, rows) = species_atlas(species);
            let side = species.sprite_size() as usize;
            for frame in 0..count {
                let pattern = pet_pattern(species, frame);
                assert_eq!(pattern.len(), rows, "{species:?} frame {frame}");
                assert_eq!(rows, side, "{species:?} atlas must match sprite_size()");
                for (i, row) in pattern.iter().enumerate() {
                    assert_eq!(row.len(), side, "{species:?} frame {frame} row {i}");
                }
            }
        }
        // The cat atlas is the enlarged 32x32 one with 27 frames; dogs now
        // share the same 32x32 / 27-frame layout with their own dog artwork.
        assert_eq!(pat::CAT_FRAME_ROWS, 32);
        assert_eq!(pat::CAT_FRAME_COUNT, 27);
        assert_eq!(pat::DOG_FRAME_ROWS, 32);
        assert_eq!(pat::DOG_FRAME_COUNT, 27);
    }

    #[test]
    fn every_pet_pixel_maps_to_a_color() {
        for species in [Species::Cat, Species::Dog] {
            let (count, _) = species_atlas(species);
            for breed in 0..species.breed_count() {
                let table = pet_palette(species, breed);
                for frame in 0..count {
                    for row in pet_pattern(species, frame) {
                        for ch in row.bytes() {
                            if ch == b'.' {
                                continue;
                            }
                            assert!(
                                table[ch as usize] != 0,
                                "{species:?} breed {breed} frame {frame}: role '{}' has no color",
                                ch as char
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn breeds_produce_distinct_palettes() {
        for species in [Species::Cat, Species::Dog] {
            let n = species.breed_count();
            for a in 0..n {
                for b in (a + 1)..n {
                    assert_ne!(
                        pet_palette(species, a)[b'b' as usize],
                        pet_palette(species, b)[b'b' as usize],
                        "{species:?} breeds {a} and {b} share a body color"
                    );
                }
            }
        }
    }

    #[test]
    fn small_sprites_are_rectangular_and_fully_mapped() {
        let all: [&SmallSprite; 24] = [
            &FLY_A,
            &FLY_B,
            &FIREFLY_A,
            &FIREFLY_B,
            &YARN,
            &TENNIS,
            &FISH,
            &BONE,
            &HEART,
            &DUST_A,
            &DUST_B,
            &SPARKLE,
            &CRUMB,
            &Z_PARTICLE,
            &EMOTE_HEART,
            &EMOTE_QUESTION,
            &EMOTE_EXCLAIM,
            &EMOTE_ZZZ,
            &EMOTE_PAW,
            &EMOTE_BOLT,
            &butterfly(0, true),
            &butterfly(1, false),
            &butterfly(2, true),
            &butterfly(3, false),
        ];
        for sprite in all {
            let w = sprite.rows[0].len();
            for (i, row) in sprite.rows.iter().enumerate() {
                assert_eq!(row.len(), w, "row {i} of {row:?}");
                for ch in row.bytes() {
                    if ch != b'.' {
                        assert!(sprite.lookup[ch as usize] != 0, "unmapped role {}", ch as char);
                    }
                }
            }
        }
    }

    #[test]
    fn emote_and_toy_sprites_cover_all_variants() {
        for emote in [
            Emote::Heart,
            Emote::Question,
            Emote::Exclaim,
            Emote::Zzz,
            Emote::Paw,
            Emote::Bolt,
            Emote::Fish,
        ] {
            assert!(!emote_sprite(emote).rows.is_empty());
        }
        for kind in [ToyKind::Yarn, ToyKind::Tennis, ToyKind::TreatFish, ToyKind::TreatBone] {
            assert!(!toy_sprite(kind).rows.is_empty());
        }
    }

    #[test]
    fn frame_selection_matches_state() {
        let mut rng = Rng::new(7);
        let mut pet = Pet::new(
            1,
            Species::Cat,
            0,
            Vec2::new(100.0, 100.0),
            1,
            Personality::random(Species::Cat, &mut rng),
        );
        pet.state = PetState::Sleep;
        pet.state_time = 0.0;
        assert_eq!(pet_frame(&pet), CAT_SLEEP_A);
        pet.state = PetState::Dragged;
        assert_eq!(pet_frame(&pet), CAT_DRAGGED_A);
        pet.state = PetState::Walk;
        pet.state_time = 0.0;
        assert_eq!(pet_frame(&pet), CAT_WALK_1);
        pet.state_time = 1.0 / 8.0 + 0.001;
        assert_eq!(pet_frame(&pet), CAT_WALK_2);
        pet.state_time = 3.0 / 8.0 + 0.001;
        assert_eq!(pet_frame(&pet), CAT_WALK_4);
        pet.state = PetState::Run;
        pet.state_time = 0.0;
        assert_eq!(pet_frame(&pet), CAT_RUN_1);
        pet.state_time = 1.0 / 12.0 + 0.001;
        assert_eq!(pet_frame(&pet), CAT_RUN_2);
        // A fresh landing overrides calm states with the squash frame.
        pet.state = PetState::Idle;
        pet.land_timer = 0.1;
        assert_eq!(pet_frame(&pet), CAT_LAND);
        pet.land_timer = 0.0;
        pet.stretch_timer = 0.2;
        assert_eq!(pet_frame(&pet), CAT_PLAY);
        pet.stretch_timer = 0.0;
        for state in PetState::ALL {
            pet.state = state;
            pet.land_timer = 0.0;
            assert!(pet_frame(&pet) < pat::CAT_FRAME_COUNT);
        }

        // Dogs use the same slot layout with their own artwork and cadence.
        let mut dog = Pet::new(
            2,
            Species::Dog,
            0,
            Vec2::new(100.0, 100.0),
            1,
            Personality::random(Species::Dog, &mut rng),
        );
        dog.state = PetState::Sleep;
        dog.state_time = 0.0;
        assert_eq!(pet_frame(&dog), DOG_SLEEP_A);
        dog.state = PetState::Walk;
        dog.state_time = 0.0;
        assert_eq!(pet_frame(&dog), DOG_WALK_1);
        dog.state_time = 1.0 / 9.0 + 0.001;
        assert_eq!(pet_frame(&dog), DOG_WALK_2);
        dog.state = PetState::Run;
        dog.state_time = 0.0;
        assert_eq!(pet_frame(&dog), DOG_RUN_1);
        dog.state = PetState::Idle;
        dog.land_timer = 0.1;
        assert_eq!(pet_frame(&dog), DOG_LAND);
        dog.land_timer = 0.0;
        dog.stretch_timer = 0.2;
        assert_eq!(pet_frame(&dog), DOG_PLAY);
        dog.stretch_timer = 0.0;
        for state in PetState::ALL {
            dog.state = state;
            dog.state_time = 0.0;
            dog.land_timer = 0.0;
            assert!(pet_frame(&dog) < pat::DOG_FRAME_COUNT);
        }
        dog.state = PetState::Jump;
        assert_eq!(pet_frame(&dog), DOG_JUMP);
        dog.state = PetState::Fall;
        assert_eq!(pet_frame(&dog), DOG_FALL);
        dog.state = PetState::PlayBow;
        assert_eq!(pet_frame(&dog), DOG_PLAY);
    }

    #[test]
    fn critter_animation_toggles_frames() {
        let mut rng = Rng::new(11);
        let fly = Critter::new(1, CritterKind::Fly, Vec2::new(100.0, 100.0), Vec2::new(800.0, 600.0), &mut rng);
        let a = critter_sprite(fly.kind, fly.variant, 0.0);
        let b = critter_sprite(fly.kind, fly.variant, 0.06);
        assert_ne!(a.rows.as_ptr(), b.rows.as_ptr());
        let bfly = Critter::new(2, CritterKind::Butterfly, Vec2::new(100.0, 100.0), Vec2::new(800.0, 600.0), &mut rng);
        let s = critter_sprite(bfly.kind, bfly.variant, 0.0);
        assert_eq!(s.rows.len(), 7);
    }

    #[test]
    fn no_palette_color_collides_with_transparent_key() {
        for species in [Species::Cat, Species::Dog] {
            for breed in 0..species.breed_count() {
                let table = pet_palette(species, breed);
                for &color in table.iter() {
                    if color != 0 {
                        assert_ne!(
                            color & 0x00FF_FFFF,
                            crate::TRANSPARENT_KEY_RGB,
                            "{species:?} breed {breed} collides with transparent color key"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn husky_shading_ramp_uses_cool_grey_tones() {
        let husky = pet_palette(Species::Dog, 3);
        for role in *b"ksbdt" {
            let rgb = husky[role as usize];
            let r = (rgb >> 16) & 0xFF;
            let b = rgb & 0xFF;
            assert!(
                b >= r,
                "husky role '{}' (0x{rgb:06x}) should be cool grey/blue, not warm orange",
                role as char
            );
        }
    }
}
