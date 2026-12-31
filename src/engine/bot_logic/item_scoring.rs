//! Persona-specific and generic item pickup / ammo / goal scoring rules.

use super::*;

/// Computes the exact `fP` priority multiplier from OG `ShineEng.dll`
/// `AICallback_FindItem_Think` (`0x100b7c90`), `AICallback_Mario_FindItem_Think` (`0x1007b350`),
/// `AICallback_Lr300_FindItem_Think` (`0x10081800`), and `RefreshBotVisibleWaypoints` (`0x100e2610`).
/// `AICallback_R_*_BaseGetItem` multiplies the item score by `(fP + 1.0)`.
pub fn find_item_fp_factor(
    visible_waypoint_count: usize,
    bot_z: f32,
    item_z: f32,
    hops_if_reachable: Option<f32>,
) -> f32 {
    find_item_fp_factor_for_persona(BotItemPersona::Generic, visible_waypoint_count, bot_z, item_z, hops_if_reachable)
}

/// Persona-aware `fP` priority multiplier matching:
/// - `Mario` (`0x1007b350`): outside-BFS drop delta clamped at `1000.0 * 0.006` (slope `0.006`), `urge * 0.7`.
/// - `Lr300` (`0x10081800`): inside-BFS linear `(52.0 - hops) * urge * 0.03`;
///   outside-BFS drop delta clamped at `1000.0 * 0.005` (slope `0.005`), `urge * 1.3`.
/// - Others (`0x100b7c90`): inside-BFS `(10.0 - sqrt(min(hops, 64.0))) * 6.0 * urge * 0.03`;
///   outside-BFS drop delta clamped at `512.0 * 0.006` (slope `0.006`), `urge * 0.7`.
pub fn find_item_fp_factor_for_persona(
    persona: BotItemPersona,
    visible_waypoint_count: usize,
    bot_z: f32,
    item_z: f32,
    hops_if_reachable: Option<f32>,
) -> f32 {
    let mut urge = visible_waypoint_count.min(256) as f32 * (1.0 / 48.0);
    if urge > 1.0 {
        urge = (urge - 1.0) * 0.4 + 1.0;
    }
    if urge > 2.0 {
        urge = (urge - 2.0) * 0.4 + 2.0;
    }
    let mut fp = -(1.0 - urge * 0.4);
    if let Some(hops) = hops_if_reachable {
        let high_start = bot_z + 140.0;
        if item_z > high_start {
            fp += ((item_z - high_start) * 0.005).clamp(0.0, 2.56);
        }
        match persona {
            BotItemPersona::Lr300 => fp += (52.0 - hops) * urge * 0.03,
            BotItemPersona::Mario => fp += (85.0 - hops) * urge * 0.02,
            _ => {
                let h = hops.clamp(0.0, 64.0);
                fp += (10.0 - h.sqrt()) * 6.0 * urge * 0.03;
            }
        }
    } else {
        let low_start = bot_z - 100.0;
        let (slope, max_dz, urge_mult) = match persona {
            BotItemPersona::Mario => (0.006, 1000.0, 0.7),
            BotItemPersona::Lr300 => (0.005, 1000.0, 1.3),
            _ => (0.006, 512.0, 0.7),
        };
        if item_z < low_start {
            fp += ((low_start - item_z) * slope).clamp(0.0, max_dz * slope);
        }
        fp += urge * urge_mult;
    }
    fp
}

/// Character-specific `R_*_BaseGetItem` personality from `Data/Scripts/*.map` and `ShineEng.dll`:
/// - `Baster`: `R_Baster_BaseGetItem` (`0x100790a0`) → `ScoreBotItemGoalVariantA` (`0x100786e0`).
/// - `Mario`: `R_Mario_BaseGetItem` (`0x1007f4e0`) → `ScoreBotItemGoalVariantB` (`0x1007ec00`).
/// - `Lr300`: `R_Lr300_BaseGetItem` (`0x10085e60`) → `EvaluateBotItemPickupScore` (`0x10085450`).
/// - `Ron`: `R_Ron_BaseGetItem` (`0x1008b4d0`) → `ScoreBotItemGoalVariantC` (`0x1008ab50`).
/// - `Gregor`: `R_Gregor_BaseGetItem` (`0x10091190`) → `ScoreBotItemGoalVariantD` (`0x10090640`).
/// - `Generic`: fallback `AICallback_R_BaseGetItem` (`0x100c1be0`) → `EvaluateBotItemGoalScore` (`0x100c0d20`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotItemPersona {
    Generic,
    Baster,
    Mario,
    Lr300,
    Ron,
    Gregor,
}

impl BotItemPersona {
    pub fn from_script_name(script: &[u8]) -> Self {
        if script.eq_ignore_ascii_case(b"baster") {
            Self::Baster
        } else if script.eq_ignore_ascii_case(b"mario") {
            Self::Mario
        } else if script.eq_ignore_ascii_case(b"lr300") {
            Self::Lr300
        } else if script.eq_ignore_ascii_case(b"ron") {
            Self::Ron
        } else if script.eq_ignore_ascii_case(b"gregor") {
            Self::Gregor
        } else {
            Self::Generic
        }
    }

    /// Evaluates the character-specific `R_*_BaseGetItem` score.
    /// Returns `Some(None)` when `CheckEntityNeedsItemOrAmmo` returns `false` (`-100.0` penalty),
    /// or `None` for `Generic` (caller falls back to `EvaluateBotItemGoalScore`).
    pub fn evaluate_item_goal(self, item_id: u32, s: &BotItemEvalInput) -> Option<Option<f32>> {
        match self {
            Self::Baster => Some(evaluate_bot_item_goal_baster(item_id, s)),
            Self::Mario => Some(evaluate_bot_item_goal_mario(item_id, s)),
            Self::Lr300 => Some(evaluate_bot_item_goal_lr300(item_id, s)),
            Self::Ron => Some(evaluate_bot_item_goal_ron(item_id, s)),
            Self::Gregor => Some(evaluate_bot_item_goal_gregor(item_id, s)),
            Self::Generic => None,
        }
    }
}

/// Inputs for OG `CheckEntityNeedsItemOrAmmo` (`0x100b7260`) and per-bot
/// `ScoreBotItemGoalVariantA` (`0x100786e0`) / `EvaluateBotItemPickupScore` (`0x10085450`).
#[derive(Clone, Copy, Debug)]
pub struct BotItemEvalInput {
    pub health: f32,
    pub armor: i32,
    pub has_medipack: bool,
    /// Native weapon ownership flags (`[1]=MG, [2]=SG, [3]=GL, [4]=Rifle, [5]=RL, [6]=HB, [7]=Elektra, [8]=Sonic`).
    pub owned_weapons: [bool; 9],
    /// Native ammo counts (`[1]=bullets, [2]=shells, [3]=grenades, [4]=slugs, [5]=rockets, [6]=cells, [7]=elektra`).
    pub ammo: [i32; 9],
    pub has_usable_weapon: bool,
    /// `g_flServer_game_time - C_ItemState.last_visited` (clamped to `150.0`).
    pub item_staleness: f32,
    /// `g_flServer_game_time - C_EnemyState.last_seen` (clamped to `25.0`/`50.0`).
    pub enemy_unseen_time: f32,
    /// Active `trigger_hurt` damage if linked refpoint is inside a hurt volume (`> 0`).
    pub hurt_damage: f32,
    /// Configured `w_sonic_shot_size` (`ammo[6]` cells required to fire Supersonic `8`).
    pub sonic_shot_size: i32,
}

/// Exact OG `CheckEntityNeedsItemOrAmmo` (`0x100b7260`).
/// Preserves the 95% ammo/health thresholds; returns `false` when the bot does not need the item
/// (which causes `R_*_BaseGetItem` to apply `-100.0` and skip `ScoreBotItemGoal*`).
pub fn check_entity_needs_item_or_ammo(item_id: u32, s: &BotItemEvalInput) -> bool {
    if legacy_og_bugs_enabled() && matches!(item_id, 0x0e | 0x0f | 0x11 | 0x10) {
        // Exact OG `CheckEntityNeedsItemOrAmmo` (`0x100b7260`) missing-`break` fallthrough:
        // 0x0e -> 0x0f -> 0x11 -> 0x10 -> 0x12.
        let hb_full = s.owned_weapons[6] && s.ammo[6] > 199;
        let sonic_full = s.owned_weapons[8] && s.ammo[6] > 199;
        let mg_full = s.owned_weapons[1] && s.ammo[1] > 199;
        let elektra_full = s.owned_weapons[7] && s.ammo[7] > 199;
        let sg_full = s.owned_weapons[2] && s.ammo[2] > 49;
        return match item_id {
            0x0e => !(hb_full || sonic_full || mg_full || elektra_full || sg_full),
            0x0f => !(sonic_full || mg_full || elektra_full || sg_full),
            0x11 => !(mg_full || elektra_full || sg_full),
            0x10 => !(elektra_full || sg_full),
            _ => unreachable!(),
        };
    }
    match item_id {
        0 => !(s.health > 90.0 && s.has_medipack),
        1..=3 => s.health <= 95.0,
        4 => s.health <= 180.0,
        5 => s.ammo[1] <= 190,
        6 => (s.ammo[2] as f64) <= 47.5,
        7 => (s.ammo[5] as f64) <= 47.5,
        8 => (s.ammo[3] as f64) <= 51.3,
        9 => s.ammo[6] <= 190,
        10 => (s.ammo[4] as f64) <= 28.5,
        11 => s.ammo[7] <= 190,
        0x0e => !(s.owned_weapons[6] && s.ammo[6] > 199),
        0x0f => !(s.owned_weapons[8] && s.ammo[6] > 199),
        0x10 => !(s.owned_weapons[7] && s.ammo[7] > 199),
        0x11 => !(s.owned_weapons[1] && s.ammo[1] > 199),
        0x12 => !(s.owned_weapons[2] && s.ammo[2] > 49),
        0x14 => !(s.owned_weapons[3] && s.ammo[3] > 53),
        0x16 => !(s.owned_weapons[5] && s.ammo[5] > 49),
        0x19 => !(s.owned_weapons[4] && s.ammo[4] > 29),
        0x1d | 0x1e => s.armor <= 180,
        _ => true,
    }
}

