//! Active match session split into authoritative match state, per-player state,
//! and local client presentation state.

use crate::engine::ctf::Team;
use crate::engine::sim::{
    EntityIdAllocator, MatchWinner, PlayerId, PlayerSlots, SimRng, DEFAULT_GAMEPLAY_SEED,
};

use super::*;

#[cfg(test)]
pub(in crate::frontend::sdl3_window) fn bot_shot_gain(source: [f32; 3], listener: [f32; 3]) -> f32 {
    let distance = source.iter().zip(listener).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt();
    if !distance.is_finite() { return 0.0; }
    (1.0 - (distance - 128.0).max(0.0) / 1920.0).clamp(0.0, 1.0)
}

pub(in crate::frontend::sdl3_window) const HUD_WEAPONS: [&str; 9] = [
    "Pistol",
    "MachineGun",
    "Shotgun",
    "Grenade Launcher",
    "Rifle",
    "Rocket Launcher",
    "HyperBlaster",
    "Elektra",
    "Sonic",
];

// Preview scoring: a player frag is credited on a bot's alive-to-dead
// transition during player weapon processing; team kills subtract one.
pub(in crate::frontend::sdl3_window) fn player_frag_delta(team_game: bool, victim_team: Option<&[u8]>) -> i32 {
    if team_game && victim_team == Some(b"1") { -1 } else { 1 }
}

pub(in crate::frontend::sdl3_window) fn preview_team_scores(player_frags: i32, bots: &[(Option<&[u8]>, i32)]) -> (i32, i32) {
    let mut scores = (player_frags, 0i32);
    for (team, frags) in bots {
        match *team {
            Some(b"1") => scores.0 = scores.0.saturating_add(*frags),
            Some(b"2") => scores.1 = scores.1.saturating_add(*frags),
            _ => {}
        }
    }
    scores
}

// Stable ties retain roster order (local player first); this is a preview
// ordering, not a claim about the original game's tie-break rules.
pub(in crate::frontend::sdl3_window) fn preview_standings(scores: &[(i32, u32)]) -> Vec<usize> {
    let mut order: Vec<_> = (0..scores.len()).collect();
    order.sort_by(|&a, &b| scores[b].0.cmp(&scores[a].0).then(scores[a].1.cmp(&scores[b].1)));
    order
}

pub(in crate::frontend::sdl3_window) fn visible_standings(total: usize, capacity: usize) -> (usize, usize) {
    if total <= capacity { (total, 0) }
    else if capacity == 0 { (0, total) }
    else { (capacity - 1, total - (capacity - 1)) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::frontend::sdl3_window) enum MatchResult { Win, Loss, Draw }

pub(in crate::frontend::sdl3_window) fn match_clock_seconds(limit: Option<f32>, elapsed: f32) -> u32 {
    match limit {
        Some(seconds) if seconds > 0.0 => (seconds - elapsed).max(0.0).ceil() as u32,
        _ => elapsed as u32,
    }
}

/// Modes 5 and 6 share the signed Blue-first checks at 0x100528c1.
/// The native campaign player is on Blue.
pub(in crate::frontend::sdl3_window) fn point_match_result(
    limit: Option<i32>, [blue, red]: [i32; 2], timed_out: bool,
) -> Option<(MatchResult, &'static str)> {
    if let Some(target) = limit.filter(|&n| n > 0) {
        // The shipped CaptureHit strings refer to flags; use the point messages.
        if blue >= target { return Some((MatchResult::Win, "BlueHit")); }
        if red >= target { return Some((MatchResult::Loss, "RedHit")); }
    }
    if !timed_out { return None; }
    let result = match blue.cmp(&red) {
        std::cmp::Ordering::Greater => MatchResult::Win,
        std::cmp::Ordering::Less => MatchResult::Loss,
        std::cmp::Ordering::Equal => MatchResult::Draw,
    };
    Some((result, "TimeLimitHit"))
}

pub(in crate::frontend::sdl3_window) fn match_reason_fallback(key: &str) -> &'static [u8] {
    match key {
        "BlueHit" => b"Blue reached the point limit",
        "RedHit" => b"Red reached the point limit",
        "TimeLimitHit" => b"Time limit hit",
        _ => b"Frag limit hit",
    }
}

