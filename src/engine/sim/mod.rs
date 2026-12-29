//! Portable headless gameplay simulation primitives (no SDL3, OpenGL, or audio dependencies).

pub mod command;
pub mod events;

pub use command::{CommandButtons, PlayerCommand, PlayerInputAccumulator, WeaponSelect};
pub use events::{
    BotVoiceCue, FootstepKind, GameplayEvent, PickupEventKind, ProjectileImpactKind,
    ScoreChangeReason, WeaponAnimCueKind,
};
