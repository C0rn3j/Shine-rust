//! Versioned, bounded, little-endian binary codec for [`NetMessage`].
//!
//! Zero external dependencies; validates magic, protocol version, container lengths
//! (before allocating), finite floats, UTF-8 strings, enum tags, and trailing bytes.

use crate::engine::ctf::Team;
use crate::engine::sim::command::{CommandButtons, PlayerCommand, WeaponSelect};
use crate::engine::sim::events::{MatchWinner, PickupEventKind};
use crate::engine::sim::ids::{ActorId, EntityId, PlayerId};
use crate::engine::sim::snapshot::{
    BotSnapshot, ClientInputMessage, MoverSnapshot, NetMessage, PickupSnapshot, PlayerSnapshot,
    ProjectileSnapshot, SequencedEvent, TickSnapshot, WireEventKind, WireMatchOutcome,
    MAX_BOTS, MAX_CMD_HISTORY, MAX_EVENTS_PER_SNAPSHOT, MAX_MOVERS, MAX_NAME_BYTES, MAX_PICKUPS,
    MAX_PLAYERS, MAX_PROJECTILES, MAX_WIRE_MESSAGE_BYTES, PROTOCOL_VERSION,
};

const MAGIC: [u8; 2] = [b'S', b'N'];

const MSG_JOIN_REQUEST: u8 = 1;
const MSG_JOIN_ACCEPTED: u8 = 2;
const MSG_CLIENT_INPUT: u8 = 3;
const MSG_SERVER_SNAPSHOT: u8 = 4;