pub(in crate::frontend::sdl3_window) fn team_match_result(limit: Option<i32>, blue: i32, red: i32) -> Option<MatchResult> {
    let limit = limit.filter(|&n| n > 0)?;
    if blue < limit && red < limit { return None; }
    Some(match blue.cmp(&red) {
        std::cmp::Ordering::Greater => MatchResult::Win,
        std::cmp::Ordering::Less => MatchResult::Loss,
        std::cmp::Ordering::Equal => MatchResult::Draw,
    })
}

pub(in crate::frontend::sdl3_window) fn deathmatch_result(limit: Option<i32>, player: i32, bots: impl Iterator<Item = i32>) -> Option<MatchResult> {
    let limit = limit.filter(|&n| n > 0)?;
    let best_bot = bots.max();
    if player < limit && best_bot.is_none_or(|score| score < limit) { return None; }
    Some(match best_bot {
        Some(score) if score > player => MatchResult::Loss,
        Some(score) if score == player => MatchResult::Draw,
        _ => MatchResult::Win,
    })
}

/// Authoritative per-player gameplay state (health, inventory, cooldowns, movement).
#[derive(Debug)]
pub(in crate::frontend::sdl3_window) struct PlayerState {
    pub(in crate::frontend::sdl3_window) name: String,
    pub(in crate::frontend::sdl3_window) team: Option<Team>,
    pub(in crate::frontend::sdl3_window) player_model: Vec<u8>,
    pub(in crate::frontend::sdl3_window) weapon_hand: u8,
    pub(in crate::frontend::sdl3_window) feet_pos: [f32; 3],
    pub(in crate::frontend::sdl3_window) velocity: [f32; 3],
    pub(in crate::frontend::sdl3_window) aim_yaw_deg: f32,
    pub(in crate::frontend::sdl3_window) aim_pitch_deg: f32,
    pub(in crate::frontend::sdl3_window) on_ground: bool,
    pub(in crate::frontend::sdl3_window) knockback_time: f32,
    pub(in crate::frontend::sdl3_window) landing_time: f32,
    pub(in crate::frontend::sdl3_window) noclip: bool,
    pub(in crate::frontend::sdl3_window) god: bool,
    pub(in crate::frontend::sdl3_window) notarget: bool,
    pub(in crate::frontend::sdl3_window) fly: bool,
    pub(in crate::frontend::sdl3_window) health: i32,
    pub(in crate::frontend::sdl3_window) deaths: u32,
    pub(in crate::frontend::sdl3_window) frags: i32,
    pub(in crate::frontend::sdl3_window) armor: i32,
    pub(in crate::frontend::sdl3_window) active_weapon: usize,
    pub(in crate::frontend::sdl3_window) owned_weapons: [bool; 9],
    pub(in crate::frontend::sdl3_window) ammo: [i32; 9],
    pub(in crate::frontend::sdl3_window) fire_cooldown: f32,
    pub(in crate::frontend::sdl3_window) weapon_fire_animation: Option<(usize, f32)>,
    pub(in crate::frontend::sdl3_window) elektra_release_elapsed: Option<f32>,
    pub(in crate::frontend::sdl3_window) machinegun_release_elapsed: Option<f32>,
    pub(in crate::frontend::sdl3_window) hyperblaster_release_elapsed: Option<f32>,
    pub(in crate::frontend::sdl3_window) hyperblaster_events: Option<HyperblasterEvents>,
    pub(in crate::frontend::sdl3_window) machinegun_events: Option<MachinegunEvents>,
    pub(in crate::frontend::sdl3_window) elektra_events: Option<ElektraEvents>,
    pub(in crate::frontend::sdl3_window) hurt_cooldown: f32,
    pub(in crate::frontend::sdl3_window) teleport_cooldown: f32,
    pub(in crate::frontend::sdl3_window) jumppad_cooldown: f32,
    pub(in crate::frontend::sdl3_window) water_level: u8,
    pub(in crate::frontend::sdl3_window) air_deadline: f32,
    pub(in crate::frontend::sdl3_window) liquid_pain_until: f32,
    pub(in crate::frontend::sdl3_window) drown_damage: i32,
    pub(in crate::frontend::sdl3_window) weapon_switch: Option<WeaponSwitchState>,
    pub(in crate::frontend::sdl3_window) pending_weapon_switch: Option<usize>,
    pub(in crate::frontend::sdl3_window) tactical_bleed: [i8; 4],
    pub(in crate::frontend::sdl3_window) tactical_bleed_accum: f32,
    pub(in crate::frontend::sdl3_window) tactical_bleed_drop_timer: f32,
    pub(in crate::frontend::sdl3_window) tactical_organ_damage: [i16; 4],
    /// Per-alias-group accumulated damage (`CEntity + 0x208`, clamped to `[0.0, 100.0]`).
    pub(in crate::frontend::sdl3_window) body_group_damage: [f32; 8],
    /// Per-alias-group progressive damage level (`CEntity + 0x334`: `0`, `1`, or `2`).
    pub(in crate::frontend::sdl3_window) body_group_levels: [u8; 8],
    pub(in crate::frontend::sdl3_window) medipacks: i32,
    pub(in crate::frontend::sdl3_window) boomer_timer: f32,
    pub(in crate::frontend::sdl3_window) protector_timer: f32,
    pub(in crate::frontend::sdl3_window) protector_regen_timer: f32,
    pub(in crate::frontend::sdl3_window) fatality_timer: f32,
    pub(in crate::frontend::sdl3_window) bob_cycle: f32,
    pub(in crate::frontend::sdl3_window) death_cam: Option<DeathCamera>,
    pub(in crate::frontend::sdl3_window) respawn_input_locked: bool,
    pub(in crate::frontend::sdl3_window) death_gibbed: bool,
    pub(in crate::frontend::sdl3_window) death_raw_health: i32,
    pub(in crate::frontend::sdl3_window) last_cmd_seq: u32,
}

