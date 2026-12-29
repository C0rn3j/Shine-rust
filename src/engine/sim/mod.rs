//! Portable headless gameplay simulation primitives (no SDL3, OpenGL, or audio dependencies).

pub mod clock;
pub mod command;
pub mod events;
pub mod ids;
pub mod rng;

pub use clock::{
    MatchClock, DEFAULT_MAX_FRAME_DT, DEFAULT_MAX_TICKS_PER_FRAME, DEFAULT_TICK_DT, DEFAULT_TICK_HZ,
};

pub use command::{CommandButtons, PlayerCommand, PlayerInputAccumulator, WeaponSelect};
pub use events::{
    BotVoiceCue, FootstepKind, GameplayEvent, MatchWinner, PickupEventKind, ProjectileImpactKind,
    ScoreChangeReason, WeaponAnimCueKind,
};
pub use ids::{ActorId, EntityId, EntityIdAllocator, PlayerId, PlayerSlots};
pub use rng::{SimRng, DEFAULT_GAMEPLAY_SEED};
