//! Combat sub-mode selection, target threat scoring, weapon evaluation, and enemy prediction.

use super::*;

/// Tactical waypoint-scoring parameters from `OB_FightingPros` (`Scripts/*.map`)
/// and `AICallback_FightingPros_GetTargetsFild` (`0x100bd5e0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FightingProsParams {
    pub vis_factor: f32,
    pub counter_weight: f32,
    pub max_water_delta_z: f32,
    pub water_z_factor: f32,
    pub z_factor: f32,
    pub max_delta_z: f32,
    pub distance_quality_weight: f32,
    pub max_enemy_rpoi_dist: f32,
    pub enemy_rpoi_factor: f32,
    pub enemy_rpoi_z_factor: f32,
    pub forward_dot_factor: f32,
    pub strafe_factor: f32,
}

impl Default for FightingProsParams {
    fn default() -> Self {
        Self {
            vis_factor: 30.0,
            counter_weight: 10.0,
            max_water_delta_z: 256.0,
            water_z_factor: 1.2,
            z_factor: 0.3,
            max_delta_z: 512.0,
            distance_quality_weight: 200.0,
            max_enemy_rpoi_dist: 1000.0,
            enemy_rpoi_factor: 0.1,
            enemy_rpoi_z_factor: 0.05,
            forward_dot_factor: 200.0,
            strafe_factor: 250.0,
        }
    }
}

impl FightingProsParams {
    /// Extract `&*OPros*` parameter overrides from `OB_FightingPros` if present.
    pub fn from_entities(entities: &[LogicEntity]) -> Self {
        fn find_suffix_f32(ent: &LogicEntity, suffix: &[u8]) -> Option<f32> {
            ent.fields.iter().rev().find(|(k, _)| {
                k.starts_with(b"&")
                    && k.len() >= suffix.len()
                    && k[k.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
            }).and_then(|(_, v)| std::str::from_utf8(v).ok()?.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
        }
        let mut p = Self::default();
        for ent in entities {
            if ent.get(b"classname").is_some_and(|c| c.eq_ignore_ascii_case(b"AI_Ideal_Objective"))
                && ent.get(b"name").is_some_and(|n| n.eq_ignore_ascii_case(b"OB_FightingPros"))
                && ent.get(b"template") != Some(b"0")
            {
                if let Some(v) = find_suffix_f32(ent, b"OProsVisFactor") { p.vis_factor = v; }
                if let Some(v) = find_suffix_f32(ent, b"OProsCounterWeight") { p.counter_weight = v; }
                if let Some(v) = find_suffix_f32(ent, b"OProsMaxWaterDeltaZ") { p.max_water_delta_z = v.max(0.0); }
                if let Some(v) = find_suffix_f32(ent, b"OProsWaterZFactor") { p.water_z_factor = v; }
                if let Some(v) = find_suffix_f32(ent, b"OProsZFactor") { p.z_factor = v; }
                if let Some(v) = find_suffix_f32(ent, b"OProsMaxDeltaZ") { p.max_delta_z = v.max(0.0); }
                if let Some(v) = find_suffix_f32(ent, b"OProsDistanceQualityWeight") { p.distance_quality_weight = v; }
                if let Some(v) = find_suffix_f32(ent, b"OProsMaxEnemyRPoiDist") { p.max_enemy_rpoi_dist = v.max(0.0); }
                if let Some(v) = find_suffix_f32(ent, b"OProsEnemyRPoiFactor") { p.enemy_rpoi_factor = v; }
                if let Some(v) = find_suffix_f32(ent, b"OProsEnemyRPoiZFactor") { p.enemy_rpoi_z_factor = v; }
                if let Some(v) = find_suffix_f32(ent, b"OProsForwardDotFactor") { p.forward_dot_factor = v; }
                if let Some(v) = find_suffix_f32(ent, b"OProsStrafeFactor") { p.strafe_factor = v; }
            }
        }
        p
    }
}

/// Select the highest-scoring tactical combat waypoint around the bot, mirroring
/// `AICallback_FightingPros_GetTargetsFild` (`0x100bd5e0`).
///
/// Performs two 12-hop, 256-node BFS sweeps from the bot's and enemy's nearest
/// reference points, scoring candidates by inverse enemy distance, reachability
/// hops, water escape, hazard avoidance, high ground, proximity, and flanking
/// angle outside `enemy_forward`.
pub fn select_fighting_pros_waypoint(
    graph: &[PatrolPoint],
    bot_pos: [f32; 3],
    bot_in_water: bool,
    enemy_pos: [f32; 3],
    enemy_forward: [f32; 3],
    params: &FightingProsParams,
) -> Option<[f32; 3]> {
    use std::collections::{HashMap, VecDeque};
    if graph.is_empty() {
        return None;
    }
    let nearest = |p: [f32; 3]| -> usize {
        graph
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let da = (a.origin[0] - p[0]).powi(2) + (a.origin[1] - p[1]).powi(2) + (a.origin[2] - p[2]).powi(2);
                let db = (b.origin[0] - p[0]).powi(2) + (b.origin[1] - p[1]).powi(2) + (b.origin[2] - p[2]).powi(2);
                da.total_cmp(&db)
            })
            .map(|(i, _)| i)
            .unwrap_or(0)
    };
    let bfs_hops = |start: usize| -> HashMap<usize, usize> {
        let mut hops = HashMap::new();
        let mut q = VecDeque::new();
        hops.insert(start, 0);
        q.push_back(start);
        while let Some(u) = q.pop_front() {
            let d = hops[&u];
            if d >= 12 {
                continue;
            }
            for &v in &graph[u].neighbors {
                if hops.len() >= 256 {
                    break;
                }
                if !hops.contains_key(&v) {
                    hops.insert(v, d + 1);
                    q.push_back(v);
                }
            }
        }
        hops
    };
    let bot_node = nearest(bot_pos);
    let enemy_node = nearest(enemy_pos);
    let bot_hops = bfs_hops(bot_node);
    let enemy_hops = bfs_hops(enemy_node);
    let bot_enemy_d2 = (bot_pos[0] - enemy_pos[0]).powi(2)
        + (bot_pos[1] - enemy_pos[1]).powi(2)
        + (bot_pos[2] - enemy_pos[2]).powi(2);
    let half_fwd = params.forward_dot_factor * 0.5;
    let mut best: Option<(f32, usize)> = None;
    for &idx in bot_hops.keys() {
        let node = &graph[idx];
        let dx = node.origin[0] - enemy_pos[0];
        let dy = node.origin[1] - enemy_pos[1];
        let dz = node.origin[2] - enemy_pos[2];
        let d2 = dx * dx + dy * dy + dz * dz;
        let denom = d2.max(10_000.0) + 10_000.0;
        let mut score = (bot_enemy_d2 / denom).min(20.0) * params.counter_weight;
        if let Some(&eh) = enemy_hops.get(&idx) {
            score += (32.0 - eh as f32) * params.counter_weight;
        } else {
            score -= 400.0;
        }
        if bot_in_water && node.origin[2] > bot_pos[2] + 40.0 {
            let rise = (node.origin[2] - (bot_pos[2] + 40.0)).min(params.max_water_delta_z);
            score += rise * params.water_z_factor;
        }
        if node.has_trigger_hurt {
            score -= 450.0;
        }
        score += ((node.origin[2] - bot_pos[2]) * params.z_factor)
            .clamp(-params.max_delta_z, params.max_delta_z);
        let d = d2.sqrt();
        if d < params.max_enemy_rpoi_dist {
            score += (params.max_enemy_rpoi_dist - d) * params.enemy_rpoi_factor;
        }
        score += dz * params.enemy_rpoi_z_factor;
        if d > 1e-4 {
            let dot = (enemy_forward[0] * dx + enemy_forward[1] * dy + enemy_forward[2] * dz) / d;
            score += (1.0 - dot) * half_fwd;
        }
        if idx == bot_node {
            score -= params.distance_quality_weight;
        }
        if best.is_none_or(|(bs, _)| score > bs) {
            best = Some((score, idx));
        }
    }
    best.map(|(_, idx)| graph[idx].origin)
}


/// Per-bot `R_*_Fighting_Control` enemy-selection score delta:
/// - `Baster`/`Lr300`/`Ron`/`Gregor` shared (`0x1007a380`):
///   `+150.0` if targeting self, `+dist_sq * (500.0 / 300.0^2)` within `300.0u`,
///   and `(enemy_frags - my_frags) * 10.0`.
/// - `Mario` (`0x10080850`):
///   `+250.0` if targeting self, `+dist_sq * (1500.0 / 800.0^2)` within `800.0u`,
///   and `(enemy_frags - my_frags) * 20.0`.
/// - `Generic` (`0x100c3170`): falls back to [`fighting_control_enemy_score_delta`].
pub fn fighting_control_enemy_score_delta_for_persona(
    persona: BotItemPersona,
    targeting_me: bool,
    my_health: f32,
    enemy_health: f32,
    my_frags: i32,
    enemy_frags: i32,
    dz: f32,
    dist: f32,
    enemy_visible: bool,
) -> f32 {
    match persona {
        BotItemPersona::Generic => fighting_control_enemy_score_delta(
            targeting_me,
            my_health,
            enemy_health,
            dz,
            dist,
            enemy_visible,
        ),
        BotItemPersona::Mario => {
            let mut s = if targeting_me { 250.0 } else { 0.0 };
            if dist <= 800.0 {
                s += dist * dist * 0.00234375;
            }
            s + (enemy_frags - my_frags) as f32 * 20.0
        }
        BotItemPersona::Baster
        | BotItemPersona::Lr300
        | BotItemPersona::Ron
        | BotItemPersona::Gregor => {
            let mut s = if targeting_me { 150.0 } else { 0.0 };
            if dist <= 300.0 {
                s += dist * dist * 0.0055555557;
            }
            s + (enemy_frags - my_frags) as f32 * 10.0
        }
    }
}