/// Errors returned while encoding or decoding a [`NetMessage`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireError {
    UnexpectedEof,
    InvalidMagic,
    UnsupportedVersion(u16),
    InvalidTag(&'static str, u8),
    LimitExceeded(&'static str, usize),
    NonFiniteFloat,
    InvalidUtf8,
    TrailingBytes(usize),
}

struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    fn new(tag: u8) -> Self {
        let mut buf = Vec::with_capacity(64);
        buf.extend_from_slice(&MAGIC);
        buf.extend_from_slice(&PROTOCOL_VERSION.to_le_bytes());
        buf.push(tag);
        Self { buf }
    }

    fn finish(self) -> Result<Vec<u8>, WireError> {
        if self.buf.len() > MAX_WIRE_MESSAGE_BYTES {
            return Err(WireError::LimitExceeded("message_bytes", self.buf.len()));
        }
        Ok(self.buf)
    }

    fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    fn bool(&mut self, v: bool) {
        self.buf.push(u8::from(v));
    }

    fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn i16(&mut self, v: i16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn i8(&mut self, v: i8) {
        self.buf.push(v as u8);
    }

    fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn f32(&mut self, v: f32) -> Result<(), WireError> {
        if !v.is_finite() {
            return Err(WireError::NonFiniteFloat);
        }
        self.buf.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }

    fn vec3(&mut self, v: [f32; 3]) -> Result<(), WireError> {
        self.f32(v[0])?;
        self.f32(v[1])?;
        self.f32(v[2])
    }

    fn bytes_u8(&mut self, label: &'static str, data: &[u8], max: usize) -> Result<(), WireError> {
        if data.len() > max || data.len() > u8::MAX as usize {
            return Err(WireError::LimitExceeded(label, data.len()));
        }
        self.u8(data.len() as u8);
        self.buf.extend_from_slice(data);
        Ok(())
    }

    fn str_u8(&mut self, label: &'static str, s: &str, max: usize) -> Result<(), WireError> {
        self.bytes_u8(label, s.as_bytes(), max)
    }

    fn player_id(&mut self, id: PlayerId) {
        self.u16(id.slot_u16());
        self.u32(id.generation());
    }

    fn opt_player_id(&mut self, id: Option<PlayerId>) {
        match id {
            None => self.u8(0),
            Some(pid) => {
                self.u8(1);
                self.player_id(pid);
            }
        }
    }

    fn entity_id(&mut self, id: EntityId) {
        self.u16(id.slot_u16());
        self.u32(id.generation());
    }

    fn actor_id(&mut self, id: ActorId) {
        match id {
            ActorId::Player(pid) => {
                self.u8(1);
                self.player_id(pid);
            }
            ActorId::Bot(eid) => {
                self.u8(2);
                self.entity_id(eid);
            }
        }
    }

    fn opt_actor_id(&mut self, id: Option<ActorId>) {
        match id {
            None => self.u8(0),
            Some(aid) => self.actor_id(aid),
        }
    }

    fn opt_team(&mut self, team: Option<Team>) {
        self.u8(match team {
            None => 0,
            Some(Team::Blue) => 1,
            Some(Team::Red) => 2,
        });
    }

    fn match_winner(&mut self, winner: MatchWinner) {
        match winner {
            MatchWinner::Draw => self.u8(0),
            MatchWinner::Player(pid) => {
                self.u8(1);
                self.player_id(pid);
            }
            MatchWinner::Bot(eid) => {
                self.u8(2);
                self.entity_id(eid);
            }
            MatchWinner::Team(Team::Blue) => self.u8(3),
            MatchWinner::Team(Team::Red) => self.u8(4),
        }
    }

    fn outcome(&mut self, outcome: WireMatchOutcome) {
        self.match_winner(outcome.winner);
        self.u8(outcome.reason_code);
    }

    fn command(&mut self, cmd: &PlayerCommand) -> Result<(), WireError> {
        self.u32(cmd.seq);
        self.f32(cmd.forward_move)?;
        self.f32(cmd.side_move)?;
        self.f32(cmd.up_move)?;
        self.f32(cmd.aim_yaw_deg)?;
        self.f32(cmd.aim_pitch_deg)?;
        self.u32(cmd.held_buttons.bits());
        self.u32(cmd.pressed_buttons.bits());
        match cmd.weapon_select {
            None => self.u8(0),
            Some(WeaponSelect::Slot(slot)) => {
                self.u8(1);
                self.u8(slot);
            }
            Some(WeaponSelect::Cycle(delta)) => {
                self.u8(2);
                self.i8(delta);
            }
        }
        Ok(())
    }

    fn event(&mut self, ev: &SequencedEvent) -> Result<(), WireError> {
        self.u64(ev.seq);
        self.u64(ev.tick);
        match &ev.kind {
            WireEventKind::WeaponFired { player_id, weapon_idx, origin, dir } => {
                self.u8(1);
                self.player_id(*player_id);
                self.u8(*weapon_idx);
                self.vec3(*origin)?;
                self.vec3(*dir)?;
            }
            WireEventKind::HitscanHit {
                shooter, weapon_idx, hit_pos, hit_normal, hit_actor, blood, oil,
            } => {
                self.u8(2);
                self.player_id(*shooter);
                self.u8(*weapon_idx);
                self.vec3(*hit_pos)?;
                self.vec3(*hit_normal)?;
                self.u8(u8::from(*hit_actor) | (u8::from(*blood) << 1) | (u8::from(*oil) << 2));
            }
            WireEventKind::Explosion { weapon_idx, pos, owner } => {
                self.u8(3);
                self.u8(*weapon_idx);
                self.vec3(*pos)?;
                self.opt_actor_id(*owner);
            }
            WireEventKind::PickupCollected { player_id, kind } => {
                self.u8(4);
                self.player_id(*player_id);
                match kind {
                    PickupEventKind::Health { amount } => {
                        self.u8(0);
                        self.i16((*amount).clamp(i16::MIN as i32, i16::MAX as i32) as i16);
                    }
                    PickupEventKind::Armor => self.u8(1),
                    PickupEventKind::Weapon { weapon_idx } => {
                        self.u8(2);
                        self.u8((*weapon_idx).min(u8::MAX as usize) as u8);
                    }
                    PickupEventKind::Ammo => self.u8(3),
                    PickupEventKind::Powerup => self.u8(4),
                    PickupEventKind::Medipack => self.u8(5),
                }
            }
            WireEventKind::PlayerDamaged { player_id, damage, remaining_health, drowned } => {
                self.u8(5);
                self.player_id(*player_id);
                self.i16(*damage);
                self.i16(*remaining_health);
                self.bool(*drowned);
            }
            WireEventKind::PlayerDied { player_id, pos, deaths, gibbed, drowned } => {
                self.u8(6);
                self.player_id(*player_id);
                self.vec3(*pos)?;
                self.u16(*deaths);
                self.u8(u8::from(*gibbed) | (u8::from(*drowned) << 1));
            }
            WireEventKind::PlayerRespawned { player_id, feet, yaw_deg } => {
                self.u8(7);
                self.player_id(*player_id);
                self.vec3(*feet)?;
                self.f32(*yaw_deg)?;
            }
            WireEventKind::PlayerJumped { player_id, pos } => {
                self.u8(8);
                self.player_id(*player_id);
                self.vec3(*pos)?;
            }
            WireEventKind::PlayerTeleported { player_id, from, to, dest_yaw_deg } => {
                self.u8(9);
                self.player_id(*player_id);
                self.vec3(*from)?;
                self.vec3(*to)?;
                self.f32(*dest_yaw_deg)?;
            }
            WireEventKind::JumppadLaunched { player_id, pos } => {
                self.u8(10);
                self.player_id(*player_id);
                self.vec3(*pos)?;
            }
            WireEventKind::ScoreChanged { actor, delta, new_frags, reason_code } => {
                self.u8(11);
                self.actor_id(*actor);
                self.i16(*delta);
                self.i16(*new_frags);
                self.u8(*reason_code);
            }
            WireEventKind::MatchEnded { outcome } => {
                self.u8(12);
                self.outcome(*outcome);
            }
            WireEventKind::BotFired { origin, weapon_idx, yaw_deg } => {
                self.u8(13);
                self.vec3(*origin)?;
                self.u8(*weapon_idx);
                self.f32(*yaw_deg)?;
            }
            WireEventKind::BotKilled { attacker_name, victim_name, weapon_idx, self_kill } => {
                self.u8(14);
                self.bytes_u8("attacker_name", attacker_name, MAX_NAME_BYTES)?;
                self.bytes_u8("victim_name", victim_name, MAX_NAME_BYTES)?;
                self.u8(*weapon_idx);
                self.bool(*self_kill);
            }
            WireEventKind::DominationCaptured => {
                self.u8(15);
            }
        }
        Ok(())
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Result<(Self, u8), WireError> {
        if bytes.len() > MAX_WIRE_MESSAGE_BYTES {
            return Err(WireError::LimitExceeded("message_bytes", bytes.len()));
        }
        if bytes.len() < 5 {
            return Err(WireError::UnexpectedEof);
        }
        if bytes[0..2] != MAGIC {
            return Err(WireError::InvalidMagic);
        }
        let version = u16::from_le_bytes([bytes[2], bytes[3]]);
        if version != PROTOCOL_VERSION {
            return Err(WireError::UnsupportedVersion(version));
        }
        let tag = bytes[4];
        Ok((Self { bytes, pos: 5 }, tag))
    }

    fn finish(self) -> Result<(), WireError> {
        if self.pos != self.bytes.len() {
            return Err(WireError::TrailingBytes(self.bytes.len() - self.pos));
        }
        Ok(())
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], WireError> {
        let end = self.pos.checked_add(n).ok_or(WireError::UnexpectedEof)?;
        if end > self.bytes.len() {
            return Err(WireError::UnexpectedEof);
        }
        let slice = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, WireError> {
        Ok(self.take(1)?[0])
    }

    fn bool(&mut self) -> Result<bool, WireError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(WireError::InvalidTag("bool", other)),
        }
    }

    fn i8(&mut self) -> Result<i8, WireError> {
        Ok(self.u8()? as i8)
    }

    fn u16(&mut self) -> Result<u16, WireError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn i16(&mut self) -> Result<i16, WireError> {
        let b = self.take(2)?;
        Ok(i16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32, WireError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u64(&mut self) -> Result<u64, WireError> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
    }

    fn f32(&mut self) -> Result<f32, WireError> {
        let v = f32::from_bits(self.u32()?);
        if !v.is_finite() {
            return Err(WireError::NonFiniteFloat);
        }
        Ok(v)
    }

    fn vec3(&mut self) -> Result<[f32; 3], WireError> {
        Ok([self.f32()?, self.f32()?, self.f32()?])
    }

    fn bytes_u8(&mut self, label: &'static str, max: usize) -> Result<Vec<u8>, WireError> {
        let len = self.u8()? as usize;
        if len > max {
            return Err(WireError::LimitExceeded(label, len));
        }
        Ok(self.take(len)?.to_vec())
    }

    fn str_u8(&mut self, label: &'static str, max: usize) -> Result<String, WireError> {
        let raw = self.bytes_u8(label, max)?;
        String::from_utf8(raw).map_err(|_| WireError::InvalidUtf8)
    }

    fn player_id(&mut self) -> Result<PlayerId, WireError> {
        Ok(PlayerId::from_raw(self.u16()?, self.u32()?))
    }

    fn opt_player_id(&mut self) -> Result<Option<PlayerId>, WireError> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.player_id()?)),
            other => Err(WireError::InvalidTag("opt_player_id", other)),
        }
    }

    fn entity_id(&mut self) -> Result<EntityId, WireError> {
        Ok(EntityId::from_raw(self.u16()?, self.u32()?))
    }

    fn actor_id(&mut self) -> Result<ActorId, WireError> {
        match self.u8()? {
            1 => Ok(ActorId::Player(self.player_id()?)),
            2 => Ok(ActorId::Bot(self.entity_id()?)),
            other => Err(WireError::InvalidTag("actor_id", other)),
        }
    }

    fn opt_actor_id(&mut self) -> Result<Option<ActorId>, WireError> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(ActorId::Player(self.player_id()?))),
            2 => Ok(Some(ActorId::Bot(self.entity_id()?))),
            other => Err(WireError::InvalidTag("opt_actor_id", other)),
        }
    }

    fn opt_team(&mut self) -> Result<Option<Team>, WireError> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(Team::Blue)),
            2 => Ok(Some(Team::Red)),
            other => Err(WireError::InvalidTag("team", other)),
        }
    }

    fn match_winner(&mut self) -> Result<MatchWinner, WireError> {
        match self.u8()? {
            0 => Ok(MatchWinner::Draw),
            1 => Ok(MatchWinner::Player(self.player_id()?)),
            2 => Ok(MatchWinner::Bot(self.entity_id()?)),
            3 => Ok(MatchWinner::Team(Team::Blue)),
            4 => Ok(MatchWinner::Team(Team::Red)),
            other => Err(WireError::InvalidTag("match_winner", other)),
        }
    }

    fn outcome(&mut self) -> Result<WireMatchOutcome, WireError> {
        let winner = self.match_winner()?;
        let reason_code = self.u8()?;
        Ok(WireMatchOutcome { winner, reason_code })
    }

    fn command(&mut self) -> Result<PlayerCommand, WireError> {
        let seq = self.u32()?;
        let forward_move = self.f32()?;
        let side_move = self.f32()?;
        let up_move = self.f32()?;
        let aim_yaw_deg = self.f32()?;
        let aim_pitch_deg = self.f32()?;
        let held_buttons = CommandButtons::from_bits_truncate(self.u32()?);
        let pressed_buttons = CommandButtons::from_bits_truncate(self.u32()?);
        let weapon_select = match self.u8()? {
            0 => None,
            1 => Some(WeaponSelect::Slot(self.u8()?)),
            2 => Some(WeaponSelect::Cycle(self.i8()?)),
            other => return Err(WireError::InvalidTag("weapon_select", other)),
        };
        Ok(PlayerCommand {
            seq,
            forward_move,
            side_move,
            up_move,
            aim_yaw_deg,
            aim_pitch_deg,
            held_buttons,
            pressed_buttons,
            weapon_select,
        })
    }

    fn event(&mut self) -> Result<SequencedEvent, WireError> {
        let seq = self.u64()?;
        let tick = self.u64()?;
        let tag = self.u8()?;
        let kind = match tag {
            1 => WireEventKind::WeaponFired {
                player_id: self.player_id()?,
                weapon_idx: self.u8()?,
                origin: self.vec3()?,
                dir: self.vec3()?,
            },
            2 => {
                let shooter = self.player_id()?;
                let weapon_idx = self.u8()?;
                let hit_pos = self.vec3()?;
                let hit_normal = self.vec3()?;
                let flags = self.u8()?;
                WireEventKind::HitscanHit {
                    shooter,
                    weapon_idx,
                    hit_pos,
                    hit_normal,
                    hit_actor: flags & 1 != 0,
                    blood: flags & 2 != 0,
                    oil: flags & 4 != 0,
                }
            }
            3 => WireEventKind::Explosion {
                weapon_idx: self.u8()?,
                pos: self.vec3()?,
                owner: self.opt_actor_id()?,
            },
            4 => {
                let player_id = self.player_id()?;
                let kind = match self.u8()? {
                    0 => PickupEventKind::Health { amount: i32::from(self.i16()?) },
                    1 => PickupEventKind::Armor,
                    2 => PickupEventKind::Weapon { weapon_idx: usize::from(self.u8()?) },
                    3 => PickupEventKind::Ammo,
                    4 => PickupEventKind::Powerup,
                    5 => PickupEventKind::Medipack,
                    other => return Err(WireError::InvalidTag("pickup_kind", other)),
                };
                WireEventKind::PickupCollected { player_id, kind }
            }
            5 => WireEventKind::PlayerDamaged {
                player_id: self.player_id()?,
                damage: self.i16()?,
                remaining_health: self.i16()?,
                drowned: self.bool()?,
            },
            6 => {
                let player_id = self.player_id()?;
                let pos = self.vec3()?;
                let deaths = self.u16()?;
                let flags = self.u8()?;
                WireEventKind::PlayerDied {
                    player_id,
                    pos,
                    deaths,
                    gibbed: flags & 1 != 0,
                    drowned: flags & 2 != 0,
                }
            }
            7 => WireEventKind::PlayerRespawned {
                player_id: self.player_id()?,
                feet: self.vec3()?,
                yaw_deg: self.f32()?,
            },
            8 => WireEventKind::PlayerJumped {
                player_id: self.player_id()?,
                pos: self.vec3()?,
            },
            9 => WireEventKind::PlayerTeleported {
                player_id: self.player_id()?,
                from: self.vec3()?,
                to: self.vec3()?,
                dest_yaw_deg: self.f32()?,
            },
            10 => WireEventKind::JumppadLaunched {
                player_id: self.player_id()?,
                pos: self.vec3()?,
            },
            11 => WireEventKind::ScoreChanged {
                actor: self.actor_id()?,
                delta: self.i16()?,
                new_frags: self.i16()?,
                reason_code: self.u8()?,
            },
            12 => WireEventKind::MatchEnded { outcome: self.outcome()? },
            13 => WireEventKind::BotFired {
                origin: self.vec3()?,
                weapon_idx: self.u8()?,
                yaw_deg: self.f32()?,
            },
            14 => WireEventKind::BotKilled {
                attacker_name: self.bytes_u8("attacker_name", MAX_NAME_BYTES)?,
                victim_name: self.bytes_u8("victim_name", MAX_NAME_BYTES)?,
                weapon_idx: self.u8()?,
                self_kill: self.bool()?,
            },
            15 => WireEventKind::DominationCaptured,
            other => return Err(WireError::InvalidTag("event_kind", other)),
        };
        Ok(SequencedEvent { seq, tick, kind })
    }
}