/// Exact OG `ScoreBotItemGoalVariantA` (`0x100786e0`, used by `R_Baster_BaseGetItem` `0x100790a0`).
/// Returns `None` when `!check_entity_needs_item_or_ammo` (caller applies `-100.0`).
pub fn evaluate_bot_item_goal_baster(item_id: u32, s: &BotItemEvalInput) -> Option<f32> {
    if !check_entity_needs_item_or_ammo(item_id, s) {
        return None;
    }
    let hp = s.health;
    let unarmed = !s.has_usable_weapon;
    let ow = &s.owned_weapons;
    let a = &s.ammo;
    let mut score = match item_id {
        0 => {
            if !s.has_medipack {
                if hp < 75.0 { (80.0 - hp) * 15.0 + 1500.0 } else { 1500.0 }
            } else if hp >= 75.0 {
                -100.0
            } else {
                (80.0 - hp) * 15.0 + 700.0
            }
        }
        1..=3 => {
            let mut v = if hp < 25.0 { 300.0 } else { 0.0 };
            if hp < 95.0 { v += (100.0 - hp) * 2.5; } else { v -= 100.0; }
            v
        }
        4 => {
            let mut v = if hp < 25.0 { 600.0 } else { 0.0 };
            if hp < 180.0 { v += (250.0 - hp) * 2.5; } else { v -= 100.0; }
            v
        }
        5 => {
            let mut v = (200 - a[1]) as f32 * 0.25;
            if ow[1] {
                v *= 4.0;
                if unarmed { v += 100.0; }
            }
            v
        }
        6 => {
            let base = (50 - a[2]) as f32 * 0.5;
            if ow[2] { base * 2.0 + if unarmed { 100.0 } else { 0.0 } } else { base * 0.5 }
        }
        7 => {
            let base = if a[5] < 20 { a[5] * -3 + 170 } else { 60 - a[5] } as f32;
            if ow[5] { base * 2.0 + if unarmed { 200.0 } else { 0.0 } } else { base * 0.5 }
        }
        8 => {
            let base = if a[3] < 15 { a[3] * -3 + 170 } else { 54 - a[3] } as f32;
            if ow[3] { base * 2.5 + if unarmed { 150.0 } else { 0.0 } } else { base * 0.5 }
        }
        9 => {
            let base = (200 - a[6]) as f32;
            if ow[6] || ow[8] { base * 2.5 + if unarmed { 100.0 } else { 0.0 } } else { base * 0.5 }
        }
        10 => {
            let base = ((30 - a[4]) * 3) as f32;
            if ow[4] { base * 2.0 + if unarmed { 50.0 } else { 0.0 } } else { base * 0.7 }
        }
        11 => {
            let mut v = (200 - a[7]) as f32 * 1.4;
            if ow[7] {
                v *= 1.5;
                if unarmed { v += 100.0; }
            }
            v
        }
        0x0e => (if unarmed { 650.0 } else { 0.0 }) + if !ow[6] { 115.0 } else { (160 - a[6]) as f32 },
        0x0f => (if unarmed { 320.0 } else { 0.0 }) + if !ow[8] { 150.0 } else { (200 - a[6]) as f32 },
        0x10 => (if unarmed { 520.0 } else { 0.0 }) + if !ow[7] { 550.0 } else { ((200 - a[7]) * 2) as f32 },
        0x11 => {
            let mut v = if unarmed { 580.0 } else { 0.0 };
            if (ow[6] && a[6] >= 80) || (ow[5] && a[5] > 4) {
                v -= 10.0;
            } else if ow[3] && a[3] >= 10 {
                v -= 20.0;
            }
            if !ow[1] { v += 110.0; }
            v += (100 - a[1]) as f32;
            if !ow[4] { v += 30.0; }
            v
        }
        0x12 => {
            let v = if unarmed { 400.0 } else { 0.0 };
            if (ow[6] && a[6] >= 40) || (ow[3] && a[3] >= 5) || (ow[5] && a[5] >= 5) {
                v + 10.0
            } else if !ow[2] {
                v + 60.0
            } else {
                v + (40 - a[2]) as f32
            }
        }
        0x14 => {
            let mut v = if unarmed { 2120.0 } else { 0.0 };
            if !ow[3] {
                v += s.enemy_unseen_time.clamp(0.0, 25.0) * 240.0 + 650.0;
            } else {
                v += ((50 - a[3]) * 4) as f32;
            }
            v
        }
        0x16 => (if unarmed { 1400.0 } else { 0.0 }) + if !ow[5] { 180.0 } else { (60 - a[5]) as f32 },
        0x19 => (if unarmed { 700.0 } else { 0.0 }) + if !ow[4] { 230.0 } else { (50 - a[4]) as f32 },
        0x1d | 0x1e => {
            let mut v = if hp < 100.0 && s.armor < 180 { (100.0 - hp) * 3.0 } else { 0.0 };
            if s.armor < 200 { v += ((200 - s.armor) * 3) as f32; }
            if s.armor < 50 && (ow[5] || a[5] > 0) { v += 1000.0; }
            v
        }
        0x1f => 1500.0,
        0x20 | 0x21 | 0x24 => 500.0,
        _ => 0.0,
    };
    if s.hurt_damage > 0.0 {
        score -= s.hurt_damage * 800.0;
    } else {
        score *= s.item_staleness.clamp(0.0, 150.0) * 0.025 + 0.9;
    }
    Some(score)
}

/// Exact OG `EvaluateBotItemPickupScore` (`0x10085450`, used by `R_Lr300_BaseGetItem` `0x10085e60`).
/// Returns `None` when `!check_entity_needs_item_or_ammo` (caller applies `-100.0`).
pub fn evaluate_bot_item_goal_lr300(item_id: u32, s: &BotItemEvalInput) -> Option<f32> {
    if !check_entity_needs_item_or_ammo(item_id, s) {
        return None;
    }
    let hp = s.health;
    let unarmed = !s.has_usable_weapon;
    let ow = &s.owned_weapons;
    let a = &s.ammo;
    let mut score = match item_id {
        0 => {
            if !s.has_medipack {
                if hp < 75.0 { (80.0 - hp) * 15.0 + 1500.0 } else { 1500.0 }
            } else if hp >= 75.0 {
                -100.0
            } else {
                (80.0 - hp) * 15.0 + 700.0
            }
        }
        1..=3 => {
            let mut v = if hp < 25.0 { 400.0 } else { 0.0 };
            if hp < 100.0 { v += (100.0 - hp) * 3.6; } else { v -= 100.0; }
            v
        }
        4 => {
            let mut v = if hp < 25.0 { 800.0 } else { 0.0 };
            if hp < 190.0 { v += (270.0 - hp) * 5.0; } else { v -= 100.0; }
            v
        }
        5 => {
            let mut v = (200 - a[1]) as f32 * 0.25;
            if ow[1] {
                v *= 4.0;
                if unarmed { v += 120.0; }
            }
            v
        }
        6 => {
            let base = (50 - a[2]) as f32;
            if ow[2] { base * 1.2 + if unarmed { 100.0 } else { 0.0 } } else { base * 0.3 }
        }
        7 => {
            let base = if a[5] < 20 { a[5] * -3 + 170 } else { 60 - a[5] } as f32;
            if ow[5] { base * 1.5 + if unarmed { 200.0 } else { 0.0 } } else { base * 0.4 }
        }
        8 => {
            let base = if a[3] < 20 { a[3] * -4 + 190 } else { 54 - a[3] } as f32;
            if ow[3] { base * 1.5 + if unarmed { 100.0 } else { 0.0 } } else { base * 0.4 }
        }
        9 => {
            let base = (200 - a[6]) as f32;
            if ow[6] || ow[8] { base * 1.2 + if unarmed { 100.0 } else { 0.0 } } else { base * 0.4 }
        }
        10 => ((40 - a[4]) * 4) as f32,
        11 => {
            let mut v = (200 - a[7]) as f32 * 1.4;
            if ow[7] {
                v *= 1.5;
                if unarmed { v += 300.0; }
            }
            v
        }
        0x0e => (if unarmed { 650.0 } else { 0.0 }) + if !ow[6] { 115.0 } else { (160 - a[6]) as f32 },
        0x0f => (if unarmed { 320.0 } else { 0.0 }) + if !ow[8] { 150.0 } else { (200 - a[6]) as f32 },
        0x10 => (if unarmed { 920.0 } else { 0.0 }) + if !ow[7] { 350.0 } else { (200 - a[7]) as f32 },
        0x11 => {
            let mut v = if unarmed { 580.0 } else { 0.0 };
            if (ow[6] && a[6] >= 40) || (ow[5] && a[5] > 4) {
                v -= 10.0;
            } else if ow[3] && a[3] >= 10 {
                v -= 20.0;
            }
            if !ow[1] { v += 110.0; }
            v += (100 - a[1]) as f32;
            if !ow[4] { v += 30.0; }
            v
        }
        0x12 => {
            let v = if unarmed { 400.0 } else { 0.0 };
            if (ow[6] && a[6] >= 40) || (ow[3] && a[3] >= 5) || (ow[5] && a[5] >= 5) {
                v + 10.0
            } else if !ow[2] {
                v + 60.0
            } else {
                v + (40 - a[2]) as f32
            }
        }
        0x14 => (if unarmed { 520.0 } else { 0.0 }) + if !ow[3] { 350.0 } else { ((50 - a[3]) * 4) as f32 },
        0x16 => (if unarmed { 900.0 } else { 0.0 }) + if !ow[5] { 180.0 } else { (60 - a[5]) as f32 },
        0x19 => {
            let mut v = if unarmed { 2400.0 } else { 0.0 };
            if !(ow[4] && a[4] > 0) {
                v += 1400.0;
            }
            if !ow[4] {
                v += s.enemy_unseen_time.clamp(0.0, 50.0) * 100.0 + 700.0;
            } else {
                v += ((50 - a[4]) * 20) as f32;
            }
            v
        }
        0x1d | 0x1e => {
            let mut v = if hp < 100.0 && s.armor < 180 { (100.0 - hp) * 4.0 } else { 0.0 };
            if s.armor < 200 { v += ((200 - s.armor) * 5) as f32; }
            if (s.armor as f32) < hp { v += (hp - s.armor as f32) * 5.0; }
            if (s.armor < 10 && ow[5]) || a[5] > 0 { v += 1800.0; }
            if (s.armor < 200 && ow[5]) || a[5] > 0 { v += ((200 - s.armor) * 10) as f32; }
            v
        }
        0x21 => 1500.0,
        0x1f | 0x20 | 0x24 => 500.0,
        _ => 0.0,
    };
    if s.hurt_damage > 0.0 {
        score -= s.hurt_damage * 800.0;
    } else {
        score *= s.item_staleness.clamp(0.0, 150.0) * 0.025 + 0.9;
    }
    Some(score)
}