/// Exact OG `CheckDistanceWithinSkillThreshold` (`0x100c55f0`) aim-ray cone check
/// called by `AICallback_S_CheckAttack` (`0x100c56c0`) on weapon fire event `0x16`.
///
/// Constants verified against `Bin/ShineEng.dll`:
/// - `0x10156368 = 64.0f`
/// - `0x10156644 = 128.0f`
/// - `0x1015a430 = 4_000_000.0f`
/// - `0x10159918 = 16_384.0f`
/// - `0x1015a428 = 2e-7`
pub fn og_check_attack_aim_hit(dist: f32, aim_dot: f32) -> bool {
    if dist < 64.0 {
        return true;
    }
    if dist < 128.0 && aim_dot > 0.0 {
        return true;
    }
    let dist_sq = (dist * dist).min(4_000_000.0);
    ((dist_sq - 16_384.0) * 2e-7_f32) < aim_dot
}

/// Exact OG `EvaluateEnemyThreatPower` (`0x100c11e0`) distance- and elevation-weighted
/// enemy threat power score (base `100.0`).
///
/// Intentional fixes relative to OG typos noted in Ghidra:
/// - Hyperblaster active-weapon bonus checks mask bit `0x40` (not RL bit `0x20`).
/// - Elektra uses its own ammo slot (`ammo[7]`, index matching `weapon_idx == 7`).
pub fn evaluate_enemy_threat_power(
    delta: [f32; 3],
    active_weapon: usize,
    owned_weapons: &[bool; 9],
    ammo: &[i32; 9],
) -> f32 {
    let legacy = legacy_og_bugs_enabled();
    let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
    let elektra_ammo = if legacy { ammo[5] } else { ammo[7] };
    let has = |idx: usize| {
        idx < 9
            && owned_weapons[idx]
            && match idx {
                7 => elektra_ammo > 0,
                8 => ammo[6] > 0,
                _ => ammo[idx] > 0,
            }
    };
    let mut power = 100.0;
    // MG (1, mask 0x02)
    if has(1) {
        power += (ammo[1].min(25) * 2) as f32;
    }
    // SG (2, mask 0x04)
    if has(2) {
        power += (128.0 / (dist + 128.0)) * (ammo[2].min(10) * 3) as f32;
    }
    // GL (3, mask 0x08)
    if has(3) {
        let elev = if delta[2] <= 0.0 { 1.2 } else { 0.5 };
        power += (200.0 / (dist + 200.0)) * elev * (ammo[3].min(10) * 6) as f32;
    }
    // Sonic/Rifle (4, mask 0x10)
    if has(4) {
        power += if ammo[4] < 3 {
            (ammo[4] * 30) as f32
        } else {
            100.0
        };
    }
    // RL (5, mask 0x20)
    if has(5) {
        power += (512.0 / (dist + 512.0)) * (ammo[5].min(12) * 8) as f32;
    }
    // HB (6, mask 0x40)
    if has(6) {
        power += (512.0 / (dist + 512.0)) * ammo[6].min(100) as f32;
    }
    // Elektra / Rail (7, mask 0x80)
    if has(7) {
        power += (elektra_ammo.min(30) * 4) as f32;
    }
    // Extra (8, mask 0x100)
    if has(8) {
        power += 100.0;
    }
    // Active-weapon bonus matching `0x100c11e0`.
    let active_bonus = match active_weapon {
        1 if has(1) => 50.0,
        2 if has(2) => 50.0,
        3 if has(3) => 80.0,
        4 if has(4) => 120.0,
        5 if has(5) => 120.0,
        6 if if legacy { has(5) } else { has(6) } => 100.0,
        7 if has(7) => 250.0,
        8 if has(8) => 100.0,
        _ => 0.0,
    };
    power + active_bonus
}

/// Relative enemy threat-power delta from `R_*_Fighting` (`0x100c2d22`..`0x100c2d6b`).
pub fn fighting_enemy_threat_power_delta(
    curr_power: f32,
    cand_power: f32,
    d_ratio: f32,
) -> f32 {
    if curr_power <= 1e-3 || cand_power <= 1e-3 {
        return 0.0;
    }
    if cand_power > curr_power * 1.2 {
        ((cand_power * d_ratio) / curr_power).min(6.0) * 30.0
    } else if curr_power > cand_power * 1.2 {
        -((curr_power * d_ratio) / cand_power).min(6.0) * 30.0
    } else {
        0.0
    }
}

/// Per-bot `R_*_Fighting` (`Baster` `0x10079850`, `Mario` `0x1007fd30`,
/// `Lr300` `0x100866c0`, `Ron` `0x1008bc90`, `Gregor` `0x10091900`,
/// generic `0x100c26d0`) enemy-target scoring branch (`iVar5 == 1`).
#[allow(clippy::too_many_arguments)]
pub fn fighting_enemy_score_delta_for_persona(
    persona: BotItemPersona,
    curr_d2: f32,
    cand_d2: f32,
    curr_visible: bool,
    cand_visible: bool,
    curr_targeting_me: bool,
    cand_targeting_me: bool,
    curr_frags: i32,
    cand_frags: i32,
) -> f32 {
    let (ratio_thresh, dist_num, vis_bonus, vis_slope, tgt_mult, tgt_bonus, frag_scale) =
        match persona {
            BotItemPersona::Baster => (1.4, 50.0, 150.0, 0.003, 20.0, 50.0, 12.0),
            BotItemPersona::Mario => (1.4, 40.0, 550.0, 0.008, 150.0, 150.0, 40.0),
            BotItemPersona::Lr300 => (1.5, 0.2, 550.0, 0.006, 20.0, 50.0, 12.0),
            BotItemPersona::Ron => (1.5, 0.2, 350.0, 0.004, 20.0, 50.0, 12.0),
            BotItemPersona::Gregor => (1.5, 0.2, 250.0, 0.004, 20.0, 50.0, 12.0),
            BotItemPersona::Generic => (1.5, 0.2, 250.0, 0.003, 20.0, 50.0, 0.0),
        };
    let mut score = 0.0;
    if curr_d2 > cand_d2 * ratio_thresh {
        score += (curr_d2 * dist_num) / (cand_d2 + 1000.0) + 100.0;
    } else if cand_d2 > curr_d2 * ratio_thresh {
        score -= (cand_d2 * dist_num) / (curr_d2 + 1000.0) + 100.0;
    }
    if !curr_visible && cand_visible {
        score += vis_bonus;
        if cand_d2 < 200_000.0 {
            score += (200_000.0 - cand_d2) * vis_slope;
        }
    }
    let d_ratio = if curr_d2 > 1e-3 {
        (cand_d2 / curr_d2).clamp(0.1, 10.0)
    } else {
        1.0
    };
    if cand_targeting_me {
        score += d_ratio * tgt_mult;
        if !curr_targeting_me {
            score += tgt_bonus;
        }
    }
    if !curr_targeting_me && frag_scale != 0.0 {
        score += (cand_frags - curr_frags) as f32 * frag_scale;
    }
    score
}


/// Exact OG `AICallback_R_Fighting_Control` (`0x100c3170`) enemy target scoring modifier.
pub fn fighting_control_enemy_score_delta(
    targeting_me: bool,
    my_hp: f32,
    enemy_hp: f32,
    enemy_dz: f32,
    dist: f32,
    enemy_visible: bool,
) -> f32 {
    let mut score = 0.0;
    if targeting_me {
        score += 150.0;
    }
    score += (my_hp - enemy_hp) * 4.0;
    if enemy_dz > 100.0 {
        score -= 150.0;
    } else if enemy_dz < -100.0 {
        score += 150.0;
    }
    score += (1000.0 - dist.min(1000.0)) * 0.25;
    if enemy_visible {
        score += 400.0;
    }
    score
}


