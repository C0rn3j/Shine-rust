//! Wire-independent observable tick state and protocol messages.
//!
//! These types use fixed-width primitives and stable generational IDs with no
//! dependency on `MatchState`, `PlayerState`, `MapWorld`, `LoadedMap`, or renderer
//! layouts so native QUIC/UDP and browser WebTransport/WebRTC adapters can share them.

use crate::engine::ctf::Team;
use crate::engine::sim::command::PlayerCommand;
use crate::engine::sim::events::{GameplayEvent, MatchWinner, PickupEventKind, ScoreChangeReason};
use crate::engine::sim::ids::{ActorId, EntityId, PlayerId};

/// Native protocol version for observable tick snapshots and input messages.
pub const PROTOCOL_VERSION: u16 = 1;
/// Hard cap on any decoded/encoded wire message to prevent allocation bombs.
pub const MAX_WIRE_MESSAGE_BYTES: usize = 64 * 1024;
/// Initial application datagram budget (including framing/envelope overhead).
pub const DEFAULT_DATAGRAM_BUDGET: usize = 1200;

pub const MAX_PLAYERS: usize = 64;
pub const MAX_BOTS: usize = 64;
pub const MAX_PROJECTILES: usize = 256;
pub const MAX_PICKUPS: usize = 512;
pub const MAX_MOVERS: usize = 256;
pub const MAX_EVENTS_PER_SNAPSHOT: usize = 256;
pub const MAX_CMD_HISTORY: usize = 8;
pub const MAX_NAME_BYTES: usize = 64;

pub const REASON_FRAG_LIMIT: u8 = 0;
pub const REASON_TIME_LIMIT: u8 = 1;
pub const REASON_BLUE_HIT: u8 = 2;
pub const REASON_RED_HIT: u8 = 3;

/// Clamps an `i32` into the wire `i16` range.
#[inline]
pub(crate) fn clamp_i16(v: i32) -> i16 {
    v.clamp(i16::MIN as i32, i16::MAX as i32) as i16
}

/// Truncates a byte slice to at most `max_bytes`.
pub(crate) fn truncate_bytes(b: &[u8], max_bytes: usize) -> Vec<u8> {
    let mut out = b.to_vec();
    out.truncate(max_bytes);
    out
}

/// Wire-safe match outcome independent of `&'static str` pointers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WireMatchOutcome {
    pub winner: MatchWinner,
    pub reason_code: u8,
}

impl WireMatchOutcome {
    pub fn from_reason_key(winner: MatchWinner, reason_key: &str) -> Self {
        let reason_code = match reason_key {
            "TimeLimitHit" => REASON_TIME_LIMIT,
            "BlueHit" => REASON_BLUE_HIT,
            "RedHit" => REASON_RED_HIT,
            _ => REASON_FRAG_LIMIT,
        };
        Self { winner, reason_code }
    }

    pub fn reason_key(self) -> &'static str {
        match self.reason_code {
            REASON_TIME_LIMIT => "TimeLimitHit",
            REASON_BLUE_HIT => "BlueHit",
            REASON_RED_HIT => "RedHit",
            _ => "FragLimitHit",
        }
    }
}

/// Observable state for one connected human player at a simulation tick.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerSnapshot {
    pub id: PlayerId,
    pub name: String,
    pub model: Vec<u8>,
    pub team: Option<Team>,
    pub feet_pos: [f32; 3],
    pub velocity: [f32; 3],
    pub aim_yaw_deg: f32,
    pub aim_pitch_deg: f32,
    pub on_ground: bool,
    pub water_level: u8,
    pub alive: bool,
    pub death_cam_elapsed_ms: u16,
    pub health: i16,
    pub armor: i16,
    pub frags: i16,
    pub deaths: u16,
    pub active_weapon: u8,
    pub owned_weapons_mask: u16,
    pub ammo: [i16; 9],
    pub medipacks: u8,
    pub fire_cooldown_ms: u16,
    pub knockback_ms: u16,
    pub landing_ms: u16,
    pub last_cmd_seq: u32,
}

/// Observable state for one bot actor at a simulation tick.
#[derive(Clone, Debug, PartialEq)]
pub struct BotSnapshot {
    pub entity_id: EntityId,
    pub name: String,
    pub model: Vec<u8>,
    pub team: Option<Team>,
    pub feet_pos: [f32; 3],
    pub velocity: [f32; 3],
    pub yaw_deg: f32,
    pub health: i16,
    pub armor: i16,
    pub frags: i16,
    pub deaths: u16,
    pub active_weapon: u8,
    pub on_ground: bool,
    pub alive: bool,
}