/// Exact OG `ScoreBotItemGoalVariantB` (`0x1007ec00`, used by `R_Mario_BaseGetItem` `0x1007f4e0`).
/// Returns `None` when `!check_entity_needs_item_or_ammo` (caller applies `-100.0`).
/// Note: preserves OG's `uVar5` (`usable_mask`) checks in SG/GL/Rifle and operator precedence in armor.
pub fn evaluate_bot_item_goal_mario(item_id: u32, s: &BotItemEvalInput) -> Option<f32> {
    if !check_entity_needs_item_or_ammo(item_id, s) {
        return None;
    }
    let hp = s.health;
    let unarmed = !s.has_usable_weapon;
    let ow = &s.owned_weapons;
    let a = &s.ammo;
    let usable = |i: usize| ow[i] && if i == 8 { a[6] > s.sonic_shot_size } else { a[i] > 0 };
    let mut score = match item_id {
        0 => {
            if !s.has_medipack {
                if hp < 75.0 { (80.0 - hp) * 15.0 + 1500.0 } else { 1500.0 }
            } else if hp >= 84.0 {
                -100.0
            } else {
                (85.0 - hp) * 15.0 + 700.0
            }
        }
        1..=3 => {
            let mut v = if hp < 25.0 { 200.0 } else { 0.0 };
            if hp < 85.0 { v += (100.0 - hp) * 1.5; } else { v -= 100.0; }
            v
        }
        4 => {
            let mut v = if hp < 25.0 { 400.0 } else { 0.0 };
            if hp < 180.0 { v += (250.0 - hp) * 1.5; } else { v -= 100.0; }
            v
        }
        5 => {
            let mut v = (200 - a[1]) as f32 * 0.25;
            if ow[1] {
                v *= 4.0;
                if unarmed { v += 100.0; }
            }
            v
        }
        6 => {
            let base = ((50 - a[2]) * 3) as f32;
            if ow[2] { base * 2.0 + if unarmed { 200.0 } else { 0.0 } } else { base * 0.5 }
        }
        7 => {
            let base = if a[5] < 30 { (66 - a[5]) * 10 } else { (60 - a[5]) * 4 } as f32;
            if ow[5] {
                base * 2.0 + if unarmed { 300.0 } else { 0.0 } + if a[5] < 20 { 200.0 } else { 0.0 }
            } else {
                base * 0.6
            }
        }
        8 => {
            let base = if a[3] < 10 { (15 - a[3]) * 2 } else { 54 - a[3] } as f32;
            if ow[3] { base * 1.5 + if unarmed { 150.0 } else { 0.0 } } else { base * 0.5 }
        }
        9 => {
            let base = (200 - a[6]) as f32;
            if ow[6] || ow[8] { base * 1.2 + if unarmed { 100.0 } else { 0.0 } } else { base * 0.4 }
        }
        10 => {
            let base = ((40 - a[4]) * 4) as f32;
            if ow[4] { base * 1.2 + if unarmed { 50.0 } else { 0.0 } } else { base * 0.25 }
        }
        11 => {
            let mut v = (200 - a[7]) as f32 * 1.4;
            if ow[7] {
                v *= 1.5;
                if unarmed { v += 400.0; }
            }
            v
        }
        0x0e => (if unarmed { 650.0 } else { 0.0 }) + if !ow[6] { 115.0 } else { (160 - a[6]) as f32 },
        0x0f => (if unarmed { 420.0 } else { 0.0 }) + if !ow[8] { 150.0 } else { (200 - a[6]) as f32 },
        0x10 => (if unarmed { 950.0 } else { 0.0 }) + if !ow[7] { 115.0 } else { (200 - a[7]) as f32 },
        0x11 => {
            let mut v = if unarmed { 500.0 } else { 0.0 };
            if (ow[6] && a[6] >= 40) || (ow[5] && a[5] > 4) { v -= 10.0; }
            if !ow[1] { v += 110.0; }
            v += (100 - a[1]) as f32;
            if !usable(4) { v += 30.0; }
            v
        }
        0x12 => {
            let mut v = if unarmed { 800.0 } else if ow[5] && a[5] > 4 { -10.0 } else { 0.0 };
            if !usable(2) { v += 260.0; } else { v += ((30 - a[2]) * 3) as f32; }
            v
        }
        0x14 => (if unarmed { 720.0 } else { 0.0 }) + if !usable(3) { 50.0 } else { ((50 - a[3]) * 4) as f32 },
        0x16 => {
            let mut v = if unarmed { 2800.0 } else { 0.0 };
            if !usable(5) { v += 200.0; }
            if !ow[5] {
                v += s.enemy_unseen_time.clamp(0.0, 70.0) * 100.0 + 480.0;
            } else if a[5] < 30 {
                v += 750.0;
            } else {
                v += ((50 - a[5]) * 35) as f32;
            }
            v
        }
        0x19 => (if unarmed { 500.0 } else { 0.0 }) + if !usable(4) { 230.0 } else { (50 - a[4]) as f32 },
        0x1d | 0x1e => {
            let mut v = if hp < 70.0 && s.armor < 100 { (90.0 - hp) * 2.5 } else { 0.0 };
            if s.armor < 200 { v += (200 - s.armor) as f32 * 1.5; }
            if (s.armor < 10 && ow[5]) || a[5] > 0 { v += 900.0; }
            v
        }
        0x1f | 0x20 | 0x21 | 0x24 => 500.0,
        _ => 0.0,
    };
    if s.hurt_damage > 0.0 {
        score -= s.hurt_damage * 800.0;
    } else {
        score *= s.item_staleness.clamp(0.0, 150.0) * 0.02 + 0.5;
    }
    Some(score)
}