/// Exact OG `ScoreWeaponRangeEffectiveness` (`0x100bf0a0`) piecewise linear range effectiveness
/// for weapons `0..=8`, used by per-bot `FightingPros` / `FightingDuel` target selectors.
pub fn score_weapon_range_effectiveness(weapon_id: usize, distance: f32) -> f32 {
    let d = distance.max(0.0);
    match weapon_id {
        0 => {
            if d >= 2000.0 {
                0.0
            } else if d > 1000.0 {
                (2000.0 - d) * 0.001
            } else {
                d * 0.001
            }
        }
        1 => {
            if d < 1000.0 {
                (1000.0 - d) * 0.001
            } else {
                0.0
            }
        }
        2 | 3 => {
            if d < 500.0 {
                (500.0 - d) * 0.002
            } else {
                0.0
            }
        }
        4 => {
            if d >= 1000.0 {
                1.0
            } else {
                d * 0.001
            }
        }
        5 => {
            if d >= 2500.0 {
                0.0
            } else if d > 500.0 {
                (2500.0 - d) * 0.0005
            } else {
                d * 0.002
            }
        }
        6 => {
            if d < 3000.0 {
                (3000.0 - d) * 0.00033
            } else {
                0.0
            }
        }
        7 => {
            if d >= 6000.0 {
                0.0
            } else if d <= 1000.0 {
                1.0
            } else {
                (6000.0 - d) * 0.0002
            }
        }
        8 => {
            if d >= 3000.0 {
                0.0
            } else if d > 1000.0 {
                (3000.0 - d) * 0.0005
            } else {
                d * 0.001
            }
        }
        _ => 0.0,
    }
}

/// Tactical combat sub-objective selected by `EvaluateBotFightingWeaponScores` (`0x100b9760`)
/// and per-bot `BotSelectCombatWeapons_*` (`0x10075d60`..`0x1008dd40`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombatSubMode {
    /// `OB_FightingDuel` (`S_NewDuel`, profile slot 0)
    Duel,
    /// `OB_FightingPros` (`S_NewPros`, profile slot 1)
    Pros,
    /// `OB_FightingEvas` (`S_NewEvas`, profile slot 2)
    Evas,
}

/// Inputs for `evaluate_bot_combat_weapons_and_profiles`.
#[derive(Clone, Copy, Debug)]
pub struct CombatWeaponEvalInput {
    pub persona: BotItemPersona,
    pub health: f32,
    pub distance: f32,
    /// `bot.z - enemy.z` (`> 0` means bot holds high ground!).
    pub dz_bot_minus_enemy: f32,
    pub visible: bool,
    pub active_weapon: usize,
    pub owned_weapons: [bool; 9],
    /// Native ammo slots (`[1]=MG, [2]=SG, [3]=GL, [4]=Rifle, [5]=RL, [6]=HB/Sonic, [7]=Elektra`).
    pub ammo: [i32; 9],
    pub skill: u8,
    pub gravity: f32,
    pub sonic_shot_size: i32,
    pub pistol_hspread: i32,
    pub pistol_vspread: i32,
    pub shotgun_hspread: i32,
    pub shotgun_vspread: i32,
    pub max_lead_dist: f32,
}

/// Result of `evaluate_bot_combat_weapons_and_profiles`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CombatWeaponEvalResult {
    /// `[Duel, Pros, Evas]` tactical profile base scores.
    pub profile_scores: [f32; 3],
    /// `[Duel, Pros, Evas]` winning weapon IDs.
    pub profile_weapons: [usize; 3],
    pub selected_profile: CombatSubMode,
    pub selected_weapon: usize,
}

