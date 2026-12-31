//! Full native save/load state serialization for `ShineNative` (and `ShineWeb`).
//!
//! Serializes and restores authoritative `MapWorld` + `MatchState` + `PlayerState`
//! using [`crate::engine::savegame::ObjectBlock`] key/value records (no extra
//! dependencies, WASM-safe). Compatibility with OG `Shine.exe` save files is
//! not required.

use crate::engine::bot_logic::BotRosterEntry;
use crate::engine::ctf::{FlagState, Team};
use crate::engine::savegame::{NATIVE_SAVE_VERSION, ObjectBlock};
use crate::engine::sim::{ActorId, EntityId, MatchWinner, PlayerId};
use crate::frontend::match_sim::{MatchState, PlayerState};

use super::loader_entities::PendingTrigger;
use super::projectile::ProjectileClock;
use super::types::{LiftPhase, PickupItem, PickupKind, PowerupKind, Projectile};
use super::world::MapWorld;

/// Metadata header stored in the `native_header` block of `ShineNative.sav`.
#[derive(Clone, Debug, PartialEq)]
pub struct NativeSaveHeader {
    pub version: u32,
    pub map_name: String,
    pub mission_index: Option<usize>,
    pub mission_title: String,
    pub task_type: String,
    pub sv_game_type: String,
    pub sv_rule_profile: String,
    pub sv_rule_task: String,
    pub sv_rule_task_num: f32,
    pub score_limit: Option<i32>,
    pub time_limit_secs: Option<f32>,
    pub bot_skill: usize,
    pub match_elapsed: f32,
    pub offline_paused: bool,
    pub rotator_time: f32,
    pub hurt_clock: f32,
    pub gravity: f32,
    pub fast_rand_idx: u8,
    pub spawn_cursors: [usize; 3],
    pub entity_slot_time: f32,
    pub match_outcome: Option<(MatchWinner, &'static str)>,
}

impl NativeSaveHeader {
    /// Builds a save header reading internal `MapWorld` clocks/cursors without exposing them outside `map_view`.
    #[allow(clippy::too_many_arguments)]
    pub fn from_world_and_match(
        world: &MapWorld,
        ms: &MatchState,
        map_name: String,
        sv_game_type: String,
        sv_rule_profile: String,
        sv_rule_task: String,
        sv_rule_task_num: f32,
    ) -> Self {
        Self {
            version: NATIVE_SAVE_VERSION,
            map_name,
            mission_index: ms.mission_index,
            mission_title: ms.mission_title.clone(),
            task_type: ms.task_type.clone(),
            sv_game_type,
            sv_rule_profile,
            sv_rule_task,
            sv_rule_task_num,
            score_limit: ms.score_limit,
            time_limit_secs: ms.time_limit_secs,
            bot_skill: ms.bot_skill,
            match_elapsed: ms.match_elapsed,
            offline_paused: ms.offline_paused,
            rotator_time: world.rotator_time,
            hurt_clock: world.hurt_clock,
            gravity: world.gravity,
            fast_rand_idx: world.fast_rand_idx,
            spawn_cursors: [
                world.spawn_cursors[0].get(),
                world.spawn_cursors[1].get(),
                world.spawn_cursors[2].get(),
            ],
            entity_slot_time: world.entity_slots.time,
            match_outcome: ms.match_outcome,
        }
    }
}

fn fmt_vec3(v: [f32; 3]) -> String {
    format!("{} {} {}", v[0], v[1], v[2])
}

fn parse_vec3(s: &str) -> Option<[f32; 3]> {
    let mut it = s.split_whitespace();
    Some([
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
    ])
}

fn fmt_bool(v: bool) -> String {
    if v { "1" } else { "0" }.to_string()
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.trim() {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    }
}

fn fmt_opt_f32(v: Option<f32>) -> String {
    match v {
        Some(f) => f.to_string(),
        None => "none".to_string(),
    }
}

fn parse_opt_f32(s: &str) -> Option<f32> {
    if s.trim().eq_ignore_ascii_case("none") {
        None
    } else {
        s.trim().parse().ok()
    }
}

fn fmt_opt_usize(v: Option<usize>) -> String {
    match v {
        Some(n) => n.to_string(),
        None => "none".to_string(),
    }
}

fn parse_opt_usize(s: &str) -> Option<usize> {
    if s.trim().eq_ignore_ascii_case("none") {
        None
    } else {
        s.trim().parse().ok()
    }
}

fn fmt_opt_i32(v: Option<i32>) -> String {
    match v {
        Some(n) => n.to_string(),
        None => "none".to_string(),
    }
}

fn parse_opt_i32(s: &str) -> Option<i32> {
    if s.trim().eq_ignore_ascii_case("none") {
        None
    } else {
        s.trim().parse().ok()
    }
}

fn fmt_phase(p: LiftPhase) -> String {
    match p {
        LiftPhase::Bottom => "bottom".to_string(),
        LiftPhase::Up => "up".to_string(),
        LiftPhase::Waiting(t) => format!("waiting:{t}"),
        LiftPhase::Down => "down".to_string(),
    }
}

fn parse_phase(s: &str) -> Option<LiftPhase> {
    let s = s.trim();
    if s == "bottom" {
        Some(LiftPhase::Bottom)
    } else if s == "up" {
        Some(LiftPhase::Up)
    } else if s == "down" {
        Some(LiftPhase::Down)
    } else if let Some(rest) = s.strip_prefix("waiting:") {
        Some(LiftPhase::Waiting(rest.parse().ok()?))
    } else {
        None
    }
}

fn fmt_pair_f32(v: Option<(f32, f32)>) -> String {
    match v {
        Some((a, b)) => format!("{a} {b}"),
        None => "none".to_string(),
    }
}

fn parse_pair_f32(s: &str) -> Option<(f32, f32)> {
    if s.trim().eq_ignore_ascii_case("none") {
        return None;
    }
    let mut it = s.split_whitespace();
    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
}

fn fmt_leg_vec3(v: Option<(f32, [f32; 3])>) -> String {
    match v {
        Some((d, p)) => format!("{d} {} {} {}", p[0], p[1], p[2]),
        None => "none".to_string(),
    }
}

fn parse_leg_vec3(s: &str) -> Option<(f32, [f32; 3])> {
    if s.trim().eq_ignore_ascii_case("none") {
        return None;
    }
    let mut it = s.split_whitespace();
    Some((
        it.next()?.parse().ok()?,
        [
            it.next()?.parse().ok()?,
            it.next()?.parse().ok()?,
            it.next()?.parse().ok()?,
        ],
    ))
}

fn intern_reason(raw: &str) -> &'static str {
    match raw {
        "FragLimitHit" => "FragLimitHit",
        "TimeLimitHit" => "TimeLimitHit",
        "CaptureLimitHit" => "CaptureLimitHit",
        "ScoreLimitHit" => "ScoreLimitHit",
        "MissionComplete" => "MissionComplete",
        _ => "MatchEnded",
    }
}