/// Exact OG `ScoreBotItemGoalVariantC` (`0x1008ab50`, used by `R_Ron_BaseGetItem` `0x1008b4d0`).
/// Returns `None` when `!check_entity_needs_item_or_ammo` (caller applies `-100.0`).
pub fn evaluate_bot_item_goal_ron(item_id: u32, s: &BotItemEvalInput) -> Option<f32> {
    if !check_entity_needs_item_or_ammo(item_id, s) {
        return None;
    }
    let hp = s.health;
    let unarmed = !s.has_usable_weapon;
    let ow = &s.owned_weapons;
    let a = &s.ammo;
    let mut score = match item_id {
        0 => {
            if !s.has_medipack {
                if hp < 75.0 { (80.0 - hp) * 15.0 + 1500.0 } else { 1500.0 }
            } else if hp >= 75.0 {
                -100.0
            } else {
                (80.0 - hp) * 15.0 + 700.0
            }
        }
        1..=3 => {
            let mut v = if hp < 25.0 { 500.0 } else { 0.0 };
            if hp < 100.0 { v += (100.0 - hp) * 7.0 + 100.0; } else { v -= 100.0; }
            v
        }
        4 => {
            let mut v = if hp < 25.0 { 700.0 } else { 0.0 };
            if hp < 200.0 { v += (250.0 - hp) * 7.0; } else { v -= 100.0; }
            v
        }
        5 => {
            let mut v = (200 - a[1]) as f32 * 0.5;
            if ow[1] {
                v *= 4.0;
                if unarmed { v += 320.0; }
            }
            v
        }
        6 => {
            let base = (50 - a[2]) as f32;
            if ow[2] { base * 1.2 + if unarmed { 120.0 } else { 0.0 } } else { base * 0.3 }
        }
        7 => {
            let base = if a[5] < 20 { (45 - a[5]) * 2 } else { 60 - a[5] } as f32;
            if ow[5] { base * 1.5 + if unarmed { 320.0 } else { 0.0 } } else { base * 0.4 }
        }
        8 => {
            let base = if a[3] < 20 { (35 - a[3]) * 2 } else { 54 - a[3] } as f32;
            if ow[3] { base * 1.5 + if unarmed { 120.0 } else { 0.0 } } else { base * 0.4 }
        }
        9 => {
            let base = (200 - a[6]) as f32;
            if ow[6] || ow[8] { base * 3.2 + if unarmed { 420.0 } else { 0.0 } } else { base * 0.6 }
        }
        10 => {
            let base = ((40 - a[4]) * 8) as f32;
            if ow[4] { base * 1.5 + if unarmed { 120.0 } else { 0.0 } } else { base * 0.3 }
        }
        11 => {
            let mut v = ((200 - a[7]) * 2) as f32;
            if ow[7] {
                v *= 1.5;
                if unarmed { v += 300.0; }
            }
            v
        }
        0x0e => {
            let mut v = if unarmed { 1350.0 } else { 0.0 };
            if !ow[6] {
                v += s.enemy_unseen_time.clamp(0.0, 50.0) * 150.0 + 115.0;
            } else {
                v += (160 - a[6]) as f32;
            }
            v
        }
        0x0f => (if unarmed { 320.0 } else { 0.0 }) + if !ow[8] { 150.0 } else { (200 - a[6]) as f32 },
        0x10 => (if unarmed { 620.0 } else { 0.0 }) + if !ow[7] { 750.0 } else { ((200 - a[7]) * 4) as f32 },
        0x11 => {
            let mut v = if unarmed { 1580.0 } else { 0.0 };
            if !ow[1] {
                v += s.enemy_unseen_time.clamp(0.0, 45.0) * 40.0 + 210.0;
            }
            v + (200 - a[1]) as f32
        }
        0x12 => (if unarmed { 350.0 } else { 0.0 }) + if !ow[2] { 60.0 } else { (40 - a[2]) as f32 },
        0x14 => (if unarmed { 420.0 } else { 0.0 }) + if !ow[3] { 150.0 } else { (50 - a[3]) as f32 },
        0x16 => (if unarmed { 800.0 } else { 0.0 }) + if !ow[5] { 180.0 } else { (60 - a[5]) as f32 },
        0x19 => (if unarmed { 500.0 } else { 0.0 }) + if !ow[4] { 230.0 } else { ((50 - a[4]) * 6) as f32 },
        0x1d | 0x1e => {
            let mut v = if hp < 100.0 && s.armor < 180 { (100.0 - hp) * 4.0 } else { 0.0 };
            if s.armor < 200 { v += ((200 - s.armor) * 5) as f32; }
            if (s.armor < 10 && ow[5]) || a[5] > 0 { v += 1000.0; }
            v
        }
        0x1f => 2500.0,
        0x20 | 0x21 | 0x24 => 500.0,
        _ => 0.0,
    };
    if s.hurt_damage > 0.0 {
        score -= s.hurt_damage * 800.0;
    } else {
        score *= s.item_staleness.clamp(0.0, 150.0) * 0.025 + 0.9;
    }
    Some(score)
}

/// Exact OG `ScoreBotItemGoalVariantD` (`0x10090640`, used by `R_Gregor_BaseGetItem` `0x10091190`).
/// Returns `None` when `!check_entity_needs_item_or_ammo` (caller applies `-100.0`).
pub fn evaluate_bot_item_goal_gregor(item_id: u32, s: &BotItemEvalInput) -> Option<f32> {
    if !check_entity_needs_item_or_ammo(item_id, s) {
        return None;
    }
    let hp = s.health;
    let unarmed = !s.has_usable_weapon;
    let ow = &s.owned_weapons;
    let a = &s.ammo;
    let usable = |i: usize| ow[i] && if i == 8 { a[6] > s.sonic_shot_size } else { a[i] > 0 };
    let mut score = match item_id {
        0 => {
            if !s.has_medipack {
                if hp < 75.0 { (80.0 - hp) * 15.0 + 1500.0 } else { 1500.0 }
            } else if hp >= 75.0 {
                -100.0
            } else {
                (80.0 - hp) * 15.0 + 700.0
            }
        }
        1..=3 => {
            let mut v = if hp < 25.0 { 200.0 } else { 0.0 };
            if hp < 100.0 { v += (100.0 - hp) * 2.5 + 100.0; } else { v -= 100.0; }
            v
        }
        4 => {
            let mut v = if hp < 25.0 { 400.0 } else { 0.0 };
            if hp < 200.0 { v += (250.0 - hp) * 2.5; } else { v -= 100.0; }
            v
        }
        5 => {
            let mut v = (200 - a[1]) as f32 * 0.25;
            if ow[1] {
                v *= 4.0;
                if unarmed { v += 320.0; }
            }
            v
        }
        6 => {
            let base = (50 - a[2]) as f32;
            if ow[2] { base * 1.5 + if unarmed { 120.0 } else { 0.0 } } else { base * 0.4 }
        }
        7 => {
            let base = if a[5] < 20 { (71 - a[5]) * 10 } else { (50 - a[5]) * 5 } as f32;
            if ow[5] { base * 1.5 + if unarmed { 320.0 } else { 0.0 } } else { base * 0.4 }
        }
        8 => {
            let base = if a[3] < 20 { a[3] * -3 + 170 } else { 54 - a[3] } as f32;
            if ow[3] { base * 1.5 + if unarmed { 120.0 } else { 0.0 } } else { base * 0.4 }
        }
        9 => {
            let base = if a[6] < s.sonic_shot_size { 500.0 } else { ((200 - a[6]) * 6) as f32 };
            if ow[6] || ow[8] { base * 5.2 + if unarmed { 720.0 } else { 0.0 } } else { base * 0.65 }
        }
        10 => {
            let base = ((40 - a[4]) * 4) as f32;
            if ow[4] { base * 1.5 + if unarmed { 120.0 } else { 0.0 } } else { base * 0.3 }
        }
        11 => {
            let mut v = (200 - a[7]) as f32 * 1.4;
            if ow[7] {
                v *= 1.5;
                if unarmed { v += 300.0; }
            }
            v
        }
        0x0e => {
            let mut v = if unarmed { 2000.0 } else { 0.0 };
            if usable(6) { v += 400.0; }
            if ow[6] {
                v + ((200 - a[6]) * 2) as f32
            } else {
                v + 580.0 + s.enemy_unseen_time.clamp(0.0, 70.0) * 100.0
            }
        }
        0x0f => {
            let mut v = if unarmed { 2600.0 } else { 0.0 };
            if usable(8) { v += 400.0; }
            if ow[8] {
                v + if a[6] < s.sonic_shot_size { 800.0 } else { ((200 - a[6]) * 2) as f32 }
            } else {
                v + 780.0 + s.enemy_unseen_time.clamp(0.0, 70.0) * 100.0
            }
        }
        0x10 => (if unarmed { 900.0 } else { 0.0 }) + if !ow[7] { 230.0 } else { (200 - a[7]) as f32 * 1.4 },
        0x11 => {
            let mut v = if unarmed { 480.0 } else { 0.0 };
            if (ow[6] && a[6] >= 40) || (ow[5] && a[5] > 4) { v -= 10.0; }
            else if ow[3] && a[3] >= 10 { v -= 20.0; }
            if !ow[1] { v += 110.0; }
            v += (100 - a[1]) as f32;
            if !ow[4] { v += 30.0; }
            v
        }
        0x12 => {
            let v = if unarmed { 300.0 } else { 0.0 };
            if (ow[6] && a[6] >= 40) || (ow[3] && a[3] >= 5) || (ow[5] && a[5] >= 5) {
                v + 10.0
            } else if !ow[2] {
                v + 60.0
            } else {
                v + (40 - a[2]) as f32
            }
        }
        0x14 => {
            let mut v = if unarmed { 220.0 } else { 0.0 };
            if !ow[3] {
                v += s.enemy_unseen_time.clamp(0.0, 25.0) * 40.0 + 150.0;
            } else {
                v += ((50 - a[3]) * 4) as f32;
            }
            v
        }
        0x16 => {
            let mut v = if unarmed { 1200.0 } else { 0.0 };
            if usable(5) { v += 200.0; }
            if ow[5] {
                v + ((50 - a[5]) * 4) as f32
            } else {
                v + 480.0 + s.enemy_unseen_time.clamp(0.0, 70.0) * 100.0
            }
        }
        0x19 => (if unarmed { 700.0 } else { 0.0 }) + if !ow[4] { 230.0 } else { (50 - a[4]) as f32 },
        0x1d | 0x1e => {
            let mut v = if hp < 100.0 && s.armor < 180 { (100.0 - hp) * 10.0 } else { 0.0 };
            if s.armor < 200 {
                v += ((200 - s.armor) * 10) as f32;
                if ow[5] || a[5] > 0 { v += ((200 - s.armor) * 10) as f32; }
            }
            v
        }
        0x1f | 0x20 | 0x21 | 0x24 => 500.0,
        _ => 0.0,
    };
    if s.hurt_damage > 0.0 {
        score -= s.hurt_damage * 800.0;
    } else {
        score *= s.item_staleness.clamp(0.0, 150.0) * 0.025 + 0.9;
    }
    Some(score)
}