/// Exact OG `EvaluateBotFightingWeaponScores` (`0x100b9760`) and all 5 per-bot
/// `BotSelectCombatWeapons_*` (`0x10075d60` Baster, `0x1007c870` Mario,
/// `0x10082c40` Lr300, `0x100886f0` Ron, `0x1008dd40` Gregor) plus
/// `SelectBotFightingWeapon` (`0x100bbd70`) profile arbitration.
///
/// Preserves the intentional Elektra ID fix (`7` instead of Generic `100b9760`'s typo `6`;
/// all 5 per-bot evaluators already emit `7`).
pub fn evaluate_bot_combat_weapons_and_profiles(inp: &CombatWeaponEvalInput) -> CombatWeaponEvalResult {
    let d = inp.distance.max(0.0);
    let dz = inp.dz_bot_minus_enemy;
    let z_ratio = if d > 1e-4 { dz / d } else { 0.0 };
    let hp = inp.health;
    let s = inp.skill.min(9) as f32;
    let sonic_sz = inp.sonic_shot_size.max(1) as f32;
    let active_has_ammo = match inp.active_weapon {
        0 => true,
        8 => inp.ammo[6] > inp.sonic_shot_size,
        w if w < 9 => inp.ammo[w] > 0,
        _ => false,
    };
    let is_per_bot = inp.persona != BotItemPersona::Generic;
    let apply_hyst = |w: usize, vals: &mut [f32; 3], keep: [f32; 3], switch_pen: f32, sg_ok: bool| {
        if !is_per_bot || !inp.visible {
            return;
        }
        let holding_this = inp.active_weapon == w && (w != 2 || sg_ok);
        if holding_this {
            for i in 0..3 { vals[i] += keep[i]; }
        } else if inp.active_weapon != 0 && (inp.persona == BotItemPersona::Gregor || active_has_ammo) {
            for i in 0..3 { vals[i] -= switch_pen; }
        }
    };

    // Profile base scores: [Duel, Pros, Evas].
    let mut base = [0.0f32; 3];
    match inp.persona {
        BotItemPersona::Generic => {
            if d < 512.0 {
                if hp <= 50.0 { base[2] = 20.0; } else { base[1] = ((hp - 50.0) * 10.0 + 70.0).trunc(); }
            } else if d < 1024.0 {
                base[0] = 10.0;
                if hp < 20.0 { base[2] = 30.0; }
            } else if hp >= 20.0 {
                base[0] = 20.0;
            } else {
                base[2] = 40.0;
            }
        }
        BotItemPersona::Baster => {
            if d < 300.0 {
                base[1] = if hp <= 50.0 { base[2] = 25.0; 100.0 } else { 900.0 };
            } else if d < 1024.0 {
                base[0] = 10.0;
                if hp < 20.0 { base[2] = 35.0; }
            } else if hp >= 20.0 {
                base[0] = 20.0;
            } else {
                base[2] = 45.0;
            }
        }
        BotItemPersona::Mario => {
            if d < 512.0 {
                base[1] = if hp <= 30.0 { base[2] = 25.0; 180.0 } else { 1180.0 };
            } else if d < 1024.0 {
                base[0] = 10.0;
                base[1] = 80.0;
                if hp < 20.0 { base[2] = 35.0; }
            } else if hp >= 20.0 {
                base[0] = 20.0;
            } else {
                base[2] = 45.0;
            }
        }
        BotItemPersona::Lr300 => {
            if d < 200.0 {
                if hp <= 50.0 {
                    base[0] = 40.0;
                    base[1] = 100.0;
                    if hp < 30.0 { base[2] = 25.0; }
                } else {
                    base[1] = 800.0;
                }
            } else if d <= 512.0 || d >= 1024.0 {
                if hp >= 60.0 { base[0] = 60.0; } else { base[0] = 40.0; base[2] = 130.0; }
            } else {
                base[0] = 40.0;
                if hp < 60.0 { base[2] = ((60.0 - hp) * 3.0 + 35.0).trunc(); }
            }
        }
        BotItemPersona::Ron => {
            if d < 400.0 {
                base[1] = if hp <= 50.0 { base[2] = 25.0; 100.0 } else { 600.0 };
            } else if d < 1024.0 {
                base[0] = 10.0;
                if hp < 20.0 { base[2] = 35.0; }
            } else if hp >= 20.0 {
                base[0] = 20.0;
            } else {
                base[2] = 45.0;
            }
        }
        BotItemPersona::Gregor => {
            if d < 200.0 {
                base[1] = if hp <= 50.0 { base[2] = 25.0; 100.0 } else { 600.0 };
            } else if d <= 512.0 || d >= 1024.0 {
                if hp >= 20.0 { base[0] = 20.0; } else { base[2] = 45.0; }
            } else {
                base[0] = 10.0;
                if hp < 20.0 { base[2] = 35.0; }
            }
        }
    }
    if z_ratio > 0.0 {
        base[0] += 10.0;
        if inp.persona == BotItemPersona::Mario { base[1] += 40.0; }
    }
    if z_ratio > 0.5 {
        base[0] += if inp.persona == BotItemPersona::Ron { 40.0 } else { 10.0 };
        if inp.persona == BotItemPersona::Mario { base[1] += 35.0; }
    }
    if z_ratio > 0.7 {
        base[0] += if inp.persona == BotItemPersona::Ron { 110.0 } else { 10.0 };
        if inp.persona == BotItemPersona::Mario { base[1] += 25.0; }
    }

    let max_lead = inp.max_lead_dist.max(1.0);
    let pistol_base = if is_per_bot {
        if d <= max_lead {
            let denom = d * 4.0 * inp.pistol_hspread as f32 * inp.pistol_vspread as f32 * 0.00012207 + 1.0;
            let att = (2048.0 / denom).min(1.0);
            let f = 1.0 - d / max_lead;
            f * f * att * -2000.0 - 300.0
        } else {
            -10300.0
        }
    } else {
        -300.0
    };
    let mut best_s = if is_per_bot { [pistol_base; 3] } else { [-300.0, -500.0, -200.0] };
    let mut best_w = [0usize; 3];
    let mut consider = |w: usize, vals: [f32; 3], allow: [bool; 3]| {
        for i in 0..3 {
            if allow[i] && best_s[i] < base[i] + vals[i] {
                best_s[i] = base[i] + vals[i];
                best_w[i] = w;
            }
        }
    };

    // Rifle (4)
    if inp.owned_weapons[4] && inp.ammo[4] > 0 {
        let a = inp.ammo[4];
        let mut v = if inp.persona == BotItemPersona::Lr300 {
            if a > 2 { [145.0, 40.0, 85.0] } else { [120.0, 35.0, 75.0] }
        } else if a > 5 {
            [30.0, 20.0, 20.0]
        } else {
            [20.0, 15.0, 10.0]
        };
        if inp.persona == BotItemPersona::Lr300 {
            if d <= 512.0 {
                let pen = (550.0 - d) * (10.0 - s) * 0.1;
                for x in &mut v { *x -= pen; }
            } else {
                v[0] += (d.min(2000.0) - 512.0) * 0.2 + 90.0;
                v[1] += 12.0;
                v[2] += 10.0;
            }
            apply_hyst(4, &mut v, [700.0, 400.0, 500.0], 50.0, true);
        } else {
            if d > 512.0 { v[0] += 10.0; v[1] += 5.0; v[2] += 10.0; }
            if d > 1024.0 { v[0] += 20.0; }
            if d > 2048.0 { v[0] += 40.0; }
            apply_hyst(4, &mut v, [100.0; 3], 100.0, true);
        }
        consider(4, v, [true; 3]);
    }

    // Shotgun (2)
    if inp.owned_weapons[2] && inp.ammo[2] > 0 {
        let a = inp.ammo[2];
        if is_per_bot {
            let (sg_a, sg_b, keep, c_base, l_base, e_base) = match inp.persona {
                BotItemPersona::Baster => (75.0, 180.0, 100.0, 10.0, 5.0, 2.0),
                BotItemPersona::Mario => (80.0, 100.0, 180.0, 25.0, 15.0, 12.0),
                BotItemPersona::Lr300 => (30.0, 170.0, 100.0, 10.0, 5.0, 2.0),
                BotItemPersona::Ron => (80.0, 300.0, 120.0, 10.0, 5.0, 2.0),
                BotItemPersona::Gregor => (100.0, 400.0, 100.0, 10.0, 5.0, 2.0),
                BotItemPersona::Generic => unreachable!(),
            };
            let sg_base = if d <= max_lead {
                let denom = d * 4.0 * inp.shotgun_hspread as f32 * inp.shotgun_vspread as f32 * 0.00012207 + 1.0;
                let att = (2048.0 / denom).min(1.0);
                let f = 1.0 - d / max_lead;
                sg_a - (1.0 - f * f * att) * sg_b
            } else {
                -10000.0
            };
            let mut v = [
                sg_base + l_base,
                if a < 11 { sg_base + c_base } else { sg_base * 0.5 + c_base },
                sg_base + e_base,
            ];
            if d < 512.0 { v[1] += if inp.persona == BotItemPersona::Mario { 25.0 } else { 10.0 }; }
            if a > 10 { v[1] += 10.0; }
            if d < 256.0 {
                v[1] += if inp.persona == BotItemPersona::Mario { 90.0 } else { 30.0 };
                v[2] += 20.0;
                v[0] += 15.0;
            }
            if d < 160.0 {
                v[1] += if inp.persona == BotItemPersona::Mario { 130.0 } else { 30.0 };
            }
            if inp.persona == BotItemPersona::Mario && d < 100.0 { v[1] += 50.0; }
            apply_hyst(2, &mut v, [keep; 3], 100.0, sg_base > 0.0);
            consider(2, v, [true; 3]);
        } else {
            let mut c = if d < 1024.0 { 20.0 } else { 10.0 };
            if a > 10 { c += 10.0; }
            let (mut l, mut e) = (5.0, 2.0);
            if d < 512.0 { c += 30.0; l = 20.0; e = 22.0; }
            if d < 200.0 { c += 30.0; }
            consider(2, [l, c, e], [true; 3]);
        }
    }

    // Supersonic (8, shares ammo[6])
    if inp.owned_weapons[8] && inp.ammo[6] as f32 > sonic_sz {
        let a = inp.ammo[6] as f32;
        let (mut l, mut e) = if inp.persona == BotItemPersona::Gregor {
            let l0 = if a > sonic_sz * 3.0 { 300.0 } else { 200.0 };
            let mut e0 = if a > sonic_sz * 2.0 { 125.0 } else { 25.0 };
            if a > sonic_sz * 3.0 { e0 += 150.0; }
            (l0, e0)
        } else {
            let l0 = if a > sonic_sz * (if is_per_bot { 3.0 } else { 2.0 }) { 30.0 } else { 20.0 };
            let mut e0 = if a > sonic_sz * 2.0 { 35.0 } else { 25.0 };
            if a > sonic_sz * 3.0 { e0 += if is_per_bot { 15.0 } else { 10.0 }; }
            (l0, e0)
        };
        if inp.persona == BotItemPersona::Gregor {
            if d < 512.0 { l -= 130.0; }
            if d > 512.0 { l += 140.0; }
            if d > 1024.0 { l += 150.0; }
            if d > 2048.0 { l += 120.0; }
            if d < 256.0 { e -= 120.0; }
            if d > 256.0 { e += 140.0; }
            if d > 512.0 { e += 150.0; }
            if d > 1024.0 { e += 130.0; }
        } else if is_per_bot {
            if d < 512.0 { l -= 30.0; }
            if d > 512.0 { l += 40.0; }
            if d > 1024.0 { l += 50.0; }
            if d > 2048.0 { l += 20.0; }
            if d < 256.0 { e -= 20.0; }
            if d > 256.0 { e += 40.0; }
            if d > 512.0 { e += 50.0; }
            if d > 1024.0 { e += 30.0; }
        } else {
            if d < 512.0 { l -= 30.0; }
            if d > 512.0 { l += 30.0; }
            if d > 1024.0 { l += 30.0; }
            if d > 2048.0 { l += 30.0; }
            if d < 256.0 { e -= 20.0; }
            if d > 256.0 { e += 30.0; }
            if d > 512.0 { e += 30.0; }
            if d > 1024.0 { e += 30.0; }
        }
        let mut v = [l, 0.0, e];
        if matches!(inp.persona, BotItemPersona::Baster | BotItemPersona::Mario | BotItemPersona::Gregor) {
            apply_hyst(8, &mut v, [100.0; 3], 100.0, true);
        } else if inp.persona == BotItemPersona::Ron && inp.visible {
            if inp.active_weapon == 8 { v[2] += 100.0; }
            else if inp.active_weapon != 0 && active_has_ammo { v[2] -= 100.0; }
        }
        consider(8, v, [true, false, true]);
    }

    // Rocket Launcher (5)
    if inp.owned_weapons[5] && inp.ammo[5] > 0 {
        let a = inp.ammo[5];
        let mut v = match inp.persona {
            BotItemPersona::Baster if !inp.visible => [30.0, 40.0, 50.0],
            BotItemPersona::Gregor if !inp.visible => [80.0, 90.0, 50.0],
            BotItemPersona::Gregor => [25.0, 20.0, 25.0],
            BotItemPersona::Mario => [15.0, 70.0, 15.0],
            BotItemPersona::Lr300 => [15.0, 10.0, 35.0],
            _ => [15.0, 20.0, 25.0],
        };
        if is_per_bot {
            let z_adj = if z_ratio > 0.0 {
                z_ratio * if inp.persona == BotItemPersona::Mario { 70.0 } else { 50.0 }
            } else if z_ratio < -0.4 {
                if inp.persona == BotItemPersona::Mario { -100.0 } else { -150.0 }
            } else {
                0.0
            };
            if inp.persona == BotItemPersona::Lr300 {
                v[0] += z_adj; v[1] += z_adj * 0.7; v[2] += z_adj;
            } else {
                for x in &mut v { *x += z_adj; }
            }
            if a > 5 {
                v[0] += if inp.persona == BotItemPersona::Gregor { 35.0 } else { 15.0 };
                v[2] += 10.0;
                if inp.persona == BotItemPersona::Mario { v[1] += 45.0; } else { v[1] = 10.0; }
            }
            if d >= 150.0 {
                let t = d * 0.0025;
                let arc = (t * 400.0 - 0.5 * inp.gravity * t * t) - d * z_ratio;
                if d < 512.0 {
                    v[0] += arc + 15.0;
                    if arc <= 0.0 {
                        v[1] += arc + if inp.persona == BotItemPersona::Mario { 30.0 } else { 20.0 };
                    } else {
                        v[1] += if inp.persona == BotItemPersona::Mario { 80.0 } else { 20.0 };
                    }
                    v[2] += arc + if inp.persona == BotItemPersona::Lr300 { 70.0 } else { 50.0 };
                } else if d >= 1024.0 {
                    v[0] -= 100.0;
                    v[1] -= if inp.persona == BotItemPersona::Mario { 60.0 } else { 100.0 };
                    v[2] -= 100.0;
                } else if arc > 0.0 {
                    v[0] += 10.0;
                    v[2] += if inp.persona == BotItemPersona::Lr300 { 40.0 } else { 20.0 };
                }
            } else {
                v[0] -= 30.0;
                v[1] -= if inp.persona == BotItemPersona::Mario { 40.0 } else { 30.0 };
                v[2] += if inp.persona == BotItemPersona::Lr300 { 15.0 } else { 5.0 };
            }
            let sw = match inp.persona {
                BotItemPersona::Baster => 30.0,
                BotItemPersona::Ron => 50.0,
                BotItemPersona::Mario => 70.0,
                BotItemPersona::Lr300 => 80.0,
                BotItemPersona::Gregor => 300.0,
                BotItemPersona::Generic => 0.0,
            };
            apply_hyst(5, &mut v, [300.0; 3], sw, true);
        } else {
            let mut z = 0.0;
            if z_ratio > 0.0 { z += 10.0; }
            if z_ratio > 0.5 { z += 10.0; }
            if z_ratio > 0.7 { z += 10.0; }
            v = [z + 15.0, z + 20.0, z + 15.0];
            if a > 5 { v[0] += 15.0; v[2] += 5.0; v[1] = 10.0; }
            if d < 150.0 { v[0] -= 30.0; v[1] -= 30.0; }
            else if d < 512.0 { v[0] += 30.0; v[1] += 30.0; v[2] += 50.0; }
            else if d < 1024.0 { v[0] += 10.0; v[2] += 20.0; }
            else { v[0] -= 20.0; }
        }
        consider(5, v, [true; 3]);
    }

    // Grenade Launcher (3)
    if inp.owned_weapons[3] && inp.ammo[3] > 0 && (inp.persona != BotItemPersona::Baster || d < 1024.0) {
        let a = inp.ammo[3];
        let mut z = 0.0;
        if z_ratio < 0.0 {
            if inp.persona == BotItemPersona::Baster {
                z = z_ratio * 0.5 - 10.0;
                if d > 150.0 { z -= d * 15.0; }
            } else {
                z = if d > 200.0 { -30.0 } else { -10.0 };
            }
        }
        if z_ratio > 0.0 { z += if inp.persona == BotItemPersona::Lr300 { 10.0 } else { 30.0 }; }
        if z_ratio > 0.5 { z += if inp.persona == BotItemPersona::Lr300 { 25.0 } else { 45.0 }; }
        if z_ratio > 0.7 { z += if inp.persona == BotItemPersona::Lr300 { 20.0 } else { 40.0 }; }
        let mut v = match inp.persona {
            BotItemPersona::Baster if !inp.visible => [75.0 + z, 20.0 + z, 185.0 + z],
            BotItemPersona::Baster => [35.0 + z, 10.0 + z, 95.0 + z],
            BotItemPersona::Gregor if !inp.visible => [35.0 + z, 10.0 + z, 95.0 + z],
            _ => [15.0 + z, z, 45.0 + z],
        };
        if a > 5 { v[0] += 10.0; v[2] += 20.0; }
        if d < 256.0 { v[0] += 10.0; v[2] += if inp.persona == BotItemPersona::Lr300 { 55.0 } else { 75.0 }; }
        else if d < 512.0 { v[2] += 15.0; }
        else if d < 1024.0 { v[0] -= 10.0; }
        else if inp.persona == BotItemPersona::Lr300 { v[0] -= 200.0; v[2] -= 150.0; }
        else { v[0] -= 20.0; v[2] -= 15.0; }
        let (keep, sw) = match inp.persona {
            BotItemPersona::Baster => (300.0, 100.0),
            BotItemPersona::Lr300 => (100.0, 100.0),
            BotItemPersona::Ron => (150.0, 200.0),
            BotItemPersona::Mario | BotItemPersona::Gregor => (100.0, 200.0),
            BotItemPersona::Generic => (0.0, 0.0),
        };
        apply_hyst(3, &mut v, [keep; 3], sw, true);
        consider(3, v, [true; 3]);
    }

    // Machinegun (1)
    if inp.owned_weapons[1] && inp.ammo[1] > 0 {
        let a = inp.ammo[1];
        let mut v = match inp.persona {
            BotItemPersona::Mario => if a > 15 { [20.0, 110.0, 5.0] } else { [15.0, 90.0, 5.0] },
            BotItemPersona::Lr300 => if a > 15 { [20.0, 50.0, 35.0] } else { [15.0, 40.0, 35.0] },
            _ => if a > 15 { [20.0, 50.0, 5.0] } else { [15.0, 40.0, 5.0] },
        };
        if a > 50 {
            v[0] += 15.0;
            v[1] += if inp.persona == BotItemPersona::Mario { 40.0 } else { 20.0 };
        }
        if d < 256.0 {
            v[0] += 20.0;
            v[1] += if inp.persona == BotItemPersona::Mario { 70.0 } else { 20.0 };
        } else if d < 512.0 {
            v[0] += 10.0;
            v[1] += if inp.persona == BotItemPersona::Mario { 40.0 } else { 10.0 };
        }
        let (keep, sw) = match inp.persona {
            BotItemPersona::Baster => ([200.0; 3], 80.0),
            BotItemPersona::Mario => ([200.0; 3], 200.0),
            BotItemPersona::Lr300 => ([170.0, 270.0, 200.0], 80.0),
            BotItemPersona::Ron => ([200.0, 300.0, 200.0], 50.0),
            BotItemPersona::Gregor => ([300.0; 3], 200.0),
            BotItemPersona::Generic => ([0.0; 3], 0.0),
        };
        apply_hyst(1, &mut v, keep, sw, true);
        consider(1, v, [true; 3]);
    }

    // Hyperblaster (6)
    if inp.owned_weapons[6] && inp.ammo[6] > 0 {
        let a = inp.ammo[6];
        let mut v = match inp.persona {
            BotItemPersona::Mario => if a > 15 { [30.0, 110.0, 10.0] } else { [15.0, 80.0, 5.0] },
            BotItemPersona::Lr300 => if a > 5 { [40.0, 30.0, 50.0] } else { [15.0, 10.0, 15.0] },
            _ => if a > 5 { [30.0, 20.0, 10.0] } else { [15.0, 10.0, 5.0] },
        };
        if a > 50 {
            v[0] += 10.0;
            v[1] += if inp.persona == BotItemPersona::Mario { 50.0 } else { 5.0 };
            v[2] += 25.0;
        }
        if a > 100 {
            v[0] += 10.0;
            v[1] += if inp.persona == BotItemPersona::Mario { 25.0 } else { 5.0 };
        }
        if d < 256.0 {
            v[0] += 20.0;
            v[1] += if inp.persona == BotItemPersona::Mario { 100.0 } else { 20.0 };
            v[2] += 15.0;
        } else if d < 512.0 {
            v[0] += if is_per_bot { -10.0 } else { 10.0 };
            v[1] += if inp.persona == BotItemPersona::Mario { 70.0 } else { 10.0 };
            v[2] += 25.0;
        }
        let (keep, sw) = match inp.persona {
            BotItemPersona::Baster | BotItemPersona::Gregor => (200.0, 200.0),
            BotItemPersona::Mario => (200.0, 100.0),
            BotItemPersona::Lr300 => (200.0, 70.0),
            BotItemPersona::Ron => (400.0, 40.0),
            BotItemPersona::Generic => (0.0, 0.0),
        };
        apply_hyst(6, &mut v, [keep; 3], sw, true);
        consider(6, v, [true; 3]);
    }

    // Elektra (7): fixed OG Generic typo (`6` -> `7`); all 5 per-bot evaluators already emit `7`.
    if inp.owned_weapons[7] && inp.ammo[7] > 0 {
        let a = inp.ammo[7];
        let mut v = match inp.persona {
            BotItemPersona::Mario => if a > 15 { [50.0, 120.0, 15.0] } else { [25.0, 90.0, 15.0] },
            BotItemPersona::Lr300 => if a > 15 { [110.0, 70.0, 45.0] } else { [75.0, 50.0, 45.0] },
            _ => if a > 15 { [40.0, 80.0, 15.0] } else { [25.0, 60.0, 15.0] },
        };
        if a > 50 {
            v[0] += if inp.persona == BotItemPersona::Mario { 75.0 } else { 15.0 };
            v[1] += if inp.persona == BotItemPersona::Mario { 50.0 } else { 30.0 };
        }
        if inp.persona == BotItemPersona::Lr300 {
            if d < 512.0 { v[0] += 200.0; }
        } else if d < 256.0 {
            v[0] += if inp.persona == BotItemPersona::Mario { 80.0 } else { 20.0 };
            v[1] += if inp.persona == BotItemPersona::Mario { 120.0 } else { 20.0 };
        } else if d < 512.0 {
            v[0] += if inp.persona == BotItemPersona::Mario { 40.0 } else { 10.0 };
            v[1] += if inp.persona == BotItemPersona::Mario { 60.0 } else { 10.0 };
        }
        let (keep, sw) = match inp.persona {
            BotItemPersona::Baster => (200.0, 50.0),
            BotItemPersona::Mario => (350.0, 40.0),
            BotItemPersona::Lr300 => (500.0, 50.0),
            BotItemPersona::Ron => (300.0, 20.0),
            BotItemPersona::Gregor => (200.0, 200.0),
            BotItemPersona::Generic => (0.0, 0.0),
        };
        apply_hyst(7, &mut v, [keep; 3], sw, true);
        let elektra_id = if legacy_og_bugs_enabled() && inp.persona == BotItemPersona::Generic {
            6
        } else {
            7
        };
        consider(elektra_id, v, [true; 3]);
    }

    // Exact OG `SelectBotFightingWeapon` (`0x100bbd70`): start from Pros (slot 1),
    // prefer Duel (slot 0) if base[1] < base[0], then Evas (slot 2) if best < base[2].
    let mut selected_profile = CombatSubMode::Pros;
    let mut selected_weapon = best_w[1];
    let mut win_score = base[1];
    if win_score < base[0] {
        selected_profile = CombatSubMode::Duel;
        selected_weapon = best_w[0];
        win_score = base[0];
    }
    if win_score < base[2] {
        selected_profile = CombatSubMode::Evas;
        selected_weapon = best_w[2];
    }
    CombatWeaponEvalResult {
        profile_scores: base,
        profile_weapons: best_w,
        selected_profile,
        selected_weapon,
    }
}