/// Observable state for one in-flight projectile at a simulation tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectileSnapshot {
    pub entity_id: EntityId,
    pub weapon_idx: u8,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub owner: Option<ActorId>,
}

/// Observable state for one map pickup slot at a simulation tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickupSnapshot {
    pub index: u16,
    pub active: bool,
    pub respawn_remaining_ms: u16,
}

/// Observable state for one dynamic world mover (`kind = 0`: lift, `kind = 1`: rotator).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoverSnapshot {
    pub kind: u8,
    pub submodel: u16,
    pub translation: [f32; 3],
    pub angle_deg: f32,
}

/// Wire-safe discrete gameplay event payload.
#[derive(Clone, Debug, PartialEq)]
pub enum WireEventKind {
    WeaponFired {
        player_id: PlayerId,
        weapon_idx: u8,
        origin: [f32; 3],
        dir: [f32; 3],
    },
    HitscanHit {
        shooter: PlayerId,
        weapon_idx: u8,
        hit_pos: [f32; 3],
        hit_normal: [f32; 3],
        hit_actor: bool,
        blood: bool,
        oil: bool,
    },
    Explosion {
        weapon_idx: u8,
        pos: [f32; 3],
        owner: Option<ActorId>,
    },
    PickupCollected {
        player_id: PlayerId,
        kind: PickupEventKind,
    },
    PlayerDamaged {
        player_id: PlayerId,
        damage: i16,
        remaining_health: i16,
        drowned: bool,
    },
    PlayerDied {
        player_id: PlayerId,
        pos: [f32; 3],
        deaths: u16,
        gibbed: bool,
        drowned: bool,
    },
    PlayerRespawned {
        player_id: PlayerId,
        feet: [f32; 3],
        yaw_deg: f32,
    },
    PlayerJumped {
        player_id: PlayerId,
        pos: [f32; 3],
    },
    PlayerTeleported {
        player_id: PlayerId,
        from: [f32; 3],
        to: [f32; 3],
        dest_yaw_deg: f32,
    },
    JumppadLaunched {
        player_id: PlayerId,
        pos: [f32; 3],
    },
    ScoreChanged {
        actor: ActorId,
        delta: i16,
        new_frags: i16,
        reason_code: u8,
    },
    MatchEnded {
        outcome: WireMatchOutcome,
    },
    BotFired {
        origin: [f32; 3],
        weapon_idx: u8,
        yaw_deg: f32,
    },
    BotKilled {
        attacker_name: Vec<u8>,
        victim_name: Vec<u8>,
        weapon_idx: u8,
        self_kill: bool,
    },
    DominationCaptured,
}