/// Exact OG `Mario_FindItem_Think` (`0x1007b350`) / `Lr300_FindItem_Think` (`0x10081800`)
/// signed enemy-proximity item score term (`local_28 * local_30 * 0.01`).
/// Negative `power` repels the bot from items near enemies; positive `power` pulls it toward them.
pub fn find_item_enemy_proximity_score(
    persona: BotItemPersona,
    health: f32,
    armor: i32,
    has_usable_weapon: bool,
    has_usable_rl: bool,
    has_usable_rifle: bool,
    bot_pos: [f32; 3],
    item_pos: [f32; 3],
    enemies: &[([f32; 3], bool, bool)], // (pos, is_current_enemy, targets_me)
) -> f32 {
    let adapted: Vec<([f32; 3], [f32; 3], bool, bool)> = enemies
        .iter()
        .map(|&(epos, is_cur, targets_me)| (epos, epos, is_cur, targets_me))
        .collect();
    find_item_enemy_proximity_score_with_known_pos(
        persona,
        health,
        armor,
        has_usable_weapon,
        has_usable_rl,
        has_usable_rifle,
        bot_pos,
        item_pos,
        &adapted,
    )
}

/// Same as [`find_item_enemy_proximity_score`], separating live enemy origin (`live_pos`, used
/// for `distances[i] = |enemy->origin - bot->origin|` with Z `* 0.7`) from `C_EnemyState.points[0]`
/// (`known_pos`, used for item-to-enemy separation `|item->origin - points[0]|`).
/// Matches `AICallback_Lr300_FindItem_Think` (`ai_combat.cpp:249-291`) and
/// `AICallback_Mario_FindItem_Think` (`ai_decisions.cpp:265-305`).
#[allow(clippy::too_many_arguments)]
pub fn find_item_enemy_proximity_score_with_known_pos(
    persona: BotItemPersona,
    health: f32,
    armor: i32,
    has_usable_weapon: bool,
    has_usable_rl: bool,
    has_usable_rifle: bool,
    bot_pos: [f32; 3],
    item_pos: [f32; 3],
    enemies: &[([f32; 3], [f32; 3], bool, bool)], // (live_pos, known_pos, is_current_enemy, targets_me)
) -> f32 {
    let power = match persona {
        BotItemPersona::Mario => {
            let mut p = (health - 50.0) + (armor - 50) as f32 * 0.4;
            if !has_usable_weapon { p -= 50.0; }
            if has_usable_rl && health > 40.0 { p += 50.0; }
            p
        }
        BotItemPersona::Lr300 => {
            let mut p = (75.0 - health) + (40 - armor) as f32 * 0.25;
            if !has_usable_weapon { p -= 65.0; }
            if has_usable_rifle && health > 30.0 { p += 50.0; }
            p
        }
        _ => return 0.0,
    };
    let mut sum = 0.0f32;
    for &(live_pos, known_pos, is_cur, targets_me) in enemies {
        let bx = live_pos[0] - bot_pos[0];
        let by = live_pos[1] - bot_pos[1];
        let mut bz = live_pos[2] - bot_pos[2];
        if (power <= 0.0 && live_pos[2] > bot_pos[2]) || (power > 0.0 && live_pos[2] < bot_pos[2]) {
            bz *= 0.7;
        }
        let bot_dist = (bx * bx + by * by + bz * bz).sqrt();
        let dx = item_pos[0] - known_pos[0];
        let dy = item_pos[1] - known_pos[1];
        let dz = item_pos[2] - known_pos[2];
        if dx.abs() <= 1024.0 && dy.abs() <= 1024.0 && dz.abs() <= 1024.0 {
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 <= 1_048_576.0 {
                let d = d2.sqrt();
                let weight = 1.0 + if is_cur { 1.0 } else { 0.0 } + if targets_me { 1.0 } else { 0.0 };
                let scale = if d < bot_dist { 0.1 } else { 0.05 };
                sum += weight * (1024.0 - d) * scale;
            }
        }
    }
    sum * power * 0.01
}

/// Per-bot `R_*_BaseOrgCtrl` (`Baster` `0x1007a100`, `Mario` `0x10080620`,
/// `Lr300`/`Ron`/`Gregor` shared `0x1008c500`). Unlike generic `AICallback_R_BaseOrgCtrl`
/// (`0x100c2e60`), none of the 5 shipped bot overrides apply the underwater item penalty.
pub fn base_org_ctrl_item_score_delta_for_persona(
    persona: BotItemPersona,
    dist: f32,
    bad_pos_near: bool,
    item_has_water: bool,
    in_water: bool,
    item_free_water_surface: bool,
    same_rp: bool,
) -> f32 {
    if persona == BotItemPersona::Generic {
        base_org_ctrl_item_score_delta(
            dist,
            bad_pos_near,
            item_has_water,
            in_water,
            item_free_water_surface,
            same_rp,
        )
    } else {
        let mut score = 100.0 - dist * 0.03;
        if bad_pos_near {
            score -= 400.0;
        }
        score
    }
}

/// Exact OG `R_*_BaseOrgCtrl` (`Baster` `0x1007a100`, `Mario` `0x10080620`,
/// `Lr300`/`Ron`/`Gregor` shared `0x1008c500`) airborne suppression on category-6
/// items: subtracts `20000.0` when `(CIdealWorld::dwMotion_flags & BOT_AIRBORNE) != 0`
/// (from `IsBotAirborneOrFalling` at `0x100da6c0`) and
/// `pMain_objective` is active with a script or target-field procedure.
/// Generic `AICallback_R_BaseOrgCtrl` (`0x100c2e60`) does not apply this penalty.
pub fn base_org_ctrl_airborne_item_penalty(
    persona: BotItemPersona,
    airborne_with_main_objective: bool,
) -> f32 {
    if airborne_with_main_objective && persona != BotItemPersona::Generic {
        -20_000.0
    } else {
        0.0
    }
}

/// Exact OG `R_Baster_BaseOrgCtrl` (`0x1007a100`) airborne suppression on
/// combat (`category == 1`, subtypes `2..=4`) and movement (`category == 2`,
/// subtype `!= 3`) rules: subtracts `10000.0` when `(CIdealWorld::dwMotion_flags & BOT_AIRBORNE) != 0`
/// and `pMain_objective` is active. `Mario`/`Lr300`/`Ron`/`Gregor`/`Generic`
/// do not apply this penalty on categories `1`/`2`.
pub fn base_org_ctrl_airborne_action_penalty(
    persona: BotItemPersona,
    category: u8,
    subtype: u8,
    airborne_with_main_objective: bool,
) -> f32 {
    if !airborne_with_main_objective || persona != BotItemPersona::Baster {
        return 0.0;
    }
    match category {
        1 if (2..=4).contains(&subtype) => -10_000.0,
        2 if subtype != 3 => -10_000.0,
        6 => -20_000.0,
        _ => 0.0,
    }
}


/// Per-bot `R_*_TakeItem` (`Baster` `0x10079460`, `Mario` `0x1007f990`,
/// `Lr300` `0x10086230`, `Ron` `0x1008b8b0`, `Gregor` `0x10091550`,
/// generic `0x100c23e0`) category-6 (`S_TakeItem`, subtype 0) competing-item
/// scoring modifier when an `OB_TakeItem` target is already active.
#[allow(clippy::too_many_arguments)]
pub fn take_item_score_delta_for_persona(
    persona: BotItemPersona,
    cur_dist: f32,
    cur_goal_score: f32,
    cur_is_health: bool,
    bot_health: f32,
    cand_dist: f32,
    cand_needed: bool,
    cand_pickup_score: f32,
    cand_fp: f32,
    cand_respawn_remaining: f32,
    has_valid_nav: bool,
    direct_path: bool,
    remaining_nav_hops: i32,
) -> f32 {
    if persona == BotItemPersona::Lr300 {
        // `AICallback_R_Lr300_TakeItem` (`0x10086230`) applies the `-2000.0` unneeded
        // and respawn penalties on top of `R_Lr300_BaseGetItem` (`0x10085e60`).
        // Do NOT re-add `(cand_fp + 1.0) * cand_pickup_score` here: `sim_bots.rs`
        // already includes it in `base_score`, and adding it a second time only to
        // competing items (`p.origin != prev`) causes 30 Hz ping-ponging (267 flips/30s
        // on Cross, 262 on ruiner, 261 on scf, 120 on trial).
        if !cand_needed {
            return -2000.0;
        }
        let mut delta = 0.0;
        if legacy_og_bugs_enabled() {
            delta += (cand_fp + 1.0) * cand_pickup_score;
        }
        if cand_respawn_remaining > 5.0 {
            delta -= 1500.0;
        } else if cand_respawn_remaining > 0.0 {
            delta -= (cand_respawn_remaining + 5.0) * 100.0;
        }
        return delta;
    }

    let (dist_scale, hp_scale, direct_bonus, hop_scale, closer_bonus) = match persona {
        BotItemPersona::Baster => (0.015, 0.03, 500.0, 10.0, 130.0),
        BotItemPersona::Mario => (0.01, 0.03, 300.0, 5.0, 130.0),
        BotItemPersona::Ron => (0.012, 0.03, 500.0, 8.0, 100.0),
        BotItemPersona::Gregor => (0.005, 0.03, 200.0, 10.0, 150.0),
        BotItemPersona::Generic => (0.005, 0.1, 200.0, 10.0, 0.0),
        BotItemPersona::Lr300 => unreachable!(),
    };

    let eff_cur_goal = if cur_dist < 1000.0 { cur_goal_score } else { 0.0 };
    let mut base = if cur_dist < 1000.0 {
        let mut g = (1000.0 - cur_dist) * cur_goal_score * dist_scale;
        if persona != BotItemPersona::Generic && cur_dist < 300.0 {
            g += g;
        }
        if bot_health < 75.0 && cur_is_health {
            g *= (100.0 - bot_health) * hp_scale;
        }
        g
    } else {
        0.0
    };
    if has_valid_nav {
        base += if direct_path {
            direct_bonus
        } else {
            ((64 - remaining_nav_hops).max(0) as f32) * hop_scale
        };
    }

    match persona {
        BotItemPersona::Mario => -130.0,
        BotItemPersona::Generic => -2000.0 - base,
        BotItemPersona::Baster | BotItemPersona::Ron | BotItemPersona::Gregor => {
            if cand_dist < cur_dist {
                -(eff_cur_goal + closer_bonus)
            } else {
                -((cand_dist / (cur_dist + 1.0)) * eff_cur_goal + 130.0)
            }
        }
        BotItemPersona::Lr300 => unreachable!(),
    }
}

