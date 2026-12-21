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
    (b'o', 0x24140b),
    (b'k', 0x874317),
    (b's', 0xbb6220),
    (b'b', 0xe58c32),
    (b'd', 0xf2aa52),
    (b't', 0xffc876),
    (b'f', 0xd47428),
    (b'a', 0xae5218),
    (b'l', 0xf4dbb0),
    (b'w', 0xf5ecdc),
    (b'p', 0xf2a09a),
    (b'u', 0xf4a088),
    (b'e', 0x160f0c),
    (b'i', 0x8cc94c),
    (b'h', 0xffffff),
    (b'c', 0x2e9c98),
    (b'r', 0xe55d5d),
    (b'n', 0xdc7e72),
    (b'y', 0xffca2c),
]);

const CAT_TUXEDO: Lookup = over(
    &CAT_TABBY,
    &[
        (b'o', 0x0c0c14),
        (b'k', 0x101018),
        (b's', 0x1e1f29),
        (b'b', 0x2b2c38),
        (b'd', 0x3c3e4e),
        (b't', 0x5c5e74),
        (b'f', 0x33344a),
        (b'a', 0x3c3e4e),
        (b'l', 0xe8e3da),
        (b'w', 0xf5f1ea),
        (b'p', 0xee9aa2),
        (b'u', 0xee9aa2),
        (b'e', 0x101018),
        (b'i', 0x8cc94c),
        (b'h', 0xffffff),
        (b'c', 0xd94444),
        (b'r', 0xe55d5d),
        (b'n', 0xee9aa2),
    ],
);

const CAT_CALICO: Lookup = over(
    &CAT_TABBY,
    &[
        (b'o', 0x231610),
        (b'k', 0x9e8466),
        (b's', 0xc9b398),
        (b'b', 0xebe0ce),
        (b'd', 0xf4ece0),
        (b't', 0xfff5e8),
        (b'f', 0xdc8232),
        (b'a', 0x2e2426),
        (b'l', 0xf2e7d6),
        (b'w', 0xf7eee0),
        (b'p', 0xf09d96),
        (b'u', 0xf09d96),
        (b'e', 0x160f0c),
        (b'i', 0xe09c32),
        (b'h', 0xffffff),
        (b'r', 0xe55d5d),
        (b'n', 0xe29082),
    ],
);

const CAT_SIAMESE: Lookup = over(
    &CAT_TABBY,
    &[
        (b'o', 0x281911),
        (b'k', 0x967a56),
        (b's', 0xbda17c),
        (b'b', 0xdec6a3),
        (b'd', 0xecdbb9),
        (b't', 0xf6ead2),
        (b'f', 0x7c5d46),
        (b'a', 0x4e392c),
        (b'l', 0xe8d7b8),
        (b'w', 0xf4e8d2),
        (b'p', 0x5f4738),
        (b'u', 0x7c5d46),
        (b'e', 0x160f0c),
        (b'i', 0x3582d6),
        (b'h', 0xffffff),
        (b'r', 0xe08d8d),
        (b'n', 0x5f4738),
    ],
);

const CAT_BLACK: Lookup = over(
    &CAT_TABBY,
    &[
        (b'o', 0x12121a),
        (b'k', 0x191924),
        (b's', 0x242432),
        (b'b', 0x323244),
        (b'd', 0x46465c),
        (b't', 0x6c6c8a),
        (b'f', 0x282838),
        (b'a', 0x282838),
        (b'l', 0x424256),
        (b'w', 0x64647c),
        (b'p', 0x5c4654),
        (b'u', 0x5c4654),
        (b'e', 0x141012),
        (b'i', 0xffc930),
        (b'h', 0xfff8cf),
        (b'c', 0xe04848),
        (b'r', 0xe55d5d),
        (b'n', 0x6b5663),
    ],
);

const CAT_RUSSIAN_BLUE: Lookup = over(
    &CAT_TABBY,
    &[
        (b'o', 0x1c2430),
        (b'k', 0x404d62),
        (b's', 0x5c6d84),
        (b'b', 0x788aa4),
        (b'd', 0x97acc4),
        (b't', 0xc0d2e6),
        (b'f', 0x647892),
        (b'a', 0x4d5d74),
        (b'l', 0xb2c2d6),
        (b'w', 0xe0eaf4),
        (b'p', 0xc6929c),
        (b'u', 0xc6929c),
        (b'e', 0x161a1e),
        (b'i', 0x48cc78),
        (b'h', 0xffffff),
        (b'c', 0xd68436),
        (b'r', 0xe57070),
        (b'n', 0x726272),
    ],
);

