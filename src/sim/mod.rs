//! OS-agnostic pet simulation.

pub mod critter;
pub mod pet;
pub mod toy;
pub mod world;

pub use critter::{Critter, CritterKind, MAX_CRITTERS};
pub use pet::{
    Emote, EmoteBubble, JumpArc, Personality, Pet, PetState, Species, Surface, CAT_BREED_NAMES,
    DOG_BREED_NAMES, GRAVITY, SPRITE_SIZE,
};
pub use toy::{Toy, ToyKind};
pub use world::{
    CursorInput, CursorState, Perch, SimEvent, SimEventKind, World, FIXED_DT, MAX_BALLS,
    MAX_TOYS,
};