/// Exact OG `*_Fighting_Control_Think` (`0x100bbfc0` Generic + 5 per-bot overrides
/// `0x10075120`, `0x1007aec0`, `0x10081360`, `0x10087ac0`, `0x1008d0f0`) initial target score.
pub fn fighting_control_think_enemy_score(
    persona: BotItemPersona,
    enemy_hp: f32,
    enemy_visible: bool,
    dist_sq: f32,
    is_bot_target: bool,
    skill_d1: u8,
) -> f32 {
    let d1 = skill_d1.min(9) as f32;
    if persona == BotItemPersona::Generic {
        let term = d1 * 75.0 - 100.0;
        return if is_bot_target { -term } else { term };
    }
    let (dead_pen, low_mul, close_r, close_scale, d1_mul) = match persona {
        BotItemPersona::Baster => (-200.0, 8.0, 400.0, 0.0025, 19.0),
        BotItemPersona::Mario => (-300.0, 12.0, 400.0, 0.0025, 29.0),
        BotItemPersona::Lr300 => (-200.0, 8.0, 400.0, 0.0025, 17.0),
        BotItemPersona::Ron => (-250.0, 18.0, 300.0, 1.0 / 300.0, 25.0),
        BotItemPersona::Gregor => (-250.0, 18.0, 300.0, 1.3 / 300.0, 12.0),
        BotItemPersona::Generic => unreachable!(),
    };
    let mut s = 0.0f32;
    if enemy_hp <= 0.0 {
        s += dead_pen;
    } else if enemy_hp <= 25.0 {
        s += (30.0 - enemy_hp) * low_mul;
    }
    if enemy_visible && enemy_hp > 0.0 {
        s += 100.0;
    }
    if dist_sq <= close_r * close_r {
        s += 400.0 - dist_sq * close_scale;
    }
    let d1_term = d1 * d1_mul - 100.0;
    s + if is_bot_target { -d1_term } else { d1_term }
}