impl PlayerState {
    pub(in crate::frontend::sdl3_window) fn new_spawned(
        feet_pos: [f32; 3],
        player_model: Vec<u8>,
        team: Option<Team>,
        weapon_switch: Option<WeaponSwitchState>,
    ) -> Self {
        Self {
            name: "Player".to_string(),
            team,
            player_model,
            weapon_hand: 0,
            feet_pos,
            velocity: [0.0; 3],
            aim_yaw_deg: 0.0,
            aim_pitch_deg: 0.0,
            on_ground: false,
            knockback_time: 0.0,
            landing_time: 0.0,
            noclip: false,
            god: false,
            notarget: false,
            fly: false,
            health: 100,
            deaths: 0,
            frags: 0,
            armor: 0,
            active_weapon: 0,
            owned_weapons: [true, false, false, false, false, false, false, false, false],
            ammo: [999, 0, 0, 0, 0, 0, 0, 0, 0],
            fire_cooldown: 0.0,
            weapon_fire_animation: None,
            elektra_release_elapsed: None,
            machinegun_release_elapsed: None,
            hyperblaster_release_elapsed: None,
            hyperblaster_events: None,
            machinegun_events: None,
            elektra_events: None,
            hurt_cooldown: 0.0,
            teleport_cooldown: 0.0,
            jumppad_cooldown: 0.0,
            water_level: 0,
            air_deadline: 20.0,
            liquid_pain_until: 0.0,
            drown_damage: 2,
            weapon_switch,
            pending_weapon_switch: None,
            tactical_bleed: [0; 4],
            tactical_bleed_accum: 0.0,
            tactical_bleed_drop_timer: 0.0,
            tactical_organ_damage: [0; 4],
            body_group_damage: [0.0; 8],
            body_group_levels: [0; 8],
            medipacks: 0,
            boomer_timer: 0.0,
            protector_timer: 0.0,
            protector_regen_timer: 0.0,
            fatality_timer: 0.0,
            bob_cycle: 0.0,
            death_cam: None,
            respawn_input_locked: false,
            death_gibbed: false,
            death_raw_health: 0,
            last_cmd_seq: 0,
        }
    }