fn fmt_outcome(outcome: Option<(MatchWinner, &'static str)>) -> String {
    match outcome {
        None => "none".to_string(),
        Some((MatchWinner::Draw, reason)) => format!("draw:{reason}"),
        Some((MatchWinner::Player(_), reason)) => format!("player:{reason}"),
        Some((MatchWinner::Bot(id), reason)) => format!("bot:{}:{reason}", id.slot()),
        Some((MatchWinner::Team(t), reason)) => format!("team:{}:{reason}", t.index()),
    }
}

fn parse_outcome(s: &str, local_player_id: PlayerId) -> Option<(MatchWinner, &'static str)> {
    let s = s.trim();
    if s == "none" {
        return None;
    }
    if let Some(reason) = s.strip_prefix("draw:") {
        return Some((MatchWinner::Draw, intern_reason(reason)));
    }
    if let Some(reason) = s.strip_prefix("player:") {
        return Some((MatchWinner::Player(local_player_id), intern_reason(reason)));
    }
    if let Some(rest) = s.strip_prefix("bot:") {
        let (slot_s, reason) = rest.split_once(':')?;
        let slot = slot_s.parse::<u16>().ok()?;
        return Some((MatchWinner::Bot(EntityId::from_raw(slot, 1)), intern_reason(reason)));
    }
    if let Some(rest) = s.strip_prefix("team:") {
        let (team_s, reason) = rest.split_once(':')?;
        let team = match team_s {
            "0" => Team::Blue,
            "1" => Team::Red,
            _ => return None,
        };
        return Some((MatchWinner::Team(team), intern_reason(reason)));
    }
    None
}

fn fmt_pickup_kind(kind: PickupKind) -> String {
    match kind {
        PickupKind::Health { amount, overheal } => {
            format!("health {amount} {}", u8::from(overheal))
        }
        PickupKind::Armor { amount, max_armor } => format!("armor {amount} {max_armor}"),
        PickupKind::Weapon { weapon_idx, ammo_amount } => format!("weapon {weapon_idx} {ammo_amount}"),
        PickupKind::Ammo { weapon_idx, amount } => format!("ammo {weapon_idx} {amount}"),
        PickupKind::Powerup(p) => {
            let tag = match p {
                PowerupKind::Fatality => "fatality",
                PowerupKind::Protector => "protector",
                PowerupKind::Boomer => "boomer",
                PowerupKind::Pack => "pack",
            };
            format!("powerup {tag}")
        }
        PickupKind::Medipack => "medipack".to_string(),
    }
}

fn parse_pickup_kind(s: &str) -> Option<PickupKind> {
    let mut it = s.split_whitespace();
    match it.next()? {
        "health" => Some(PickupKind::Health {
            amount: it.next()?.parse().ok()?,
            overheal: parse_bool(it.next()?)?,
        }),
        "armor" => Some(PickupKind::Armor {
            amount: it.next()?.parse().ok()?,
            max_armor: it.next()?.parse().ok()?,
        }),
        "weapon" => Some(PickupKind::Weapon {
            weapon_idx: it.next()?.parse().ok()?,
            ammo_amount: it.next()?.parse().ok()?,
        }),
        "ammo" => Some(PickupKind::Ammo {
            weapon_idx: it.next()?.parse().ok()?,
            amount: it.next()?.parse().ok()?,
        }),
        "powerup" => {
            let p = match it.next()? {
                "fatality" => PowerupKind::Fatality,
                "protector" => PowerupKind::Protector,
                "boomer" => PowerupKind::Boomer,
                "pack" => PowerupKind::Pack,
                _ => return None,
            };
            Some(PickupKind::Powerup(p))
        }
        "medipack" => Some(PickupKind::Medipack),
        _ => None,
    }
}

fn fmt_flag_state(flag: FlagState) -> String {
    match flag {
        FlagState::Home => "home".to_string(),
        FlagState::Carried { actor, deaths, last_position } => {
            format!(
                "carried {actor} {deaths} {} {} {}",
                last_position[0], last_position[1], last_position[2]
            )
        }
        FlagState::Dropped { position, remaining } => {
            format!(
                "dropped {} {} {} {remaining}",
                position[0], position[1], position[2]
            )
        }
    }
}

fn parse_flag_state(s: &str) -> Option<FlagState> {
    let mut it = s.split_whitespace();
    match it.next()? {
        "home" => Some(FlagState::Home),
        "carried" => Some(FlagState::Carried {
            actor: it.next()?.parse().ok()?,
            deaths: it.next()?.parse().ok()?,
            last_position: [
                it.next()?.parse().ok()?,
                it.next()?.parse().ok()?,
                it.next()?.parse().ok()?,
            ],
        }),
        "dropped" => Some(FlagState::Dropped {
            position: [
                it.next()?.parse().ok()?,
                it.next()?.parse().ok()?,
                it.next()?.parse().ok()?,
            ],
            remaining: it.next()?.parse().ok()?,
        }),
        _ => None,
    }
}

fn owned_mask(owned: &[bool; 9]) -> u32 {
    owned
        .iter()
        .enumerate()
        .fold(0u32, |acc, (i, &own)| acc | (u32::from(own) << i))
}

fn push_kv(pairs: &mut Vec<(String, String)>, k: &str, v: impl Into<String>) {
    pairs.push((k.to_string(), v.into()));
}

/// Exports the full authoritative `MapWorld`, `MatchState`, local `PlayerState`,
/// and cvar list into portable [`ObjectBlock`] records.
pub fn export_world_and_match_blocks(
    world: &MapWorld,
    match_state: &MatchState,
    local_player: &PlayerState,
    cam_yaw: f32,
    cam_pitch: f32,
    header: &NativeSaveHeader,
    cvars: &[(String, String)],
) -> Vec<ObjectBlock> {
    let mut blocks = Vec::new();

    // 1. native_header
    let mut h = Vec::new();
    push_kv(&mut h, "classname", "native_header");
    push_kv(&mut h, "version", header.version.to_string());
    push_kv(&mut h, "map_name", header.map_name.clone());
    push_kv(&mut h, "mission_index", fmt_opt_usize(header.mission_index));
    push_kv(&mut h, "mission_title", header.mission_title.clone());
    push_kv(&mut h, "task_type", header.task_type.clone());
    push_kv(&mut h, "sv_game_type", header.sv_game_type.clone());
    push_kv(&mut h, "sv_rule_profile", header.sv_rule_profile.clone());
    push_kv(&mut h, "sv_rule_task", header.sv_rule_task.clone());
    push_kv(&mut h, "sv_rule_task_num", header.sv_rule_task_num.to_string());
    push_kv(&mut h, "score_limit", fmt_opt_i32(header.score_limit));
    push_kv(&mut h, "time_limit_secs", fmt_opt_f32(header.time_limit_secs));
    push_kv(&mut h, "bot_skill", header.bot_skill.to_string());
    push_kv(&mut h, "match_elapsed", header.match_elapsed.to_string());
    push_kv(&mut h, "offline_paused", fmt_bool(header.offline_paused));
    push_kv(&mut h, "rotator_time", header.rotator_time.to_string());
    push_kv(&mut h, "hurt_clock", header.hurt_clock.to_string());
    push_kv(&mut h, "gravity", header.gravity.to_string());
    push_kv(&mut h, "fast_rand_idx", header.fast_rand_idx.to_string());
    push_kv(
        &mut h,
        "spawn_cursors",
        format!(
            "{} {} {}",
            header.spawn_cursors[0], header.spawn_cursors[1], header.spawn_cursors[2]
        ),
    );
    push_kv(&mut h, "entity_slot_time", header.entity_slot_time.to_string());
    push_kv(&mut h, "match_outcome", fmt_outcome(header.match_outcome));
    blocks.push(ObjectBlock { pairs: h });

    // 2. cvars
    if !cvars.is_empty() {
        let mut c = Vec::with_capacity(cvars.len() + 1);
        push_kv(&mut c, "classname", "cvars");
        for (name, val) in cvars {
            push_kv(&mut c, name, val.clone());
        }
        blocks.push(ObjectBlock { pairs: c });
    }

    // 3. player
    let mut pl = Vec::new();
    push_kv(&mut pl, "classname", "player");
    push_kv(&mut pl, "origin", fmt_vec3(local_player.feet_pos));
    push_kv(&mut pl, "velocity", fmt_vec3(local_player.velocity));
    push_kv(
        &mut pl,
        "angles",
        format!(
            "{cam_yaw} {cam_pitch} {} {}",
            local_player.aim_yaw_deg, local_player.aim_pitch_deg
        ),
    );
    push_kv(&mut pl, "on_ground", fmt_bool(local_player.on_ground));
    push_kv(&mut pl, "crouching", fmt_bool(local_player.crouching));
    push_kv(&mut pl, "knockback_time", local_player.knockback_time.to_string());
    push_kv(&mut pl, "landing_time", local_player.landing_time.to_string());
    push_kv(&mut pl, "health", local_player.health.to_string());
    push_kv(&mut pl, "armor", local_player.armor.to_string());
    push_kv(&mut pl, "frags", local_player.frags.to_string());
    push_kv(&mut pl, "deaths", local_player.deaths.to_string());
    push_kv(
        &mut pl,
        "team",
        match local_player.team {
            Some(Team::Blue) => "0",
            Some(Team::Red) => "1",
            None => "none",
        },
    );
    push_kv(&mut pl, "active_weapon", local_player.active_weapon.to_string());
    push_kv(&mut pl, "owned_weapons", owned_mask(&local_player.owned_weapons).to_string());
    push_kv(
        &mut pl,
        "ammo",
        local_player.ammo.iter().map(i32::to_string).collect::<Vec<_>>().join(" "),
    );
    push_kv(&mut pl, "fire_cooldown", local_player.fire_cooldown.to_string());
    push_kv(
        &mut pl,
        "pending_weapon_switch",
        fmt_opt_usize(local_player.pending_weapon_switch),
    );
    push_kv(&mut pl, "medipacks", local_player.medipacks.to_string());
    push_kv(&mut pl, "god", fmt_bool(local_player.god));
    push_kv(&mut pl, "noclip", fmt_bool(local_player.noclip));
    push_kv(&mut pl, "notarget", fmt_bool(local_player.notarget));
    push_kv(&mut pl, "fly", fmt_bool(local_player.fly));
    push_kv(&mut pl, "boomer_timer", local_player.boomer_timer.to_string());
    push_kv(&mut pl, "protector_timer", local_player.protector_timer.to_string());
    push_kv(
        &mut pl,
        "protector_regen_timer",
        local_player.protector_regen_timer.to_string(),
    );
    push_kv(&mut pl, "fatality_timer", local_player.fatality_timer.to_string());
    push_kv(&mut pl, "water_level", local_player.water_level.to_string());
    push_kv(&mut pl, "air_deadline", local_player.air_deadline.to_string());
    push_kv(&mut pl, "liquid_pain_until", local_player.liquid_pain_until.to_string());
    push_kv(&mut pl, "drown_damage", local_player.drown_damage.to_string());
    push_kv(&mut pl, "hurt_cooldown", local_player.hurt_cooldown.to_string());
    push_kv(&mut pl, "teleport_cooldown", local_player.teleport_cooldown.to_string());
    push_kv(&mut pl, "jumppad_cooldown", local_player.jumppad_cooldown.to_string());
    push_kv(
        &mut pl,
        "tactical_bleed",
        local_player.tactical_bleed.iter().map(i8::to_string).collect::<Vec<_>>().join(" "),
    );
    push_kv(
        &mut pl,
        "tactical_bleed_accum",
        local_player.tactical_bleed_accum.to_string(),
    );
    push_kv(
        &mut pl,
        "tactical_bleed_drop_timer",
        local_player.tactical_bleed_drop_timer.to_string(),
    );
    push_kv(
        &mut pl,
        "tactical_organ_damage",
        local_player
            .tactical_organ_damage
            .iter()
            .map(i16::to_string)
            .collect::<Vec<_>>()
            .join(" "),
    );
    push_kv(
        &mut pl,
        "body_group_damage",
        local_player
            .body_group_damage
            .iter()
            .map(f32::to_string)
            .collect::<Vec<_>>()
            .join(" "),
    );
    push_kv(
        &mut pl,
        "body_group_levels",
        local_player
            .body_group_levels
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(" "),
    );
    push_kv(
        &mut pl,
        "death_cam",
        match local_player.death_cam {
            Some(dc) => format!("{} {}", dc.elapsed, dc.yaw),
            None => "none".to_string(),
        },
    );
    push_kv(
        &mut pl,
        "respawn_input_locked",
        fmt_bool(local_player.respawn_input_locked),
    );
    push_kv(&mut pl, "death_gibbed", fmt_bool(local_player.death_gibbed));
    push_kv(&mut pl, "death_raw_health", local_player.death_raw_health.to_string());
    blocks.push(ObjectBlock { pairs: pl });

    // 4. lifts (doors, plats, trains)
    for (idx, lift) in world.lifts.iter().enumerate() {
        let mut p = Vec::new();
        push_kv(&mut p, "classname", "lift");
        push_kv(&mut p, "index", idx.to_string());
        push_kv(&mut p, "submodel", lift.submodel.to_string());
        push_kv(&mut p, "offset", lift.offset.to_string());
        push_kv(&mut p, "phase", fmt_phase(lift.phase));
        push_kv(&mut p, "bounds_min", fmt_vec3(lift.bounds_min));
        push_kv(&mut p, "bounds_max", fmt_vec3(lift.bounds_max));
        push_kv(&mut p, "waypoint_idx", lift.waypoint_idx.to_string());
        push_kv(&mut p, "waypoint_wait", lift.waypoint_wait.to_string());
        push_kv(&mut p, "train_time", lift.train_time.to_string());
        push_kv(&mut p, "train_leg", fmt_leg_vec3(lift.train_leg));
        push_kv(&mut p, "correction", fmt_pair_f32(lift.correction));
        push_kv(&mut p, "door_time", lift.door_time.to_string());
        push_kv(&mut p, "door_leg", fmt_pair_f32(lift.door_leg));
        push_kv(&mut p, "door_correction", fmt_pair_f32(lift.door_correction));
        push_kv(&mut p, "trigger_cooldown_until", lift.trigger_cooldown_until.to_string());
        push_kv(&mut p, "damage_cooldown", lift.damage_cooldown.to_string());
        push_kv(&mut p, "portal_open", fmt_bool(lift.portal_open));
        blocks.push(ObjectBlock { pairs: p });
    }

    // 5. rotators (enter fan, rotating doors, etc.)
    for (idx, rot) in world.rotators.iter().enumerate() {
        let mut p = Vec::new();
        push_kv(&mut p, "classname", "rotator");
        push_kv(&mut p, "index", idx.to_string());
        push_kv(&mut p, "submodel", rot.submodel.to_string());
        push_kv(&mut p, "active", fmt_bool(rot.active));
        push_kv(&mut p, "base_angle", rot.base_angle.to_string());
        push_kv(&mut p, "changed_at", rot.changed_at.to_string());
        push_kv(&mut p, "simulation_time", fmt_opt_f32(rot.simulation_time));
        push_kv(&mut p, "door_phase", fmt_phase(rot.door_phase));
        push_kv(&mut p, "door_angle", rot.door_angle.to_string());
        push_kv(&mut p, "portal_open", fmt_bool(rot.portal_open));
        blocks.push(ObjectBlock { pairs: p });
    }

    // 6. rotator_triggers
    if !world.rotator_triggers.is_empty() {
        let inside = world
            .rotator_triggers
            .iter()
            .map(|t| if t.inside { "1" } else { "0" })
            .collect::<Vec<_>>()
            .join(" ");
        blocks.push(ObjectBlock {
            pairs: vec![
                ("classname".into(), "rotator_triggers".into()),
                ("inside".into(), inside),
            ],
        });
    }

    // 7. pending_triggers
    for pt in &world.pending_triggers {
        blocks.push(ObjectBlock {
            pairs: vec![
                ("classname".into(), "pending_trigger".into()),
                ("target".into(), pt.target.clone()),
                ("fire_time".into(), pt.fire_time.to_string()),
            ],
        });
    }

    // 8. breakables
    for (idx, brk) in world.breakables.iter().enumerate() {
        let mut p = Vec::new();
        push_kv(&mut p, "classname", "breakable");
        push_kv(&mut p, "index", idx.to_string());
        push_kv(&mut p, "model", brk.model.to_string());
        push_kv(&mut p, "broken", fmt_bool(brk.broken));
        push_kv(&mut p, "health", brk.health.to_string());
        push_kv(&mut p, "respawn_timer", brk.respawn_timer.to_string());
        blocks.push(ObjectBlock { pairs: p });
    }

    // 9. pickups (static & dropped)
    let mut static_idx = 0usize;
    for pickup in &world.pickups {
        if let Some(despawn) = pickup.despawn_timer {
            let mut p = Vec::new();
            push_kv(&mut p, "classname", "pickup_dropped");
            push_kv(&mut p, "origin", fmt_vec3(pickup.origin));
            push_kv(&mut p, "yaw", pickup.yaw.to_string());
            push_kv(&mut p, "kind", fmt_pickup_kind(pickup.kind));
            push_kv(&mut p, "despawn_timer", despawn.to_string());
            push_kv(&mut p, "mins", fmt_vec3(pickup.mins));
            push_kv(&mut p, "maxs", fmt_vec3(pickup.maxs));
            blocks.push(ObjectBlock { pairs: p });
        } else {
            blocks.push(ObjectBlock {
                pairs: vec![
                    ("classname".into(), "pickup_static".into()),
                    ("index".into(), static_idx.to_string()),
                    ("respawn_timer".into(), pickup.respawn_timer.to_string()),
                ],
            });
            static_idx += 1;
        }
    }

    // 10. bots
    for bot in &world.bots {
        let mut p = Vec::new();
        push_kv(&mut p, "classname", "bot");
        push_kv(&mut p, "spec", bot.roster.format_spec());
        push_kv(&mut p, "feet", fmt_vec3(bot.feet));
        push_kv(&mut p, "yaw", bot.yaw.to_string());
        push_kv(&mut p, "aim_pitch", bot.aim_pitch.to_string());
        push_kv(&mut p, "velocity", fmt_vec3(bot.velocity));
        push_kv(&mut p, "on_ground", fmt_bool(bot.on_ground));
        push_kv(&mut p, "partial_ground", fmt_bool(bot.partial_ground));
        push_kv(&mut p, "crouching", fmt_bool(bot.crouching));
        push_kv(&mut p, "health", bot.health.to_string());
        push_kv(&mut p, "armor", bot.armor.to_string());
        push_kv(&mut p, "frags", bot.frags.to_string());
        push_kv(&mut p, "deaths", bot.deaths.to_string());
        push_kv(&mut p, "respawn_timer", bot.respawn_timer.to_string());
        push_kv(&mut p, "gibbed", fmt_bool(bot.gibbed));
        push_kv(&mut p, "death_raw_health", bot.death_raw_health.to_string());
        push_kv(&mut p, "death_variant", bot.death_variant.to_string());
        push_kv(&mut p, "active_weapon", bot.active_weapon.to_string());
        push_kv(&mut p, "owned_weapons", owned_mask(&bot.owned_weapons).to_string());
        push_kv(
            &mut p,
            "ammo",
            bot.ammo.iter().map(i32::to_string).collect::<Vec<_>>().join(" "),
        );
        push_kv(&mut p, "fire_cooldown", bot.fire_cooldown.to_string());
        push_kv(&mut p, "knockback_time", bot.knockback_time.to_string());
        push_kv(&mut p, "landing_time", bot.landing_time.to_string());
        push_kv(&mut p, "water_level", bot.water_level.to_string());
        push_kv(&mut p, "air_timer", bot.air_timer.to_string());
        push_kv(&mut p, "drown_tick_timer", bot.drown_tick_timer.to_string());
        push_kv(&mut p, "teleport_cooldown", bot.teleport_cooldown.to_string());
        push_kv(&mut p, "jumppad_cooldown", bot.jumppad_cooldown.to_string());
        push_kv(&mut p, "hurt_cooldown", bot.hurt_cooldown.to_string());
        push_kv(
            &mut p,
            "hit_location_damage",
            bot.hit_location_damage.iter().map(i16::to_string).collect::<Vec<_>>().join(" "),
        );
        push_kv(
            &mut p,
            "hit_location_bleed",
            bot.hit_location_bleed.iter().map(i8::to_string).collect::<Vec<_>>().join(" "),
        );
        blocks.push(ObjectBlock { pairs: p });
    }

    // 11. domination
    if !world.dom_points.is_empty() || world.dom_scores != [0, 0] {
        let clock = world.dom_clock.snapshot();
        let owners = world
            .dom_points
            .iter()
            .map(|pt| pt.owner_team.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        blocks.push(ObjectBlock {
            pairs: vec![
                ("classname".into(), "domination".into()),
                ("scores".into(), format!("{} {}", world.dom_scores[0], world.dom_scores[1])),
                (
                    "clock".into(),
                    format!("{} {} {} {}", clock[0], clock[1], clock[2], clock[3]),
                ),
                ("owners".into(), owners),
            ],
        });
    }

    // 12. ctf
    if let Some(ctf) = &match_state.ctf {
        let personal = ctf
            .personal_captures
            .iter()
            .map(|(id, c)| format!("{id}:{c}"))
            .collect::<Vec<_>>()
            .join(" ");
        blocks.push(ObjectBlock {
            pairs: vec![
                ("classname".into(), "ctf".into()),
                ("assault".into(), fmt_bool(ctf.assault)),
                ("captures".into(), format!("{} {}", ctf.captures[0], ctf.captures[1])),
                ("personal_captures".into(), personal),
                ("flag0".into(), fmt_flag_state(ctf.flags[0])),
                ("flag1".into(), fmt_flag_state(ctf.flags[1])),
            ],
        });
    }

    // 13. projectiles
    for proj in &match_state.projectiles {
        let owner_actor = match proj.owner_actor {
            Some(ActorId::Player(_)) => "player".to_string(),
            Some(ActorId::Bot(id)) => format!("bot:{}", id.slot()),
            None => "none".to_string(),
        };
        let launch_angles = match proj.launch_angles {
            Some([p, y]) => format!("{p} {y}"),
            None => "none".to_string(),
        };
        blocks.push(ObjectBlock {
            pairs: vec![
                ("classname".into(), "projectile".into()),
                ("weapon_idx".into(), proj.weapon_idx.to_string()),
                ("pos".into(), fmt_vec3(proj.pos)),
                ("vel".into(), fmt_vec3(proj.vel)),
                ("gravity".into(), proj.gravity.to_string()),
                ("bounce".into(), fmt_bool(proj.bounce)),
                ("color".into(), fmt_vec3(proj.color)),
                ("ttl".into(), proj.ttl.to_string()),
                ("in_water".into(), fmt_bool(proj.in_water)),
                ("spawn_time".into(), proj.spawn_time.to_string()),
                ("next_trail_time".into(), proj.next_trail_time.to_string()),
                ("owner_actor".into(), owner_actor),
                ("owner_bot".into(), fmt_opt_usize(proj.owner_bot)),
                ("launch_angles".into(), launch_angles),
            ],
        });
    }

    blocks
}

/// Parses and validates the `native_header` and `cvars` blocks from a `ShineNative.sav` stream.
pub fn parse_native_header(
    blocks: &[ObjectBlock],
) -> Result<(NativeSaveHeader, Vec<(String, String)>), String> {
    let hdr = blocks
        .iter()
        .find(|b| b.classname() == Some("native_header"))
        .ok_or_else(|| "Missing native_header block in save file".to_string())?;
    let version: u32 = hdr
        .get("version")
        .ok_or_else(|| "Missing save version".to_string())?
        .parse()
        .map_err(|e| format!("Invalid save version: {e}"))?;
    if version != NATIVE_SAVE_VERSION {
        return Err(format!(
            "Unsupported ShineNative save version {version} (expected {NATIVE_SAVE_VERSION})"
        ));
    }
    let map_name = hdr
        .get("map_name")
        .ok_or_else(|| "Missing map_name in save file".to_string())?
        .to_string();
    let spawn_cursors = hdr
        .get("spawn_cursors")
        .and_then(|s| {
            let mut it = s.split_whitespace();
            Some([
                it.next()?.parse().ok()?,
                it.next()?.parse().ok()?,
                it.next()?.parse().ok()?,
            ])
        })
        .unwrap_or([0; 3]);
    let match_outcome = hdr
        .get("match_outcome")
        .and_then(|s| parse_outcome(s, PlayerId::from_raw(0, 1)));
    let header = NativeSaveHeader {
        version,
        map_name,
        mission_index: hdr.get("mission_index").and_then(parse_opt_usize),
        mission_title: hdr.get("mission_title").unwrap_or("").to_string(),
        task_type: hdr.get("task_type").unwrap_or("Deathmatch").to_string(),
        sv_game_type: hdr.get("sv_game_type").unwrap_or("DM").to_string(),
        sv_rule_profile: hdr.get("sv_rule_profile").unwrap_or("Custom").to_string(),
        sv_rule_task: hdr.get("sv_rule_task").unwrap_or("None").to_string(),
        sv_rule_task_num: hdr
            .get("sv_rule_task_num")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0),
        score_limit: hdr.get("score_limit").and_then(parse_opt_i32),
        time_limit_secs: hdr.get("time_limit_secs").and_then(parse_opt_f32),
        bot_skill: hdr.get("bot_skill").and_then(|s| s.parse().ok()).unwrap_or(0),
        match_elapsed: hdr
            .get("match_elapsed")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0),
        offline_paused: hdr
            .get("offline_paused")
            .and_then(parse_bool)
            .unwrap_or(false),
        rotator_time: hdr
            .get("rotator_time")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0),
        hurt_clock: hdr
            .get("hurt_clock")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0),
        gravity: hdr
            .get("gravity")
            .and_then(|s| s.parse().ok())
            .unwrap_or(800.0),
        fast_rand_idx: hdr
            .get("fast_rand_idx")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0),
        spawn_cursors,
        entity_slot_time: hdr
            .get("entity_slot_time")
            .and_then(|s| s.parse().ok())
            .unwrap_or(1.1),
        match_outcome,
    };

    let mut cvars = Vec::new();
    if let Some(cblock) = blocks.iter().find(|b| b.classname() == Some("cvars")) {
        for (k, v) in &cblock.pairs {
            if !k.eq_ignore_ascii_case("classname") {
                cvars.push((k.clone(), v.clone()));
            }
        }
    }
    Ok((header, cvars))
}