/// Exact OG range/visibility validity checks for `FightingEvas_Check` (`0x100bc3d0`),
/// `FightingPros_Check` (`0x100bd240`), and `FightingDuel_Check` (`0x100be3f0`).
pub fn check_combat_submode_valid(
    mode: CombatSubMode,
    start_dist: f32,
    dist: f32,
    enemy_visible: bool,
    unseen_sec: f32,
) -> bool {
    let r = start_dist.max(100.0);
    match mode {
        CombatSubMode::Evas => {
            (enemy_visible || unseen_sec <= 5.0)
                && dist >= 0.5 * r
                && dist <= (5.4 * r).max(500.0)
        }
        CombatSubMode::Pros => {
            (enemy_visible || unseen_sec <= 30.0)
                && dist <= 5.4 * r
                && (dist >= 0.25 * r || r - dist <= 280.0)
        }
        CombatSubMode::Duel => {
            (enemy_visible || unseen_sec <= 1.5) && dist >= 0.5 * r && dist <= 1.8 * r
        }
    }
}

/// Exact OG `*_FightingEvas_GetTargetsFild` (`0x100bc760` Generic + 5 per-bot overrides
/// `0x100772a0`, `0x1007dde0`, `0x10084130`, `0x10089b60`, `0x1008f240`).
pub fn select_fighting_evas_waypoint(
    persona: BotItemPersona,
    graph: &[PatrolPoint],
    bot_pos: [f32; 3],
    bot_in_water: bool,
    enemy_pos: [f32; 3],
    other_enemies: &[[f32; 3]],
) -> Option<[f32; 3]> {
    use std::collections::{HashMap, VecDeque};
    if graph.is_empty() {
        return None;
    }
    let nearest = |p: [f32; 3]| -> usize {
        graph.iter().enumerate().min_by(|(_, a), (_, b)| {
            let da = (a.origin[0] - p[0]).powi(2) + (a.origin[1] - p[1]).powi(2) + (a.origin[2] - p[2]).powi(2);
            let db = (b.origin[0] - p[0]).powi(2) + (b.origin[1] - p[1]).powi(2) + (b.origin[2] - p[2]).powi(2);
            da.total_cmp(&db)
        }).map(|(i, _)| i).unwrap_or(0)
    };
    let bfs_hops = |start: usize, max_hops: usize| -> HashMap<usize, usize> {
        let mut hops = HashMap::new();
        let mut q = VecDeque::new();
        hops.insert(start, 0);
        q.push_back(start);
        while let Some(u) = q.pop_front() {
            let d = hops[&u];
            if d >= max_hops { continue; }
            for &v in &graph[u].neighbors {
                if hops.len() >= 256 { break; }
                if v < graph.len() && !hops.contains_key(&v) {
                    hops.insert(v, d + 1);
                    q.push_back(v);
                }
            }
        }
        hops
    };
    let bot_max_hops = match persona {
        BotItemPersona::Baster | BotItemPersona::Mario | BotItemPersona::Lr300 => 32,
        BotItemPersona::Ron | BotItemPersona::Gregor => 12,
        BotItemPersona::Generic => 24,
    };
    let bot_hops = bfs_hops(nearest(bot_pos), bot_max_hops);
    let enemy_hops = bfs_hops(nearest(enemy_pos), 12);
    let e_pos = [enemy_pos[0], enemy_pos[1], enemy_pos[2] + 30.0];
    let base_d2 = (bot_pos[0] - e_pos[0]).powi(2) + (bot_pos[1] - e_pos[1]).powi(2) + (bot_pos[2] - e_pos[2]).powi(2) + 1000.0;
    let mut best: Option<(f32, usize)> = None;
    for (&idx, &bh) in &bot_hops {
        let node = &graph[idx];
        let dx = node.origin[0] - e_pos[0];
        let dy = node.origin[1] - e_pos[1];
        let dz = node.origin[2] - e_pos[2];
        let d2 = dx * dx + dy * dy + dz * dz;
        let mut score = bh as f32 * 10.0;
        let mut r = (d2 / base_d2 - 1.0).min(20.0);
        if r < 0.0 { r *= 20.0; }
        score += r * 10.0;
        score += enemy_hops.get(&idx).map_or(200.0, |&eh| eh as f32 * 5.0);
        if bot_in_water && node.origin[2] > bot_pos[2] + 40.0 {
            score += (node.origin[2] - (bot_pos[2] + 40.0)).min(256.0) * 1.2;
        }
        if persona != BotItemPersona::Gregor && (node.has_trigger_hurt || node.has_water) {
            score -= 450.0;
        }
        score += ((node.origin[2] - bot_pos[2]) * 0.3).clamp(-512.0, 512.0);
        score += (256.0 - node.env_point_count.min(256) as f32) + (8.0 - node.neighbors.len() as f32) * 10.0;
        if node.ground_class.is_some() {
            score += if persona == BotItemPersona::Lr300 { 800.0 } else { -500.0 };
        }
        if !matches!(persona, BotItemPersona::Generic | BotItemPersona::Gregor) && node.poi_type == 7 {
            score -= 1000.0;
        }
        if persona == BotItemPersona::Lr300 {
            for oe in other_enemies {
                let ox = node.origin[0] - oe[0];
                let oy = node.origin[1] - oe[1];
                let oz = node.origin[2] - oe[2];
                if ox.abs() <= 1024.0 && oy.abs() <= 1024.0 && oz.abs() <= 1024.0 {
                    let od2 = ox * ox + oy * oy + oz * oz;
                    if od2 <= 1_048_576.0 {
                        score -= 1024.0 - od2.sqrt();
                    }
                }
            }
        }
        score += d2.sqrt() * 0.04 + dz * 0.05;
        if best.is_none_or(|(bs, _)| score > bs) {
            best = Some((score, idx));
        }
    }
    best.map(|(_, idx)| graph[idx].origin)
}