    pub(in crate::frontend::sdl3_window) fn apply_hurt_trigger(
        &mut self,
        map: &crate::frontend::map_view::LoadedMap,
        now: f32,
        tactical_mode: bool,
    ) -> Option<i32> {
        if self.health <= 0 || self.hurt_cooldown > 0.0 || self.noclip { return None; }
        let mut armor = self.armor;
        let dmg = map.touch_hurt(self.feet_pos, now, &mut armor, tactical_mode)?;
        if dmg < 0 {
            self.health = (self.health - dmg).min(200);
            return None;
        }
        if self.god || dmg == 0 { return None; }
        self.armor = armor;
        self.health -= dmg;
        Some(dmg)
    }

    // UpdatePlayerWaterAndHazardDamage (10117f90) uses absolute f32
    // deadlines. Drowning advances the previous deadline, not the hit time.
    pub(in crate::frontend::sdl3_window) fn apply_liquid_damage(
        &mut self,
        map: &crate::frontend::map_view::LoadedMap,
        now: f32,
        tactical_mode: bool,
    ) -> Option<(i32, bool)> {
        if self.water_level != 3 || self.god || self.noclip {
            self.air_deadline = now + 20.0;
            self.drown_damage = 2;
        }
        if self.health <= 0 || self.god || self.noclip || self.water_level == 0 { return None; }
        let drowning = self.water_level == 3 && now > self.air_deadline;
        let damage = if drowning {
            self.air_deadline += 1.0;
            self.drown_damage = (self.drown_damage + 2).min(15);
            self.liquid_pain_until = now + 0.2;
            self.drown_damage
        } else {
            if now < self.liquid_pain_until { return None; }
            let amount = map.liquid_hazard_at(self.feet_pos, self.water_level);
            if amount == 0 { return None; }
            self.liquid_pain_until = now + 0.7;
            amount - crate::frontend::map_view::apply_armor_absorption(
                amount, &mut self.armor, tactical_mode, 0)
        };
        self.health -= damage;
        Some((damage, drowning))
    }

    // ThinkWeapon dispatches the incoming attack on the first draw update.
    // A released press from an earlier holster update is never queued.
    pub(in crate::frontend::sdl3_window) fn can_start_attack(&self, attack: bool, ft: f32) -> bool {
        if !attack || self.fire_cooldown > 0.0 ||
            matches!(self.weapon_switch, Some(WeaponSwitchState::Holster { .. })) {
            return false;
        }
        match self.active_weapon {
            1 => self.machinegun_release_elapsed.is_none()
                && !matches!(self.weapon_fire_animation, Some((1, _))),
            6 => hyperblaster_fire_gate(self.weapon_fire_animation, ft) == HyperblasterFireGate::Start,
            7 => !matches!(self.weapon_fire_animation, Some((7, _))),
            _ => true,
        }
    }

    /// True exactly on the holster-to-draw handoff (weapon change sound).
    pub(in crate::frontend::sdl3_window) fn advance_weapon_switch(&mut self, dt: f32, ft: f32) -> bool {
        use crate::frontend::map_view::weapon_switch_duration;
        match self.weapon_switch.as_mut() {
            Some(WeaponSwitchState::Holster { target, elapsed }) => {
                *elapsed += dt;
                if *elapsed >= weapon_switch_duration(self.active_weapon, false, ft) {
                    self.active_weapon = *target;
                    self.fire_cooldown = 0.0;
                    self.weapon_fire_animation = None;
                    self.pending_weapon_switch = None;
                    self.weapon_switch = Some(WeaponSwitchState::Draw { elapsed: 0.0 });
                    return true;
                }
            }
            Some(WeaponSwitchState::Draw { elapsed }) => {
                *elapsed += dt;
                if *elapsed >= weapon_switch_duration(self.active_weapon, true, ft) {
                    self.weapon_switch = None;
                }
            }
            None => {}
        }
        false
    }

