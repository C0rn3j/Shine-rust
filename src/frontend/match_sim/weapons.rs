//! Weapon state machine, switching, ammo slots, and per-player firing step.

use crate::engine::sim::{
    ActorId, CommandButtons, GameplayEvent, PlayerCommand, PlayerId, ScoreChangeReason,
    WeaponAnimCueKind,
};
use crate::frontend::map_view::{
    camera_axes, grenade_cycle_times, hitscan_max_distance,
    hitscan_tactical_spread, lcg_unit_f32, shotgun_cycle_times, LoadedMap, MultiHitscanHit,
    Projectile, WeaponRulesOverrides, PLAYER_EYE_HEIGHT, WEAPONS,
};

use super::combat::{apply_player_damage_raw, begin_player_death};
use super::state::{is_team_game, team_frag_delta, MatchState, PlayerState};
use super::step::MatchStepConfig;

pub fn handed_right_sign(weapon_hand: u8) -> f32 {
    match weapon_hand {
        1 => -1.0,
        2 => 0.0,
        _ => 1.0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WeaponSwitchState {
    Holster { target: usize, elapsed: f32 },
    Draw { elapsed: f32 },
}

impl WeaponSwitchState {
    pub fn upper_progress(self, weapon: usize, frame_time: f32) -> f32 {
        let (draw, elapsed) = match self {
            Self::Holster { elapsed, .. } => (false, elapsed),
            Self::Draw { elapsed } => (true, elapsed),
        };
        let duration = crate::frontend::map_view::weapon_switch_duration(weapon, draw, frame_time);
        let fraction = if duration > 0.0 { (elapsed / duration).clamp(0.0, 1.0) } else { 1.0 };
        (if draw { 0.5 } else { 0.0 }) + 0.5 * fraction
    }
}

pub fn shotgun_reload_event_crossed(previous: f32, current: f32, frame_time: f32) -> bool {
    let (fire_end, _) = shotgun_cycle_times(frame_time);
    previous < fire_end && current >= fire_end
}

pub fn grenade_reload_event_crossed(previous: f32, current: f32, frame_time: f32) -> bool {
    let (fire_end, _) = grenade_cycle_times(frame_time);
    previous < fire_end && current >= fire_end
}

pub fn single_shot_time(weapon: usize, ft: f32) -> Option<f32> {
    match weapon {
        0 | 3 | 4 | 5 => Some(ft),
        2 => Some(2.0 * ft),
        8 => Some(crate::frontend::map_view::sonic_cycle_times(ft).0),
        _ => None,
    }
}

pub fn is_weapon_busy(player: &PlayerState, frame_time: f32) -> bool {
    let ft = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    if matches!(player.weapon_switch, Some(WeaponSwitchState::Holster { .. })) {
        return true;
    }
    match player.active_weapon {
        1 => player.machinegun_release_elapsed.is_some()
            || player.weapon_fire_animation.is_some_and(|(w, e)| w == 1 && e < 2.0 * ft),
        6 => player.weapon_fire_animation.is_some_and(|(w, e)| w == 6 && e < 10.0 * ft),
        7 => player.weapon_fire_animation.is_some_and(|(w, e)| w == 7 && e < 10.0 * ft),
        _ => player.fire_cooldown > 0.0,
    }
}

pub fn request_weapon_switch(player: &mut PlayerState, target: usize, frame_time: f32) -> bool {
    if target >= 9 || !player.owned_weapons[target] || player.active_weapon == target {
        return false;
    }
    if let Some(WeaponSwitchState::Holster { target: cur_target, elapsed }) = player.weapon_switch {
        if cur_target == target {
            return false;
        }
        player.weapon_switch = Some(WeaponSwitchState::Holster { target, elapsed });
        return true;
    }
    if is_weapon_busy(player, frame_time) {
        if player.pending_weapon_switch == Some(target) {
            return false;
        }
        player.pending_weapon_switch = Some(target);
        return true;
    }
    player.pending_weapon_switch = None;
    player.weapon_fire_animation = None;
    player.elektra_release_elapsed = None;
    player.machinegun_release_elapsed = None;
    player.hyperblaster_release_elapsed = None;
    player.hyperblaster_events = None;
    player.machinegun_events = None;
    player.elektra_events = None;
    player.weapon_switch = Some(WeaponSwitchState::Holster { target, elapsed: 0.0 });
    true
}

pub fn cycle_owned_weapon_with_ammo(
    owned: &[bool; 9],
    ammo: &[i32; 9],
    current: usize,
    forward: bool,
    rules: &WeaponRulesOverrides,
) -> Option<usize> {
    let step = if forward { 1 } else { 8 };
    for off in 1..9 {
        let cand = (current + off * step) % 9;
        if !owned[cand] {
            continue;
        }
        let cost = weapon_ammo_cost(cand, rules);
        if cost == 0 || ammo[weapon_ammo_slot(cand)] >= cost {
            return Some(cand);
        }
    }
    None
}

pub fn weapon_ammo_slot(widx: usize) -> usize {
    if widx == 8 { 6 } else { widx }
}

pub fn weapon_ammo_cost(widx: usize, rules: &WeaponRulesOverrides) -> i32 {
    if widx == 8 { rules.sonic_shot_size } else { WEAPONS[widx].ammo_per_shot }
}

pub fn best_available_weapon_on_empty(
    owned: &[bool; 9],
    ammo: &[i32; 9],
    current: usize,
    rules: &WeaponRulesOverrides,
) -> Option<usize> {
    for idx in (0..9).rev() {
        if idx == current || !owned[idx] {
            continue;
        }
        let cost = weapon_ammo_cost(idx, rules);
        if cost == 0 || ammo[weapon_ammo_slot(idx)] >= cost {
            return Some(idx);
        }
    }
    None
}

pub fn advance_elektra_release(
    fire: &mut Option<(usize, f32)>,
    release: &mut Option<f32>,
    active: usize,
    held: bool,
    ammo: i32,
    dt: f32,
    frame_time: f32,
) {
    if active != 7 {
        *release = None;
    } else if let Some(elapsed) = release {
        *elapsed += dt;
        if *elapsed >= 10.0 * frame_time { *release = None; }
    }
    if fire.is_some_and(|(weapon, elapsed)| {
        weapon == 7 && (active != 7 || (elapsed >= 10.0 * frame_time && (!held || ammo <= 0)))
    }) {
        *fire = None;
        if active == 7 { *release = Some(0.0); }
    }
}

pub fn advance_machinegun_release(
    fire: &mut Option<(usize, f32)>,
    release: &mut Option<f32>,
    active: usize,
    held: bool,
    ammo: i32,
    dt: f32,
    frame_time: f32,
) {
    if active != 1 {
        *release = None;
    } else if let Some(elapsed) = release {
        *elapsed += dt;
        if *elapsed >= 6.0 * frame_time { *release = None; }
    }
    if fire.is_some_and(|(weapon, elapsed)| {
        weapon == 1 && (active != 1 || ammo <= 0 || (!held && elapsed >= 2.0 * frame_time))
    }) {
        *fire = None;
        if active == 1 { *release = Some(0.0); }
    }
}

pub fn advance_hyperblaster_release(
    fire: &mut Option<(usize, f32)>,
    release: &mut Option<f32>,
    active: usize,
    held: bool,
    ammo: i32,
    dt: f32,
    frame_time: f32,
) -> bool {
    if active != 6 {
        *release = None;
    } else if let Some(elapsed) = release {
        *elapsed += dt;
        if *elapsed >= 30.0 * frame_time { *release = None; }
    }
    let _ = ammo;
    if fire.is_some_and(|(weapon, elapsed)| {
        weapon == 6
            && (active != 6
                || (!held && elapsed >= crate::frontend::map_view::hyperblaster_startup_duration(frame_time)))
    }) {
        *fire = None;
        if active == 6 {
            *release = Some(0.0);
            return true;
        }
    }
    false
}

#[derive(Debug, Default)]
pub struct MachinegunEvents {
    pub startup_fired: bool,
    pub loop_start: Option<f32>,
    pub next_event: usize,
}

impl MachinegunEvents {
    pub fn advance(&mut self, elapsed: f32, frame_time: f32) -> usize {
        let mut shots = 0;
        if !self.startup_fired && elapsed >= frame_time {
            self.startup_fired = true;
            shots += 1;
        }
        let startup = 3.0 * frame_time;
        if self.loop_start.is_none() {
            if elapsed >= startup { self.loop_start = Some(elapsed); }
            return shots;
        }
        let loop_ft = frame_time * 1.5;
        let start = self.loop_start.unwrap();
        let offsets = [0.0, 3.0, 6.0, 9.0, 12.0];
        while self.next_event < offsets.len() && elapsed >= start + offsets[self.next_event] * loop_ft {
            shots += 1;
            self.next_event += 1;
        }
        if self.next_event == offsets.len() {
            self.loop_start = Some(elapsed);
            self.next_event = 0;
        }
        shots
    }
}

#[derive(Debug)]
pub struct ElektraEvents {
    pub next_tick: f32,
    loop_started: bool,
}

impl ElektraEvents {
    pub fn new(frame_time: f32) -> Self {
        Self { next_tick: 10.0 * frame_time, loop_started: false }
    }

    pub fn advance(&mut self, elapsed: f32, frame_time: f32) -> usize {
        let ft = frame_time.max(0.001);
        if !self.loop_started {
            if elapsed >= self.next_tick {
                self.loop_started = true;
                self.next_tick = elapsed;
            }
            return 0;
        }
        let mut shots = 0;
        while elapsed >= self.next_tick {
            shots += 1;
            self.next_tick += ft;
            if shots >= 4 {
                self.next_tick = elapsed + ft;
                break;
            }
        }
        shots
    }
}

#[derive(Debug, Default)]
pub struct HyperblasterEvents {
    pub loop_start: Option<f32>,
    pub next_event: usize,
}

impl HyperblasterEvents {
    pub fn advance(&mut self, elapsed: f32, frame_time: f32) -> usize {
        let frame_time = crate::frontend::map_view::hyperblaster_startup_duration(frame_time) / 10.0;
        if self.loop_start.is_none() {
            if elapsed >= 10.0 * frame_time { self.loop_start = Some(elapsed); }
            return 0;
        }
        let start = self.loop_start.unwrap();
        let offsets = [0.0, 3.0, 6.0, 9.0, 12.0];
        let mut shots = 0;
        while self.next_event < offsets.len() && elapsed >= start + offsets[self.next_event] * frame_time {
            shots += 1;
            self.next_event += 1;
        }
        if self.next_event == offsets.len() {
            self.loop_start = Some(elapsed);
            self.next_event = 0;
        }
        shots
    }

    pub fn pose_elapsed(&self, elapsed: f32, frame_time: f32) -> f32 {
        self.loop_start.map_or(elapsed, |start| {
            crate::frontend::map_view::hyperblaster_startup_duration(frame_time) + (elapsed - start).max(0.0)
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum HyperblasterFireGate { Start, Wait, Ready }

pub fn hyperblaster_fire_gate(current: Option<(usize, f32)>, frame_time: f32) -> HyperblasterFireGate {
    match current {
        Some((6, elapsed))
            if elapsed >= crate::frontend::map_view::hyperblaster_startup_duration(frame_time) =>
        {
            HyperblasterFireGate::Ready
        }
        Some((6, _)) => HyperblasterFireGate::Wait,
        _ => HyperblasterFireGate::Start,
    }
}

fn mod_key_for_player_weapon(weapon_idx: usize) -> &'static str {
    match weapon_idx {
        1 => "MOD3",
        2 => "MOD4",
        3 => "MOD6",
        4 => "MOD5",
        5 => "MOD8",
        6 => "MOD9",
        7 => "MOD11",
        8 => "MOD10",
        _ => "MOD2",
    }
}

fn trigger_empty_weapon_switch(
    player_id: PlayerId,
    player: &mut PlayerState,
    rules: &WeaponRulesOverrides,
    widx: usize,
    frame_time: f32,
    events: &mut Vec<GameplayEvent>,
) {
    if matches!(player.weapon_switch, Some(WeaponSwitchState::Holster { .. })) {
        return;
    }
    events.push(GameplayEvent::WeaponEmpty { player_id, weapon_idx: widx });
    if let Some(next_w) =
        best_available_weapon_on_empty(&player.owned_weapons, &player.ammo, widx, rules)
    {
        if request_weapon_switch(player, next_w, frame_time) {
            events.push(GameplayEvent::WeaponSwitchStarted { player_id, target: next_w });
        } else {
            player.fire_cooldown = 0.25;
        }
    } else {
        player.fire_cooldown = 0.25;
    }
}

/// Steps a single player's weapon state machine, powerup timers, and firing (PvP + PvE).
#[allow(clippy::too_many_arguments)]
pub(super) fn step_player_weapon_and_fire(
    map: &mut LoadedMap,
    match_state: &mut MatchState,
    player_id: PlayerId,
    cmd: &PlayerCommand,
    dt: f32,
    cfg: MatchStepConfig,
    events: &mut Vec<GameplayEvent>,
) {
    let cam_yaw = cmd.aim_yaw_deg;
    let cam_pitch = cmd.aim_pitch_deg;
    let yaw_rad = cam_yaw.to_radians();
    let rules = match_state.weapon_rules.clone();
    let team_game = is_team_game(&match_state.task_type);
    let mut new_projectiles: Vec<Projectile> = Vec::new();
    let mut pending_pvp_hits: Vec<(PlayerId, i32, [f32; 3], [f32; 3], usize)> = Vec::new();

    let living_targets: Vec<(PlayerId, [f32; 3])> = match_state
        .players
        .iter()
        .filter(|(id, p)| *id != player_id && p.health > 0)
        .map(|(id, p)| (id, p.feet_pos))
        .collect();

    let (shooter_name, shooter_team) = {
        let Some(p) = match_state.players.get(player_id) else {
            return;
        };
        (p.name.as_bytes().to_vec(), p.team)
    };

    let rng = &mut match_state.gameplay_rng;
    let entity_ids = &mut match_state.entity_ids;
    let p = match_state.players.get_mut(player_id).unwrap();

    p.fire_cooldown = (p.fire_cooldown - dt).max(0.0);
    p.boomer_timer = (p.boomer_timer - dt).max(0.0);
    p.fatality_timer = (p.fatality_timer - dt).max(0.0);
    if p.protector_timer > 0.0 {
        p.protector_timer = (p.protector_timer - dt).max(0.0);
        p.protector_regen_timer += dt;
        if p.protector_regen_timer >= 1.0 && p.health > 1 {
            p.protector_regen_timer -= 1.0;
            p.health = (p.health + 5).min(200);
            p.armor = (p.armor + 5).min(200);
        }
    }

    if p.weapon_switch.is_some()
        && p.advance_weapon_switch(dt, map.view_weapon_frame_time(p.active_weapon))
    {
        events.push(GameplayEvent::WeaponSwitched {
            player_id,
            weapon_idx: p.active_weapon,
        });
    }
    if let Some(target) = p.pending_weapon_switch {
        let ft = map.view_weapon_frame_time(p.active_weapon);
        if !is_weapon_busy(p, ft) {
            p.pending_weapon_switch = None;
            if request_weapon_switch(p, target, ft) {
                events.push(GameplayEvent::WeaponSwitchStarted { player_id, target });
            }
        }
    }

    let attack = cmd.is_active(CommandButtons::ATTACK) && p.health > 0 && !p.respawn_input_locked;
    advance_elektra_release(
        &mut p.weapon_fire_animation,
        &mut p.elektra_release_elapsed,
        p.active_weapon,
        attack,
        p.ammo[7],
        dt,
        map.view_weapon_frame_time(7),
    );
    advance_machinegun_release(
        &mut p.weapon_fire_animation,
        &mut p.machinegun_release_elapsed,
        p.active_weapon,
        attack,
        p.ammo[1],
        dt,
        map.view_weapon_frame_time(1),
    );
    if advance_hyperblaster_release(
        &mut p.weapon_fire_animation,
        &mut p.hyperblaster_release_elapsed,
        p.active_weapon,
        attack,
        p.ammo[6],
        dt,
        map.view_weapon_frame_time(6),
    ) {
        events.push(GameplayEvent::WeaponAnimCue {
            player_id,
            weapon_idx: 6,
            cue: WeaponAnimCueKind::HyperblasterStop,
        });
    }
    if !p.weapon_fire_animation.is_some_and(|(w, _)| w == 6) { p.hyperblaster_events = None; }
    if !p.weapon_fire_animation.is_some_and(|(w, _)| w == 1) { p.machinegun_events = None; }
    if !p.weapon_fire_animation.is_some_and(|(w, _)| w == 7) { p.elektra_events = None; }

    let mut single_shot_events = 0usize;
    if let Some((weapon, elapsed)) = &mut p.weapon_fire_animation {
        let previous = *elapsed;
        *elapsed += dt;
        let ft = map.view_weapon_frame_time(*weapon);
        if *weapon == 2 && p.active_weapon == 2 && p.ammo[2] > 0
            && shotgun_reload_event_crossed(previous, *elapsed, ft)
        {
            events.push(GameplayEvent::WeaponAnimCue {
                player_id,
                weapon_idx: 2,
                cue: WeaponAnimCueKind::ShotgunReload,
            });
        }
        if *weapon == 3 && p.active_weapon == 3 && p.ammo[3] > 0
            && grenade_reload_event_crossed(previous, *elapsed, ft)
        {
            events.push(GameplayEvent::WeaponAnimCue {
                player_id,
                weapon_idx: 3,
                cue: WeaponAnimCueKind::GrenadeReload,
            });
        }
        if *weapon == 8 && p.active_weapon == 8 {
            let (_, fly_event_t, _) = crate::frontend::map_view::sonic_cycle_times(ft);
            if previous < fly_event_t && *elapsed >= fly_event_t {
                events.push(GameplayEvent::WeaponAnimCue {
                    player_id,
                    weapon_idx: 8,
                    cue: WeaponAnimCueKind::SonicFly,
                });
            }
        }
        if *weapon == p.active_weapon {
            if let Some(ev_t) = single_shot_time(*weapon, ft) && previous < ev_t && *elapsed >= ev_t {
                single_shot_events = 1;
            }
        }
    }

    let eye_pos = [p.feet_pos[0], p.feet_pos[1], p.feet_pos[2] + PLAYER_EYE_HEIGHT];
    let start_attack = p.can_start_attack(attack, map.view_weapon_frame_time(p.active_weapon));
    if start_attack && p.active_weapon == 6 && p.ammo[6] >= WEAPONS[6].ammo_per_shot {
        p.weapon_switch = None;
        p.weapon_fire_animation = Some((6, 0.0));
        p.hyperblaster_events = Some(HyperblasterEvents::default());
        p.hyperblaster_release_elapsed = None;
        events.push(GameplayEvent::WeaponAnimCue {
            player_id,
            weapon_idx: 6,
            cue: WeaponAnimCueKind::HyperblasterStart,
        });
    }
    if start_attack && p.active_weapon == 1 {
        if p.ammo[1] >= WEAPONS[1].ammo_per_shot {
            p.weapon_switch = None;
            p.weapon_fire_animation = Some((1, 0.0));
            p.machinegun_events = Some(MachinegunEvents::default());
            p.machinegun_release_elapsed = None;
        } else {
            trigger_empty_weapon_switch(player_id, p, &rules, 1, map.view_weapon_frame_time(1), events);
        }
    }
    if start_attack && p.active_weapon == 7 {
        if p.ammo[7] >= WEAPONS[7].ammo_per_shot {
            let ft = map.view_weapon_frame_time(7);
            p.weapon_switch = None;
            p.weapon_fire_animation = Some((7, 0.0));
            p.elektra_events = Some(ElektraEvents::new(ft));
            p.elektra_release_elapsed = None;
        } else {
            trigger_empty_weapon_switch(player_id, p, &rules, 7, map.view_weapon_frame_time(7), events);
        }
    }
    if start_attack && !matches!(p.active_weapon, 1 | 6 | 7) {
        let widx = p.active_weapon.min(WEAPONS.len() - 1);
        let wdef = WEAPONS[widx];
        let slot = weapon_ammo_slot(widx);
        let cost = weapon_ammo_cost(widx, &rules);
        let ft = map.view_weapon_frame_time(widx);
        if cost == 0 || p.ammo[slot] >= cost {
            p.weapon_switch = None;
            p.weapon_fire_animation = Some((widx, 0.0));
            p.fire_cooldown = match widx {
                2 => {
                    if p.ammo[slot] > cost {
                        shotgun_cycle_times(ft).1
                    } else {
                        shotgun_cycle_times(ft).0
                    }
                }
                3 => grenade_cycle_times(ft).1,
                4 => crate::frontend::map_view::rifle_cycle_times_with_delay(ft, rules.rifle_delay).2,
                5 => 20.0 * ft,
                8 => crate::frontend::map_view::sonic_cycle_times(ft).2,
                _ => wdef.fire_interval,
            };
            if widx == 8 {
                events.push(GameplayEvent::WeaponAnimCue {
                    player_id,
                    weapon_idx: 8,
                    cue: WeaponAnimCueKind::SonicPreshot,
                });
            }
        } else {
            trigger_empty_weapon_switch(player_id, p, &rules, widx, ft, events);
        }
    }

    let hyperblaster_shots = if p.active_weapon == 6 {
        match (p.weapon_fire_animation, &mut p.hyperblaster_events) {
            (Some((6, elapsed)), Some(ev)) => ev.advance(elapsed, map.view_weapon_frame_time(6)),
            _ => 0,
        }
    } else { 0 };
    let machinegun_shots = if p.active_weapon == 1 {
        match (p.weapon_fire_animation, &mut p.machinegun_events) {
            (Some((1, elapsed)), Some(ev)) => ev.advance(elapsed, map.view_weapon_frame_time(1)),
            _ => 0,
        }
    } else { 0 };
    let elektra_shots = if p.active_weapon == 7 {
        match (p.weapon_fire_animation, &mut p.elektra_events) {
            (Some((7, elapsed)), Some(ev)) => ev.advance(elapsed, map.view_weapon_frame_time(7)),
            _ => 0,
        }
    } else { 0 };
    let shot_attempts = match p.active_weapon {
        1 => machinegun_shots,
        6 => hyperblaster_shots,
        7 => elektra_shots,
        _ => single_shot_events,
    };

    for _ in 0..shot_attempts {
        let widx = p.active_weapon.min(WEAPONS.len() - 1);
        let wdef = WEAPONS[widx];
        let slot = weapon_ammo_slot(widx);
        let cost = weapon_ammo_cost(widx, &rules);
        let base_dmg = rules.damages[widx];
        let dmg = if p.boomer_timer > 0.0 { base_dmg * 4 } else { base_dmg };
        if cost == 0 || p.ammo[slot] >= cost {
            if cost > 0 { p.ammo[slot] -= cost; }
            if widx == 7 { p.elektra_release_elapsed = None; }
            if widx == 1 { p.machinegun_release_elapsed = None; }
            if widx == 6 { p.hyperblaster_release_elapsed = None; }

            let (dir, right, up) = camera_axes(cam_yaw, cam_pitch);
            let hand_sign = handed_right_sign(p.weapon_hand);
            events.push(GameplayEvent::WeaponFired {
                player_id,
                weapon_idx: widx,
                origin: eye_pos,
                dir,
                right,
                up,
                hand_sign,
                is_projectile: wdef.is_projectile,
            });

            if wdef.is_projectile {
                let mut proj = Projectile::fire_player(
                    widx, eye_pos, (dir, right, up), hand_sign, rules.sonic_speed, cfg.sim_time_sec,
                );
                proj.id = entity_ids.allocate();
                proj.owner_actor = Some(ActorId::Player(player_id));
                new_projectiles.push(proj);
            } else if widx == 2 {
                let right = right.map(|v| v * hand_sign);
                let nlead = rules.shotgun_pellets.max(1);
                let h_amp = rules.shotgun_hspread as f32 / 8192.0;
                let v_amp = rules.shotgun_vspread as f32 / 8192.0;
                let pellet_kick = rules.kicks[2];
                let max_dist = hitscan_max_distance(widx, &rules);
                for _ in 0..nlead {
                    let rx = (lcg_unit_f32(rng.state_mut()) - 0.5) * 2.0 * h_amp;
                    let ry = (lcg_unit_f32(rng.state_mut()) - 0.5) * 2.0 * v_amp;
                    let raw = [
                        dir[0] + right[0] * rx + up[0] * ry,
                        dir[1] + right[1] * rx + up[1] * ry,
                        dir[2] + right[2] * rx + up[2] * ry,
                    ];
                    let plen = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2]).sqrt().max(1e-6);
                    let pdir = [raw[0] / plen, raw[1] / plen, raw[2] / plen];
                    if let Some(hit) = map.apply_hitscan_ray_weapon_multi(
                        eye_pos, pdir, max_dist, dmg.max(1), pellet_kick, widx, &rules,
                        Some(player_id), &living_targets,
                    ) {
                        match hit {
                            MultiHitscanHit::World(res) => {
                                let break_sound = if res.broke_now { map.take_last_break_sound() } else { None };
                                let hit_normal = if !res.blood && !res.oil && !res.hit_actor {
                                    map.surface_normal_at_hit(eye_pos, res.pos, [-pdir[0], -pdir[1], -pdir[2]])
                                } else {
                                    [-pdir[0], -pdir[1], -pdir[2]]
                                };
                                events.push(GameplayEvent::HitscanHit {
                                    shooter: player_id,
                                    weapon_idx: widx,
                                    eye: eye_pos,
                                    dir: pdir,
                                    hit_pos: res.pos,
                                    hit_normal,
                                    color: wdef.color,
                                    blood: res.blood,
                                    oil: res.oil,
                                    hit_actor: res.hit_actor,
                                    broke_now: res.broke_now,
                                    hit_unbroken_breakable: res.hit_unbroken_breakable,
                                    break_sound,
                                    beam_start: None,
                                });
                            }
                            MultiHitscanHit::Player { target, damage, hit_pos, hit_normal, .. } => {
                                pending_pvp_hits.push((target, damage, hit_pos, pdir, widx));
                                events.push(GameplayEvent::HitscanHit {
                                    shooter: player_id,
                                    weapon_idx: widx,
                                    eye: eye_pos,
                                    dir: pdir,
                                    hit_pos,
                                    hit_normal,
                                    color: wdef.color,
                                    blood: true,
                                    oil: false,
                                    hit_actor: true,
                                    broke_now: false,
                                    hit_unbroken_breakable: false,
                                    break_sound: None,
                                    beam_start: None,
                                });
                            }
                        }
                    }
                }
            } else {
                let right = right.map(|v| v * hand_sign);
                let dir = {
                    let (base_hs, base_vs) = if rules.og_inaccuracy && widx == 0 {
                        (rules.pistol_hspread, rules.pistol_vspread)
                    } else if rules.og_inaccuracy && widx == 1 {
                        (rules.machinegun_hspread, rules.machinegun_vspread)
                    } else if widx == 7 {
                        (100, 100)
                    } else {
                        (0, 0)
                    };
                    let (hs, vs) = hitscan_tactical_spread(
                        widx, base_hs, base_vs, p.velocity, rules.max_speed, &rules,
                    );
                    if hs != 0 || vs != 0 {
                        let rx = (lcg_unit_f32(rng.state_mut()) - 0.5) * 2.0 * (hs as f32 / 8192.0);
                        let ry = (lcg_unit_f32(rng.state_mut()) - 0.5) * 2.0 * (vs as f32 / 8192.0);
                        let raw = [
                            dir[0] + right[0] * rx + up[0] * ry,
                            dir[1] + right[1] * rx + up[1] * ry,
                            dir[2] + right[2] * rx + up[2] * ry,
                        ];
                        let len = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2]).sqrt().max(1e-6);
                        [raw[0] / len, raw[1] / len, raw[2] / len]
                    } else {
                        dir
                    }
                };
                let max_dist = hitscan_max_distance(widx, &rules);
                if let Some(hit) = map.apply_hitscan_ray_weapon_multi(
                    eye_pos, dir, max_dist, dmg, rules.kicks[widx], widx, &rules,
                    Some(player_id), &living_targets,
                ) {
                    let beam_start = if matches!(widx, 1 | 7) {
                        let basis_right = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
                        let fire_elapsed = p.weapon_fire_animation.and_then(|(weapon, elapsed)| {
                            (weapon == widx).then(|| {
                                if weapon == 6 {
                                    p.hyperblaster_events.as_ref().map_or(elapsed, |ev| {
                                        ev.pose_elapsed(elapsed, map.view_weapon_frame_time(6))
                                    })
                                } else {
                                    elapsed
                                }
                            })
                        });
                        let release_elapsed = match widx {
                            1 => p.machinegun_release_elapsed,
                            6 => p.hyperblaster_release_elapsed,
                            7 => p.elektra_release_elapsed,
                            _ => None,
                        };
                        Some(map.view_weapon_barrel_world_pos(
                            widx,
                            crate::frontend::map_view::CameraBasis {
                                eye: eye_pos, fwd: dir, right: basis_right, up, fov: 90.0, aspect: 4.0 / 3.0,
                            },
                            crate::frontend::map_view::ViewWeaponPose {
                                fire_elapsed, release_elapsed, shotgun_reload: p.ammo[2] > 0,
                            },
                        ))
                    } else {
                        None
                    };
                    match hit {
                        MultiHitscanHit::World(res) => {
                            let break_sound = if res.broke_now { map.take_last_break_sound() } else { None };
                            let hit_normal = if !res.blood && !res.oil && !res.hit_actor || widx == 7 {
                                map.surface_normal_at_hit(eye_pos, res.pos, [-dir[0], -dir[1], -dir[2]])
                            } else {
                                [-dir[0], -dir[1], -dir[2]]
                            };
                            events.push(GameplayEvent::HitscanHit {
                                shooter: player_id,
                                weapon_idx: widx,
                                eye: eye_pos,
                                dir,
                                hit_pos: res.pos,
                                hit_normal,
                                color: wdef.color,
                                blood: res.blood,
                                oil: res.oil,
                                hit_actor: res.hit_actor,
                                broke_now: res.broke_now,
                                hit_unbroken_breakable: res.hit_unbroken_breakable,
                                break_sound,
                                beam_start,
                            });
                        }
                        MultiHitscanHit::Player { target, damage, hit_pos, hit_normal, .. } => {
                            pending_pvp_hits.push((target, damage, hit_pos, dir, widx));
                            events.push(GameplayEvent::HitscanHit {
                                shooter: player_id,
                                weapon_idx: widx,
                                eye: eye_pos,
                                dir,
                                hit_pos,
                                hit_normal,
                                color: wdef.color,
                                blood: true,
                                oil: false,
                                hit_actor: true,
                                broke_now: false,
                                hit_unbroken_breakable: false,
                                break_sound: None,
                                beam_start,
                            });
                        }
                    }
                } else if widx == 7 {
                    let basis_right = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
                    let fire_elapsed = p.weapon_fire_animation.and_then(|(w, e)| (w == 7).then_some(e));
                    let barrel = map.view_weapon_barrel_world_pos(
                        7,
                        crate::frontend::map_view::CameraBasis {
                            eye: eye_pos, fwd: dir, right: basis_right, up, fov: 90.0, aspect: 4.0 / 3.0,
                        },
                        crate::frontend::map_view::ViewWeaponPose {
                            fire_elapsed, release_elapsed: p.elektra_release_elapsed, shotgun_reload: p.ammo[2] > 0,
                        },
                    );
                    let sky_end = [
                        eye_pos[0] + dir[0] * 4096.0,
                        eye_pos[1] + dir[1] * 4096.0,
                        eye_pos[2] + dir[2] * 4096.0,
                    ];
                    events.push(GameplayEvent::PulserSkyBeam { shooter: player_id, barrel, sky_end });
                }
            }
        } else if cost > 0 && p.ammo[slot] < cost {
            if widx == 6 {
                p.weapon_fire_animation = None;
                p.hyperblaster_events = None;
                p.hyperblaster_release_elapsed = Some(0.0);
                events.push(GameplayEvent::WeaponAnimCue {
                    player_id,
                    weapon_idx: 6,
                    cue: WeaponAnimCueKind::HyperblasterStop,
                });
                if let Some(next_w) =
                    best_available_weapon_on_empty(&p.owned_weapons, &p.ammo, widx, &rules)
                {
                    if request_weapon_switch(p, next_w, map.view_weapon_frame_time(6)) {
                        events.push(GameplayEvent::WeaponSwitchStarted { player_id, target: next_w });
                    }
                }
            } else {
                trigger_empty_weapon_switch(player_id, p, &rules, widx, map.view_weapon_frame_time(widx), events);
            }
            break;
        }
    }
    if !matches!(p.weapon_switch, Some(WeaponSwitchState::Holster { .. }))
        && attack
        && p.active_weapon == 6
        && p.weapon_fire_animation.is_none()
        && p.ammo[6] < WEAPONS[6].ammo_per_shot
        && p.fire_cooldown <= 0.0
        && hyperblaster_shots == 0
    {
        trigger_empty_weapon_switch(player_id, p, &rules, 6, map.view_weapon_frame_time(6), events);
    }

    match_state.projectiles.extend(new_projectiles);

    // Apply any PvP hitscan hits against other live human players.
    for (target_id, dmg, hit_pos, dir, widx) in pending_pvp_hits {
        let mut killed_victim = None;
        if let Some(victim) = match_state.players.get_mut(target_id)
            && victim.health > 0
            && !victim.god
        {
            let absorbed = apply_player_damage_raw(victim, dmg, &rules, Some(hit_pos), Some(dir));
            if absorbed > 0 {
                if victim.health <= 0 {
                    let mod_key = mod_key_for_player_weapon(widx);
                    let killer_yaw = victim.aim_yaw_deg;
                    let vname = victim.name.as_bytes().to_vec();
                    let vteam = victim.team;
                    begin_player_death(
                        map,
                        target_id,
                        victim,
                        killer_yaw,
                        false,
                        mod_key,
                        b"killed by",
                        Some(shooter_name.clone()),
                        events,
                    );
                    killed_victim = Some((vname, vteam));
                } else {
                    let is_robot = crate::frontend::map_view::is_robotic_player_model(&victim.player_model);
                    events.push(GameplayEvent::PlayerDamaged {
                        player_id: target_id,
                        damage: absorbed,
                        remaining_health: victim.health,
                        hit_pos: Some(hit_pos),
                        hit_dir: Some(dir),
                        directional_kick: None,
                        screen_blood: None,
                        drowned: false,
                        is_robot,
                    });
                }
            }
        }
        if let Some((victim_name, victim_team)) = killed_victim
            && let Some(shooter) = match_state.players.get_mut(player_id)
        {
            let delta = team_frag_delta(team_game, shooter_team, victim_team);
            shooter.frags = shooter.frags.saturating_add(delta);
            events.push(GameplayEvent::ScoreChanged {
                actor: ActorId::Player(player_id),
                delta,
                new_frags: shooter.frags,
                reason: ScoreChangeReason::PlayerFrag { victim_name },
            });
        }
    }
}