/// Exact OG `*_FightingDuel_GetTargetsFild` (`0x100be8f0` Generic + 5 per-bot overrides
/// `0x10077fc0`, `0x1007e710`, `0x10084e90`, `0x1008a590`, `0x1008ff10`).
pub fn select_fighting_duel_waypoint(
    persona: BotItemPersona,
    graph: &[PatrolPoint],
    bot_pos: [f32; 3],
    bot_in_water: bool,
    enemy_pos: [f32; 3],
    enemy_forward: [f32; 3],
    active_weapon: usize,
) -> Option<[f32; 3]> {
    use std::collections::{HashMap, VecDeque};
    if graph.is_empty() {
        return None;
    }
    let nearest = |p: [f32; 3]| -> usize {
        graph.iter().enumerate().min_by(|(_, a), (_, b)| {
            let da = (a.origin[0] - p[0]).powi(2) + (a.origin[1] - p[1]).powi(2) + (a.origin[2] - p[2]).powi(2);
            let db = (b.origin[0] - p[0]).powi(2) + (b.origin[1] - p[1]).powi(2) + (b.origin[2] - p[2]).powi(2);
            da.total_cmp(&db)
        }).map(|(i, _)| i).unwrap_or(0)
    };
    let bot_node = nearest(bot_pos);
    let max_hops = if matches!(persona, BotItemPersona::Baster | BotItemPersona::Mario) { 32 } else { 10 };
    let mut hops = HashMap::new();
    let mut q = VecDeque::new();
    hops.insert(bot_node, 0usize);
    q.push_back(bot_node);
    while let Some(u) = q.pop_front() {
        let d = hops[&u];
        if d >= max_hops { continue; }
        for &v in &graph[u].neighbors {
            if hops.len() >= 256 { break; }
            if v < graph.len() && !hops.contains_key(&v) {
                hops.insert(v, d + 1);
                q.push_back(v);
            }
        }
    }
    let e_z = enemy_pos[2] + 30.0;
    let be = [enemy_pos[0] - bot_pos[0], e_z - bot_pos[2], enemy_pos[1] - bot_pos[1]];
    let be_v = [enemy_pos[0] - bot_pos[0], enemy_pos[1] - bot_pos[1], e_z - bot_pos[2]];
    let _ = be;
    let d_be = (be_v[0] * be_v[0] + be_v[1] * be_v[1] + be_v[2] * be_v[2]).sqrt();
    let dir_be = if d_be > 1e-4 { [be_v[0] / d_be, be_v[1] / d_be, be_v[2] / d_be] } else { [1.0, 0.0, 0.0] };
    let use_wep_range = matches!(
        persona,
        BotItemPersona::Baster | BotItemPersona::Lr300 | BotItemPersona::Ron | BotItemPersona::Gregor
    );
    let mut best: Option<(f32, usize)> = None;
    for &idx in hops.keys() {
        let node = &graph[idx];
        let mut score = if idx == bot_node { -180.0 } else { 0.0 };
        let dz_e = e_z - node.origin[2];
        if dz_e < 0.0 {
            score += dz_e.min(512.0) * 0.2;
        }
        if node.has_trigger_hurt || node.has_water {
            score -= 450.0;
        }
        if bot_in_water && node.origin[2] > bot_pos[2] + 40.0 {
            score += (node.origin[2] - (bot_pos[2] + 40.0)).min(256.0) * 0.5;
        }
        let ev = [enemy_pos[0] - node.origin[0], enemy_pos[1] - node.origin[1], e_z - node.origin[2]];
        let d_ev = (ev[0] * ev[0] + ev[1] * ev[1] + ev[2] * ev[2]).sqrt();
        if d_be < 400.0 && d_ev > 1e-4 {
            let dot_e = (enemy_forward[0] * ev[0] + enemy_forward[1] * ev[1] + enemy_forward[2] * ev[2]) / d_ev;
            score += (1.0 - dot_e) * 100.0;
        }
        let bv = [node.origin[0] - bot_pos[0], node.origin[1] - bot_pos[1], node.origin[2] - bot_pos[2]];
        let d_bv = (bv[0] * bv[0] + bv[1] * bv[1] + bv[2] * bv[2]).sqrt();
        if d_bv > 1e-4 {
            let dot_b = (bv[0] * dir_be[0] + bv[1] * dir_be[1] + bv[2] * dir_be[2]) / d_bv;
            let perp = (1.0 - dot_b * dot_b).max(0.0);
            score += perp * 100.0;
            if d_bv < 1000.0 {
                if d_bv > 300.0 {
                    score += (1000.0 - d_bv) * perp * 0.2;
                } else {
                    score += d_bv * perp * 0.5;
                }
            }
        }
        if persona != BotItemPersona::Generic && node.poi_type == 7 {
            score -= 1000.0;
        }
        if use_wep_range {
            score += score_weapon_range_effectiveness(active_weapon, d_ev) * 200.0;
        }
        if best.is_none_or(|(bs, _)| score > bs) {
            best = Some((score, idx));
        }
    }
    best.map(|(_, idx)| graph[idx].origin)
}

/// Per-bot `*_FightingPros_GetTargetsFild` (`0x100bd5e0` Generic + 5 per-bot overrides
/// `0x100778b0`, `0x1007e2b0`, `0x10084930`, `0x1008a030`, `0x1008f840`).
#[allow(clippy::too_many_arguments)]
pub fn select_fighting_pros_waypoint_for_persona(
    persona: BotItemPersona,
    graph: &[PatrolPoint],
    bot_pos: [f32; 3],
    bot_in_water: bool,
    enemy_pos: [f32; 3],
    enemy_forward: [f32; 3],
    active_weapon: usize,
    params: &FightingProsParams,
) -> Option<[f32; 3]> {
    if persona == BotItemPersona::Generic {
        return select_fighting_pros_waypoint(graph, bot_pos, bot_in_water, enemy_pos, enemy_forward, params);
    }
    use std::collections::{HashMap, VecDeque};
    if graph.is_empty() {
        return None;
    }
    let nearest = |p: [f32; 3]| -> usize {
        graph.iter().enumerate().min_by(|(_, a), (_, b)| {
            let da = (a.origin[0] - p[0]).powi(2) + (a.origin[1] - p[1]).powi(2) + (a.origin[2] - p[2]).powi(2);
            let db = (b.origin[0] - p[0]).powi(2) + (b.origin[1] - p[1]).powi(2) + (b.origin[2] - p[2]).powi(2);
            da.total_cmp(&db)
        }).map(|(i, _)| i).unwrap_or(0)
    };
    let bfs_hops = |start: usize, max_hops: usize| -> HashMap<usize, usize> {
        let mut hops = HashMap::new();
        let mut q = VecDeque::new();
        hops.insert(start, 0);
        q.push_back(start);
        while let Some(u) = q.pop_front() {
            let d = hops[&u];
            if d >= max_hops { continue; }
            for &v in &graph[u].neighbors {
                if hops.len() >= 256 { break; }
                if v < graph.len() && !hops.contains_key(&v) {
                    hops.insert(v, d + 1);
                    q.push_back(v);
                }
            }
        }
        hops
    };
    let bot_max_hops = if matches!(persona, BotItemPersona::Baster | BotItemPersona::Mario) { 32 } else { 12 };
    let bot_hops = bfs_hops(nearest(bot_pos), bot_max_hops);
    let enemy_hops = bfs_hops(nearest(enemy_pos), 12);
    let bot_enemy_d2 = (bot_pos[0] - enemy_pos[0]).powi(2)
        + (bot_pos[1] - enemy_pos[1]).powi(2)
        + (bot_pos[2] - enemy_pos[2]).powi(2);
    let use_wep_range = matches!(
        persona,
        BotItemPersona::Baster | BotItemPersona::Lr300 | BotItemPersona::Ron | BotItemPersona::Gregor
    );
    let mut best: Option<(f32, usize)> = None;
    for &idx in bot_hops.keys() {
        let node = &graph[idx];
        let dx = node.origin[0] - enemy_pos[0];
        let dy = node.origin[1] - enemy_pos[1];
        let dz = node.origin[2] - enemy_pos[2];
        let d2 = dx * dx + dy * dy + dz * dz;
        let denom = d2.max(10_000.0) + 10_000.0;
        let mut score = (bot_enemy_d2 / denom).min(20.0) * params.counter_weight;
        score += match enemy_hops.get(&idx) {
            Some(&eh) => match persona {
                BotItemPersona::Baster | BotItemPersona::Ron | BotItemPersona::Gregor => (4.0 - eh as f32) * 50.0,
                BotItemPersona::Mario => (20.0 - eh as f32) * 10.0,
                BotItemPersona::Lr300 => 12.0 - eh as f32 * 10.0,
                BotItemPersona::Generic => (32.0 - eh as f32) * 10.0,
            },
            None => -400.0,
        };
        if bot_in_water && node.origin[2] > bot_pos[2] + 40.0 {
            let rise = (node.origin[2] - (bot_pos[2] + 40.0)).min(params.max_water_delta_z);
            score += rise * params.water_z_factor;
        }
        if node.has_trigger_hurt {
            score -= 450.0;
        }
        if node.poi_type == 7 {
            score -= 1000.0;
        }
        score += ((node.origin[2] - bot_pos[2]) * params.z_factor)
            .clamp(-params.max_delta_z, params.max_delta_z);
        let d = d2.sqrt();
        if d < params.max_enemy_rpoi_dist {
            score += (params.max_enemy_rpoi_dist - d) * params.enemy_rpoi_factor;
        }
        score += dz * params.enemy_rpoi_z_factor;
        if d > 1e-4 {
            let dot = (enemy_forward[0] * dx + enemy_forward[1] * dy + enemy_forward[2] * dz) / d;
            score += (1.0 - dot) * params.forward_dot_factor;
            if use_wep_range {
                score += (1.0 - dot * dot).max(0.0).powi(4) * params.strafe_factor;
            }
        }
        if use_wep_range {
            score += score_weapon_range_effectiveness(active_weapon, d) * 200.0;
        }
        if best.is_none_or(|(bs, _)| score > bs) {
            best = Some((score, idx));
        }
    }
    best.map(|(_, idx)| graph[idx].origin)
}