    pub(in crate::frontend::sdl3_window) fn reset_death_loadout(&mut self, match_elapsed: f32) {
        self.active_weapon = 0;
        self.owned_weapons = [true, false, false, false, false, false, false, false, false];
        self.ammo = [999, 0, 0, 0, 0, 0, 0, 0, 0];
        self.fire_cooldown = 0.0;
        self.weapon_fire_animation = None;
        self.weapon_switch = Some(WeaponSwitchState::Draw { elapsed: 0.0 });
        self.pending_weapon_switch = None;
        self.elektra_release_elapsed = None;
        self.machinegun_release_elapsed = None;
        self.hyperblaster_release_elapsed = None;
        self.hyperblaster_events = None;
        self.machinegun_events = None;
        self.elektra_events = None;
        self.water_level = 0;
        self.air_deadline = match_elapsed + 20.0;
        self.liquid_pain_until = 0.0;
        self.drown_damage = 2;
        self.tactical_bleed = [0; 4];
        self.tactical_bleed_accum = 0.0;
        self.tactical_bleed_drop_timer = 0.0;
        self.tactical_organ_damage = [0; 4];
        self.body_group_damage = [0.0; 8];
        self.body_group_levels = [0; 8];
        self.medipacks = 0;
        self.boomer_timer = 0.0;
        self.protector_timer = 0.0;
        self.protector_regen_timer = 0.0;
        self.fatality_timer = 0.0;
        self.bob_cycle = 0.0;
        self.death_cam = None;
        self.respawn_input_locked = true;
        self.death_gibbed = false;
        self.death_raw_health = 0;
    }

    pub(in crate::frontend::sdl3_window) fn signed_stride(&self) -> f32 {
        stride_wave((self.bob_cycle * 256.) as u8)
    }
}

/// Shared authoritative match state (rules, timers, players, dynamic entities, gameplay RNG).
pub(in crate::frontend::sdl3_window) struct MatchState {
    pub(in crate::frontend::sdl3_window) mission_title: String,
    pub(in crate::frontend::sdl3_window) task_type: String,
    pub(in crate::frontend::sdl3_window) score_limit: Option<i32>,
    pub(in crate::frontend::sdl3_window) time_limit_secs: Option<f32>,
    pub(in crate::frontend::sdl3_window) mission_index: Option<usize>,
    /// Active SP mission-briefing overlay text. While `Some`, world/bots are frozen
    /// and player moves in `PM_SPECTATOR` free-fly until dismissed.
    pub(in crate::frontend::sdl3_window) briefing_text: Option<Vec<u8>>,
    pub(in crate::frontend::sdl3_window) match_outcome: Option<(MatchWinner, &'static str)>,
    pub(in crate::frontend::sdl3_window) ctf: Option<crate::engine::ctf::CtfMatch>,
    pub(in crate::frontend::sdl3_window) team_score_audio: crate::engine::ctf::TeamScoreAudio,
    pub(in crate::frontend::sdl3_window) deathmatch_score_audio: crate::engine::ctf::DeathmatchScoreAudio,
    pub(in crate::frontend::sdl3_window) bot_skill: usize,
    pub(in crate::frontend::sdl3_window) weapon_rules: crate::frontend::map_view::WeaponRulesOverrides,
    pub(in crate::frontend::sdl3_window) match_elapsed: f32,
    pub(in crate::frontend::sdl3_window) players: PlayerSlots<PlayerState>,
    pub(in crate::frontend::sdl3_window) entity_ids: EntityIdAllocator,
    pub(in crate::frontend::sdl3_window) projectiles: Vec<crate::frontend::map_view::Projectile>,
    pub(in crate::frontend::sdl3_window) sonic_clouds: Vec<crate::frontend::map_view::SonicCloud>,
    /// Deterministic RNG state for gameplay decisions (spread, respawns), separate from cosmetic RNG.
    pub(in crate::frontend::sdl3_window) gameplay_rng: SimRng,
}

impl MatchState {
    pub(in crate::frontend::sdl3_window) fn new(
        mission_title: String,
        task_type: String,
        score_limit: Option<i32>,
        time_limit_secs: Option<f32>,
        mission_index: Option<usize>,
        briefing_text: Option<Vec<u8>>,
        ctf: Option<crate::engine::ctf::CtfMatch>,
        bot_skill: usize,
        weapon_rules: crate::frontend::map_view::WeaponRulesOverrides,
    ) -> Self {
        Self {
            mission_title,
            task_type,
            score_limit,
            time_limit_secs,
            mission_index,
            briefing_text,
            match_outcome: None,
            ctf,
            team_score_audio: Default::default(),
            deathmatch_score_audio: Default::default(),
            bot_skill,
            weapon_rules,
            match_elapsed: 0.0,
            players: PlayerSlots::new(),
            entity_ids: EntityIdAllocator::new(),
            projectiles: Vec::new(),
            sonic_clouds: Vec::new(),
            gameplay_rng: SimRng::new(DEFAULT_GAMEPLAY_SEED),
        }
    }

