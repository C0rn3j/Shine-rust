//! Transport-independent authoritative server host and reconciling client replica.
//!
//! Operates strictly on encoded [`NetMessage`] bytes and immutable `&MapWorld`
//! collision data so native QUIC/UDP and browser WebTransport/WebRTC adapters
//! stay completely outside the simulation.

use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::engine::sim::{
    decode_message, encode_message, ClientInputMessage, GameplayEvent, NetMessage, PickupSnapshot,
    PlayerCommand, PlayerId, PlayerSnapshot, BotSnapshot, ProjectileSnapshot, SequencedEvent,
    TickSnapshot, WireError, WireEventKind, WireMatchOutcome, MAX_CMD_HISTORY,
    MAX_EVENTS_PER_SNAPSHOT, MAX_NAME_BYTES, PROTOCOL_VERSION,
};
use crate::frontend::map_view::MapWorld;

use super::runner::MatchRunner;
use super::state::PlayerState;

const EVENT_LOG_CAP: usize = 512;
const MAX_PENDING_CMDS_PER_PEER: usize = 32;
const MAX_UNACKED_CLIENT_CMDS: usize = 64;

#[inline]
fn secs_to_ms_u16(secs: f32) -> u16 {
    if !secs.is_finite() || secs <= 0.0 {
        0
    } else {
        (secs * 1000.0).round().min(u16::MAX as f32) as u16
    }
}

#[inline]
fn clamp_i16(v: i32) -> i16 {
    v.clamp(i16::MIN as i32, i16::MAX as i32) as i16
}

fn owned_weapons_mask(owned: &[bool; 9]) -> u16 {
    let mut mask = 0u16;
    for (i, &has) in owned.iter().enumerate() {
        if has {
            mask |= 1u16 << i;
        }
    }
    mask
}