/// Exact OG `C_EnemyState` (`0x100a4ba0` / `0x100a50e0` / `0x100a5210`) skill-tiered
/// belief update cadence (seconds, distance threshold).
pub fn enemy_state_update_cadence(skill: u8) -> (f32, f32) {
    match skill.min(9) {
        0..=1 => (2.5, 96.0),
        2..=3 => (1.6, 64.0),
        4..=5 => (0.8, 48.0),
        6..=7 => (0.4, 32.0),
        _ => (0.2, 20.0),
    }
}

/// Exact OG `TryRecordEnemyEventPosition` (`0x100c4a90`, called by `S_UpdateEnemy` `0x100c4c40`):
/// returns `true` when the bot perceives an unseen enemy sound/event.
pub fn try_record_enemy_event_position(skill_d1: u8, rand_unit: f32) -> bool {
    let threshold = 9.5 - skill_d1.min(9) as f32 * 0.8;
    rand_unit * 10.0 > threshold
}

/// Exact OG `CheckDistanceWithinSkillThreshold` (`0x100c55f0`, called by `S_CheckAttack` `0x100c56c0`):
/// returns `true` when an incoming attack from `(dist, dot)` triggers awareness.
pub fn check_attack_awareness(dist: f32, dot: f32) -> bool {
    if dist < 64.0 {
        return true;
    }
    if dist < 128.0 && dot > 0.0 {
        return true;
    }
    let d2 = (dist * dist).min(4_000_000.0);
    dot > (d2 - 16_384.0) * 2e-7
}


/// Waypoint-graph enemy position prediction mirroring OG `AICallback_C_EnemyPredict`
/// (`0x100adea0` / `0x100aeb20` / `0x100af010`).
/// Walks up to `min(steps, 32)` steps of `0.6s` along the waypoint graph favoring alignment
/// with `velocity`, unvisited nodes (`+12.0`), distance (`+0.015 * dist`), and avoiding the
/// 4 most recently visited nodes weighted `[0.5, 1.0, 0.75, 0.5] * 0.001`.
pub fn predict_enemy_position(
    graph: &[PatrolPoint],
    start_pos: [f32; 3],
    velocity: [f32; 3],
    horizon_sec: f32,
    skill_d1: u8,
    min_pause: f32,
) -> [f32; 3] {
    if graph.is_empty() || horizon_sec <= 0.0 {
        return start_pos;
    }
    let max_steps = ((horizon_sec / 0.6).ceil() as usize)
        .min((4 + skill_d1.min(9) as usize * 3).min(32));
    if max_steps == 0 || min_pause < 0.0 {
        return start_pos;
    }
    let mut cur = graph.iter().enumerate().min_by(|(_, a), (_, b)| {
        let da = (a.origin[0] - start_pos[0]).powi(2) + (a.origin[1] - start_pos[1]).powi(2) + (a.origin[2] - start_pos[2]).powi(2);
        let db = (b.origin[0] - start_pos[0]).powi(2) + (b.origin[1] - start_pos[1]).powi(2) + (b.origin[2] - start_pos[2]).powi(2);
        da.total_cmp(&db)
    }).map(|(i, _)| i).unwrap_or(0);
    let mut vel = velocity;
    let mut recent = [usize::MAX; 4];
    recent[0] = cur;
    let weights = [0.5f32, 1.0, 0.75, 0.5];
    for step in 0..max_steps {
        let vlen = (vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2]).sqrt();
        if vlen < 1.0 {
            break;
        }
        let vn = [vel[0] / vlen, vel[1] / vlen, vel[2] / vlen];
        let origin = graph[cur].origin;
        let next = graph[cur].neighbors.iter().copied()
            .filter(|&nb| nb < graph.len())
            .max_by(|&a, &b| {
                let score = |idx: usize| -> f32 {
                    let o = graph[idx].origin;
                    let d = [o[0] - origin[0], o[1] - origin[1], o[2] - origin[2]];
                    let dl = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                    let align = if dl > 1e-3 { (d[0] * vn[0] + d[1] * vn[1] + d[2] * vn[2]) / dl } else { 0.0 };
                    let mut s = align * 10.0 + dl * 0.015;
                    if !recent.contains(&idx) {
                        s += 12.0;
                    } else {
                        for (k, &r) in recent.iter().enumerate() {
                            if r == idx {
                                s -= dl.clamp(200.0, 350.0) * weights[k] * 0.001;
                            }
                        }
                    }
                    s
                };
                score(a).total_cmp(&score(b))
            });
        let Some(nidx) = next else { break };
        let no = graph[nidx].origin;
        let d = [no[0] - origin[0], no[1] - origin[1], no[2] - origin[2]];
        let dl = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if dl > 1e-3 {
            vel = [d[0] / dl * vlen, d[1] / dl * vlen, d[2] / dl * vlen];
        }
        recent[(step + 1) % 4] = nidx;
        cur = nidx;
    }
    graph[cur].origin
}


/// Exact OG `R_Fighting` (`0x100c26d0`) `senttype 2` (`S_Walk`) penalty.
pub fn fighting_walk_score_delta(persona: BotItemPersona) -> f32 {
    if persona == BotItemPersona::Generic { -400.0 } else { 0.0 }
}

/// Exact OG per-bot `R_*_Fighting` skill-digit-3 anti-switch hysteresis.
pub fn fighting_skill_hysteresis_delta(
    persona: BotItemPersona,
    time_since_switch: f32,
    skill_d3: u8,
) -> f32 {
    let (c, m) = match persona {
        BotItemPersona::Baster | BotItemPersona::Mario => (13.0, 12.0),
        BotItemPersona::Lr300 => (14.0, 10.0),
        BotItemPersona::Ron => (12.0, 15.0),
        BotItemPersona::Gregor => (12.0, 10.0),
        BotItemPersona::Generic => return 0.0,
    };
    let t = time_since_switch.clamp(0.0, 10.0);
    let d3 = skill_d3.min(9) as f32;
    let v = ((c - t) - d3) * (d3 * m);
    if v > 0.0 {
        -(if t < 0.3 { v * 3.0 } else { v })
    } else {
        0.0
    }
}

/// Per-bot `R_*_Fighting` `GetEnemyEstimatedEffectiveHealth` comparison delta.
pub fn fighting_eff_hp_delta(curr_eff_hp: f32, cand_eff_hp: f32) -> f32 {
    -(100.0 - curr_eff_hp) * 3.0 + (100.0 - cand_eff_hp) * 2.0
}

/// Per-bot `R_*_Fighting` non-visible candidate enemy penalty.
pub fn fighting_non_visible_candidate_penalty(cand_visible: bool) -> f32 {
    if !cand_visible { -250.0 } else { 0.0 }
}

/// Exact OG `R_Lr300_Fighting` (`0x100866c0:278-340`) third-party engagement delta.
pub fn lr300_fighting_third_party_delta(
    dist_bot_to_cand: f32,
    dist_cand_to_its_enemy: f32,
    is_pros_subtype: bool,
) -> f32 {
    if dist_bot_to_cand <= dist_cand_to_its_enemy {
        if is_pros_subtype { -100.0 } else { 100.0 }
    } else if is_pros_subtype {
        ((dist_bot_to_cand * 100.0) / dist_cand_to_its_enemy.max(1.0)).min(400.0)
    } else {
        -100.0
    }
}

/// Exact OG `R_Mario_FightingEvas` (`0x100809e0:38-41`) HP/armor penalty when `hp > 40`.
pub fn mario_fighting_evas_hp_armor_penalty(my_hp: f32, my_armor: i32) -> f32 {
    if my_hp > 40.0 {
        -(my_armor as f32 + my_hp - 40.0) * 3.0
    } else {
        0.0
    }
}

/// Exact OG `R_*_Fighting{Evas,Pros,Duel}` penalty for competing `senttype`s `1/2/3/5/9`.
pub fn fighting_submode_other_sentence_penalty(sent_type: u8) -> f32 {
    if matches!(sent_type, 1 | 2 | 3 | 5 | 9) { -1000.0 } else { 0.0 }
}