/// Encodes a [`NetMessage`] into bounded, deterministic little-endian bytes.
pub fn encode_message(msg: &NetMessage) -> Result<Vec<u8>, WireError> {
    match msg {
        NetMessage::JoinRequest { protocol_version, name, model, team, spectator } => {
            if *protocol_version != PROTOCOL_VERSION {
                return Err(WireError::UnsupportedVersion(*protocol_version));
            }
            let mut w = Writer::new(MSG_JOIN_REQUEST);
            w.str_u8("name", name, MAX_NAME_BYTES)?;
            w.bytes_u8("model", model, MAX_NAME_BYTES)?;
            w.opt_team(*team);
            w.bool(*spectator);
            w.finish()
        }
        NetMessage::JoinAccepted {
            protocol_version, session_epoch, assigned_player, map_name, task_type, tick_hz,
        } => {
            if *protocol_version != PROTOCOL_VERSION {
                return Err(WireError::UnsupportedVersion(*protocol_version));
            }
            let mut w = Writer::new(MSG_JOIN_ACCEPTED);
            w.u32(*session_epoch);
            w.opt_player_id(*assigned_player);
            w.str_u8("map_name", map_name, MAX_NAME_BYTES)?;
            w.str_u8("task_type", task_type, MAX_NAME_BYTES)?;
            w.u32(*tick_hz);
            w.finish()
        }
        NetMessage::ClientInput(inp) => {
            if inp.protocol_version != PROTOCOL_VERSION {
                return Err(WireError::UnsupportedVersion(inp.protocol_version));
            }
            if inp.commands.len() > MAX_CMD_HISTORY {
                return Err(WireError::LimitExceeded("commands", inp.commands.len()));
            }
            let mut w = Writer::new(MSG_CLIENT_INPUT);
            w.u32(inp.session_epoch);
            w.player_id(inp.player_id);
            w.u64(inp.ack_server_tick);
            w.u64(inp.ack_event_seq);
            w.u8(inp.commands.len() as u8);
            for cmd in &inp.commands {
                w.command(cmd)?;
            }
            w.finish()
        }
        NetMessage::ServerSnapshot(snap) => {
            if snap.protocol_version != PROTOCOL_VERSION {
                return Err(WireError::UnsupportedVersion(snap.protocol_version));
            }
            if snap.players.len() > MAX_PLAYERS {
                return Err(WireError::LimitExceeded("players", snap.players.len()));
            }
            if snap.bots.len() > MAX_BOTS {
                return Err(WireError::LimitExceeded("bots", snap.bots.len()));
            }
            if snap.projectiles.len() > MAX_PROJECTILES {
                return Err(WireError::LimitExceeded("projectiles", snap.projectiles.len()));
            }
            if snap.pickups.len() > MAX_PICKUPS {
                return Err(WireError::LimitExceeded("pickups", snap.pickups.len()));
            }
            if snap.movers.len() > MAX_MOVERS {
                return Err(WireError::LimitExceeded("movers", snap.movers.len()));
            }
            if snap.events.len() > MAX_EVENTS_PER_SNAPSHOT {
                return Err(WireError::LimitExceeded("events", snap.events.len()));
            }

            let mut w = Writer::new(MSG_SERVER_SNAPSHOT);
            w.u32(snap.session_epoch);
            w.u64(snap.server_tick);
            w.f32(snap.match_elapsed)?;
            w.opt_player_id(snap.observer_id);
            w.u32(snap.ack_cmd_seq);
            w.u64(snap.last_event_seq);
            w.i16(snap.dom_scores[0]);
            w.i16(snap.dom_scores[1]);
            w.i16(snap.ctf_captures[0]);
            w.i16(snap.ctf_captures[1]);
            match snap.outcome {
                None => w.u8(0),
                Some(outcome) => {
                    w.u8(1);
                    w.outcome(outcome);
                }
            }

            w.u16(snap.players.len() as u16);
            for p in &snap.players {
                w.player_id(p.id);
                w.str_u8("player_name", &p.name, MAX_NAME_BYTES)?;
                w.bytes_u8("player_model", &p.model, MAX_NAME_BYTES)?;
                w.opt_team(p.team);
                w.vec3(p.feet_pos)?;
                w.vec3(p.velocity)?;
                w.f32(p.aim_yaw_deg)?;
                w.f32(p.aim_pitch_deg)?;
                w.u8(u8::from(p.on_ground) | (u8::from(p.alive) << 1) | ((p.water_level & 0x3) << 2));
                w.u16(p.death_cam_elapsed_ms);
                w.i16(p.health);
                w.i16(p.armor);
                w.i16(p.frags);
                w.u16(p.deaths);
                w.u8(p.active_weapon);
                w.u16(p.owned_weapons_mask);
                for ammo in p.ammo {
                    w.i16(ammo);
                }
                w.u8(p.medipacks);
                w.u16(p.fire_cooldown_ms);
                w.u16(p.knockback_ms);
                w.u16(p.landing_ms);
                w.u32(p.last_cmd_seq);
            }

            w.u16(snap.bots.len() as u16);
            for b in &snap.bots {
                w.entity_id(b.entity_id);
                w.str_u8("bot_name", &b.name, MAX_NAME_BYTES)?;
                w.bytes_u8("bot_model", &b.model, MAX_NAME_BYTES)?;
                w.opt_team(b.team);
                w.vec3(b.feet_pos)?;
                w.vec3(b.velocity)?;
                w.f32(b.yaw_deg)?;
                w.i16(b.health);
                w.i16(b.armor);
                w.i16(b.frags);
                w.u16(b.deaths);
                w.u8(b.active_weapon);
                w.u8(u8::from(b.on_ground) | (u8::from(b.alive) << 1));
            }

            w.u16(snap.projectiles.len() as u16);
            for pr in &snap.projectiles {
                w.entity_id(pr.entity_id);
                w.u8(pr.weapon_idx);
                w.vec3(pr.pos)?;
                w.vec3(pr.vel)?;
                w.opt_actor_id(pr.owner);
            }

            w.u16(snap.pickups.len() as u16);
            for pk in &snap.pickups {
                w.u16(pk.index);
                w.bool(pk.active);
                w.u16(pk.respawn_remaining_ms);
            }

            w.u16(snap.movers.len() as u16);
            for mv in &snap.movers {
                w.u8(mv.kind);
                w.u16(mv.submodel);
                w.vec3(mv.translation)?;
                w.f32(mv.angle_deg)?;
            }

            w.u16(snap.events.len() as u16);
            for ev in &snap.events {
                w.event(ev)?;
            }
            w.finish()
        }
    }
}

