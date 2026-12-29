//! Portable headless gameplay simulation primitives (no SDL3, OpenGL, or audio dependencies).

pub mod clock;
pub mod command;
pub mod events;
pub mod ids;
pub mod rng;
pub mod snapshot;
pub mod transport;
pub mod wire;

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
pub use snapshot::{
    BotSnapshot, ClientInputMessage, MoverSnapshot, NetMessage, PickupSnapshot, PlayerSnapshot,
    ProjectileSnapshot, SequencedEvent, TickSnapshot, WireEventKind, WireMatchOutcome,
    DEFAULT_DATAGRAM_BUDGET, MAX_BOTS, MAX_CMD_HISTORY, MAX_EVENTS_PER_SNAPSHOT, MAX_MOVERS,
    MAX_NAME_BYTES, MAX_PICKUPS, MAX_PLAYERS, MAX_PROJECTILES, MAX_WIRE_MESSAGE_BYTES,
    PROTOCOL_VERSION,
};
pub use transport::{Endpoint, FaultProfile, MessageTransport, SimulatedChannel, SimulatedNetwork, TransportStats};
pub use wire::{decode_message, encode_message, WireError};