    pub(in crate::frontend::sdl3_window) fn match_end_reason(&self) -> Option<&'static str> {
        self.match_outcome.map(|(_, reason)| reason)
    }

    pub(in crate::frontend::sdl3_window) fn match_result_for(&self, observer: Option<PlayerId>) -> Option<MatchResult> {
        let (winner, _) = self.match_outcome?;
        Some(match winner {
            MatchWinner::Draw => MatchResult::Draw,
            MatchWinner::Player(pid) => {
                if observer == Some(pid) { MatchResult::Win } else { MatchResult::Loss }
            }
            MatchWinner::Bot(_) => MatchResult::Loss,
            MatchWinner::Team(team) => {
                let observer_team = observer
                    .and_then(|pid| self.players.get(pid))
                    .and_then(|p| p.team)
                    .unwrap_or(Team::Blue);
                if observer_team == team { MatchResult::Win } else { MatchResult::Loss }
            }
        })
    }

    pub(in crate::frontend::sdl3_window) fn hud_clock(&self) -> u32 {
        let countdown = self.task_type.eq_ignore_ascii_case("Domination");
        match_clock_seconds(if countdown { self.time_limit_secs } else { None }, self.match_elapsed)
    }
}

/// Local client-only presentation state (HUD timers, camera springs, audio cooldowns, decals).
pub(in crate::frontend::sdl3_window) struct LocalPresentationState {
    pub(in crate::frontend::sdl3_window) zoom: ViewZoom,
    pub(in crate::frontend::sdl3_window) announcement_remaining: f32,
    pub(in crate::frontend::sdl3_window) recoil_kick: f32,
    pub(in crate::frontend::sdl3_window) muzzle_flash_timer: f32,
    pub(in crate::frontend::sdl3_window) last_hud_shot: Option<(usize, f32)>,
    pub(in crate::frontend::sdl3_window) impacts: Vec<crate::frontend::map_view::ImpactEffect>,
    pub(in crate::frontend::sdl3_window) underwater_sound_timer: f32,
    pub(in crate::frontend::sdl3_window) step_sound_cooldown: f32,
    pub(in crate::frontend::sdl3_window) pain_sound_cooldown: f32,
    pub(in crate::frontend::sdl3_window) brass_sound_timer: Option<f32>,
    pub(in crate::frontend::sdl3_window) v_gun_offset: [f32; 3],
    pub(in crate::frontend::sdl3_window) view_weapon_spring: ViewWeaponSpring,
    pub(in crate::frontend::sdl3_window) target_player_hint: Option<(String, u8, f32)>,
    pub(in crate::frontend::sdl3_window) damage_view_kick: (f32, f32, f32),
    pub(in crate::frontend::sdl3_window) damage_indicator: Option<(f32, f32, f32)>,
    pub(in crate::frontend::sdl3_window) weapon_bar_highlight_timer: f32,
    pub(in crate::frontend::sdl3_window) pickup_hud: super::super::pickup_hud::PickupHud,
    pub(in crate::frontend::sdl3_window) third_person: bool,
    pub(in crate::frontend::sdl3_window) bob_xy_speed: f32,
    pub(in crate::frontend::sdl3_window) previous_view: super::super::view_motion::ViewAxes,
    pub(in crate::frontend::sdl3_window) view_origin_spring: ViewOriginSpring,
    pub(in crate::frontend::sdl3_window) view_origin_spring_offset: [f32; 3],
}