/// Exact OG `R_*_TakeItem` (`Baster` `0x10079460`, `Mario` `0x1007f990`, `Lr300` `0x10086230`,
/// `Ron` `0x1008b8b0`, `Gregor` `0x10091550`, generic `0x100c23e0`) category-1 (`S_NewEvas`,
/// `S_NewPros`, `S_NewDuel`, subtypes `2..=4`) score penalty while `OB_TakeItem` is active.
/// When this penalty drives `S_NewEvas`/`S_NewPros`/`S_NewDuel` below `S_DuringSooting` (`+100.0`),
/// the bot continues executing `OB_TakeItem` movement while aiming and shooting at the enemy.
#[allow(clippy::too_many_arguments)]
pub fn take_item_combat_movement_penalty_for_persona(
    persona: BotItemPersona,
    cur_dist: f32,
    cur_goal_score: f32,
    cur_item_id: i32,
    bot_health: f32,
    has_usable_weapon: bool,
    has_any_owned_weapon: bool,
    has_valid_nav: bool,
    direct_path: bool,
    remaining_nav_hops: i32,
) -> f32 {
    let (dist_scale, hp_scale, direct_bonus, hop_scale, unarmed_mult, fav_weapon, low_hp_thresh, low_hp_scale) =
        match persona {
            BotItemPersona::Baster => (0.015, 0.03, 500.0, 10.0, 4.0, Some((20, 500.0)), 75.0, 0.04),
            BotItemPersona::Mario => (0.010, 0.03, 300.0, 5.0, 1.0, Some((22, 200.0)), 40.0, 0.02),
            BotItemPersona::Lr300 => (0.022, 0.04, 550.0, 9.0, 1.0, Some((25, 100.0)), 75.0, 0.05),
            BotItemPersona::Ron => (0.012, 0.03, 500.0, 8.0, 1.0, Some((22, 100.0)), 75.0, 0.02),
            BotItemPersona::Gregor => (0.005, 0.03, 200.0, 10.0, 1.0, Some((20, 100.0)), 0.0, 0.0),
            BotItemPersona::Generic => (0.005, 0.10, 200.0, 10.0, 1.0, None, 75.0, 0.01),
        };
    let is_health = (0..=4).contains(&cur_item_id);
    let is_weapon = (13..=28).contains(&cur_item_id);
    let mut base = if cur_dist < 1000.0 {
        let mut g = (1000.0 - cur_dist) * cur_goal_score * dist_scale;
        if persona != BotItemPersona::Generic && cur_dist < 300.0 {
            g += g;
        }
        if bot_health < 75.0 && is_health {
            g *= (100.0 - bot_health) * hp_scale;
        }
        g
    } else {
        0.0
    };
    if has_valid_nav {
        base += if direct_path {
            direct_bonus
        } else {
            ((64 - remaining_nav_hops).max(0) as f32) * hop_scale
        };
    }
    let mut delta = -base;
    let unarmed = if persona == BotItemPersona::Generic {
        !has_any_owned_weapon
    } else {
        !has_usable_weapon
    };
    if unarmed {
        if is_weapon {
            delta -= base * unarmed_mult;
        }
        if let Some((fav_id, fav_pen)) = fav_weapon {
            if cur_item_id == fav_id {
                delta -= fav_pen;
            }
        }
    }
    if is_health && bot_health < low_hp_thresh {
        delta -= (75.0 - bot_health) * base * low_hp_scale;
    }
    delta
}


/// Exact OG `AICallback_R_BaseOrgCtrl` (`0x100c2e60`, `ai_item_scoring.cpp:586-596`)
/// item pickup scoring modifier.
pub fn base_org_ctrl_item_score_delta(
    dist_to_bot: f32,
    bad_pos_near: bool,
    item_has_water: bool,
    in_water: bool,
    item_free_water_surface: bool,
    same_refpoint: bool,
) -> f32 {
    let mut score = 100.0 - dist_to_bot * 0.03;
    if bad_pos_near {
        score -= 400.0;
    }
    if item_has_water {
        score -= 100.0;
        if !in_water {
            score -= 300.0;
        }
        if !item_free_water_surface {
            score -= 400.0;
        }
        if !same_refpoint {
            score -= 50.0;
        }
        if dist_to_bot > 100.0 {
            score -= (dist_to_bot.min(500.0) - 100.0) * 10.0;
        }
    }
    score
}

/// Exact OG `AICallback_R_FightingEvas` (`0x100c3430`) item pickup scoring modifier
/// when evaluating pickups with an active combat enemy.
pub fn fighting_evas_item_score_delta(
    item_id: u32,
    bot_hp: f32,
    has_medipack: bool,
    has_any_owned_weapon: bool,
    item_dist: f32,
    enemy_dist: f32,
    dot_to_enemy: f32,
) -> f32 {
    fighting_evas_item_score_delta_for_persona(
        BotItemPersona::Generic,
        item_id,
        bot_hp,
        has_medipack,
        has_any_owned_weapon,
        item_dist,
        enemy_dist,
        dot_to_enemy,
        0.0,
    )
}

/// Persona-aware `R_*_FightingEvas` item pickup scoring modifier:
/// - `Baster` (`0x1007a510`), `Lr300` (`0x10087110`), `Ron` (`0x1008c740`), and
///   `Gregor` (`0x10092160`) additionally add `(fp + 1.0) * (300.0 - item_dist / 300.0) * 0.5`
///   when `enemy_dist <= item_dist * 0.7` and `item_dist < 90000.0` (OG compares linear dist
///   against `300.0^2`).
/// - All five per-bot overrides fix medipack `hp < 25` bonus (`+200.0`) and health
///   `25 <= hp < 50` slope (`(hp - 50.0) * 4.0 + 100.0`).
#[allow(clippy::too_many_arguments)]
pub fn fighting_evas_item_score_delta_for_persona(
    persona: BotItemPersona,
    item_id: u32,
    bot_hp: f32,
    has_medipack: bool,
    has_any_owned_weapon: bool,
    item_dist: f32,
    enemy_dist: f32,
    dot_to_enemy: f32,
    fp: f32,
) -> f32 {
    let mut score = -100.0;
    if enemy_dist > item_dist * 0.7 {
        return score;
    }
    score -= dot_to_enemy * 100.0;
    if !matches!(persona, BotItemPersona::Generic | BotItemPersona::Mario)
        && item_dist < 90_000.0
    {
        score += (fp + 1.0) * (300.0 - item_dist * 0.003_333_333_4) * 0.5;
    }
    match item_id {
        0 if !has_medipack => {
            score += 100.0;
            if bot_hp < 50.0 {
                score += 50.0;
            }
            if bot_hp < 25.0 {
                score += if persona == BotItemPersona::Generic { 10.0 } else { 200.0 };
            }
        }
        1..=4 => {
            if bot_hp < 25.0 {
                score += 200.0;
            } else if bot_hp < 50.0 {
                score += if persona == BotItemPersona::Generic {
                    100.0
                } else {
                    (bot_hp - 50.0) * 4.0 + 100.0
                };
            }
        }
        0x0e..=0x12 | 0x14 | 0x16 | 0x19 if !has_any_owned_weapon => {
            score += 250.0;
        }
        _ => {}
    }
    score
}

/// Exact OG `AICallback_R_FightingPros` (`0x100c3830`) and per-bot overrides
/// (`Baster` `0x1007a900`, `Mario` `0x10080dc0`, `Lr300` `0x10087500`,
/// `Ron` `0x1008cb30`, `Gregor` `0x10092550`) item pickup scoring modifier during pursuit.
pub fn fighting_pros_item_score_delta_for_persona(
    persona: BotItemPersona,
    item_score: f32,
    my_hp: f32,
    my_armor: i32,
    enemy_hp: f32,
    enemy_visible_within_window: bool,
    item_dist: f32,
    enemy_dist: f32,
    dot_to_enemy: f32,
    fp: f32,
) -> f32 {
    let mut score = -1000.0;
    if persona == BotItemPersona::Mario {
        if my_hp > 40.0 {
            score -= (my_armor as f32 + my_hp - 40.0) * 5.0;
        }
        if enemy_hp < 70.0 {
            score -= (100.0 - enemy_hp) * 12.0;
        }
        if enemy_visible_within_window {
            score -= 300.0;
        } else if enemy_dist <= item_dist * 1.7 {
            score += dot_to_enemy * item_score * 0.5;
        }
        return score;
    }
    if enemy_visible_within_window {
        score -= 300.0;
    } else if enemy_dist <= item_dist * 1.7 {
        score += dot_to_enemy * item_score;
    } else {
        return score;
    }
    if persona != BotItemPersona::Generic && item_dist < 40_000.0 {
        score += (fp + 1.0) * (200.0 - item_dist * 0.005) * 0.5;
    }
    score
}

