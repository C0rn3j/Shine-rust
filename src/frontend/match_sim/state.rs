//! Authoritative match state, per-player state, scoring, and win-condition evaluation.

use crate::engine::ctf::Team;
use crate::engine::sim::{
    EntityIdAllocator, MatchClock, MatchWinner, PlayerId, PlayerSlots, SimRng,
    DEFAULT_GAMEPLAY_SEED,
};
use crate::frontend::map_view::{apply_armor_absorption, MapWorld, WeaponRulesOverrides};

use super::weapons::{hyperblaster_fire_gate, HyperblasterEvents, HyperblasterFireGate, ElektraEvents, MachinegunEvents, WeaponSwitchState};

#[derive(Clone, Copy, Debug)]
pub struct DeathCamera {
    pub elapsed: f64,
    pub yaw: f32,
}

impl DeathCamera {
    // PlayerDie (10116d40) sets the deadline. ServerProcessClientMoveCommand
    // (1004d940) checks the current attack bit and uses strict comparisons.
    pub fn advance(&mut self, dt: f32, attack: bool, force_delay: f32) -> bool {
        self.elapsed += f64::from(dt);
        let overdue = self.elapsed as f32 - 2.0;
        overdue > 0.0 && (attack || (force_delay > 0.0 && overdue > force_delay))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchResult { Win, Loss, Draw }

pub fn player_frag_delta(team_game: bool, victim_team: Option<&[u8]>) -> i32 {
    if team_game && victim_team == Some(b"1") { -1 } else { 1 }
}

pub fn team_frag_delta(team_game: bool, killer_team: Option<Team>, victim_team: Option<Team>) -> i32 {
    if team_game && killer_team.is_some() && killer_team == victim_team { -1 } else { 1 }
}

pub fn preview_team_scores(player_frags: i32, bots: &[(Option<&[u8]>, i32)]) -> (i32, i32) {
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

pub fn team_scores(players: &PlayerSlots<PlayerState>, bots: &[(Option<&[u8]>, i32)]) -> (i32, i32) {
    let mut scores = (0i32, 0i32);
    for (_, p) in players.iter() {
        match p.team.unwrap_or(Team::Blue) {
            Team::Blue => scores.0 = scores.0.saturating_add(p.frags),
            Team::Red => scores.1 = scores.1.saturating_add(p.frags),
        }
    }
    for (team, frags) in bots {
        match *team {
            Some(b"1") => scores.0 = scores.0.saturating_add(*frags),
            Some(b"2") => scores.1 = scores.1.saturating_add(*frags),
            _ => {}
        }
    }
    scores
}

pub fn preview_standings(scores: &[(i32, u32)]) -> Vec<usize> {
    let mut order: Vec<_> = (0..scores.len()).collect();
    order.sort_by(|&a, &b| scores[b].0.cmp(&scores[a].0).then(scores[a].1.cmp(&scores[b].1)));
    order
}

pub fn visible_standings(total: usize, capacity: usize) -> (usize, usize) {
    if total <= capacity { (total, 0) }
    else if capacity == 0 { (0, total) }
    else { (capacity - 1, total - (capacity - 1)) }
}

pub fn match_clock_seconds(limit: Option<f32>, elapsed: f32) -> u32 {
    match limit {
        Some(seconds) if seconds > 0.0 => (seconds - elapsed).max(0.0).ceil() as u32,
        _ => elapsed as u32,
    }
}

pub fn point_match_result(
    limit: Option<i32>, [blue, red]: [i32; 2], timed_out: bool,
) -> Option<(MatchResult, &'static str)> {
    if let Some(target) = limit.filter(|&n| n > 0) {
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

pub fn match_reason_fallback(key: &str) -> &'static [u8] {
    match key {
        "BlueHit" => b"Blue reached the point limit",
        "RedHit" => b"Red reached the point limit",
        "TimeLimitHit" => b"Time limit hit",
        _ => b"Frag limit hit",
    }
}

pub fn team_match_result(limit: Option<i32>, blue: i32, red: i32) -> Option<MatchResult> {
    let limit = limit.filter(|&n| n > 0)?;
    if blue < limit && red < limit { return None; }
    Some(match blue.cmp(&red) {
        std::cmp::Ordering::Greater => MatchResult::Win,
        std::cmp::Ordering::Less => MatchResult::Loss,
        std::cmp::Ordering::Equal => MatchResult::Draw,
    })
}

pub fn deathmatch_result(limit: Option<i32>, player: i32, bots: impl Iterator<Item = i32>) -> Option<MatchResult> {
    let limit = limit.filter(|&n| n > 0)?;
    let best_bot = bots.max();
    if player < limit && best_bot.is_none_or(|score| score < limit) { return None; }
    Some(match best_bot {
        Some(score) if score > player => MatchResult::Loss,
        Some(score) if score == player => MatchResult::Draw,
        _ => MatchResult::Win,
    })
}

pub fn normalize_player_model_name(raw: Option<&[u8]>) -> Vec<u8> {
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

pub fn is_dm_task_type(task_type: &str) -> bool {
    task_type.eq_ignore_ascii_case("Deathmatch") || task_type.eq_ignore_ascii_case("DM")
}

pub fn is_tdm_task_type(task_type: &str) -> bool {
    (task_type.len() >= 4 && task_type.as_bytes()[..4].eq_ignore_ascii_case(b"Team"))
        || task_type.eq_ignore_ascii_case("TDM")
}

pub fn is_team_game(task_type: &str) -> bool {
    is_tdm_task_type(task_type)
        || task_type.eq_ignore_ascii_case("CTF")
        || task_type.eq_ignore_ascii_case("Domination")
        || task_type.eq_ignore_ascii_case("Assault")
}

/// Authoritative per-player gameplay state (health, inventory, cooldowns, movement).
#[derive(Debug)]
pub struct PlayerState {
    pub name: String,
    pub team: Option<Team>,
    pub player_model: Vec<u8>,
    pub weapon_hand: u8,
    pub feet_pos: [f32; 3],
    pub velocity: [f32; 3],
    pub aim_yaw_deg: f32,
    pub aim_pitch_deg: f32,
    pub on_ground: bool,
    pub crouching: bool,
    pub knockback_time: f32,
    pub landing_time: f32,
    pub noclip: bool,
    pub god: bool,
    pub notarget: bool,
    pub fly: bool,
    pub health: i32,
    pub deaths: u32,
    pub frags: i32,
    pub armor: i32,
    pub active_weapon: usize,
    pub owned_weapons: [bool; 9],
    pub ammo: [i32; 9],
    pub fire_cooldown: f32,
    pub weapon_fire_animation: Option<(usize, f32)>,
    pub elektra_release_elapsed: Option<f32>,
    pub machinegun_release_elapsed: Option<f32>,
    pub hyperblaster_release_elapsed: Option<f32>,
    pub hyperblaster_events: Option<HyperblasterEvents>,
    pub machinegun_events: Option<MachinegunEvents>,
    pub elektra_events: Option<ElektraEvents>,
    pub hurt_cooldown: f32,
    pub teleport_cooldown: f32,
    pub jumppad_cooldown: f32,
    pub water_level: u8,
    pub air_deadline: f32,
    pub liquid_pain_until: f32,
    pub drown_damage: i32,
    pub weapon_switch: Option<WeaponSwitchState>,
    pub pending_weapon_switch: Option<usize>,
    pub tactical_bleed: [i8; 4],
    pub tactical_bleed_accum: f32,
    pub tactical_bleed_drop_timer: f32,
    pub tactical_organ_damage: [i16; 4],
    pub body_group_damage: [f32; 8],
    pub body_group_levels: [u8; 8],
    pub medipacks: i32,
    pub boomer_timer: f32,
    pub protector_timer: f32,
    pub protector_regen_timer: f32,
    pub fatality_timer: f32,
    pub bob_cycle: f32,
    pub death_cam: Option<DeathCamera>,
    pub respawn_input_locked: bool,
    pub death_gibbed: bool,
    pub death_raw_health: i32,
    pub last_cmd_seq: u32,
}

impl PlayerState {
    pub fn new_spawned(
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
            crouching: false,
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

    pub fn eye_height(&self) -> f32 {
        if self.crouching {
            crate::frontend::map_view::PLAYER_CROUCH_EYE_HEIGHT
        } else {
            crate::frontend::map_view::PLAYER_EYE_HEIGHT
        }
    }

    pub fn hull_height(&self) -> f32 {
        if self.crouching {
            crate::frontend::map_view::PLAYER_CROUCH_HEIGHT
        } else {
            crate::frontend::map_view::PLAYER_HEIGHT
        }
    }

    pub fn apply_hurt_trigger(&mut self, map: &MapWorld, now: f32, tactical_mode: bool) -> Option<i32> {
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

    pub fn apply_liquid_damage(
        &mut self,
        map: &MapWorld,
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
            amount - apply_armor_absorption(amount, &mut self.armor, tactical_mode, 0)
        };
        self.health -= damage;
        Some((damage, drowning))
    }

    pub fn can_start_attack(&self, attack: bool, ft: f32) -> bool {
        if !attack || self.fire_cooldown > 0.0
            || matches!(self.weapon_switch, Some(WeaponSwitchState::Holster { .. }))
        {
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

    pub fn advance_weapon_switch(&mut self, dt: f32, ft: f32) -> bool {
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

    pub fn reset_death_loadout(&mut self, match_elapsed: f32) {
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
        self.crouching = false;
    }

    pub fn reset_for_match_restart(&mut self, feet: [f32; 3], yaw: f32) {
        self.frags = 0;
        self.deaths = 0;
        self.health = 100;
        self.armor = 0;
        self.feet_pos = feet;
        self.velocity = [0.0; 3];
        self.aim_yaw_deg = yaw - 90.0;
        self.aim_pitch_deg = 0.0;
        self.on_ground = false;
        self.knockback_time = 0.0;
        self.landing_time = 0.0;
        self.hurt_cooldown = 0.0;
        self.teleport_cooldown = 0.0;
        self.jumppad_cooldown = 0.0;
        self.last_cmd_seq = 0;
        self.reset_death_loadout(0.0);
        self.respawn_input_locked = false;
        self.weapon_switch = None;
    }

    /// Cycle phase value in `[-1.0, 1.0]` used by view bobbing presentation.
    pub fn bob_phase_byte(&self) -> u8 {
        (self.bob_cycle * 256.0) as u8
    }
}

/// Shared authoritative match state (rules, timers, players, dynamic entities, gameplay RNG).
pub struct MatchState {
    pub mission_title: String,
    pub task_type: String,
    pub score_limit: Option<i32>,
    pub time_limit_secs: Option<f32>,
    pub mission_index: Option<usize>,
    pub briefing_text: Option<Vec<u8>>,
    pub match_outcome: Option<(MatchWinner, &'static str)>,
    pub ctf: Option<crate::engine::ctf::CtfMatch>,
    pub team_score_audio: crate::engine::ctf::TeamScoreAudio,
    pub deathmatch_score_audio: crate::engine::ctf::DeathmatchScoreAudio,
    pub bot_skill: usize,
    pub weapon_rules: WeaponRulesOverrides,
    pub match_elapsed: f32,
    /// Fixed-timestep accumulator and tick counter for deterministic simulation.
    pub clock: MatchClock,
    /// Explicit offline pause flag (halting simulation without conflating UI overlays like console).
    pub offline_paused: bool,
    pub players: PlayerSlots<PlayerState>,
    pub entity_ids: EntityIdAllocator,
    pub projectiles: Vec<crate::frontend::map_view::Projectile>,
    pub(crate) sonic_clouds: Vec<crate::frontend::map_view::SonicCloud>,
    pub gameplay_rng: SimRng,
}

impl MatchState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        mission_title: String,
        task_type: String,
        score_limit: Option<i32>,
        time_limit_secs: Option<f32>,
        mission_index: Option<usize>,
        briefing_text: Option<Vec<u8>>,
        ctf: Option<crate::engine::ctf::CtfMatch>,
        bot_skill: usize,
        weapon_rules: WeaponRulesOverrides,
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
            clock: MatchClock::default(),
            offline_paused: false,
            players: PlayerSlots::new(),
            entity_ids: EntityIdAllocator::new(),
            projectiles: Vec::new(),
            sonic_clouds: Vec::new(),
            gameplay_rng: SimRng::new(DEFAULT_GAMEPLAY_SEED),
        }
    }

    pub fn match_end_reason(&self) -> Option<&'static str> {
        self.match_outcome.map(|(_, reason)| reason)
    }

    pub fn match_result_for(&self, observer: Option<PlayerId>) -> Option<MatchResult> {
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

    pub fn hud_clock(&self) -> u32 {
        let countdown = self.task_type.eq_ignore_ascii_case("Domination");
        match_clock_seconds(if countdown { self.time_limit_secs } else { None }, self.match_elapsed)
    }

    /// Evaluates match win/time-limit conditions across 0, 1, or N humans plus bots.
    /// Stores and returns `Some((winner, reason_key))` on transition from active to ended.
    pub fn evaluate_match_result(&mut self, map: &MapWorld) -> Option<(MatchWinner, &'static str)> {
        if self.match_outcome.is_some() {
            return None;
        }
        let timed_out = self
            .time_limit_secs
            .is_some_and(|tl| tl > 0.0 && self.match_elapsed >= tl);
        let limit = self.score_limit.filter(|&n| n > 0);
        if limit.is_none() && !timed_out {
            return None;
        }

        let outcome = if self.task_type.eq_ignore_ascii_case("Domination")
            || self.task_type.eq_ignore_ascii_case("Assault")
        {
            let scores = if self.task_type.eq_ignore_ascii_case("Domination") {
                map.dom_scores
            } else {
                self.ctf.as_ref().map_or([0, 0], |g| g.captures)
            };
            point_match_result(self.score_limit, scores, timed_out).map(|(res, key)| {
                let winner = match res {
                    MatchResult::Win => MatchWinner::Team(Team::Blue),
                    MatchResult::Loss => MatchWinner::Team(Team::Red),
                    MatchResult::Draw => MatchWinner::Draw,
                };
                (winner, key)
            })
        } else if self.task_type.eq_ignore_ascii_case("CTF") {
            let [blue, red] = self.ctf.as_ref().map_or([0, 0], |c| c.captures);
            let limit_hit = limit.is_some_and(|t| blue >= t || red >= t);
            if limit_hit || timed_out {
                let winner = match blue.cmp(&red) {
                    std::cmp::Ordering::Greater => MatchWinner::Team(Team::Blue),
                    std::cmp::Ordering::Less => MatchWinner::Team(Team::Red),
                    std::cmp::Ordering::Equal => MatchWinner::Draw,
                };
                Some((winner, if limit_hit { "FragLimitHit" } else { "TimeLimitHit" }))
            } else {
                None
            }
        } else if is_tdm_task_type(&self.task_type) {
            let bots: Vec<_> = map.bots.iter().map(|b| (b.roster.option(b"t"), b.frags)).collect();
            let (blue, red) = team_scores(&self.players, &bots);
            let limit_hit = limit.is_some_and(|t| blue >= t || red >= t);
            if limit_hit || timed_out {
                let winner = match blue.cmp(&red) {
                    std::cmp::Ordering::Greater => MatchWinner::Team(Team::Blue),
                    std::cmp::Ordering::Less => MatchWinner::Team(Team::Red),
                    std::cmp::Ordering::Equal => MatchWinner::Draw,
                };
                Some((winner, if limit_hit { "FragLimitHit" } else { "TimeLimitHit" }))
            } else {
                None
            }
        } else if is_dm_task_type(&self.task_type) {
            let mut best_score = i32::MIN;
            let mut best_winner = MatchWinner::Draw;
            let mut tied = true;
            for (pid, p) in self.players.iter() {
                if p.frags > best_score {
                    best_score = p.frags;
                    best_winner = MatchWinner::Player(pid);
                    tied = false;
                } else if p.frags == best_score {
                    tied = true;
                }
            }
            for bot in &map.bots {
                if bot.frags > best_score {
                    best_score = bot.frags;
                    best_winner = MatchWinner::Bot(bot.entity_id);
                    tied = false;
                } else if bot.frags == best_score {
                    tied = true;
                }
            }
            let limit_hit = limit.is_some_and(|t| best_score >= t);
            if limit_hit || timed_out {
                let winner = if tied || best_score == i32::MIN {
                    MatchWinner::Draw
                } else {
                    best_winner
                };
                Some((winner, if limit_hit { "FragLimitHit" } else { "TimeLimitHit" }))
            } else {
                None
            }
        } else {
            None
        };

        if let Some((winner, reason)) = outcome {
            self.match_outcome = Some((winner, reason));
        }
        outcome
    }
}