/// Extracts the saved bot roster entries so callers can spawn matching 3D models
/// and team skins before calling [`apply_world_and_match_blocks`].
pub fn extract_bot_roster(blocks: &[ObjectBlock]) -> Vec<BotRosterEntry> {
    blocks
        .iter()
        .filter(|b| b.classname() == Some("bot"))
        .filter_map(|b| BotRosterEntry::parse(b.get("spec")?.as_bytes()))
        .collect()
}

/// Restores the saved world, match, entities, bots, objectives, projectiles, and
/// local player state onto a freshly loaded map. Returns `Some((cam_yaw, cam_pitch))`
/// when a `player` block was applied.
pub fn apply_world_and_match_blocks(
    world: &mut MapWorld,
    match_state: &mut MatchState,
    local_player_id: PlayerId,
    blocks: &[ObjectBlock],
) -> Result<Option<(f32, f32)>, String> {
    let (header, _) = parse_native_header(blocks)?;

    // Restore match metadata
    match_state.mission_title = header.mission_title;
    match_state.task_type = header.task_type;
    match_state.score_limit = header.score_limit;
    match_state.time_limit_secs = header.time_limit_secs;
    match_state.mission_index = header.mission_index;
    match_state.briefing_text = None;
    match_state.bot_skill = header.bot_skill;
    match_state.match_elapsed = header.match_elapsed;
    match_state.offline_paused = header.offline_paused;
    match_state.match_outcome = blocks
        .iter()
        .find(|b| b.classname() == Some("native_header"))
        .and_then(|h| h.get("match_outcome"))
        .and_then(|s| parse_outcome(s, local_player_id));

    // Restore world globals
    world.rotator_time = header.rotator_time;
    world.hurt_clock = header.hurt_clock;
    world.gravity = header.gravity;
    world.sv_game_type = header.sv_game_type;
    world.fast_rand_idx = header.fast_rand_idx;
    for (i, &c) in header.spawn_cursors.iter().enumerate() {
        world.spawn_cursors[i].set(c);
    }
    world.entity_slots.time = header.entity_slot_time;
    world.last_time.set(header.match_elapsed);

    // Restore lifts (doors, plats, trains)
    for blk in blocks.iter().filter(|b| b.classname() == Some("lift")) {
        let Some(idx) = blk.get("index").and_then(|s| s.parse::<usize>().ok()) else {
            continue;
        };
        let Some(lift) = world.lifts.get_mut(idx) else {
            continue;
        };
        if let Some(sub) = blk.get("submodel").and_then(|s| s.parse::<usize>().ok())
            && sub != lift.submodel
        {
            continue;
        }
        if let Some(v) = blk.get("offset").and_then(|s| s.parse().ok()) {
            lift.offset = v;
        }
        if let Some(v) = blk.get("phase").and_then(parse_phase) {
            lift.phase = v;
        }
        if let Some(v) = blk.get("bounds_min").and_then(parse_vec3) {
            lift.bounds_min = v;
        }
        if let Some(v) = blk.get("bounds_max").and_then(parse_vec3) {
            lift.bounds_max = v;
        }
        if let Some(v) = blk.get("waypoint_idx").and_then(|s| s.parse().ok()) {
            lift.waypoint_idx = v;
        }
        if let Some(v) = blk.get("waypoint_wait").and_then(|s| s.parse().ok()) {
            lift.waypoint_wait = v;
        }
        if let Some(v) = blk.get("train_time").and_then(|s| s.parse().ok()) {
            lift.train_time = v;
        }
        if let Some(s) = blk.get("train_leg") {
            lift.train_leg = parse_leg_vec3(s);
        }
        if let Some(s) = blk.get("correction") {
            lift.correction = parse_pair_f32(s);
        }
        if let Some(v) = blk.get("door_time").and_then(|s| s.parse().ok()) {
            lift.door_time = v;
        }
        if let Some(s) = blk.get("door_leg") {
            lift.door_leg = parse_pair_f32(s);
        }
        if let Some(s) = blk.get("door_correction") {
            lift.door_correction = parse_pair_f32(s);
        }
        if let Some(v) = blk.get("trigger_cooldown_until").and_then(|s| s.parse().ok()) {
            lift.trigger_cooldown_until = v;
        }
        if let Some(v) = blk.get("damage_cooldown").and_then(|s| s.parse().ok()) {
            lift.damage_cooldown = v;
        }
        if let Some(v) = blk.get("portal_open").and_then(parse_bool) {
            lift.portal_open = v;
        }
    }

    // Restore rotators (enter fan, rotating doors, etc.)
    for blk in blocks.iter().filter(|b| b.classname() == Some("rotator")) {
        let Some(idx) = blk.get("index").and_then(|s| s.parse::<usize>().ok()) else {
            continue;
        };
        let Some(rot) = world.rotators.get_mut(idx) else {
            continue;
        };
        if let Some(sub) = blk.get("submodel").and_then(|s| s.parse::<usize>().ok())
            && sub != rot.submodel
        {
            continue;
        }
        if let Some(v) = blk.get("active").and_then(parse_bool) {
            rot.active = v;
        }
        if let Some(v) = blk.get("base_angle").and_then(|s| s.parse().ok()) {
            rot.base_angle = v;
        }
        if let Some(v) = blk.get("changed_at").and_then(|s| s.parse().ok()) {
            rot.changed_at = v;
        }
        if let Some(s) = blk.get("simulation_time") {
            rot.simulation_time = parse_opt_f32(s);
        }
        if let Some(v) = blk.get("door_phase").and_then(parse_phase) {
            rot.door_phase = v;
        }
        if let Some(v) = blk.get("door_angle").and_then(|s| s.parse().ok()) {
            rot.door_angle = v;
        }
        if let Some(v) = blk.get("portal_open").and_then(parse_bool) {
            rot.portal_open = v;
        }
    }

    // Rebuild area portal graph cleanly from restored lift + rotator states
    world.area_portals.connections.fill(0);
    for lift in &world.lifts {
        if lift.portal_open
            && let Some((a, b)) = lift.portal_areas
        {
            world.area_portals.set_portal(a, b, true);
        }
    }
    for rot in &world.rotators {
        if rot.portal_open
            && let Some((a, b)) = rot.portal_areas
        {
            world.area_portals.set_portal(a, b, true);
        }
    }
    world.area_portals.rebuild_flood();

    // Restore rotator triggers
    if let Some(tb) = blocks.iter().find(|b| b.classname() == Some("rotator_triggers"))
        && let Some(inside) = tb.get("inside")
    {
        for (trig, tok) in world.rotator_triggers.iter_mut().zip(inside.split_whitespace()) {
            if let Some(b) = parse_bool(tok) {
                trig.inside = b;
            }
        }
    }

    // Restore pending triggers
    world.pending_triggers.clear();
    for blk in blocks.iter().filter(|b| b.classname() == Some("pending_trigger")) {
        if let (Some(target), Some(fire_time)) = (
            blk.get("target"),
            blk.get("fire_time").and_then(|s| s.parse().ok()),
        ) {
            world.pending_triggers.push(PendingTrigger {
                target: target.to_string(),
                fire_time,
            });
        }
    }

    // Restore breakables
    for blk in blocks.iter().filter(|b| b.classname() == Some("breakable")) {
        let Some(idx) = blk.get("index").and_then(|s| s.parse::<usize>().ok()) else {
            continue;
        };
        let Some(brk) = world.breakables.get_mut(idx) else {
            continue;
        };
        if let Some(m) = blk.get("model").and_then(|s| s.parse::<usize>().ok())
            && m != brk.model
        {
            continue;
        }
        if let Some(v) = blk.get("broken").and_then(parse_bool) {
            brk.broken = v;
        }
        if let Some(v) = blk.get("health").and_then(|s| s.parse().ok()) {
            brk.health = v;
        }
        if let Some(v) = blk.get("respawn_timer").and_then(|s| s.parse().ok()) {
            brk.respawn_timer = v;
        }
    }

    // Restore static and dropped pickups
    world.pickups.retain(|p| p.despawn_timer.is_none());
    for p in &mut world.pickups {
        p.respawn_timer = 0.0;
    }
    for blk in blocks.iter().filter(|b| b.classname() == Some("pickup_static")) {
        if let (Some(idx), Some(timer)) = (
            blk.get("index").and_then(|s| s.parse::<usize>().ok()),
            blk.get("respawn_timer").and_then(|s| s.parse().ok()),
        ) && let Some(p) = world.pickups.get_mut(idx)
        {
            p.respawn_timer = timer;
        }
    }
    for blk in blocks.iter().filter(|b| b.classname() == Some("pickup_dropped")) {
        let Some(origin) = blk.get("origin").and_then(parse_vec3) else {
            continue;
        };
        let Some(kind) = blk.get("kind").and_then(parse_pickup_kind) else {
            continue;
        };
        let yaw = blk.get("yaw").and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let despawn = blk
            .get("despawn_timer")
            .and_then(|s| s.parse().ok())
            .unwrap_or(45.0);
        let mins = blk
            .get("mins")
            .and_then(parse_vec3)
            .unwrap_or([-15.0, -15.0, -15.0]);
        let maxs = blk
            .get("maxs")
            .and_then(parse_vec3)
            .unwrap_or([15.0, 15.0, 15.0]);
        let model_index = world
            .pickups
            .iter()
            .find(|p| match (p.kind, kind) {
                (PickupKind::Weapon { weapon_idx: a, .. }, PickupKind::Weapon { weapon_idx: b, .. }) => a == b,
                (PickupKind::Ammo { weapon_idx: a, .. }, PickupKind::Ammo { weapon_idx: b, .. }) => a == b,
                (PickupKind::Health { amount: a, .. }, PickupKind::Health { amount: b, .. }) => a == b,
                (PickupKind::Armor { amount: a, .. }, PickupKind::Armor { amount: b, .. }) => a == b,
                (PickupKind::Powerup(a), PickupKind::Powerup(b)) => a == b,
                (PickupKind::Medipack, PickupKind::Medipack) => true,
                _ => false,
            })
            .map(|p| p.model_index)
            .unwrap_or(usize::MAX);
        let slot = world.entity_slots.allocate(world.entity_slots.time);
        world.pickups.push(PickupItem {
            entity_slot: slot,
            origin,
            yaw,
            kind,
            model_index,
            respawn_timer: 0.0,
            despawn_timer: Some(despawn),
            drop_to_floor: false,
            mins,
            maxs,
        });
    }

    // Restore live bot state onto already-spawned bots
    for (bot, blk) in world
        .bots
        .iter_mut()
        .zip(blocks.iter().filter(|b| b.classname() == Some("bot")))
    {
        if let Some(v) = blk.get("feet").and_then(parse_vec3) {
            bot.feet = v;
        }
        if let Some(v) = blk.get("yaw").and_then(|s| s.parse().ok()) {
            bot.yaw = v;
        }
        if let Some(v) = blk.get("aim_pitch").and_then(|s| s.parse().ok()) {
            bot.aim_pitch = v;
        }
        if let Some(v) = blk.get("velocity").and_then(parse_vec3) {
            bot.velocity = v;
        }
        if let Some(v) = blk.get("on_ground").and_then(parse_bool) {
            bot.on_ground = v;
        }
        if let Some(v) = blk.get("partial_ground").and_then(parse_bool) {
            bot.partial_ground = v;
        }
        if let Some(v) = blk.get("crouching").and_then(parse_bool) {
            bot.crouching = v;
        }
        if let Some(v) = blk.get("health").and_then(|s| s.parse().ok()) {
            bot.health = v;
        }
        if let Some(v) = blk.get("armor").and_then(|s| s.parse().ok()) {
            bot.armor = v;
        }
        if let Some(v) = blk.get("frags").and_then(|s| s.parse().ok()) {
            bot.frags = v;
        }
        if let Some(v) = blk.get("deaths").and_then(|s| s.parse().ok()) {
            bot.deaths = v;
        }
        if let Some(v) = blk.get("respawn_timer").and_then(|s| s.parse().ok()) {
            bot.respawn_timer = v;
        }
        if let Some(v) = blk.get("gibbed").and_then(parse_bool) {
            bot.gibbed = v;
        }
        if let Some(v) = blk.get("death_raw_health").and_then(|s| s.parse().ok()) {
            bot.death_raw_health = v;
        }
        if let Some(v) = blk.get("death_variant").and_then(|s| s.parse().ok()) {
            bot.death_variant = v;
        }
        if let Some(v) = blk.get("active_weapon").and_then(|s| s.parse::<usize>().ok()) {
            bot.active_weapon = v.min(bot.owned_weapons.len() - 1);
        }
        if let Some(mask) = blk.get("owned_weapons").and_then(|s| s.parse::<u32>().ok()) {
            for (i, slot) in bot.owned_weapons.iter_mut().enumerate() {
                *slot = (mask & (1 << i)) != 0;
            }
        }
        if let Some(ammo) = blk.get("ammo") {
            for (i, tok) in ammo.split_whitespace().take(bot.ammo.len()).enumerate() {
                if let Ok(v) = tok.parse() {
                    bot.ammo[i] = v;
                }
            }
        }
        if let Some(v) = blk.get("fire_cooldown").and_then(|s| s.parse().ok()) {
            bot.fire_cooldown = v;
        }
        if let Some(v) = blk.get("knockback_time").and_then(|s| s.parse().ok()) {
            bot.knockback_time = v;
        }
        if let Some(v) = blk.get("landing_time").and_then(|s| s.parse().ok()) {
            bot.landing_time = v;
        }
        if let Some(v) = blk.get("water_level").and_then(|s| s.parse().ok()) {
            bot.water_level = v;
        }
        if let Some(v) = blk.get("air_timer").and_then(|s| s.parse().ok()) {
            bot.air_timer = v;
        }
        if let Some(v) = blk.get("drown_tick_timer").and_then(|s| s.parse().ok()) {
            bot.drown_tick_timer = v;
        }
        if let Some(v) = blk.get("teleport_cooldown").and_then(|s| s.parse().ok()) {
            bot.teleport_cooldown = v;
        }
        if let Some(v) = blk.get("jumppad_cooldown").and_then(|s| s.parse().ok()) {
            bot.jumppad_cooldown = v;
        }
        if let Some(v) = blk.get("hurt_cooldown").and_then(|s| s.parse().ok()) {
            bot.hurt_cooldown = v;
        }
        if let Some(s) = blk.get("hit_location_damage") {
            for (i, tok) in s.split_whitespace().take(4).enumerate() {
                if let Ok(v) = tok.parse() {
                    bot.hit_location_damage[i] = v;
                }
            }
        }
        if let Some(s) = blk.get("hit_location_bleed") {
            for (i, tok) in s.split_whitespace().take(4).enumerate() {
                if let Ok(v) = tok.parse() {
                    bot.hit_location_bleed[i] = v;
                }
            }
        }
    }

    // Restore domination state
    if let Some(db) = blocks.iter().find(|b| b.classname() == Some("domination")) {
        if let Some(s) = db.get("scores") {
            let mut it = s.split_whitespace();
            if let (Some(a), Some(b)) = (
                it.next().and_then(|v| v.parse().ok()),
                it.next().and_then(|v| v.parse().ok()),
            ) {
                world.dom_scores = [a, b];
            }
        }
        if let Some(s) = db.get("clock") {
            let mut it = s.split_whitespace();
            if let (Some(a), Some(b), Some(c), Some(d)) = (
                it.next().and_then(|v| v.parse().ok()),
                it.next().and_then(|v| v.parse().ok()),
                it.next().and_then(|v| v.parse().ok()),
                it.next().and_then(|v| v.parse().ok()),
            ) {
                world.dom_clock.restore([a, b, c, d]);
            }
        }
        if let Some(owners) = db.get("owners") {
            for (pt, tok) in world.dom_points.iter_mut().zip(owners.split_whitespace()) {
                if let Ok(owner) = tok.parse::<u8>() {
                    pt.owner_team = owner;
                }
            }
        }
    }

    // Restore CTF state
    if let Some(cb) = blocks.iter().find(|b| b.classname() == Some("ctf"))
        && let Some(ctf) = match_state.ctf.as_mut()
    {
        if let Some(v) = cb.get("assault").and_then(parse_bool) {
            ctf.assault = v;
        }
        if let Some(s) = cb.get("captures") {
            let mut it = s.split_whitespace();
            if let (Some(a), Some(b)) = (
                it.next().and_then(|v| v.parse().ok()),
                it.next().and_then(|v| v.parse().ok()),
            ) {
                ctf.captures = [a, b];
            }
        }
        ctf.personal_captures.clear();
        if let Some(s) = cb.get("personal_captures") {
            for pair in s.split_whitespace() {
                if let Some((id_s, c_s)) = pair.split_once(':')
                    && let (Ok(id), Ok(c)) = (id_s.parse::<usize>(), c_s.parse::<i32>())
                {
                    ctf.personal_captures.insert(id, c);
                }
            }
        }
        if let Some(f0) = cb.get("flag0").and_then(parse_flag_state) {
            ctf.flags[0] = f0;
        }
        if let Some(f1) = cb.get("flag1").and_then(parse_flag_state) {
            ctf.flags[1] = f1;
        }
    }

    // Restore projectiles
    match_state.projectiles.clear();
    for blk in blocks.iter().filter(|b| b.classname() == Some("projectile")) {
        let Some(pos) = blk.get("pos").and_then(parse_vec3) else {
            continue;
        };
        let Some(vel) = blk.get("vel").and_then(parse_vec3) else {
            continue;
        };
        let owner_bot = blk.get("owner_bot").and_then(parse_opt_usize);
        let owner_actor = match blk.get("owner_actor") {
            Some("player") => Some(ActorId::Player(local_player_id)),
            Some(s) if s.starts_with("bot:") => owner_bot
                .and_then(|idx| world.bots.get(idx))
                .map(|b| ActorId::Bot(b.entity_id)),
            _ => None,
        };
        let launch_angles = blk.get("launch_angles").and_then(parse_pair_f32).map(|(a, b)| [a, b]);
        let id = match_state.entity_ids.allocate();
        match_state.projectiles.push(Projectile {
            id,
            clock: ProjectileClock::default(),
            weapon_idx: blk.get("weapon_idx").and_then(|s| s.parse().ok()).unwrap_or(0),
            pos,
            vel,
            gravity: blk.get("gravity").and_then(|s| s.parse().ok()).unwrap_or(0.0),
            bounce: blk.get("bounce").and_then(parse_bool).unwrap_or(false),
            color: blk.get("color").and_then(parse_vec3).unwrap_or([1.0; 3]),
            ttl: blk.get("ttl").and_then(|s| s.parse().ok()).unwrap_or(1.0),
            in_water: blk.get("in_water").and_then(parse_bool).unwrap_or(false),
            spawn_time: blk.get("spawn_time").and_then(|s| s.parse().ok()).unwrap_or(0.0),
            next_trail_time: blk
                .get("next_trail_time")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.0),
            owner_actor,
            owner_bot,
            launch_angles,
        });
    }

    // Restore local player
    let mut cam_angles = None;
    if let Some(pb) = blocks.iter().find(|b| b.classname() == Some("player"))
        && let Some(p) = match_state.players.get_mut(local_player_id)
    {
        if let Some(v) = pb.get("origin").and_then(parse_vec3) {
            p.feet_pos = v;
        }
        if let Some(v) = pb.get("velocity").and_then(parse_vec3) {
            p.velocity = v;
        }
        if let Some(angles) = pb.get("angles") {
            let mut it = angles.split_whitespace();
            let cy = it.next().and_then(|v| v.parse::<f32>().ok());
            let cp = it.next().and_then(|v| v.parse::<f32>().ok());
            let ay = it.next().and_then(|v| v.parse::<f32>().ok());
            let ap = it.next().and_then(|v| v.parse::<f32>().ok());
            if let (Some(y), Some(pt)) = (cy, cp) {
                cam_angles = Some((y, pt));
                p.aim_yaw_deg = ay.unwrap_or(y);
                p.aim_pitch_deg = ap.unwrap_or(pt);
            }
        }
        if let Some(v) = pb.get("on_ground").and_then(parse_bool) {
            p.on_ground = v;
        }
        if let Some(v) = pb.get("crouching").and_then(parse_bool) {
            p.crouching = v;
        }
        if let Some(v) = pb.get("knockback_time").and_then(|s| s.parse().ok()) {
            p.knockback_time = v;
        }
        if let Some(v) = pb.get("landing_time").and_then(|s| s.parse().ok()) {
            p.landing_time = v;
        }
        if let Some(v) = pb.get("health").and_then(|s| s.parse().ok()) {
            p.health = v;
        }
        if let Some(v) = pb.get("armor").and_then(|s| s.parse().ok()) {
            p.armor = v;
        }
        if let Some(v) = pb.get("frags").and_then(|s| s.parse().ok()) {
            p.frags = v;
        }
        if let Some(v) = pb.get("deaths").and_then(|s| s.parse().ok()) {
            p.deaths = v;
        }
        if let Some(t) = pb.get("team") {
            p.team = match t {
                "0" => Some(Team::Blue),
                "1" => Some(Team::Red),
                _ => None,
            };
        }
        if let Some(v) = pb.get("active_weapon").and_then(|s| s.parse::<usize>().ok()) {
            p.active_weapon = v.min(p.owned_weapons.len() - 1);
        }
        if let Some(mask) = pb.get("owned_weapons").and_then(|s| s.parse::<u32>().ok()) {
            for (i, slot) in p.owned_weapons.iter_mut().enumerate() {
                *slot = (mask & (1 << i)) != 0;
            }
        }
        if let Some(ammo) = pb.get("ammo") {
            for (i, tok) in ammo.split_whitespace().take(p.ammo.len()).enumerate() {
                if let Ok(v) = tok.parse() {
                    p.ammo[i] = v;
                }
            }
        }
        if let Some(v) = pb.get("fire_cooldown").and_then(|s| s.parse().ok()) {
            p.fire_cooldown = v;
        }
        if let Some(s) = pb.get("pending_weapon_switch") {
            p.pending_weapon_switch = parse_opt_usize(s);
        }
        if p.health > 0 {
            p.weapon_switch = None;
        }
        if let Some(v) = pb.get("medipacks").and_then(|s| s.parse().ok()) {
            p.medipacks = v;
        }
        if let Some(v) = pb.get("god").and_then(parse_bool) {
            p.god = v;
        }
        if let Some(v) = pb.get("noclip").and_then(parse_bool) {
            p.noclip = v;
        }
        if let Some(v) = pb.get("notarget").and_then(parse_bool) {
            p.notarget = v;
        }
        if let Some(v) = pb.get("fly").and_then(parse_bool) {
            p.fly = v;
        }
        if let Some(v) = pb.get("boomer_timer").and_then(|s| s.parse().ok()) {
            p.boomer_timer = v;
        }
        if let Some(v) = pb.get("protector_timer").and_then(|s| s.parse().ok()) {
            p.protector_timer = v;
        }
        if let Some(v) = pb.get("protector_regen_timer").and_then(|s| s.parse().ok()) {
            p.protector_regen_timer = v;
        }
        if let Some(v) = pb.get("fatality_timer").and_then(|s| s.parse().ok()) {
            p.fatality_timer = v;
        }
        if let Some(v) = pb.get("water_level").and_then(|s| s.parse().ok()) {
            p.water_level = v;
        }
        if let Some(v) = pb.get("air_deadline").and_then(|s| s.parse().ok()) {
            p.air_deadline = v;
        }
        if let Some(v) = pb.get("liquid_pain_until").and_then(|s| s.parse().ok()) {
            p.liquid_pain_until = v;
        }
        if let Some(v) = pb.get("drown_damage").and_then(|s| s.parse().ok()) {
            p.drown_damage = v;
        }
        if let Some(v) = pb.get("hurt_cooldown").and_then(|s| s.parse().ok()) {
            p.hurt_cooldown = v;
        }
        if let Some(v) = pb.get("teleport_cooldown").and_then(|s| s.parse().ok()) {
            p.teleport_cooldown = v;
        }
        if let Some(v) = pb.get("jumppad_cooldown").and_then(|s| s.parse().ok()) {
            p.jumppad_cooldown = v;
        }
        if let Some(s) = pb.get("tactical_bleed") {
            for (i, tok) in s.split_whitespace().take(4).enumerate() {
                if let Ok(v) = tok.parse() {
                    p.tactical_bleed[i] = v;
                }
            }
        }
        if let Some(v) = pb.get("tactical_bleed_accum").and_then(|s| s.parse().ok()) {
            p.tactical_bleed_accum = v;
        }
        if let Some(v) = pb.get("tactical_bleed_drop_timer").and_then(|s| s.parse().ok()) {
            p.tactical_bleed_drop_timer = v;
        }
        if let Some(s) = pb.get("tactical_organ_damage") {
            for (i, tok) in s.split_whitespace().take(4).enumerate() {
                if let Ok(v) = tok.parse() {
                    p.tactical_organ_damage[i] = v;
                }
            }
        }
        if let Some(s) = pb.get("body_group_damage") {
            for (i, tok) in s.split_whitespace().take(8).enumerate() {
                if let Ok(v) = tok.parse() {
                    p.body_group_damage[i] = v;
                }
            }
        }
        if let Some(s) = pb.get("body_group_levels") {
            for (i, tok) in s.split_whitespace().take(8).enumerate() {
                if let Ok(v) = tok.parse() {
                    p.body_group_levels[i] = v;
                }
            }
        }
        if let Some(dc_s) = pb.get("death_cam") {
            p.death_cam = if dc_s.trim().eq_ignore_ascii_case("none") {
                None
            } else {
                let mut it = dc_s.split_whitespace();
                match (
                    it.next().and_then(|v| v.parse::<f64>().ok()),
                    it.next().and_then(|v| v.parse::<f32>().ok()),
                ) {
                    (Some(elapsed), Some(yaw)) => {
                        Some(crate::frontend::match_sim::DeathCamera { elapsed, yaw })
                    }
                    _ => None,
                }
            };
        }
        if let Some(v) = pb.get("respawn_input_locked").and_then(parse_bool) {
            p.respawn_input_locked = v;
        }
        if let Some(v) = pb.get("death_gibbed").and_then(parse_bool) {
            p.death_gibbed = v;
        }
        if let Some(v) = pb.get("death_raw_health").and_then(|s| s.parse().ok()) {
            p.death_raw_health = v;
        }
    }

    Ok(cam_angles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ctf::CtfMatch;
    use crate::engine::savegame::{parse_object_blocks, serialize_object_blocks};
    use crate::frontend::map_view::world::load_headless_map;
    use crate::frontend::map_view::WeaponRulesOverrides;

    fn test_data_dir() -> Option<std::path::PathBuf> {
        let dir = std::env::var_os("SHINE_TEST_DATA_DIRECTORY")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("../NMG/HTT/Data"));
        dir.is_dir().then_some(dir)
    }

    #[test]
    fn round_trips_enter_map_movers_fan_pickups_bots_and_player() {
        let Some(data) = test_data_dir() else {
            eprintln!("skipping save_state enter.SLV test (no data dir)");
            return;
        };
        let maps_dir = data.join("Maps");
        let mut world = load_headless_map("enter", &maps_dir, Some(&data)).expect("load enter.SLV");
        let roster = vec![BotRosterEntry::parse(b"Baster t=2 s=6 n=Rock Ray").unwrap()];
        let _ = world.spawn_bots_headless(&data, &roster, true);

        let mut match_state = MatchState::new(
            "Enter Test".into(),
            "SinglePlayer".into(),
            Some(10),
            Some(300.0),
            Some(0),
            None,
            None,
            2,
            WeaponRulesOverrides::default(),
        );
        let pid = match_state.players.insert(PlayerState::new_spawned(
            [123.5, -45.0, 24.0],
            b"fatman".to_vec(),
            Some(Team::Blue),
            None,
        ));
        match_state.match_elapsed = 42.25;
        match_state.offline_paused = false;

        // Mutate player
        {
            let p = match_state.players.get_mut(pid).unwrap();
            p.velocity = [10.0, -20.0, 5.0];
            p.aim_yaw_deg = 135.0;
            p.aim_pitch_deg = -12.5;
            p.health = 77;
            p.armor = 55;
            p.frags = 4;
            p.deaths = 1;
            p.active_weapon = 2;
            p.owned_weapons[2] = true;
            p.ammo[2] = 18;
            p.medipacks = 2;
            p.crouching = true;
            p.boomer_timer = 3.5;
            p.tactical_bleed = [1, 0, 2, 0];
        }

        // Mutate lift/door
        let saved_door_idx = if !world.lifts.is_empty() {
            let lift = &mut world.lifts[0];
            lift.offset = 32.0;
            lift.phase = LiftPhase::Waiting(1.5);
            lift.portal_open = true;
            if let Some((a, b)) = lift.portal_areas {
                world.area_portals.set_portal(a, b, true);
            }
            Some(0)
        } else {
            None
        };

        // Mutate rotator (enter fan!)
        world.rotator_time = 15.75;
        let saved_rot_angle = if !world.rotators.is_empty() {
            let rot = &mut world.rotators[0];
            rot.active = true;
            rot.base_angle = 45.0;
            rot.changed_at = 12.0;
            Some(rot.angle(world.rotator_time))
        } else {
            None
        };

        // Mutate breakable
        let saved_brk_idx = if !world.breakables.is_empty() {
            world.breakables[0].broken = true;
            world.breakables[0].health = 0.0;
            Some(0)
        } else {
            None
        };

        // Collect first ammo pickup and drop a weapon
        let collected_ammo_idx = world
            .pickups
            .iter()
            .position(|p| matches!(p.kind, PickupKind::Ammo { .. }));
        if let Some(idx) = collected_ammo_idx {
            world.pickups[idx].respawn_timer = 19.5;
        }
        world.drop_weapon_at([10.0, 20.0, 30.0], 2, 12);
        let expected_dropped_count = world
            .pickups
            .iter()
            .filter(|p| p.despawn_timer.is_some())
            .count();
        assert_eq!(expected_dropped_count, 1);

        // Mutate bot
        if let Some(bot) = world.bots.get_mut(0) {
            bot.feet = [50.0, 60.0, 70.0];
            bot.health = 63;
            bot.armor = 25;
            bot.frags = 3;
            bot.ammo[1] = 88;
        }

        // Add in-flight projectile
        let proj_id = match_state.entity_ids.allocate();
        match_state.projectiles.push(Projectile {
            id: proj_id,
            clock: ProjectileClock::default(),
            weapon_idx: 3,
            pos: [1.0, 2.0, 3.0],
            vel: [100.0, 0.0, 20.0],
            gravity: 400.0,
            bounce: true,
            color: [1.0, 0.5, 0.2],
            ttl: 1.75,
            in_water: false,
            spawn_time: 41.5,
            next_trail_time: 41.6,
            owner_actor: Some(ActorId::Player(pid)),
            owner_bot: None,
            launch_angles: Some([-10.0, 0.0]),
        });

        let header = NativeSaveHeader {
            version: NATIVE_SAVE_VERSION,
            map_name: "enter".into(),
            mission_index: Some(0),
            mission_title: match_state.mission_title.clone(),
            task_type: match_state.task_type.clone(),
            sv_game_type: "Single".into(),
            sv_rule_profile: "Custom".into(),
            sv_rule_task: "None".into(),
            sv_rule_task_num: 0.0,
            score_limit: match_state.score_limit,
            time_limit_secs: match_state.time_limit_secs,
            bot_skill: match_state.bot_skill,
            match_elapsed: match_state.match_elapsed,
            offline_paused: match_state.offline_paused,
            rotator_time: world.rotator_time,
            hurt_clock: world.hurt_clock,
            gravity: world.gravity,
            fast_rand_idx: world.fast_rand_idx,
            spawn_cursors: [
                world.spawn_cursors[0].get(),
                world.spawn_cursors[1].get(),
                world.spawn_cursors[2].get(),
            ],
            entity_slot_time: world.entity_slots.time,
            match_outcome: match_state.match_outcome,
        };
        let cvars = vec![("fov".to_string(), "95".to_string())];
        let blocks = export_world_and_match_blocks(
            &world,
            &match_state,
            match_state.players.get(pid).unwrap(),
            135.0,
            -12.5,
            &header,
            &cvars,
        );
        let serialized = serialize_object_blocks(&blocks);
        let parsed = parse_object_blocks(&serialized).expect("parse serialized save");

        let (parsed_hdr, parsed_cvars) = parse_native_header(&parsed).expect("parse header");
        assert_eq!(parsed_hdr.map_name, "enter");
        assert_eq!(parsed_cvars, cvars);
        let parsed_roster = extract_bot_roster(&parsed);
        assert_eq!(parsed_roster.len(), world.bots.len());

        // Restore onto a brand-new world
        let mut world2 = load_headless_map("enter", &maps_dir, Some(&data)).expect("reload enter.SLV");
        let _ = world2.spawn_bots_headless(&data, &parsed_roster, true);
        let mut match2 = MatchState::new(
            String::new(),
            "Deathmatch".into(),
            None,
            None,
            None,
            None,
            None,
            0,
            WeaponRulesOverrides::default(),
        );
        let pid2 = match2.players.insert(PlayerState::new_spawned(
            [0.0; 3],
            b"fatman".to_vec(),
            None,
            None,
        ));
        let cam = apply_world_and_match_blocks(&mut world2, &mut match2, pid2, &parsed)
            .expect("apply save");
        assert_eq!(cam, Some((135.0, -12.5)));

        let p2 = match2.players.get(pid2).unwrap();
        assert_eq!(p2.feet_pos, [123.5, -45.0, 24.0]);
        assert_eq!(p2.health, 77);
        assert_eq!(p2.armor, 55);
        assert_eq!(p2.active_weapon, 2);
        assert!(p2.owned_weapons[2]);
        assert_eq!(p2.ammo[2], 18);
        assert_eq!(p2.medipacks, 2);
        assert!(p2.crouching);
        assert_eq!(p2.tactical_bleed, [1, 0, 2, 0]);
        assert_eq!(match2.match_elapsed, 42.25);
        assert_eq!(match2.projectiles.len(), 1);
        assert_eq!(match2.projectiles[0].weapon_idx, 3);

        if let Some(idx) = saved_door_idx {
            assert_eq!(world2.lifts[idx].offset, 32.0);
            assert_eq!(world2.lifts[idx].phase, LiftPhase::Waiting(1.5));
            assert!(world2.lifts[idx].portal_open);
        }
        if let Some(angle) = saved_rot_angle {
            let restored_angle = world2.rotators[0].angle(world2.rotator_time);
            assert!((restored_angle - angle).abs() < 1e-3);
            world2.rotator_time += 0.5;
            let advanced = world2.rotators[0].angle(world2.rotator_time);
            assert_ne!(advanced, restored_angle, "fan must keep rotating after load");
        }
        if let Some(idx) = saved_brk_idx {
            assert!(world2.breakables[idx].broken);
            assert_eq!(world2.breakables[idx].health, 0.0);
        }
        if let Some(idx) = collected_ammo_idx {
            assert_eq!(world2.pickups[idx].respawn_timer, 19.5);
        }
        assert_eq!(
            world2.pickups.iter().filter(|p| p.despawn_timer.is_some()).count(),
            1
        );
        if let Some(bot) = world2.bots.get(0) {
            assert_eq!(bot.feet, [50.0, 60.0, 70.0]);
            assert_eq!(bot.health, 63);
            assert_eq!(bot.ammo[1], 88);
        }

        // Verify another uncollected ammo pickup can still be picked up after load
        if let Some(idx) = world2
            .pickups
            .iter()
            .position(|p| matches!(p.kind, PickupKind::Ammo { .. }) && p.respawn_timer <= 0.0)
        {
            let origin = world2.pickups[idx].origin;
            let p2 = match2.players.get_mut(pid2).unwrap();
            p2.feet_pos = [origin[0], origin[1], origin[2] - 8.0];
            p2.ammo.fill(0);
            let collected = world2.step_pickups_with_ammo(
                p2.feet_pos,
                p2.health,
                p2.armor,
                &p2.ammo,
                0.05,
            );
            assert!(
                collected.iter().any(|k| matches!(k, PickupKind::Ammo { .. })),
                "ammo pickup must register after load"
            );
            assert!(world2.pickups[idx].respawn_timer > 0.0, "ammo pickup timer must arm after load");
        }
    }

    #[test]
    fn round_trips_domination_and_ctf_objectives() {
        let Some(data) = test_data_dir() else {
            return;
        };
        let maps_dir = data.join("Maps");
        let mut world = load_headless_map("enter", &maps_dir, Some(&data)).expect("load enter.SLV");
        world.dom_scores = [17, 23];
        world.dom_clock.restore([10.0, 10.1, 12.0, 14.0]);
        if let Some(pt) = world.dom_points.get_mut(0) {
            pt.owner_team = 2;
        }
        let mut ctf = CtfMatch::new([0.0, 0.0, 0.0], [100.0, 0.0, 0.0]);
        ctf.captures = [2, 1];
        ctf.personal_captures.insert(0, 2);
        ctf.flags[1] = FlagState::Dropped {
            position: [55.0, 66.0, 77.0],
            remaining: 18.5,
        };
        let mut match_state = MatchState::new(
            "CTF Test".into(),
            "CTF".into(),
            Some(5),
            None,
            None,
            None,
            Some(ctf),
            1,
            WeaponRulesOverrides::default(),
        );
        let pid = match_state.players.insert(PlayerState::new_spawned(
            [0.0; 3],
            b"fatman".to_vec(),
            Some(Team::Blue),
            None,
        ));
        let header = NativeSaveHeader {
            version: NATIVE_SAVE_VERSION,
            map_name: "enter".into(),
            mission_index: None,
            mission_title: "CTF Test".into(),
            task_type: "CTF".into(),
            sv_game_type: "CTF".into(),
            sv_rule_profile: "Custom".into(),
            sv_rule_task: "None".into(),
            sv_rule_task_num: 0.0,
            score_limit: Some(5),
            time_limit_secs: None,
            bot_skill: 1,
            match_elapsed: 10.0,
            offline_paused: false,
            rotator_time: 0.0,
            hurt_clock: 0.0,
            gravity: 800.0,
            fast_rand_idx: 0,
            spawn_cursors: [0; 3],
            entity_slot_time: 1.1,
            match_outcome: None,
        };
        let blocks = export_world_and_match_blocks(
            &world,
            &match_state,
            match_state.players.get(pid).unwrap(),
            0.0,
            0.0,
            &header,
            &[],
        );
        let parsed = parse_object_blocks(&serialize_object_blocks(&blocks)).unwrap();
        let mut world2 = load_headless_map("enter", &maps_dir, Some(&data)).unwrap();
        let mut match2 = MatchState::new(
            String::new(),
            "CTF".into(),
            None,
            None,
            None,
            None,
            Some(CtfMatch::new([0.0, 0.0, 0.0], [100.0, 0.0, 0.0])),
            0,
            WeaponRulesOverrides::default(),
        );
        let pid2 = match2.players.insert(PlayerState::new_spawned(
            [0.0; 3],
            b"fatman".to_vec(),
            Some(Team::Blue),
            None,
        ));
        apply_world_and_match_blocks(&mut world2, &mut match2, pid2, &parsed).unwrap();
        assert_eq!(world2.dom_scores, [17, 23]);
        assert_eq!(world2.dom_clock.snapshot(), [10.0, 10.1, 12.0, 14.0]);
        let ctf2 = match2.ctf.as_ref().unwrap();
        assert_eq!(ctf2.captures, [2, 1]);
        assert_eq!(ctf2.personal_captures.get(&0), Some(&2));
        assert_eq!(
            ctf2.flags[1],
            FlagState::Dropped {
                position: [55.0, 66.0, 77.0],
                remaining: 18.5,
            }
        );
    }
}