impl Default for LocalPresentationState {
    fn default() -> Self {
        Self {
            zoom: ViewZoom::default(),
            announcement_remaining: 0.0,
            recoil_kick: 0.0,
            muzzle_flash_timer: 0.0,
            last_hud_shot: None,
            impacts: Vec::new(),
            underwater_sound_timer: 0.0,
            step_sound_cooldown: 0.0,
            pain_sound_cooldown: 0.0,
            brass_sound_timer: None,
            v_gun_offset: [0.0; 3],
            view_weapon_spring: ViewWeaponSpring::default(),
            target_player_hint: None,
            damage_view_kick: (0.0, 0.0, 0.0),
            damage_indicator: None,
            weapon_bar_highlight_timer: 0.0,
            pickup_hud: Default::default(),
            third_person: false,
            bob_xy_speed: 0.0,
            previous_view: Default::default(),
            view_origin_spring: ViewOriginSpring::default(),
            view_origin_spring_offset: [0.0; 3],
        }
    }
}

impl LocalPresentationState {
    pub(in crate::frontend::sdl3_window) fn reset_for_respawn(&mut self) {
        self.zoom = ViewZoom::default();
        self.recoil_kick = 0.0;
        self.muzzle_flash_timer = 0.0;
        self.last_hud_shot = None;
        self.underwater_sound_timer = 0.0;
        self.step_sound_cooldown = 0.0;
        self.pain_sound_cooldown = 0.0;
        self.brass_sound_timer = None;
        self.view_weapon_spring = ViewWeaponSpring::default();
        self.target_player_hint = None;
        self.damage_view_kick = (0.0, 0.0, 0.0);
        self.bob_xy_speed = 0.0;
        self.previous_view = Default::default();
        self.view_origin_spring.reset();
        self.view_origin_spring_offset = [0.0; 3];
    }
}

/// Client container uniting the authoritative match state, the local player's handle,
/// and local-only presentation state.
pub(in crate::frontend::sdl3_window) struct ActiveGameSession {
    pub(in crate::frontend::sdl3_window) match_state: MatchState,
    pub(in crate::frontend::sdl3_window) presentation: LocalPresentationState,
    pub(in crate::frontend::sdl3_window) local_player_id: PlayerId,
}

impl ActiveGameSession {
    pub(in crate::frontend::sdl3_window) fn new_local(
        mut match_state: MatchState,
        local_player: PlayerState,
        presentation: LocalPresentationState,
    ) -> Self {
        let local_player_id = match_state.players.insert(local_player);
        Self { match_state, presentation, local_player_id }
    }

    pub(in crate::frontend::sdl3_window) fn local_player(&self) -> &PlayerState {
        self.match_state
            .players
            .get(self.local_player_id)
            .expect("local player slot must stay live for active session")
    }

    pub(in crate::frontend::sdl3_window) fn local_player_mut(&mut self) -> &mut PlayerState {
        self.match_state
            .players
            .get_mut(self.local_player_id)
            .expect("local player slot must stay live for active session")
    }

    pub(in crate::frontend::sdl3_window) fn match_result(&self) -> Option<MatchResult> {
        self.match_state.match_result_for(Some(self.local_player_id))
    }

    pub(in crate::frontend::sdl3_window) fn match_end_reason(&self) -> Option<&'static str> {
        self.match_state.match_end_reason()
    }

    pub(in crate::frontend::sdl3_window) fn set_local_match_result(
        &mut self,
        result: MatchResult,
        reason_key: &'static str,
    ) {
        let winner = match result {
            MatchResult::Win => MatchWinner::Player(self.local_player_id),
            MatchResult::Loss => MatchWinner::Bot(crate::engine::sim::EntityId::INVALID),
            MatchResult::Draw => MatchWinner::Draw,
        };
        self.match_state.match_outcome = Some((winner, reason_key));
    }

    pub(in crate::frontend::sdl3_window) fn hud_clock(&self) -> u32 {
        self.match_state.hud_clock()
    }

    pub(in crate::frontend::sdl3_window) fn signed_stride(&self) -> f32 {
        self.local_player().signed_stride()
    }
}