const CAT_CREAM: Lookup = over(
    &CAT_TABBY,
    &[
        (b'o', 0x281b12),
        (b'k', 0x997948),
        (b's', 0xc09f6b),
        (b'b', 0xe4c99a),
        (b'd', 0xf0dbb4),
        (b't', 0xf9edd4),
        (b'f', 0xd6b788),
        (b'a', 0xb69462),
        (b'l', 0xf2e2c4),
        (b'w', 0xf8eedb),
        (b'p', 0xee9f9a),
        (b'u', 0xee9f9a),
        (b'e', 0x160f0c),
        (b'i', 0x3f88d6),
        (b'h', 0xffffff),
        (b'c', 0x4d82d2),
        (b'r', 0xe55d5d),
        (b'n', 0xdc887c),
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
    (b'o', 0x26160d),
    (b'k', 0x94521c),
    (b's', 0xb86c28),
    (b'b', 0xd68436),
    (b'd', 0xe8a254),
    (b't', 0xffd092),
    (b'f', 0xe29a4e),
    (b'l', 0xf0e0c4),
    (b'w', 0xf5ebdc),
    (b'p', 0xee9c84),
    (b'e', 0x1e1410),
    (b'i', 0x5e4022),
    (b'h', 0xffffff),
    (b'a', 0xb05e1e),
    (b'c', 0x2e9c98),
    (b'r', 0xe55d5d),
    (b'n', 0x3b221a),
    (b'u', 0xee9c84),
    (b'y', 0xffca2c),
]);

const DOG_SHIBA: Lookup = over(
    &DOG_CORGI,
    &[
        (b'o', 0x26150b),
        (b'k', 0x893c14),
        (b's', 0xb2521e),
        (b'b', 0xd46a26),
        (b'a', 0xa84b18),
        (b'd', 0xe88f4c),
        (b't', 0xffc690),
        (b'f', 0xde7d3c),
        (b'l', 0xf0d8b6),
        (b'w', 0xf4e6d0),
        (b'p', 0xf0cf9e),
        (b'u', 0xf0cf9e),
        (b'c', 0x3d70be),
        (b'e', 0x1e1410),
        (b'i', 0x54361c),
        (b'n', 0x261610),
    ],
);

/// Golden Retriever: `p`/`u` map to fur colors so the ears read as floppy.
const DOG_GOLDEN: Lookup = over(
    &DOG_CORGI,
    &[
        (b'o', 0x2c1b0c),
        (b'k', 0x9b6a1e),
        (b's', 0xbf862b),
        (b'b', 0xe3a63e),
        (b'a', 0xb57d24),
        (b'd', 0xf0c25e),
        (b't', 0xffe096),
        (b'f', 0xe2ad46),
        (b'l', 0xf2d99e),
        (b'w', 0xf5e8c8),
        (b'p', 0xbf862b),
        (b'u', 0xbf862b),
        (b'c', 0xd44040),
        (b'e', 0x24180e),
        (b'i', 0x503216),
        (b'n', 0x2e1d12),
    ],
);

const DOG_HUSKY: Lookup = over(
    &DOG_CORGI,
    &[
        (b'o', 0x181f29),
        (b'k', 0x3b4656),
        (b's', 0x586577),
        (b'b', 0x7c899b),
        (b'a', 0x4b5768),
        (b'd', 0x9ba8ba),
        (b't', 0xc8d4e4),
        (b'f', 0x6b788b),
        (b'l', 0xe4ebf2),
        (b'w', 0xf2f6fa),
        (b'p', 0x4b5768),
        (b'u', 0x7c899b),
        (b'c', 0xd64050),
        (b'e', 0x161c26),
        (b'i', 0x48a8e8),
        (b'n', 0x1c232c),
    ],
);