/// Exact OG `R_*_FightingDuel` (`Baster` `0x1007abe0`, `Mario` `0x100810c0`,
/// `Lr300` `0x100877e0`, `Ron` `0x1008ce10`, `Gregor` `0x10092830`) item pickup scoring
/// modifier during duel strafing (prefers perpendicular flanking items).
pub fn fighting_duel_item_score_delta_for_persona(
    persona: BotItemPersona,
    enemy_visible_within_window: bool,
    item_dist: f32,
    enemy_dist: f32,
    dot_to_enemy: f32,
    fp: f32,
) -> f32 {
    let mut score = -500.0;
    if enemy_visible_within_window {
        score -= 200.0;
    } else if enemy_dist <= item_dist * 2.2 || item_dist <= 100.0 {
        score += (1.0 - dot_to_enemy * dot_to_enemy) * 200.0;
    } else {
        return score;
    }
    if !matches!(persona, BotItemPersona::Generic | BotItemPersona::Mario)
        && item_dist < 250_000.0
    {
        score += (fp + 1.0) * (500.0 - item_dist * 0.002) * 0.4;
    }
    score
}

/// Exact OG `R_*_Fighting` (`Baster` `0x10079850`, `Mario` `0x1007fd30`,
/// `Lr300` `0x100866c0`, `Ron` `0x1008bc90`, `Gregor` `0x10091900`) item pickup scoring
/// modifier when an enemy is active (`iVar5 == 6`).
#[allow(clippy::too_many_arguments)]
pub fn fighting_item_score_delta_for_persona(
    persona: BotItemPersona,
    item_id: u32,
    current_enemy_hp: f32,
    active_weapon_slot: usize,
    owned_weapons: &[bool; 9],
    has_usable_weapon: bool,
    ammo: &[i32; 9],
) -> f32 {
    let mut score = if persona == BotItemPersona::Generic {
        0.0
    } else {
        -(80.0 - current_enemy_hp) * 8.0
    };
    if persona == BotItemPersona::Mario && current_enemy_hp > 70.0 && item_id == 0x16 {
        if !has_usable_weapon {
            score += 200.0;
        }
        if !(owned_weapons[5] && ammo[5] > 0) {
            score += 350.0;
        }
    }
    let has_any_owned = (1..=8).any(|i| owned_weapons[i]);
    let total_ammo_score = i32::from(owned_weapons[3]) * ammo[3] * 7
        + i32::from(owned_weapons[4]) * ammo[4] * 8
        + i32::from(owned_weapons[5]) * ammo[5] * 10
        + i32::from(owned_weapons[6]) * ammo[6]
        + i32::from(owned_weapons[1]) * ammo[1]
        + i32::from(owned_weapons[2]) * ammo[2];
    match item_id {
        5 if active_weapon_slot == 1 => {
            if ammo[1] < 80 {
                score += (80 - ammo[1]) as f32;
            }
            if !has_usable_weapon && persona == BotItemPersona::Baster {
                score += 180.0;
            } else if !has_usable_weapon && persona == BotItemPersona::Mario {
                score += 100.0;
            }
        }
        6 if active_weapon_slot == 2 => {
            if ammo[2] < 10 {
                score += ((10 - ammo[2]) * 4) as f32;
            }
            if !has_usable_weapon && matches!(persona, BotItemPersona::Baster | BotItemPersona::Mario) {
                score += 100.0;
            }
        }
        7 if active_weapon_slot == 5 => {
            if ammo[5] < 17 {
                score += ((17 - ammo[5]) * 10) as f32;
            }
            if !has_usable_weapon && persona == BotItemPersona::Baster {
                score += 380.0;
            } else if !has_usable_weapon && persona == BotItemPersona::Mario {
                score += 100.0;
            }
        }
        8 if active_weapon_slot == 3 => {
            if ammo[3] < 7 {
                score += ((7 - ammo[3]) * 10) as f32;
            }
            if !has_usable_weapon && persona == BotItemPersona::Baster {
                score += 480.0;
            } else if !has_usable_weapon && persona == BotItemPersona::Mario {
                score += 100.0;
            }
        }
        9 if active_weapon_slot == 6 => {
            if ammo[6] < 120 {
                score += ((120 - ammo[6]) * 2) as f32;
            }
            if !has_usable_weapon && persona == BotItemPersona::Baster {
                score += 180.0;
            } else if !has_usable_weapon && persona == BotItemPersona::Mario {
                score += 100.0;
            }
        }
        10 if active_weapon_slot == 4 => {
            if ammo[4] < 5 {
                score += ((5 - ammo[4]) * 10) as f32;
            }
            if !has_usable_weapon && persona == BotItemPersona::Baster {
                score += 180.0;
            } else if !has_usable_weapon && persona == BotItemPersona::Mario {
                score += 100.0;
            }
        }
        0x0b if active_weapon_slot == 7 => {
            let cap = if persona == BotItemPersona::Ron {
                100
            } else if persona == BotItemPersona::Generic {
                75
            } else {
                50
            };
            let mul = if persona == BotItemPersona::Ron { 7 } else { 10 };
            if ammo[7] < cap {
                score += ((cap - ammo[7]) * mul) as f32;
            }
            if !has_usable_weapon && persona == BotItemPersona::Baster {
                score += 480.0;
            } else if !has_usable_weapon && persona == BotItemPersona::Mario {
                score += 100.0;
            }
        }
        0x0e | 0x0f | 0x10 | 0x11 | 0x12 | 0x14 | 0x16 | 0x19 => {
            if matches!(persona, BotItemPersona::Baster | BotItemPersona::Generic)
                && item_id == 0x10
            {
                return score;
            }
            let unarmed = if persona == BotItemPersona::Gregor {
                !has_any_owned
            } else {
                !has_usable_weapon
            };
            if unarmed {
                score += match persona {
                    BotItemPersona::Baster => 850.0,
                    BotItemPersona::Mario | BotItemPersona::Lr300 => 1250.0,
                    BotItemPersona::Ron => 1500.0,
                    BotItemPersona::Gregor | BotItemPersona::Generic => 250.0,
                };
            } else if (total_ammo_score as f32) < 120.0 {
                score += 120.0 - total_ammo_score as f32;
            }
        }
        _ => {}
    }
    score
}


/// Exact OG `AICallback_C_NearstItems` (`0x100a57d0`) probabilistic skip when `fail_count >= 3`:
/// `p_skip = 0.4` if `dt >= 20.0`, else `0.4 + dt * 0.02`.
pub fn nearest_items_fail_skip_prob(fail_count: i8, time_since_visit: f32) -> f32 {
    if fail_count < 3 {
        return 0.0;
    }
    if time_since_visit >= 20.0 {
        0.4
    } else {
        (0.4 + time_since_visit.max(0.0) * 0.02).clamp(0.4, 0.8)
    }
}

/// Exact OG `AICallback_FindItem_event_entry` (`0x100b86b0`, event `0x1d/0x02`) priority factor
/// for a newly spotted item.
pub fn find_item_event_new_item_fp(
    visible_waypoint_count: usize,
    bot_z: f32,
    rp_z: f32,
    hops_if_reachable: Option<f32>,
    in_close_ground_band: bool,
) -> f32 {
    let mut urge = visible_waypoint_count.min(256) as f32 * (1.0 / 48.0);
    if urge > 1.0 {
        urge = (urge - 1.0) * 0.4 + 1.0;
    }
    if urge > 2.0 {
        urge = (urge - 2.0) * 0.4 + 2.0;
    }
    let mut fp = if let Some(hops) = hops_if_reachable {
        (64.0 - hops.clamp(0.0, 64.0)).sqrt() * 8.0 * urge * 0.03
    } else {
        let mut v = -(1.0 - urge * 0.4);
        let low = bot_z - 100.0;
        if rp_z < low {
            v += (low - rp_z).min(1000.0) * (2.0 - urge * 0.8) * 0.005;
        }
        v
    };
    if in_close_ground_band {
        fp *= 5.0;
    }
    fp
}


/// Respawn remaining penalty from `R_*_BaseGetItem` (`0x100c1be0`, `0x100790a0..0x10091190`).
pub fn base_get_item_respawn_penalty(respawn_rem: f32) -> f32 {
    if respawn_rem > 5.0 {
        -1500.0
    } else if respawn_rem > 0.0 {
        -(respawn_rem + 5.0) * 100.0
    } else {
        0.0
    }
}