impl WireEventKind {
    /// Converts an internal simulation [`GameplayEvent`] into its wire-safe form.
    /// Returns `None` for purely local/ambient presentation cues.
    pub fn from_gameplay_event(ev: &GameplayEvent) -> Option<Self> {
        Some(match ev {
            GameplayEvent::WeaponFired { player_id, weapon_idx, origin, dir, .. } => {
                Self::WeaponFired {
                    player_id: *player_id,
                    weapon_idx: (*weapon_idx).min(u8::MAX as usize) as u8,
                    origin: *origin,
                    dir: *dir,
                }
            }
            GameplayEvent::HitscanHit {
                shooter, weapon_idx, hit_pos, hit_normal, hit_actor, blood, oil, ..
            } => Self::HitscanHit {
                shooter: *shooter,
                weapon_idx: (*weapon_idx).min(u8::MAX as usize) as u8,
                hit_pos: *hit_pos,
                hit_normal: *hit_normal,
                hit_actor: *hit_actor,
                blood: *blood,
                oil: *oil,
            },
            GameplayEvent::Explosion { weapon_idx, pos, owner, .. } => Self::Explosion {
                weapon_idx: (*weapon_idx).min(u8::MAX as usize) as u8,
                pos: *pos,
                owner: *owner,
            },
            GameplayEvent::PickupCollected { player_id, kind, .. } => Self::PickupCollected {
                player_id: *player_id,
                kind: *kind,
            },
            GameplayEvent::PlayerDamaged { player_id, damage, remaining_health, drowned, .. } => {
                Self::PlayerDamaged {
                    player_id: *player_id,
                    damage: clamp_i16(*damage),
                    remaining_health: clamp_i16(*remaining_health),
                    drowned: *drowned,
                }
            }
            GameplayEvent::PlayerDied { player_id, pos, deaths, gibbed, drowned, .. } => {
                Self::PlayerDied {
                    player_id: *player_id,
                    pos: *pos,
                    deaths: (*deaths).min(u16::MAX as u32) as u16,
                    gibbed: *gibbed,
                    drowned: *drowned,
                }
            }
            GameplayEvent::PlayerRespawned { player_id, feet, yaw_deg, .. } => {
                Self::PlayerRespawned {
                    player_id: *player_id,
                    feet: *feet,
                    yaw_deg: *yaw_deg,
                }
            }
            GameplayEvent::PlayerJumped { player_id, pos } => Self::PlayerJumped {
                player_id: *player_id,
                pos: *pos,
            },
            GameplayEvent::PlayerTeleported { player_id, from, to, dest_yaw_deg } => {
                Self::PlayerTeleported {
                    player_id: *player_id,
                    from: *from,
                    to: *to,
                    dest_yaw_deg: *dest_yaw_deg,
                }
            }
            GameplayEvent::JumppadLaunched { player_id, pos } => Self::JumppadLaunched {
                player_id: *player_id,
                pos: *pos,
            },
            GameplayEvent::ScoreChanged { actor, delta, new_frags, reason } => Self::ScoreChanged {
                actor: *actor,
                delta: clamp_i16(*delta),
                new_frags: clamp_i16(*new_frags),
                reason_code: match reason {
                    ScoreChangeReason::PlayerFrag { .. } => 0,
                    ScoreChangeReason::Telefrag { .. } => 1,
                    ScoreChangeReason::Suicide => 2,
                    ScoreChangeReason::TeamKill => 3,
                },
            },
            GameplayEvent::MatchEnded { winner, reason_key } => Self::MatchEnded {
                outcome: WireMatchOutcome::from_reason_key(*winner, reason_key),
            },
            GameplayEvent::BotFired { origin, weapon_idx, yaw_deg } => Self::BotFired {
                origin: *origin,
                weapon_idx: (*weapon_idx).min(u8::MAX as usize) as u8,
                yaw_deg: *yaw_deg,
            },
            GameplayEvent::BotKilled { attacker_name, victim_name, weapon_idx, self_kill } => {
                Self::BotKilled {
                    attacker_name: truncate_bytes(attacker_name, MAX_NAME_BYTES),
                    victim_name: truncate_bytes(victim_name, MAX_NAME_BYTES),
                    weapon_idx: (*weapon_idx).min(u8::MAX as usize) as u8,
                    self_kill: *self_kill,
                }
            }
            GameplayEvent::DominationCaptured => Self::DominationCaptured,
            _ => return None,
        })
    }
}

/// Ordered gameplay event stamped with a monotonic server event sequence and tick.
#[derive(Clone, Debug, PartialEq)]
pub struct SequencedEvent {
    pub seq: u64,
    pub tick: u64,
    pub kind: WireEventKind,
}

/// Authoritative world observation delivered to a client or spectator at `server_tick`.
#[derive(Clone, Debug, PartialEq)]
pub struct TickSnapshot {
    pub protocol_version: u16,
    pub session_epoch: u32,
    pub server_tick: u64,
    pub match_elapsed: f32,
    pub observer_id: Option<PlayerId>,
    pub ack_cmd_seq: u32,
    pub last_event_seq: u64,
    pub players: Vec<PlayerSnapshot>,
    pub bots: Vec<BotSnapshot>,
    pub projectiles: Vec<ProjectileSnapshot>,
    pub pickups: Vec<PickupSnapshot>,
    pub movers: Vec<MoverSnapshot>,
    pub dom_scores: [i16; 2],
    pub ctf_captures: [i16; 2],
    pub outcome: Option<WireMatchOutcome>,
    pub events: Vec<SequencedEvent>,
}

/// Client-to-server input packet containing a bounded redundant history of recent commands.
#[derive(Clone, Debug, PartialEq)]
pub struct ClientInputMessage {
    pub protocol_version: u16,
    pub session_epoch: u32,
    pub player_id: PlayerId,
    pub ack_server_tick: u64,
    pub ack_event_seq: u64,
    pub commands: Vec<PlayerCommand>,
}

/// Top-level versioned protocol message exchanged across any transport.
#[derive(Clone, Debug, PartialEq)]
pub enum NetMessage {
    JoinRequest {
        protocol_version: u16,
        name: String,
        model: Vec<u8>,
        team: Option<Team>,
        spectator: bool,
    },
    JoinAccepted {
        protocol_version: u16,
        session_epoch: u32,
        assigned_player: Option<PlayerId>,
        map_name: String,
        task_type: String,
        tick_hz: u32,
    },
    ClientInput(ClientInputMessage),
    ServerSnapshot(TickSnapshot),
}