const DOG_BEAGLE: Lookup = over(
    &DOG_CORGI,
    &[
        (b'o', 0x221712),
        (b'k', 0x623a1e),
        (b's', 0x82502a),
        (b'b', 0xa86a3b),
        (b'a', 0x322722),
        (b'd', 0xc28452),
        (b't', 0xe2b68a),
        (b'f', 0x945c30),
        (b'l', 0xede2d2),
        (b'w', 0xf4eee4),
        (b'p', 0x82502a),
        (b'u', 0x6c3f20),
        (b'c', 0x328e62),
        (b'e', 0x1e1410),
        (b'i', 0x52341c),
        (b'n', 0x221712),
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
    if pet.land_timer > 0.0 && matches!(pet.state, PetState::Idle | PetState::Walk | PetState::Sit)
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
    if pet.land_timer > 0.0 && matches!(pet.state, PetState::Idle | PetState::Walk | PetState::Sit)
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
        rows: if open {
            pat::BUTTERFLY_A
        } else {
            pat::BUTTERFLY_B
        },
        lookup,
    }
}

pub static YARN: SmallSprite = small(
    pat::YARN,
    &[
        (b'o', 0x5a1f33),
        (b'm', 0xe0567a),
        (b'd', 0xb03a5e),
        (b'l', 0xf58aa6),
    ],
);
pub static TENNIS: SmallSprite = small(
    pat::TENNIS,
    &[
        (b'o', 0x3f4a1c),
        (b'm', 0xc8e03c),
        (b'd', 0xa4c22c),
        (b'w', 0xffffff),
    ],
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
pub static BONE: SmallSprite = small(
    pat::BONE,
    &[(b'o', 0x2c2018), (b'w', 0xebe0ca), (b'l', 0xf8f2e6)],
);

pub static HEART: SmallSprite = small(pat::HEART, &[(b'r', 0xe83a5e), (b'p', 0xff9cb0)]);
pub static DUST_A: SmallSprite = small(pat::DUST_A, &[(b'l', 0xb5a898), (b'w', 0x8e8070)]);
pub static DUST_B: SmallSprite = small(pat::DUST_B, &[(b'l', 0xb5a898), (b'w', 0x8e8070)]);
pub static SPARKLE: SmallSprite = small(pat::SPARKLE, &[(b'y', 0xf0a600), (b'w', 0xffdb4d)]);
pub static CRUMB: SmallSprite = small(pat::CRUMB, &[(b'd', 0x7d4f22)]);
pub static Z_PARTICLE: SmallSprite = small(pat::Z_PARTICLE, &[(b'z', 0x3b76c2)]);

pub static EMOTE_HEART: SmallSprite = small(
    pat::EMOTE_HEART,
    &[(b'o', 0x621528), (b'r', 0xe83a5e), (b'p', 0xffa6b8)],
);
pub static EMOTE_QUESTION: SmallSprite =
    small(pat::EMOTE_QUESTION, &[(b'o', 0x162d52), (b'b', 0x2f82ee)]);
pub static EMOTE_EXCLAIM: SmallSprite =
    small(pat::EMOTE_EXCLAIM, &[(b'o', 0x541515), (b'r', 0xe84232)]);
pub static EMOTE_ZZZ: SmallSprite = small(pat::EMOTE_ZZZ, &[(b'z', 0x2f68b8)]);
pub static EMOTE_PAW: SmallSprite = small(pat::EMOTE_PAW, &[(b'p', 0xe86c86)]);
pub static EMOTE_BOLT: SmallSprite = small(pat::EMOTE_BOLT, &[(b'o', 0x5c3c00), (b'y', 0xf2b818)]);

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
    use crate::math::{Rng, Vec2};
    use crate::sim::critter::Critter;
    use crate::sim::pet::Personality;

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
                        assert!(
                            sprite.lookup[ch as usize] != 0,
                            "unmapped role {}",
                            ch as char
                        );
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
        for kind in [
            ToyKind::Yarn,
            ToyKind::Tennis,
            ToyKind::TreatFish,
            ToyKind::TreatBone,
        ] {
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
        let fly = Critter::new(
            1,
            CritterKind::Fly,
            Vec2::new(100.0, 100.0),
            Vec2::new(800.0, 600.0),
            &mut rng,
        );
        let a = critter_sprite(fly.kind, fly.variant, 0.0);
        let b = critter_sprite(fly.kind, fly.variant, 0.06);
        assert_ne!(a.rows.as_ptr(), b.rows.as_ptr());
        let bfly = Critter::new(
            2,
            CritterKind::Butterfly,
            Vec2::new(100.0, 100.0),
            Vec2::new(800.0, 600.0),
            &mut rng,
        );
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