/// Exact OG `R_*_BaseGetItem` (`0x100c1be0`, `0x100790a0..0x10091190`) `senttype 1`, subtypes `2..=4`.
#[allow(clippy::too_many_arguments)]
pub fn base_get_item_combat_score_delta(
    persona: BotItemPersona,
    subtype: u8,
    bot_hp: f32,
    bot_armor: i32,
    usable_mask: u32,
    my_power: f32,
    enemy_hp: f32,
    enemy_power: f32,
    has_enemy_state: bool,
) -> f32 {
    if subtype == 4 {
        return match persona {
            BotItemPersona::Generic => 0.0,
            BotItemPersona::Baster | BotItemPersona::Lr300 | BotItemPersona::Gregor => {
                (40.0 - bot_hp) * 2.0
                    + (50 - bot_armor) as f32
                    + if enemy_hp > bot_hp { 20.0 } else { 0.0 }
            }
            BotItemPersona::Ron => {
                (40.0 - bot_hp) * 2.0
                    + (50 - bot_armor) as f32
                    + if enemy_hp > bot_hp { 20.0 } else { 0.0 }
                    + if (usable_mask & 0x172) != 0 { -170.0 } else { 0.0 }
            }
            BotItemPersona::Mario => {
                let mut s = (40.0 - bot_hp) * 2.0 + (50 - bot_armor) as f32;
                if usable_mask != 0 {
                    s -= 80.0;
                }
                if (usable_mask & 0x174) != 0 {
                    s -= 180.0;
                }
                if enemy_hp > bot_hp * 2.0 {
                    s += 80.0;
                }
                s
            }
        };
    }
    if !(2..=3).contains(&subtype) {
        return 0.0;
    }
    let mut s = 0.0;
    match persona {
        BotItemPersona::Generic => {
            if usable_mask == 0 {
                s -= 120.0;
            } else if (usable_mask & 0x170) == 0 {
                s -= 20.0;
            }
            s += if bot_armor < 20 && bot_hp < 25.0 {
                -100.0
            } else if bot_armor < 50 || bot_hp < 25.0 {
                -50.0
            } else {
                40.0
            };
            s += if bot_hp < 20.0 {
                -100.0
            } else if bot_hp < 40.0 {
                -20.0
            } else {
                40.0
            };
            if bot_hp > 75.0 {
                s += 40.0;
            }
        }
        BotItemPersona::Baster | BotItemPersona::Gregor => {
            if usable_mask == 0 {
                s -= 120.0;
            } else if (usable_mask & 0xe8) == 0 {
                s -= 70.0;
            }
            s += if bot_armor < 20 && bot_hp < 30.0 {
                -100.0
            } else if bot_armor < 50 || bot_hp < 25.0 {
                -50.0
            } else {
                50.0
            };
            s += if bot_hp < 20.0 {
                -100.0
            } else if bot_hp < 50.0 {
                -10.0
            } else {
                0.0
            };
        }
        BotItemPersona::Lr300 => {
            if usable_mask == 0 {
                s -= 1000.0;
            } else if (usable_mask & 0x170) == 0 {
                s -= 500.0;
            }
            s += if bot_armor < 20 && bot_hp < 30.0 {
                -100.0
            } else if bot_armor < 50 || bot_hp < 25.0 {
                -50.0
            } else {
                50.0
            };
            s += if bot_hp < 20.0 {
                -100.0
            } else if bot_hp < 50.0 {
                -10.0
            } else {
                0.0
            };
        }
        BotItemPersona::Ron => {
            if usable_mask == 0 {
                s -= 720.0;
            } else if (usable_mask & 0x172) == 0 {
                s -= 370.0;
            }
            s += if bot_armor < 20 && bot_hp < 30.0 {
                -100.0
            } else if bot_armor < 50 || bot_hp < 25.0 {
                -50.0
            } else {
                50.0
            };
            s += if bot_hp < 20.0 {
                -100.0
            } else if bot_hp < 50.0 {
                -10.0
            } else {
                0.0
            };
        }
        BotItemPersona::Mario => {
            if usable_mask == 0 {
                s -= 800.0;
            } else if (usable_mask & 0x174) == 0 {
                s -= 400.0;
            }
            s += if bot_armor < 20 && bot_hp < 30.0 {
                -70.0
            } else if bot_armor < 50 || bot_hp < 25.0 {
                -30.0
            } else {
                150.0
            };
            s += if bot_hp < 20.0 {
                -50.0
            } else if bot_hp < 40.0 {
                -10.0
            } else {
                0.0
            };
        }
    }
    if has_enemy_state {
        if persona == BotItemPersona::Mario {
            if enemy_hp < bot_hp * 0.7 {
                s += 240.0;
            }
        } else if enemy_hp < bot_hp {
            s += 40.0;
        }
        if enemy_hp < 75.0 {
            let mult = if subtype == 3 { 2.0 } else { 1.0 };
            s += (100.0 - enemy_hp) * mult;
        }
        if persona == BotItemPersona::Mario {
            if enemy_power < my_power * 1.5 {
                s += (my_power * 2.0 - enemy_power) * 0.1 + 140.0;
            } else if enemy_power * 0.5 > my_power {
                s -= (enemy_power - my_power) * 0.1 + 40.0;
            }
        } else if enemy_power < my_power {
            s += (my_power - enemy_power) * 0.1 + 40.0;
        } else if enemy_power * 0.8 > my_power {
            s -= (enemy_power - my_power) * 0.1 + 40.0;
        }
    }
    s
}

/// Exact OG `R_Mario_BaseGetItem` (`0x1007f4e0:74-96`) `senttype 6` subtypes `1..=2` (DOM).
pub fn mario_base_get_item_dom_delta(usable_mask: u32, armor: i32, hp: f32) -> f32 {
    let mut s = if usable_mask == 0 {
        -80.0
    } else if (usable_mask & 500) == 0 {
        -40.0
    } else {
        0.0
    };
    if armor < 20 && hp < 30.0 {
        s -= 20.0;
    } else if armor < 50 || hp < 25.0 {
        s -= 10.0;
    }
    s
}

/// Exact OG CTF flag bonus in `ScoreBotItemGoal*` (`0x22` Red flag, `0x23` Blue flag).
pub fn ctf_flag_item_goal_score(item_id: u32, bot_team: i32) -> f32 {
    match (item_id, bot_team) {
        (0x22, 1) | (0x23, 2) => 500.0,
        _ => 0.0,
    }
}

/// Exact OG dropped-item (`spawnflags & 0x8000`) modifier from all 5 `ScoreBotItemGoal*`.
pub fn apply_dropped_item_goal_modifier(
    persona: BotItemPersona,
    item_id: u32,
    is_dropped: bool,
    dropped_on_ground: bool,
    owned_weapons: &[bool; 9],
    ammo: &[i32; 9],
    base_score: f32,
) -> f32 {
    if !is_dropped || persona == BotItemPersona::Generic {
        return base_score;
    }
    if !dropped_on_ground {
        let pen = match persona {
            BotItemPersona::Baster | BotItemPersona::Mario => 900.0,
            BotItemPersona::Lr300 => 1900.0,
            BotItemPersona::Ron => 1000.0,
            BotItemPersona::Gregor => 2900.0,
            BotItemPersona::Generic => 0.0,
        };
        return base_score - pen;
    }
    let mult = match persona {
        BotItemPersona::Baster => 1.6,
        BotItemPersona::Mario => 2.5,
        BotItemPersona::Lr300 => 1.4,
        BotItemPersona::Ron | BotItemPersona::Gregor => 1.7,
        BotItemPersona::Generic => 1.0,
    };
    let mut s = base_score * mult;
    let boost = match persona {
        BotItemPersona::Baster | BotItemPersona::Mario | BotItemPersona::Ron => {
            item_id == 0x16 && ammo[5] < 50
        }
        BotItemPersona::Lr300 => item_id == 0x16 && (ammo[5] < 50 || !owned_weapons[5]),
        BotItemPersona::Gregor => (item_id == 0x0e || item_id == 0x0f) && ammo[6] < 150,
        BotItemPersona::Generic => false,
    };
    if boost {
        s += 300.0;
    }
    s
}

/// Exact OG `R_*_TakeItem` `senttype 2` (`S_Walk`) penalty.
pub fn take_item_walk_score_delta(persona: BotItemPersona, base: f32) -> f32 {
    if persona == BotItemPersona::Generic {
        -200.0 - base
    } else {
        -400.0
    }
}

/// Exact OG `R_*_TakeItem` `senttype 6` subtypes `1..=2` (DOM) penalty.
pub fn take_item_dom_score_delta(
    persona: BotItemPersona,
    base: f32,
    usable_mask: u32,
    armor: i32,
    hp: f32,
) -> f32 {
    match persona {
        BotItemPersona::Baster | BotItemPersona::Ron | BotItemPersona::Gregor => {
            -100.0 - base * 0.05
        }
        BotItemPersona::Mario => -200.0 - base * 0.05,
        BotItemPersona::Lr300 => mario_base_get_item_dom_delta(usable_mask, armor, hp),
        BotItemPersona::Generic => 0.0,
    }
}


/// Exact OG `Mario_FindItem_Think` (`0x1007b350:410-427`) respawn-arrival boost `(dfp, dscore)`.
pub fn mario_find_item_respawn_arrival_boost(respawn_rem: f32, travel_time: f32) -> (f32, f32) {
    if respawn_rem > 0.0 && respawn_rem - travel_time < 1.0 {
        (travel_time * 0.1, travel_time * 3.0)
    } else {
        (0.0, 0.0)
    }
}

/// Exact OG `FindItem_Think` `S_Walk` sibling recency score.
pub fn find_item_walk_sibling_score(dt_since_visit: f32) -> f32 {
    if dt_since_visit < 0.5 {
        (0.55 - dt_since_visit) * 1000.0
    } else if dt_since_visit < 6.0 {
        (6.0 - dt_since_visit) * 9.0
    } else {
        0.0
    }
}