fn truncate_string(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

fn truncate_bytes(b: &[u8], max_bytes: usize) -> Vec<u8> {
    let mut out = b.to_vec();
    out.truncate(max_bytes);
    out
}

fn player_snapshot(id: PlayerId, p: &PlayerState) -> PlayerSnapshot {
    PlayerSnapshot {
        id,
        name: truncate_string(&p.name, MAX_NAME_BYTES),
        model: truncate_bytes(&p.player_model, MAX_NAME_BYTES),
        team: p.team,
        feet_pos: p.feet_pos,
        velocity: p.velocity,
        aim_yaw_deg: p.aim_yaw_deg,
        aim_pitch_deg: p.aim_pitch_deg,
        on_ground: p.on_ground,
        water_level: p.water_level.min(3),
        alive: p.health > 0 && p.death_cam.is_none(),
        death_cam_elapsed_ms: p
            .death_cam
            .map_or(0, |cam| secs_to_ms_u16(cam.elapsed.max(0.0) as f32)),
        health: clamp_i16(p.health),
        armor: clamp_i16(p.armor),
        frags: clamp_i16(p.frags),
        deaths: p.deaths.min(u16::MAX as u32) as u16,
        active_weapon: p.active_weapon.min(u8::MAX as usize) as u8,
        owned_weapons_mask: owned_weapons_mask(&p.owned_weapons),
        ammo: std::array::from_fn(|i| clamp_i16(p.ammo[i])),
        medipacks: p.medipacks.clamp(0, u8::MAX as i32) as u8,
        fire_cooldown_ms: secs_to_ms_u16(p.fire_cooldown),
        knockback_ms: secs_to_ms_u16(p.knockback_time),
        landing_ms: secs_to_ms_u16(p.landing_time),
        last_cmd_seq: p.last_cmd_seq,
    }
}

#[derive(Debug)]
struct PeerState {
    player_id: Option<PlayerId>,
    last_applied_cmd_seq: u32,
    ack_server_tick: u64,
    ack_event_seq: u64,
    pending_cmds: BTreeMap<u32, PlayerCommand>,
}

/// Authoritative server session wrapping [`MatchRunner`] with versioned wire snapshots,
/// sequenced event history, spectator support, and bounded per-peer input queues.
pub struct ServerHost {
    pub runner: MatchRunner,
    pub session_epoch: u32,
    pub next_event_seq: u64,
    event_log: VecDeque<SequencedEvent>,
    peers: HashMap<usize, PeerState>,
}

impl ServerHost {
    pub fn new(runner: MatchRunner) -> Self {
        Self {
            runner,
            session_epoch: 1,
            next_event_seq: 0,
            event_log: VecDeque::new(),
            peers: HashMap::new(),
        }
    }

    /// Cleanly restarts the match, bumps `session_epoch`, and clears event/input queues.
    pub fn restart(&mut self) {
        self.runner.restart();
        self.session_epoch = self.session_epoch.wrapping_add(1).max(1);
        self.next_event_seq = 0;
        self.event_log.clear();
        for peer in self.peers.values_mut() {
            peer.last_applied_cmd_seq = 0;
            peer.ack_server_tick = 0;
            peer.ack_event_seq = 0;
            peer.pending_cmds.clear();
        }
    }

    pub fn peer_player_id(&self, peer_id: usize) -> Option<PlayerId> {
        self.peers.get(&peer_id).and_then(|p| p.player_id)
    }

    pub fn peer_count(&self) -> usize {
        self.peers.len()
    }

    /// Processes one encoded client message. Returns zero or more encoded reply messages.
    pub fn handle_client_bytes(
        &mut self,
        peer_id: usize,
        raw: &[u8],
    ) -> Result<Vec<Vec<u8>>, WireError> {
        match decode_message(raw)? {
            NetMessage::JoinRequest { name, model, team, spectator, .. } => {
                let assigned_player = if spectator {
                    None
                } else {
                    Some(self.runner.join_player(name, team, model))
                };
                // Late joiners start their event cursor at `next_event_seq` so pre-join
                // damage, pickup, and shot events are never replayed as fresh effects.
                let join_event_seq = self.next_event_seq;
                self.peers.insert(
                    peer_id,
                    PeerState {
                        player_id: assigned_player,
                        last_applied_cmd_seq: 0,
                        ack_server_tick: 0,
                        ack_event_seq: join_event_seq,
                        pending_cmds: BTreeMap::new(),
                    },
                );
                let accepted = NetMessage::JoinAccepted {
                    protocol_version: PROTOCOL_VERSION,
                    session_epoch: self.session_epoch,
                    assigned_player,
                    map_name: truncate_string(&self.runner.world.name, MAX_NAME_BYTES),
                    task_type: truncate_string(&self.runner.match_state.task_type, MAX_NAME_BYTES),
                    tick_hz: self.runner.config.tick_hz,
                };
                let snap = self.build_snapshot_for(assigned_player, join_event_seq);
                Ok(vec![
                    encode_message(&accepted)?,
                    encode_message(&NetMessage::ServerSnapshot(snap))?,
                ])
            }
            NetMessage::ClientInput(inp) => {
                if inp.session_epoch != self.session_epoch {
                    return Ok(Vec::new());
                }
                let Some(peer) = self.peers.get_mut(&peer_id) else {
                    return Ok(Vec::new());
                };
                if peer.player_id != Some(inp.player_id) {
                    return Ok(Vec::new());
                }
                peer.ack_server_tick = peer.ack_server_tick.max(inp.ack_server_tick);
                peer.ack_event_seq = peer.ack_event_seq.max(inp.ack_event_seq);
                for cmd in inp.commands {
                    if cmd.seq > peer.last_applied_cmd_seq {
                        peer.pending_cmds.entry(cmd.seq).or_insert(cmd);
                        while peer.pending_cmds.len() > MAX_PENDING_CMDS_PER_PEER {
                            if let Some((&oldest, _)) = peer.pending_cmds.iter().next() {
                                peer.pending_cmds.remove(&oldest);
                            } else {
                                break;
                            }
                        }
                    }
                }
                Ok(Vec::new())
            }
            _ => Ok(Vec::new()),
        }
    }

    /// Advances the authoritative simulation by one fixed tick, consuming at most one
    /// queued command per connected player (never re-triggering one-shot presses on loss).
    pub fn step_tick(&mut self) -> Vec<GameplayEvent> {
        let mut cmds: Vec<(PlayerId, PlayerCommand)> = Vec::new();
        for peer in self.peers.values_mut() {
            let Some(pid) = peer.player_id else { continue };
            let next_cmd = if let Some((seq, cmd)) = peer.pending_cmds.pop_first() {
                peer.last_applied_cmd_seq = seq;
                cmd
            } else {
                let Some(p) = self.runner.match_state.players.get(pid) else { continue };
                PlayerCommand {
                    seq: peer.last_applied_cmd_seq,
                    aim_yaw_deg: p.aim_yaw_deg,
                    aim_pitch_deg: p.aim_pitch_deg,
                    ..Default::default()
                }
            };
            cmds.push((pid, next_cmd));
        }
        cmds.sort_by_key(|(pid, _)| *pid);

        let events = self.runner.step_tick(&cmds);
        let tick = self.runner.match_state.clock.tick_index();
        for ev in &events {
            if let Some(kind) = WireEventKind::from_gameplay_event(ev) {
                self.next_event_seq = self.next_event_seq.saturating_add(1);
                if self.event_log.len() >= EVENT_LOG_CAP {
                    self.event_log.pop_front();
                }
                self.event_log.push_back(SequencedEvent {
                    seq: self.next_event_seq,
                    tick,
                    kind,
                });
            }
        }
        events
    }

    /// Builds a layout-independent [`TickSnapshot`] for `observer`, carrying only
    /// ordered events strictly newer than `after_event_seq`.
    pub fn build_snapshot_for(
        &self,
        observer: Option<PlayerId>,
        after_event_seq: u64,
    ) -> TickSnapshot {
        let ack_cmd_seq = observer
            .and_then(|pid| self.runner.match_state.players.get(pid))
            .map_or(0, |p| p.last_cmd_seq);
        let players: Vec<PlayerSnapshot> = self
            .runner
            .match_state
            .players
            .iter()
            .map(|(pid, p)| player_snapshot(pid, p))
            .collect();
        let bots: Vec<BotSnapshot> = self
            .runner
            .world
            .bots
            .iter()
            .map(|b| {
                let name = String::from_utf8_lossy(
                    b.roster.option(b"n").unwrap_or(&b.roster.logic),
                );
                let model = b.roster.option(b"m").unwrap_or(&b.roster.logic);
                let team = match b.roster.option(b"t") {
                    Some(b"1") => Some(crate::engine::ctf::Team::Blue),
                    Some(b"2") => Some(crate::engine::ctf::Team::Red),
                    _ => None,
                };
                BotSnapshot {
                    entity_id: b.entity_id,
                    name: truncate_string(&name, MAX_NAME_BYTES),
                    model: truncate_bytes(model, MAX_NAME_BYTES),
                    team,
                    feet_pos: b.feet,
                    velocity: b.velocity,
                    yaw_deg: b.yaw,
                    health: clamp_i16(b.health),
                    armor: clamp_i16(b.armor),
                    frags: clamp_i16(b.frags),
                    deaths: b.deaths.min(u16::MAX as u32) as u16,
                    active_weapon: b.active_weapon.min(u8::MAX as usize) as u8,
                    on_ground: b.on_ground,
                    alive: b.health > 0,
                }
            })
            .collect();
        let projectiles: Vec<ProjectileSnapshot> = self
            .runner
            .match_state
            .projectiles
            .iter()
            .map(|pr| ProjectileSnapshot {
                entity_id: pr.id,
                weapon_idx: pr.weapon_idx.min(u8::MAX as usize) as u8,
                pos: pr.pos,
                vel: pr.vel,
                owner: pr.owner_actor,
            })
            .collect();
        let pickups: Vec<PickupSnapshot> = self
            .runner
            .world
            .pickups
            .iter()
            .enumerate()
            .map(|(idx, pk)| PickupSnapshot {
                index: idx.min(u16::MAX as usize) as u16,
                active: pk.respawn_timer <= 0.0,
                respawn_remaining_ms: secs_to_ms_u16(pk.respawn_timer),
            })
            .collect();
        let movers = self.runner.world.mover_snapshots();
        let ctf_captures = self
            .runner
            .match_state
            .ctf
            .as_ref()
            .map_or([0, 0], |c| [clamp_i16(c.captures[0]), clamp_i16(c.captures[1])]);
        let dom_scores = [
            clamp_i16(self.runner.world.dom_scores[0]),
            clamp_i16(self.runner.world.dom_scores[1]),
        ];
        let outcome = self
            .runner
            .match_state
            .match_outcome
            .map(|(winner, key)| WireMatchOutcome::from_reason_key(winner, key));
        let events: Vec<SequencedEvent> = self
            .event_log
            .iter()
            .filter(|ev| ev.seq > after_event_seq)
            .take(MAX_EVENTS_PER_SNAPSHOT)
            .cloned()
            .collect();

        TickSnapshot {
            protocol_version: PROTOCOL_VERSION,
            session_epoch: self.session_epoch,
            server_tick: self.runner.match_state.clock.tick_index(),
            match_elapsed: self.runner.match_state.match_elapsed,
            observer_id: observer,
            ack_cmd_seq,
            last_event_seq: self.next_event_seq,
            players,
            bots,
            projectiles,
            pickups,
            movers,
            dom_scores,
            ctf_captures,
            outcome,
            events,
        }
    }

    pub fn encode_snapshot_for_peer(&self, peer_id: usize) -> Result<Vec<u8>, WireError> {
        let peer = self.peers.get(&peer_id).ok_or(WireError::InvalidTag("peer_id", 0))?;
        let snap = self.build_snapshot_for(peer.player_id, peer.ack_event_seq);
        encode_message(&NetMessage::ServerSnapshot(snap))
    }
}

/// Client-side state replica supporting prediction, authoritative reconciliation,
/// stale-snapshot rejection, and strict once-only ordered event application.
#[derive(Debug, Default)]
pub struct ClientReplica {
    pub session_epoch: u32,
    pub local_player_id: Option<PlayerId>,
    pub latest_server_tick: u64,
    pub last_applied_event_seq: u64,
    pub latest_snapshot: Option<TickSnapshot>,
    pub predicted_feet: [f32; 3],
    pub predicted_vel: [f32; 3],
    pub predicted_on_ground: bool,
    pub predicted_knockback: f32,
    pub predicted_landing: f32,
    pub unacked_inputs: VecDeque<PlayerCommand>,
    pub applied_events: Vec<SequencedEvent>,
    pub corrections_applied: u32,
    pub ignored_stale_snapshots: u32,
}

impl ClientReplica {
    pub fn new() -> Self {
        Self::default()
    }

    fn predict_step(
        world: &MapWorld,
        feet: &mut [f32; 3],
        vel: &mut [f32; 3],
        on_ground: &mut bool,
        knockback: &mut f32,
        landing: &mut f32,
        cmd: &PlayerCommand,
        tick_dt: f32,
    ) {
        let sprint = cmd.is_active(crate::engine::sim::CommandButtons::SPRINT);
        let jump = cmd.is_active(crate::engine::sim::CommandButtons::JUMP);
        world.step_player_timed(
            feet,
            vel,
            on_ground,
            cmd.wish_xy(),
            jump,
            sprint,
            cmd.aim_pitch_deg,
            tick_dt,
            knockback,
            landing,
        );
    }

    /// Queues a local command, optionally runs immutable kinematic prediction,
    /// and returns a redundant-history [`ClientInputMessage`] ready to encode.
    pub fn queue_local_input(
        &mut self,
        cmd: PlayerCommand,
        world: Option<&MapWorld>,
        tick_dt: f32,
    ) -> Option<ClientInputMessage> {
        let player_id = self.local_player_id?;
        self.unacked_inputs.push_back(cmd);
        while self.unacked_inputs.len() > MAX_UNACKED_CLIENT_CMDS {
            self.unacked_inputs.pop_front();
        }
        if let Some(w) = world
            && self
                .latest_snapshot
                .as_ref()
                .and_then(|s| s.players.iter().find(|p| p.id == player_id))
                .is_some_and(|p| p.alive)
        {
            Self::predict_step(
                w,
                &mut self.predicted_feet,
                &mut self.predicted_vel,
                &mut self.predicted_on_ground,
                &mut self.predicted_knockback,
                &mut self.predicted_landing,
                &cmd,
                tick_dt,
            );
        }
        let history_start = self.unacked_inputs.len().saturating_sub(MAX_CMD_HISTORY);
        let commands: Vec<PlayerCommand> = self.unacked_inputs.iter().skip(history_start).copied().collect();
        Some(ClientInputMessage {
            protocol_version: PROTOCOL_VERSION,
            session_epoch: self.session_epoch,
            player_id,
            ack_server_tick: self.latest_server_tick,
            ack_event_seq: self.last_applied_event_seq,
            commands,
        })
    }

    /// Decodes and applies one server message. Returns only newly applied unique events.
    pub fn apply_server_bytes(
        &mut self,
        raw: &[u8],
        world: Option<&MapWorld>,
        tick_dt: f32,
    ) -> Result<Vec<SequencedEvent>, WireError> {
        match decode_message(raw)? {
            NetMessage::JoinAccepted { session_epoch, assigned_player, .. } => {
                if session_epoch != self.session_epoch {
                    self.session_epoch = session_epoch;
                    self.latest_server_tick = 0;
                    self.last_applied_event_seq = 0;
                    self.unacked_inputs.clear();
                    self.applied_events.clear();
                    self.latest_snapshot = None;
                }
                self.local_player_id = assigned_player;
                Ok(Vec::new())
            }
            NetMessage::ServerSnapshot(snap) => {
                if self.session_epoch != 0 && snap.session_epoch < self.session_epoch {
                    self.ignored_stale_snapshots += 1;
                    return Ok(Vec::new());
                }
                if snap.session_epoch > self.session_epoch {
                    self.session_epoch = snap.session_epoch;
                    self.latest_server_tick = 0;
                    self.last_applied_event_seq = 0;
                    self.unacked_inputs.clear();
                    self.applied_events.clear();
                }
                if self.latest_snapshot.is_some() && snap.server_tick <= self.latest_server_tick {
                    self.ignored_stale_snapshots += 1;
                    return Ok(Vec::new());
                }

                // Collect strictly unseen events in ascending sequence order.
                let mut fresh_events: Vec<SequencedEvent> = snap
                    .events
                    .iter()
                    .filter(|ev| ev.seq > self.last_applied_event_seq)
                    .cloned()
                    .collect();
                fresh_events.sort_by_key(|ev| ev.seq);
                fresh_events.dedup_by_key(|ev| ev.seq);
                if let Some(last) = fresh_events.last() {
                    self.last_applied_event_seq = self.last_applied_event_seq.max(last.seq);
                }
                self.applied_events.extend(fresh_events.iter().cloned());

                // Drop acknowledged inputs and reconcile local kinematic prediction.
                while self
                    .unacked_inputs
                    .front()
                    .is_some_and(|c| c.seq <= snap.ack_cmd_seq)
                {
                    self.unacked_inputs.pop_front();
                }
                if let Some(pid) = self.local_player_id
                    && let Some(auth) = snap.players.iter().find(|p| p.id == pid)
                {
                    let prior = self.predicted_feet;
                    let had_prior = self.latest_snapshot.is_some();
                    let mut feet = auth.feet_pos;
                    let mut vel = auth.velocity;
                    let mut on_ground = auth.on_ground;
                    let mut knockback = f32::from(auth.knockback_ms) / 1000.0;
                    let mut landing = f32::from(auth.landing_ms) / 1000.0;
                    if auth.alive && let Some(w) = world {
                        for cmd in &self.unacked_inputs {
                            Self::predict_step(
                                w,
                                &mut feet,
                                &mut vel,
                                &mut on_ground,
                                &mut knockback,
                                &mut landing,
                                cmd,
                                tick_dt,
                            );
                        }
                    }
                    let diff = ((feet[0] - prior[0]).powi(2)
                        + (feet[1] - prior[1]).powi(2)
                        + (feet[2] - prior[2]).powi(2))
                    .sqrt();
                    if had_prior && diff > 1e-2 {
                        self.corrections_applied += 1;
                    }
                    self.predicted_feet = feet;
                    self.predicted_vel = vel;
                    self.predicted_on_ground = on_ground;
                    self.predicted_knockback = knockback;
                    self.predicted_landing = landing;
                }

                self.latest_server_tick = snap.server_tick;
                self.latest_snapshot = Some(snap);
                Ok(fresh_events)
            }
            _ => Ok(Vec::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::engine::bot_logic::BotRosterEntry;
    use crate::engine::sim::{
        CommandButtons, FaultProfile, MessageTransport, SimulatedNetwork,
    };
    use crate::frontend::map_view::PickupKind;
    use crate::frontend::match_sim::MatchConfig;

    use super::*;

    fn test_data_dir() -> Option<PathBuf> {
        let dir = std::env::var_os("SHINE_TEST_DATA_DIRECTORY")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data"));
        dir.join("Maps").is_dir().then_some(dir)
    }

    fn make_host(bots: Vec<BotRosterEntry>) -> Option<ServerHost> {
        let data = test_data_dir()?;
        let cfg = MatchConfig {
            map_name: "Enter".to_string(),
            task_type: "Deathmatch".to_string(),
            score_limit: Some(10),
            bot_roster: bots,
            gameplay_seed: 0x6006_1E57,
            ..Default::default()
        };
        let runner = MatchRunner::load(cfg, &data.join("Maps"), Some(&data)).ok()?;
        Some(ServerHost::new(runner))
    }

    fn join_req(name: &str, spectator: bool) -> Vec<u8> {
        encode_message(&NetMessage::JoinRequest {
            protocol_version: PROTOCOL_VERSION,
            name: name.to_string(),
            model: b"baster".to_vec(),
            team: None,
            spectator,
        })
        .unwrap()
    }

    #[test]
    fn net_session_late_join_spectator_reconciliation_and_no_duplicate_effects() {
        let Some(mut host) = make_host(vec![BotRosterEntry::parse(b"LR300 t=2 s=1 n=BotA").unwrap()]) else {
            return;
        };
        let tick_dt = host.runner.match_state.clock.tick_dt();
        let data = test_data_dir().unwrap();
        let pred_world = crate::frontend::map_view::load_headless_map(
            "Enter",
            &data.join("Maps"),
            Some(&data),
        )
        .unwrap();

        // Peer 0 (Alpha) joins at tick 0 and advances 30 ticks before late joiners arrive.
        let mut alpha = ClientReplica::new();
        for pkt in host.handle_client_bytes(0, &join_req("Alpha", false)).unwrap() {
            let _ = alpha.apply_server_bytes(&pkt, Some(&pred_world), tick_dt).unwrap();
        }
        let alpha_id = alpha.local_player_id.unwrap();
        {
            let p = host.runner.match_state.players.get_mut(alpha_id).unwrap();
            p.feet_pos = [-160.0, 64.0, 4.0125];
            p.velocity = [0.0; 3];
            p.on_ground = true;
            p.aim_yaw_deg = 180.0;
        }
        for seq in 1..=30u32 {
            let cmd = PlayerCommand {
                seq,
                forward_move: 1.0,
                aim_yaw_deg: 180.0,
                ..Default::default()
            };
            let inp = alpha.queue_local_input(cmd, Some(&pred_world), tick_dt).unwrap();
            let _ = host
                .handle_client_bytes(0, &encode_message(&NetMessage::ClientInput(inp)).unwrap())
                .unwrap();
            let _ = host.step_tick();
            let snap_bytes = host.encode_snapshot_for_peer(0).unwrap();
            let _ = alpha.apply_server_bytes(&snap_bytes, Some(&pred_world), tick_dt).unwrap();
        }
        let alpha_pos_t30 = host.runner.match_state.players.get(alpha_id).unwrap().feet_pos;

        // Late-join Peer 1 (Beta, player) AND Peer 2 (Spectator) at tick 30.
        let mut beta = ClientReplica::new();
        for pkt in host.handle_client_bytes(1, &join_req("Beta", false)).unwrap() {
            let _ = beta.apply_server_bytes(&pkt, Some(&pred_world), tick_dt).unwrap();
        }
        let beta_id = beta.local_player_id.unwrap();

        let mut spec = ClientReplica::new();
        for pkt in host.handle_client_bytes(2, &join_req("Spec", true)).unwrap() {
            let _ = spec.apply_server_bytes(&pkt, Some(&pred_world), tick_dt).unwrap();
        }
        assert_eq!(spec.local_player_id, None, "spectator must not receive a player slot");
        let spec_snap = spec.latest_snapshot.as_ref().unwrap();
        assert_eq!(spec_snap.server_tick, 30);
        assert_eq!(spec_snap.players.len(), 2, "spectator must not add a player body");
        assert!(spec_snap.events.is_empty(), "late joiner must not replay pre-join events");
        assert_eq!(
            spec_snap.players.iter().find(|p| p.id == alpha_id).unwrap().feet_pos,
            alpha_pos_t30
        );

        // Place Beta on an active health pickup with health = 50, predict 10 forward ticks,
        // and inject a server-side knockback/teleport perturbation so reconciliation must correct.
        let hp_idx = host
            .runner
            .world
            .pickups
            .iter()
            .position(|p| matches!(p.kind, PickupKind::Health { .. }))
            .unwrap();
        let hp_pos = host.runner.world.pickups[hp_idx].origin;
        host.runner.world.pickups[hp_idx].respawn_timer = 0.0;
        {
            let p = host.runner.match_state.players.get_mut(beta_id).unwrap();
            p.feet_pos = hp_pos;
            p.velocity = [0.0; 3];
            p.health = 50;
            p.on_ground = true;
            p.aim_yaw_deg = 180.0;
        }
        // Sync Beta's baseline before predicting.
        let _ = host.step_tick();
        let pre_bytes = host.encode_snapshot_for_peer(1).unwrap();
        let pre_events = beta.apply_server_bytes(&pre_bytes, Some(&pred_world), tick_dt).unwrap();
        // Re-deliver the exact same snapshot to verify duplicate snapshots never duplicate events.
        let dup_events = beta.apply_server_bytes(&pre_bytes, Some(&pred_world), tick_dt).unwrap();
        assert!(dup_events.is_empty());
        assert!(beta.ignored_stale_snapshots >= 1);
        let pickup_events_seen = pre_events
            .iter()
            .filter(|ev| matches!(ev.kind, WireEventKind::PickupCollected { player_id, .. } if player_id == beta_id))
            .count();
        assert_eq!(pickup_events_seen, 1, "pickup award must be delivered exactly once");

        // Predict 10 forward ticks on Beta without yet applying server snapshots.
        for seq in 1..=10u32 {
            let cmd = PlayerCommand {
                seq,
                forward_move: 1.0,
                aim_yaw_deg: 180.0,
                ..Default::default()
            };
            let inp = beta.queue_local_input(cmd, Some(&pred_world), tick_dt).unwrap();
            let _ = host
                .handle_client_bytes(1, &encode_message(&NetMessage::ClientInput(inp)).unwrap())
                .unwrap();
        }
        // Authoritatively push Beta laterally & damage Beta once on the server.
        {
            let p = host.runner.match_state.players.get_mut(beta_id).unwrap();
            p.feet_pos[0] += 48.0;
            p.health = 60;
        }
        for _ in 0..10 {
            let _ = host.step_tick();
        }
        let auth_bytes = host.encode_snapshot_for_peer(1).unwrap();
        let _ = beta.apply_server_bytes(&auth_bytes, Some(&pred_world), tick_dt).unwrap();
        // Redeliver duplicate bytes after reconciliation.
        let dup_after = beta.apply_server_bytes(&auth_bytes, Some(&pred_world), tick_dt).unwrap();
        assert!(dup_after.is_empty());

        let auth_beta_pos = host.runner.match_state.players.get(beta_id).unwrap().feet_pos;
        assert!(beta.corrections_applied > 0, "expected client reconciliation correction");
        assert!(beta.unacked_inputs.is_empty(), "all 10 inputs should be acknowledged");
        assert_eq!(beta.predicted_feet, auth_beta_pos);

        // Verify strictly monotonic unique event sequence numbers (zero duplicated effects).
        for pair in beta.applied_events.windows(2) {
            assert!(
                pair[0].seq < pair[1].seq,
                "event sequences must be strictly increasing without duplicates: {:?}",
                pair
            );
        }
        let total_beta_pickups = beta
            .applied_events
            .iter()
            .filter(|ev| matches!(ev.kind, WireEventKind::PickupCollected { player_id, .. } if player_id == beta_id))
            .count();
        assert_eq!(total_beta_pickups, 1, "reconciliation must never duplicate pickup events");
    }

    #[test]
    fn net_session_survives_dropped_delayed_duplicated_and_reordered_messages() {
        let Some(mut host) = make_host(Vec::new()) else { return };
        let tick_dt = host.runner.match_state.clock.tick_dt();
        let data = test_data_dir().unwrap();
        let pred_world = crate::frontend::map_view::load_headless_map(
            "Enter",
            &data.join("Maps"),
            Some(&data),
        )
        .unwrap();

        // Join Alpha (peer 0) and Beta (peer 1) over clean handshake before enabling faults.
        let mut alpha = ClientReplica::new();
        let mut beta = ClientReplica::new();
        for pkt in host.handle_client_bytes(0, &join_req("Alpha", false)).unwrap() {
            let _ = alpha.apply_server_bytes(&pkt, Some(&pred_world), tick_dt).unwrap();
        }
        for pkt in host.handle_client_bytes(1, &join_req("Beta", false)).unwrap() {
            let _ = beta.apply_server_bytes(&pkt, Some(&pred_world), tick_dt).unwrap();
        }
        let alpha_id = alpha.local_player_id.unwrap();
        let beta_id = beta.local_player_id.unwrap();
        {
            let a = host.runner.match_state.players.get_mut(alpha_id).unwrap();
            a.feet_pos = [-160.0, 64.0, 4.0125];
            a.on_ground = true;
            a.aim_yaw_deg = 180.0;
            let b = host.runner.match_state.players.get_mut(beta_id).unwrap();
            b.feet_pos = [-160.0, -32.0, 4.0125];
            b.on_ground = true;
            b.aim_yaw_deg = 0.0;
        }

        let mut net_a = SimulatedNetwork::new(FaultProfile::lossy(), 0x1111_2222);
        let mut net_b = SimulatedNetwork::new(FaultProfile::lossy(), 0x3333_4444);

        // Run 180 ticks under heavy drop/delay/duplicate/reorder faults + malformed packet injections.
        for tick in 1..=180u32 {
            let press_a = if tick % 25 == 0 { CommandButtons::ATTACK } else { CommandButtons::empty() };
            let cmd_a = PlayerCommand {
                seq: tick,
                forward_move: if tick % 40 < 20 { 1.0 } else { -1.0 },
                aim_yaw_deg: 180.0,
                held_buttons: press_a,
                pressed_buttons: press_a,
                ..Default::default()
            };
            let cmd_b = PlayerCommand {
                seq: tick,
                side_move: if tick % 30 < 15 { 1.0 } else { -1.0 },
                aim_yaw_deg: 0.0,
                ..Default::default()
            };
            if let Some(inp) = alpha.queue_local_input(cmd_a, Some(&pred_world), tick_dt) {
                net_a.client_endpoint().send(encode_message(&NetMessage::ClientInput(inp)).unwrap()).unwrap();
            }
            if let Some(inp) = beta.queue_local_input(cmd_b, Some(&pred_world), tick_dt) {
                net_b.client_endpoint().send(encode_message(&NetMessage::ClientInput(inp)).unwrap()).unwrap();
            }

            // Occasionally inject malformed/truncated packets — must fail cleanly without corrupting state.
            if tick % 45 == 0 {
                assert!(host.handle_client_bytes(0, b"SN\x01").is_err());
                assert!(alpha.apply_server_bytes(b"BAD!", Some(&pred_world), tick_dt).is_err());
            }

            net_a.advance_tick();
            net_b.advance_tick();

            while let Some(raw) = net_a.server_endpoint().recv() {
                let _ = host.handle_client_bytes(0, &raw).unwrap();
            }
            while let Some(raw) = net_b.server_endpoint().recv() {
                let _ = host.handle_client_bytes(1, &raw).unwrap();
            }

            let _ = host.step_tick();

            if let Ok(snap_a) = host.encode_snapshot_for_peer(0) {
                net_a.server_endpoint().send(snap_a).unwrap();
            }
            if let Ok(snap_b) = host.encode_snapshot_for_peer(1) {
                net_b.server_endpoint().send(snap_b).unwrap();
            }

            while let Some(raw) = net_a.client_endpoint().recv() {
                let _ = alpha.apply_server_bytes(&raw, Some(&pred_world), tick_dt).unwrap();
            }
            while let Some(raw) = net_b.client_endpoint().recv() {
                let _ = beta.apply_server_bytes(&raw, Some(&pred_world), tick_dt).unwrap();
            }
        }

        // Verify faults actually fired in both networks.
        for (label, net) in [("net_a", &net_a), ("net_b", &net_b)] {
            assert!(net.c2s.stats.dropped > 0, "{label} c2s dropped");
            assert!(net.c2s.stats.duplicated > 0, "{label} c2s duplicated");
            assert!(net.c2s.stats.reordered > 0, "{label} c2s reordered");
            assert!(net.s2c.stats.dropped > 0, "{label} s2c dropped");
            assert!(net.s2c.stats.duplicated > 0, "{label} s2c duplicated");
            assert!(net.s2c.stats.reordered > 0, "{label} s2c reordered");
        }

        // Drain 15 clean ticks so both clients converge to exact authoritative state.
        net_a.set_profile(FaultProfile::clean());
        net_b.set_profile(FaultProfile::clean());
        for _ in 0..15 {
            net_a.advance_tick();
            net_b.advance_tick();
            while let Some(raw) = net_a.server_endpoint().recv() {
                let _ = host.handle_client_bytes(0, &raw).unwrap();
            }
            while let Some(raw) = net_b.server_endpoint().recv() {
                let _ = host.handle_client_bytes(1, &raw).unwrap();
            }
            let _ = host.step_tick();
            net_a.server_endpoint().send(host.encode_snapshot_for_peer(0).unwrap()).unwrap();
            net_b.server_endpoint().send(host.encode_snapshot_for_peer(1).unwrap()).unwrap();
            while let Some(raw) = net_a.client_endpoint().recv() {
                let _ = alpha.apply_server_bytes(&raw, Some(&pred_world), tick_dt).unwrap();
            }
            while let Some(raw) = net_b.client_endpoint().recv() {
                let _ = beta.apply_server_bytes(&raw, Some(&pred_world), tick_dt).unwrap();
            }
        }

        // Final channel advance so the snapshot emitted on tick 195 is delivered.
        net_a.advance_tick();
        net_b.advance_tick();
        while let Some(raw) = net_a.client_endpoint().recv() {
            let _ = alpha.apply_server_bytes(&raw, Some(&pred_world), tick_dt).unwrap();
        }
        while let Some(raw) = net_b.client_endpoint().recv() {
            let _ = beta.apply_server_bytes(&raw, Some(&pred_world), tick_dt).unwrap();
        }

        let server_tick = host.runner.match_state.clock.tick_index();
        for (label, replica, pid) in [("alpha", &alpha, alpha_id), ("beta", &beta, beta_id)] {
            assert!(replica.ignored_stale_snapshots > 0, "{label} should reject stale/dup snapshots");
            assert_eq!(replica.latest_server_tick, server_tick, "{label} should catch up to latest tick");
            for pair in replica.applied_events.windows(2) {
                assert!(pair[0].seq < pair[1].seq, "{label} event_seq must be strictly increasing");
            }
            let auth = host.runner.match_state.players.get(pid).unwrap();
            let snap_p = replica
                .latest_snapshot
                .as_ref()
                .unwrap()
                .players
                .iter()
                .find(|p| p.id == pid)
                .unwrap();
            assert_eq!(snap_p.feet_pos, auth.feet_pos, "{label} position converged");
            assert_eq!(i32::from(snap_p.health), auth.health, "{label} health converged");
            assert_eq!(i32::from(snap_p.frags), auth.frags, "{label} frags converged");
        }
    }
}