pub(in crate::frontend::sdl3_window) fn weapon_fire_sound_candidates(weapon_idx: usize) -> &'static [&'static str] {
    match weapon_idx {
        0 => &["weapon/pistol/shot_2.wav"],
        1 => &["weapon/mg/mg_1.wav", "weapon/mg/mg_2.wav"],
        2 => &["weapon/shotgun/shot_1.wav"],
        3 => &["weapon/gl/shot.wav"],
        4 => &["weapon/rifle/shot.wav"],
        5 => &["weapon/rl/rl_6_1.wav", "weapon/rl/rl_4_1.wav", "weapon/rl/rl_1_1.wav"],
        6 => &["weapon/hyperblaster/shot.wav"],
        7 => &["weapon/elektra/elektra_fire_loop.wav"],
        _ => &["weapon/supersonic/shot.wav"],
    }
}

pub(in crate::frontend::sdl3_window) fn normalize_player_model_name(raw: Option<&[u8]>) -> Vec<u8> {
    let Some(raw) = raw else { return b"baster".to_vec(); };
    let text = String::from_utf8_lossy(raw);
    let mut name = text.trim();
    if let Some(rest) = name.strip_prefix("players/").or_else(|| name.strip_prefix("players\\"))
        .or_else(|| name.strip_prefix("Players/")).or_else(|| name.strip_prefix("Players\\"))
    {
        name = rest;
    }
    if let Some(stem) = name.strip_suffix(".smd").or_else(|| name.strip_suffix(".SMD")) {
        name = stem;
    }
    if !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        name.as_bytes().to_vec()
    } else {
        b"baster".to_vec()
    }
}

/// Matches OG `CRuleTask::RuleTaskParse` (`0x100501f0`) Deathmatch aliases.
pub(in crate::frontend::sdl3_window) fn is_dm_task_type(task_type: &str) -> bool {
    task_type.eq_ignore_ascii_case("Deathmatch") || task_type.eq_ignore_ascii_case("DM")
}

/// Matches OG `CRuleTask::RuleTaskParse` (`0x100501f0`) Team Deathmatch aliases:
/// `_strnicmp(s, "Team", 4) == 0 || _stricmp(s, "TDM") == 0`.
pub(in crate::frontend::sdl3_window) fn is_tdm_task_type(task_type: &str) -> bool {
    (task_type.len() >= 4 && task_type.as_bytes()[..4].eq_ignore_ascii_case(b"Team"))
        || task_type.eq_ignore_ascii_case("TDM")
}

pub(in crate::frontend::sdl3_window) fn is_team_game(task_type: &str) -> bool {
    is_tdm_task_type(task_type)
        || task_type.eq_ignore_ascii_case("CTF")
        || task_type.eq_ignore_ascii_case("Domination")
        || task_type.eq_ignore_ascii_case("Assault")
}

// Always stretch the rendered game frame to cover the entire OpenGL framebuffer
// (including fullscreen when the compositor/desktop resolution differs from the
// selected game resolution) instead of rendering a small box in a corner.
pub(in crate::frontend::sdl3_window) fn game_viewport(_game: (i32, i32), _window: (i32, i32), pixels: (i32, i32)) -> (i32, i32, i32, i32) {
    (0, 0, pixels.0.max(1), pixels.1.max(1))
}

// Convert SDL window-relative mouse coordinates into virtual game/UI coordinates
// matching the stretched framebuffer projection.
pub(in crate::frontend::sdl3_window) fn window_to_game_coords(x: f32, y: f32, window: (i32, i32), game: (i32, i32)) -> (f32, f32) {
    if window.0 > 0 && window.1 > 0 && game.0 > 0 && game.1 > 0 {
        (
            x * game.0 as f32 / window.0 as f32,
            y * game.1 as f32 / window.1 as f32,
        )
    } else {
        (x, y)
    }
}