/// Decodes a [`NetMessage`], rejecting malformed, oversized, truncated, or non-finite inputs.
pub fn decode_message(bytes: &[u8]) -> Result<NetMessage, WireError> {
    let (mut r, tag) = Reader::new(bytes)?;
    let msg = match tag {
        MSG_JOIN_REQUEST => {
            let name = r.str_u8("name", MAX_NAME_BYTES)?;
            let model = r.bytes_u8("model", MAX_NAME_BYTES)?;
            let team = r.opt_team()?;
            let spectator = r.bool()?;
            NetMessage::JoinRequest {
                protocol_version: PROTOCOL_VERSION,
                name,
                model,
                team,
                spectator,
            }
        }
        MSG_JOIN_ACCEPTED => {
            let session_epoch = r.u32()?;
            let assigned_player = r.opt_player_id()?;
            let map_name = r.str_u8("map_name", MAX_NAME_BYTES)?;
            let task_type = r.str_u8("task_type", MAX_NAME_BYTES)?;
            let tick_hz = r.u32()?;
            NetMessage::JoinAccepted {
                protocol_version: PROTOCOL_VERSION,
                session_epoch,
                assigned_player,
                map_name,
                task_type,
                tick_hz,
            }
        }
        MSG_CLIENT_INPUT => {
            let session_epoch = r.u32()?;
            let player_id = r.player_id()?;
            let ack_server_tick = r.u64()?;
            let ack_event_seq = r.u64()?;
            let count = r.u8()? as usize;
            if count > MAX_CMD_HISTORY {
                return Err(WireError::LimitExceeded("commands", count));
            }
            let mut commands = Vec::with_capacity(count);
            for _ in 0..count {
                commands.push(r.command()?);
            }
            NetMessage::ClientInput(ClientInputMessage {
                protocol_version: PROTOCOL_VERSION,
                session_epoch,
                player_id,
                ack_server_tick,
                ack_event_seq,
                commands,
            })
        }
        MSG_SERVER_SNAPSHOT => {
            let session_epoch = r.u32()?;
            let server_tick = r.u64()?;
            let match_elapsed = r.f32()?;
            let observer_id = r.opt_player_id()?;
            let ack_cmd_seq = r.u32()?;
            let last_event_seq = r.u64()?;
            let dom_scores = [r.i16()?, r.i16()?];
            let ctf_captures = [r.i16()?, r.i16()?];
            let outcome = match r.u8()? {
                0 => None,
                1 => Some(r.outcome()?),
                other => return Err(WireError::InvalidTag("outcome", other)),
            };

            let player_count = r.u16()? as usize;
            if player_count > MAX_PLAYERS {
                return Err(WireError::LimitExceeded("players", player_count));
            }
            let mut players = Vec::with_capacity(player_count);
            for _ in 0..player_count {
                let id = r.player_id()?;
                let name = r.str_u8("player_name", MAX_NAME_BYTES)?;
                let model = r.bytes_u8("player_model", MAX_NAME_BYTES)?;
                let team = r.opt_team()?;
                let feet_pos = r.vec3()?;
                let velocity = r.vec3()?;
                let aim_yaw_deg = r.f32()?;
                let aim_pitch_deg = r.f32()?;
                let flags = r.u8()?;
                let death_cam_elapsed_ms = r.u16()?;
                let health = r.i16()?;
                let armor = r.i16()?;
                let frags = r.i16()?;
                let deaths = r.u16()?;
                let active_weapon = r.u8()?;
                let owned_weapons_mask = r.u16()?;
                let mut ammo = [0i16; 9];
                for slot in &mut ammo {
                    *slot = r.i16()?;
                }
                let medipacks = r.u8()?;
                let fire_cooldown_ms = r.u16()?;
                let knockback_ms = r.u16()?;
                let landing_ms = r.u16()?;
                let last_cmd_seq = r.u32()?;
                players.push(PlayerSnapshot {
                    id,
                    name,
                    model,
                    team,
                    feet_pos,
                    velocity,
                    aim_yaw_deg,
                    aim_pitch_deg,
                    on_ground: flags & 1 != 0,
                    alive: flags & 2 != 0,
                    water_level: (flags >> 2) & 0x3,
                    death_cam_elapsed_ms,
                    health,
                    armor,
                    frags,
                    deaths,
                    active_weapon,
                    owned_weapons_mask,
                    ammo,
                    medipacks,
                    fire_cooldown_ms,
                    knockback_ms,
                    landing_ms,
                    last_cmd_seq,
                });
            }

            let bot_count = r.u16()? as usize;
            if bot_count > MAX_BOTS {
                return Err(WireError::LimitExceeded("bots", bot_count));
            }
            let mut bots = Vec::with_capacity(bot_count);
            for _ in 0..bot_count {
                let entity_id = r.entity_id()?;
                let name = r.str_u8("bot_name", MAX_NAME_BYTES)?;
                let model = r.bytes_u8("bot_model", MAX_NAME_BYTES)?;
                let team = r.opt_team()?;
                let feet_pos = r.vec3()?;
                let velocity = r.vec3()?;
                let yaw_deg = r.f32()?;
                let health = r.i16()?;
                let armor = r.i16()?;
                let frags = r.i16()?;
                let deaths = r.u16()?;
                let active_weapon = r.u8()?;
                let flags = r.u8()?;
                bots.push(BotSnapshot {
                    entity_id,
                    name,
                    model,
                    team,
                    feet_pos,
                    velocity,
                    yaw_deg,
                    health,
                    armor,
                    frags,
                    deaths,
                    active_weapon,
                    on_ground: flags & 1 != 0,
                    alive: flags & 2 != 0,
                });
            }

            let proj_count = r.u16()? as usize;
            if proj_count > MAX_PROJECTILES {
                return Err(WireError::LimitExceeded("projectiles", proj_count));
            }
            let mut projectiles = Vec::with_capacity(proj_count);
            for _ in 0..proj_count {
                projectiles.push(ProjectileSnapshot {
                    entity_id: r.entity_id()?,
                    weapon_idx: r.u8()?,
                    pos: r.vec3()?,
                    vel: r.vec3()?,
                    owner: r.opt_actor_id()?,
                });
            }

            let pickup_count = r.u16()? as usize;
            if pickup_count > MAX_PICKUPS {
                return Err(WireError::LimitExceeded("pickups", pickup_count));
            }
            let mut pickups = Vec::with_capacity(pickup_count);
            for _ in 0..pickup_count {
                pickups.push(PickupSnapshot {
                    index: r.u16()?,
                    active: r.bool()?,
                    respawn_remaining_ms: r.u16()?,
                });
            }

            let mover_count = r.u16()? as usize;
            if mover_count > MAX_MOVERS {
                return Err(WireError::LimitExceeded("movers", mover_count));
            }
            let mut movers = Vec::with_capacity(mover_count);
            for _ in 0..mover_count {
                movers.push(MoverSnapshot {
                    kind: r.u8()?,
                    submodel: r.u16()?,
                    translation: r.vec3()?,
                    angle_deg: r.f32()?,
                });
            }

            let event_count = r.u16()? as usize;
            if event_count > MAX_EVENTS_PER_SNAPSHOT {
                return Err(WireError::LimitExceeded("events", event_count));
            }
            let mut events = Vec::with_capacity(event_count);
            for _ in 0..event_count {
                events.push(r.event()?);
            }

            NetMessage::ServerSnapshot(TickSnapshot {
                protocol_version: PROTOCOL_VERSION,
                session_epoch,
                server_tick,
                match_elapsed,
                observer_id,
                ack_cmd_seq,
                last_event_seq,
                players,
                bots,
                projectiles,
                pickups,
                movers,
                dom_scores,
                ctf_captures,
                outcome,
                events,
            })
        }
        other => return Err(WireError::InvalidTag("message", other)),
    };
    r.finish()?;
    Ok(msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_snapshot() -> NetMessage {
        let p1 = PlayerId::from_raw(0, 1);
        let p2 = PlayerId::from_raw(1, 3);
        let b1 = EntityId::from_raw(0, 2);
        let outcome = WireMatchOutcome::from_reason_key(MatchWinner::Player(p1), "FragLimitHit");
        NetMessage::ServerSnapshot(TickSnapshot {
            protocol_version: PROTOCOL_VERSION,
            session_epoch: 7,
            server_tick: 120,
            match_elapsed: 2.0,
            observer_id: Some(p1),
            ack_cmd_seq: 42,
            last_event_seq: 15,
            players: vec![PlayerSnapshot {
                id: p1,
                name: "Alpha".to_string(),
                model: b"baster".to_vec(),
                team: Some(Team::Blue),
                feet_pos: [-160.0, 64.0, 4.0125],
                velocity: [0.0, -320.0, 0.0],
                aim_yaw_deg: 180.0,
                aim_pitch_deg: -5.5,
                on_ground: true,
                water_level: 1,
                alive: true,
                death_cam_elapsed_ms: 0,
                health: 85,
                armor: 50,
                frags: 3,
                deaths: 1,
                active_weapon: 4,
                owned_weapons_mask: 0b10011,
                ammo: [999, 50, 10, 6, 9, 5, 50, 0, 20],
                medipacks: 2,
                fire_cooldown_ms: 250,
                knockback_ms: 100,
                landing_ms: 50,
                last_cmd_seq: 42,
            }],
            bots: vec![BotSnapshot {
                entity_id: b1,
                name: "BotA".to_string(),
                model: b"lr300".to_vec(),
                team: Some(Team::Red),
                feet_pos: [10.0, 20.0, 4.0],
                velocity: [120.0, 0.0, 0.0],
                yaw_deg: 90.0,
                health: 100,
                armor: 0,
                frags: 1,
                deaths: 2,
                active_weapon: 1,
                on_ground: true,
                alive: true,
            }],
            projectiles: vec![ProjectileSnapshot {
                entity_id: EntityId::from_raw(5, 1),
                weapon_idx: 5,
                pos: [1.0, 2.0, 3.0],
                vel: [0.0, -950.0, 0.0],
                owner: Some(ActorId::Player(p1)),
            }],
            pickups: vec![PickupSnapshot { index: 0, active: false, respawn_remaining_ms: 4500 }],
            movers: vec![
                MoverSnapshot { kind: 0, submodel: 1, translation: [0.0, 0.0, 128.0], angle_deg: 0.0 },
                MoverSnapshot { kind: 1, submodel: 2, translation: [0.0; 3], angle_deg: 45.0 },
            ],
            dom_scores: [12, 8],
            ctf_captures: [1, 0],
            outcome: Some(outcome),
            events: vec![
                SequencedEvent { seq: 1, tick: 120, kind: WireEventKind::WeaponFired { player_id: p1, weapon_idx: 4, origin: [0.0; 3], dir: [0.0, -1.0, 0.0] } },
                SequencedEvent { seq: 2, tick: 120, kind: WireEventKind::HitscanHit { shooter: p1, weapon_idx: 4, hit_pos: [1.0; 3], hit_normal: [0.0, 1.0, 0.0], hit_actor: true, blood: true, oil: false } },
                SequencedEvent { seq: 3, tick: 120, kind: WireEventKind::Explosion { weapon_idx: 5, pos: [2.0; 3], owner: Some(ActorId::Bot(b1)) } },
                SequencedEvent { seq: 4, tick: 120, kind: WireEventKind::PickupCollected { player_id: p1, kind: PickupEventKind::Health { amount: 25 } } },
                SequencedEvent { seq: 5, tick: 120, kind: WireEventKind::PlayerDamaged { player_id: p2, damage: 50, remaining_health: 50, drowned: false } },
                SequencedEvent { seq: 6, tick: 120, kind: WireEventKind::PlayerDied { player_id: p2, pos: [3.0; 3], deaths: 1, gibbed: false, drowned: true } },
                SequencedEvent { seq: 7, tick: 120, kind: WireEventKind::PlayerRespawned { player_id: p2, feet: [4.0; 3], yaw_deg: 90.0 } },
                SequencedEvent { seq: 8, tick: 120, kind: WireEventKind::PlayerJumped { player_id: p1, pos: [5.0; 3] } },
                SequencedEvent { seq: 9, tick: 120, kind: WireEventKind::PlayerTeleported { player_id: p1, from: [0.0; 3], to: [9.0; 3], dest_yaw_deg: 180.0 } },
                SequencedEvent { seq: 10, tick: 120, kind: WireEventKind::JumppadLaunched { player_id: p1, pos: [6.0; 3] } },
                SequencedEvent { seq: 11, tick: 120, kind: WireEventKind::ScoreChanged { actor: ActorId::Player(p1), delta: 1, new_frags: 3, reason_code: 0 } },
                SequencedEvent { seq: 12, tick: 120, kind: WireEventKind::MatchEnded { outcome } },
                SequencedEvent { seq: 13, tick: 120, kind: WireEventKind::BotFired { origin: [7.0; 3], weapon_idx: 1, yaw_deg: 45.0 } },
                SequencedEvent { seq: 14, tick: 120, kind: WireEventKind::BotKilled { attacker_name: b"Alpha".to_vec(), victim_name: b"BotA".to_vec(), weapon_idx: 4, self_kill: false } },
                SequencedEvent { seq: 15, tick: 120, kind: WireEventKind::DominationCaptured },
            ],
        })
    }

    #[test]
    fn codec_round_trips_all_message_variants_deterministically() {
        let msgs = vec![
            NetMessage::JoinRequest {
                protocol_version: PROTOCOL_VERSION,
                name: "Spectator1".to_string(),
                model: b"baster".to_vec(),
                team: None,
                spectator: true,
            },
            NetMessage::JoinAccepted {
                protocol_version: PROTOCOL_VERSION,
                session_epoch: 3,
                assigned_player: Some(PlayerId::from_raw(2, 5)),
                map_name: "enter".to_string(),
                task_type: "Deathmatch".to_string(),
                tick_hz: 60,
            },
            NetMessage::ClientInput(ClientInputMessage {
                protocol_version: PROTOCOL_VERSION,
                session_epoch: 3,
                player_id: PlayerId::from_raw(2, 5),
                ack_server_tick: 99,
                ack_event_seq: 14,
                commands: vec![PlayerCommand {
                    seq: 10,
                    forward_move: 1.0,
                    side_move: -0.5,
                    up_move: 0.0,
                    aim_yaw_deg: 135.0,
                    aim_pitch_deg: -12.0,
                    held_buttons: CommandButtons::ATTACK.union(CommandButtons::SPRINT),
                    pressed_buttons: CommandButtons::JUMP,
                    weapon_select: Some(WeaponSelect::Slot(4)),
                }],
            }),
            sample_snapshot(),
        ];
        for msg in msgs {
            let enc1 = encode_message(&msg).unwrap();
            let enc2 = encode_message(&msg).unwrap();
            assert_eq!(enc1, enc2, "encoding must be byte-deterministic");
            assert_eq!(decode_message(&enc1).unwrap(), msg);
        }
    }

    #[test]
    fn codec_rejects_truncation_bad_header_oversized_counts_nan_and_trailing_bytes() {
        let encoded = encode_message(&sample_snapshot()).unwrap();
        for len in 0..encoded.len() {
            assert_eq!(decode_message(&encoded[..len]).is_err(), true, "prefix len {len} must fail");
        }

        let mut bad_magic = encoded.clone();
        bad_magic[0] = b'X';
        assert_eq!(decode_message(&bad_magic), Err(WireError::InvalidMagic));

        let mut bad_ver = encoded.clone();
        let ver = (PROTOCOL_VERSION + 1).to_le_bytes();
        bad_ver[2..4].copy_from_slice(&ver);
        assert_eq!(decode_message(&bad_ver), Err(WireError::UnsupportedVersion(PROTOCOL_VERSION + 1)));

        let mut bad_tag = encoded.clone();
        bad_tag[4] = 99;
        assert_eq!(decode_message(&bad_tag), Err(WireError::InvalidTag("message", 99)));

        let mut trailing = encoded.clone();
        trailing.push(0);
        assert_eq!(decode_message(&trailing), Err(WireError::TrailingBytes(1)));

        // Oversized player count must fail before allocating.
        let mut bomb = vec![b'S', b'N', PROTOCOL_VERSION as u8, (PROTOCOL_VERSION >> 8) as u8, MSG_SERVER_SNAPSHOT];
        bomb.extend_from_slice(&1u32.to_le_bytes()); // epoch
        bomb.extend_from_slice(&1u64.to_le_bytes()); // tick
        bomb.extend_from_slice(&1.0f32.to_le_bytes()); // elapsed
        bomb.push(0); // observer None
        bomb.extend_from_slice(&0u32.to_le_bytes()); // ack_cmd_seq
        bomb.extend_from_slice(&0u64.to_le_bytes()); // last_event_seq
        bomb.extend_from_slice(&[0u8; 8]); // dom + ctf scores
        bomb.push(0); // outcome None
        bomb.extend_from_slice(&((MAX_PLAYERS + 1) as u16).to_le_bytes());
        assert_eq!(decode_message(&bomb), Err(WireError::LimitExceeded("players", MAX_PLAYERS + 1)));

        // NaN float rejected on encode and decode.
        let nan_msg = NetMessage::ClientInput(ClientInputMessage {
            protocol_version: PROTOCOL_VERSION,
            session_epoch: 1,
            player_id: PlayerId::from_raw(0, 1),
            ack_server_tick: 0,
            ack_event_seq: 0,
            commands: vec![PlayerCommand { forward_move: f32::NAN, ..Default::default() }],
        });
        assert_eq!(encode_message(&nan_msg), Err(WireError::NonFiniteFloat));
    }
}
