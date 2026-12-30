//! Bot ideal profiles, weapon fire bindings, default names, and taunt banks.

use super::*;

/// Parsed per-bot personality and deviation tuning extracted from an
/// `AI_Ideal_*` script graph (`Data/Scripts/*.map`).
///
/// All five shipped bot scripts (`baster.map`, `Gregor.map`, `Lr300.map`,
/// `mario.map`, `ron.map`) share the same objective/rule/instruction graph
/// skeleton and differentiate bots via `&*` parameter overrides on
/// `OB_OTHER_Deviation`, `C_EnemyPredict`, and `OB_FightingPros`.
#[derive(Clone, Debug, PartialEq)]
pub struct BotIdealProfile {
    pub enemy_critical_dist: f32,
    pub bot_enemy_danger: f32,
    pub enemy_dist_danger: f32,
    pub enemy_vis_danger: f32,
    pub enemy_weapon_danger: f32,
    pub enemy_critical_weapon: usize,
    pub stop_jump_weight: f32,
    /// Forward, backward, then the second waypoint in each direction.
    pub trace_jump_weights: [f32; 4],
    pub breakaway_factor: f32,
    pub jump_forward_weight: f32,
    pub jump_backward_weight: f32,
    pub jump_left_weight: f32,
    pub jump_right_weight: f32,
    pub stop_weight: f32,
    pub no_change_weight: f32,
    pub enemy_predict_min_pause: f32,
    pub base_skill_override: Option<u8>,
    pub fighting_pros: FightingProsParams,
    /// Per-rule/objective procedure bindings parsed directly from `Data/Scripts/*.map`
    /// (`evaluation_procedure` / `think_procedure`), matching OG `ShineEng.dll` binding
    /// against `0x1017d280..0x1017d9a0`.
    pub base_get_item_proc: BotItemPersona,
    pub base_org_ctrl_proc: BotItemPersona,
    pub find_item_think_proc: BotItemPersona,
    pub fighting_control_proc: BotItemPersona,
    pub fighting_evas_proc: BotItemPersona,
    pub fighting_pros_proc: BotItemPersona,
    pub fighting_duel_proc: BotItemPersona,
    pub fighting_proc: BotItemPersona,
    pub take_item_proc: BotItemPersona,
    /// Per-bot objective procedure bindings from `OB_Fighting*` entities in `Data/Scripts/*.map`.
    pub fighting_check_proc: BotItemPersona,
    pub fighting_targets_proc: BotItemPersona,
    pub fighting_check_child_proc: BotItemPersona,
    pub fighting_evas_targets_proc: BotItemPersona,
    pub fighting_pros_targets_proc: BotItemPersona,
    pub fighting_duel_targets_proc: BotItemPersona,
    pub fighting_control_think_proc: BotItemPersona,
    pub fighting_control_event_proc: BotItemPersona,
    /// `OB_PolishTrace` check procedure (`Polish1A` Mario, `Polish1B` others, `Polish1C` if bound).
    pub polish_check_proc: PolishProc,
    /// `OB_PolishTrace` `&PolishQuality` keyed by skill digit 4 tier (`0`, `1`, `2..=3`, `4..=9`).
    pub polish_quality: [f32; 4],
    /// `OB_*_Fire` skill-tiered weapon check procedure bindings from `Data/Scripts/*.map`.
    pub weapon_fire_procs: Vec<WeaponFireBinding>,
    /// True when the bot `.map` script defines `EE_OB_Main` (`0x100a1c00`).
    pub has_ee_main: bool,
}

/// Path-polishing callback selector bound on `OB_PolishTrace` (`Data/Scripts/*.map`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PolishProc {
    #[default]
    Polish1B,
    Polish1A,
    Polish1C,
}

/// One `OB_<WEAPON>_Fire` skill-range binding parsed from `Data/Scripts/*.map`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeaponFireBinding {
    pub weapon_idx: usize,
    pub skill_min: u8,
    pub skill_max: u8,
    pub variant: u8,
}

impl WeaponFireBinding {
    pub fn matches_skill(self, skill: u8) -> bool {
        (self.skill_min..=self.skill_max).contains(&skill.min(9))
    }
}

impl Default for BotIdealProfile {
    fn default() -> Self {
        Self {
            enemy_critical_dist: 512.0,
            // OTHER_Deviation_Init descriptor defaults at 0x1017bd88.
            bot_enemy_danger: 1.0,
            enemy_dist_danger: 1.0,
            enemy_vis_danger: 0.2,
            enemy_weapon_danger: 1.0,
            enemy_critical_weapon: 6,
            stop_jump_weight: 100.0,
            trace_jump_weights: [280.0, 80.0, 180.0, 60.0],
            breakaway_factor: 1.0,
            jump_forward_weight: 50.0,
            jump_backward_weight: 50.0,
            jump_left_weight: 70.0,
            jump_right_weight: 70.0,
            stop_weight: 60.0,
            no_change_weight: 50.0,
            enemy_predict_min_pause: 2.5,
            base_skill_override: None,
            fighting_pros: FightingProsParams::default(),
            base_get_item_proc: BotItemPersona::Generic,
            base_org_ctrl_proc: BotItemPersona::Generic,
            find_item_think_proc: BotItemPersona::Generic,
            fighting_control_proc: BotItemPersona::Generic,
            fighting_evas_proc: BotItemPersona::Generic,
            fighting_pros_proc: BotItemPersona::Generic,
            fighting_duel_proc: BotItemPersona::Generic,
            fighting_proc: BotItemPersona::Generic,
            take_item_proc: BotItemPersona::Generic,
            fighting_check_proc: BotItemPersona::Generic,
            fighting_targets_proc: BotItemPersona::Generic,
            fighting_check_child_proc: BotItemPersona::Generic,
            fighting_evas_targets_proc: BotItemPersona::Generic,
            fighting_pros_targets_proc: BotItemPersona::Generic,
            fighting_duel_targets_proc: BotItemPersona::Generic,
            fighting_control_think_proc: BotItemPersona::Generic,
            fighting_control_event_proc: BotItemPersona::Generic,
            polish_check_proc: PolishProc::Polish1B,
            polish_quality: [1.0, 2.0, 4.0, 7.0],
            weapon_fire_procs: Vec::new(),
            has_ee_main: false,
        }
    }
}

fn parse_skill_pair_range(token: &[u8]) -> (u8, u8) {
    if token.len() >= 2 && token[0].is_ascii_digit() && token[1].is_ascii_digit() {
        ((token[0] - b'0').min(9), (token[1] - b'0').min(9))
    } else {
        (0, 9)
    }
}

fn parse_weapon_fire_binding(name: &[u8], proc_name: &[u8], skill_str: Option<&[u8]>) -> Option<WeaponFireBinding> {
    let weapon_idx = if name.eq_ignore_ascii_case(b"OB_PISTOL_Fire") { 0 }
        else if name.eq_ignore_ascii_case(b"OB_MACHINEGUN_Fire") { 1 }
        else if name.eq_ignore_ascii_case(b"OB_SHOTGUN_Fire") { 2 }
        else if name.eq_ignore_ascii_case(b"OB_GLAUNCHER_Fire") { 3 }
        else if name.eq_ignore_ascii_case(b"OB_RIFLE_Fire") { 4 }
        else if name.eq_ignore_ascii_case(b"OB_RLAUNCHER_Fire") { 5 }
        else if name.eq_ignore_ascii_case(b"OB_HYPERBLASTER_Fire") { 6 }
        else if name.eq_ignore_ascii_case(b"OB_ELEKTRA_Fire") { 7 }
        else if name.eq_ignore_ascii_case(b"OB_SUPERSONIC_Fire") { 8 }
        else { return None; };
    let (skill_min, skill_max) = skill_str
        .and_then(|s| s.split(|&b| b == b'_').next())
        .map(parse_skill_pair_range)
        .unwrap_or((0, 9));
    let variant = if proc_name.ends_with(b"_1") { 1 }
        else if proc_name.ends_with(b"_2") { 2 }
        else if proc_name.ends_with(b"_3") { 3 }
        else { 0 };
    Some(WeaponFireBinding { weapon_idx, skill_min, skill_max, variant })
}

fn proc_name_to_persona(proc_name: &[u8]) -> BotItemPersona {
    let lower = proc_name.to_ascii_lowercase();
    if lower.starts_with(b"r_baster_") || lower.starts_with(b"baster_") {
        BotItemPersona::Baster
    } else if lower.starts_with(b"r_mario_") || lower.starts_with(b"mario_") {
        BotItemPersona::Mario
    } else if lower.starts_with(b"r_lr300_") || lower.starts_with(b"lr300_") {
        BotItemPersona::Lr300
    } else if lower.starts_with(b"r_ron_") || lower.starts_with(b"ron_") {
        BotItemPersona::Ron
    } else if lower.starts_with(b"r_gregor_") || lower.starts_with(b"gregor_") {
        BotItemPersona::Gregor
    } else {
        BotItemPersona::Generic
    }
}

impl BotIdealProfile {
    /// OTHER_Deviation_Think accumulates danger over visible enemies.
    pub fn deviation_danger(&self, distance: f32, targeting_me: bool, weapon: Option<usize>) -> f32 {
        let legacy = legacy_og_bugs_enabled();
        let mut danger = self.enemy_vis_danger;
        if targeting_me {
            danger += self.bot_enemy_danger;
            if distance <= self.enemy_critical_dist { danger += self.enemy_dist_danger; }
            let weapon_cmp = if legacy { weapon.map(|w| 1usize << w) } else { weapon };
            if weapon_cmp == Some(self.enemy_critical_weapon) { danger += self.enemy_weapon_danger; }
        }
        if legacy {
            // Exact OG `OTHER_Deviation_Think` (`0x100ac8a0`) bug: compares weapon bitmask
            // against indices 3/5, which never matches a power-of-two bitmask.
            let weapon_mask = weapon.map(|w| 1usize << w);
            if matches!(weapon_mask, Some(3 | 5)) { danger } else { danger * 1.5 }
        } else if matches!(weapon, Some(3 | 5)) {
            danger
        } else {
            danger * 1.5
        }
    }

    /// Extract parameter overrides from parsed `AI_Ideal_*` entities.
    pub fn from_entities(entities: &[LogicEntity]) -> Self {
        fn parse_f32(ent: &LogicEntity, key: &[u8]) -> Option<f32> {
            std::str::from_utf8(ent.get(key)?).ok()?.trim().parse::<f32>().ok().filter(|v| v.is_finite())
        }
        let mut p = Self::default();
        p.fighting_pros = FightingProsParams::from_entities(entities);
        for ent in entities {
            let class = ent.get(b"classname").unwrap_or(b"");
            let name = ent.get(b"name").unwrap_or(b"");
            if class.eq_ignore_ascii_case(b"AI_Ideal_Objective")
                && name.eq_ignore_ascii_case(b"OB_OTHER_Deviation")
                && ent.get(b"template") != Some(b"0")
            {
                if let Some(v) = parse_f32(ent, b"&ENEMY_CRITICAL_DIST") { p.enemy_critical_dist = v; }
                if let Some(v) = parse_f32(ent, b"&BOT_ENEMY_DANGER") { p.bot_enemy_danger = v; }
                if let Some(v) = parse_f32(ent, b"&ENEMY_DIST_DANGER") { p.enemy_dist_danger = v; }
                if let Some(v) = parse_f32(ent, b"&ENEMY_VIS_DANGER") { p.enemy_vis_danger = v; }
                if let Some(v) = parse_f32(ent, b"&ENEMY_WEAPON_DANGER") { p.enemy_weapon_danger = v; }
                if let Some(v) = parse_f32(ent, b"&ENEMY_CRITICAL_WEAPON") { p.enemy_critical_weapon = v as usize; }
                if let Some(v) = parse_f32(ent, b"&STOP_AND_JUMP_WEIGHT") { p.stop_jump_weight = v.max(0.0); }
                if let Some(v) = parse_f32(ent, b"&BREAKWAY_FACTOR") { p.breakaway_factor = v.max(0.01); }
                // Note: all 5 Data/Scripts/*.map files spell this key `&JUMP_TO_TRACE_FORWARD1_WEIGTH`,
                // but `ShineEng.dll` (`0x17befc`) parses `WEIGHT` and falls back to `180.0`, so keeping
                // `WEIGHT` here is exact OG parity.
                for (slot, key) in p.trace_jump_weights.iter_mut().zip([
                    b"&JUMP_TO_TRACE_FORWARD_WEIGHT".as_slice(), b"&JUMP_TO_TRACE_BACKWARD_WEIGHT",
                    b"&JUMP_TO_TRACE_FORWARD1_WEIGHT", b"&JUMP_TO_TRACE_BACKWARD1_WEIGHT",
                ]) {
                    if let Some(v) = parse_f32(ent, key) { *slot = v.max(0.0); }
                }
                if let Some(v) = parse_f32(ent, b"&JUMP_FORWARD_WEIGHT") { p.jump_forward_weight = v.max(0.0); }
                if let Some(v) = parse_f32(ent, b"&JUMP_BACKWARD_WEIGHT") { p.jump_backward_weight = v.max(0.0); }
                if let Some(v) = parse_f32(ent, b"&JUMP_LEFT_WEIGHT") { p.jump_left_weight = v.max(0.0); }
                if let Some(v) = parse_f32(ent, b"&JUMP_RIGHT_WEIGHT") { p.jump_right_weight = v.max(0.0); }
                if let Some(v) = parse_f32(ent, b"&STOP_WEIGHT") { p.stop_weight = v.max(0.0); }
                if let Some(v) = parse_f32(ent, b"&NO_CHANGE_WEIGHT") { p.no_change_weight = v.max(0.0); }
                if let Some(v) = parse_f32(ent, b"&BASE_SKILL") {
                    p.base_skill_override = Some(v.clamp(0.0, 9.0) as u8);
                }
            } else if class.eq_ignore_ascii_case(b"AI_Ideal_Circumstance")
                && name.eq_ignore_ascii_case(b"C_EnemyPredict")
                && ent.get(b"template") != Some(b"0")
            {
                if let Some(v) = parse_f32(ent, b"min_pause") { p.enemy_predict_min_pause = v.max(0.0); }
            }
            if class.eq_ignore_ascii_case(b"AI_Ideal_Rule") {
                if let Some(eval_proc) = ent.get(b"evaluation_procedure") {
                    let persona = proc_name_to_persona(eval_proc);
                    if name.eq_ignore_ascii_case(b"R_BaseGetItem") {
                        p.base_get_item_proc = persona;
                    } else if name.eq_ignore_ascii_case(b"R_BaseOrgCtrl") {
                        p.base_org_ctrl_proc = persona;
                    } else if name.eq_ignore_ascii_case(b"R_Fighting_Control") {
                        p.fighting_control_proc = persona;
                    } else if name.eq_ignore_ascii_case(b"R_FightingEvas") {
                        p.fighting_evas_proc = persona;
                    } else if name.eq_ignore_ascii_case(b"R_FightingPros") {
                        p.fighting_pros_proc = persona;
                    } else if name.eq_ignore_ascii_case(b"R_FightingDuel") {
                        p.fighting_duel_proc = persona;
                    } else if name.eq_ignore_ascii_case(b"R_Fighting") {
                        p.fighting_proc = persona;
                    } else if name.eq_ignore_ascii_case(b"R_TakeItem") {
                        p.take_item_proc = persona;
                    }
                }
            } else if class.eq_ignore_ascii_case(b"AI_Ideal_Objective") {
                if name.eq_ignore_ascii_case(b"OB_FindItem") {
                    if let Some(think_proc) = ent.get(b"think_procedure") {
                        p.find_item_think_proc = proc_name_to_persona(think_proc);
                    }
                } else if name.eq_ignore_ascii_case(b"OB_Fighting") {
                    if let Some(v) = ent.get(b"check_procedure") {
                        p.fighting_check_proc = proc_name_to_persona(v);
                    }
                    if let Some(v) = ent.get(b"gettargetsfild_procedure") {
                        p.fighting_targets_proc = proc_name_to_persona(v);
                    }
                    if let Some(v) = ent.get(b"check_child_procedure") {
                        p.fighting_check_child_proc = proc_name_to_persona(v);
                    }
                } else if name.eq_ignore_ascii_case(b"OB_FightingEvas") {
                    if let Some(v) = ent.get(b"gettargetsfild_procedure") {
                        p.fighting_evas_targets_proc = proc_name_to_persona(v);
                    }
                } else if name.eq_ignore_ascii_case(b"OB_FightingPros") {
                    if let Some(v) = ent.get(b"gettargetsfild_procedure") {
                        p.fighting_pros_targets_proc = proc_name_to_persona(v);
                    }
                } else if name.eq_ignore_ascii_case(b"OB_FightingDuel") {
                    if let Some(v) = ent.get(b"gettargetsfild_procedure") {
                        p.fighting_duel_targets_proc = proc_name_to_persona(v);
                    }
                } else if name.eq_ignore_ascii_case(b"OB_Fighting_Control") {
                    if let Some(v) = ent.get(b"think_procedure") {
                        p.fighting_control_think_proc = proc_name_to_persona(v);
                    }
                    if let Some(v) = ent.get(b"event_entry_procedure") {
                        p.fighting_control_event_proc = proc_name_to_persona(v);
                    }
                } else if name.eq_ignore_ascii_case(b"OB_PolishTrace")
                    && ent.get(b"template") != Some(b"0")
                {
                    if let Some(cp) = ent.get(b"check_procedure") {
                        p.polish_check_proc = if cp.eq_ignore_ascii_case(b"Polish1A_Check") {
                            PolishProc::Polish1A
                        } else if cp.eq_ignore_ascii_case(b"Polish1C_Check") {
                            PolishProc::Polish1C
                        } else {
                            PolishProc::Polish1B
                        };
                    }
                    if let Some(q) = parse_f32(ent, b"&PolishQuality") {
                        let slot = ent.get(b"skill")
                            .and_then(|s| s.split(|&b| b == b'_').nth(4))
                            .map(parse_skill_pair_range);
                        match slot {
                            Some((0, 0)) => p.polish_quality[0] = q.clamp(1.0, 8.0),
                            Some((1, 1)) => p.polish_quality[1] = q.clamp(1.0, 8.0),
                            Some((2, 3)) => p.polish_quality[2] = q.clamp(1.0, 8.0),
                            Some((4, 9)) => p.polish_quality[3] = q.clamp(1.0, 8.0),
                            _ => {}
                        }
                    }
                } else if name.eq_ignore_ascii_case(b"EE_OB_Main") {
                    p.has_ee_main = true;
                } else if ent.get(b"template") != Some(b"0")
                    && let Some(cp) = ent.get(b"check_procedure")
                    && let Some(binding) = parse_weapon_fire_binding(name, cp, ent.get(b"skill"))
                {
                    p.weapon_fire_procs.push(binding);
                }
            }
        }
        p
    }

    /// Returns the `OB_PolishTrace` `&PolishQuality` value for skill digit 4 (`0..=9`).
    pub fn polish_quality_for_skill(&self, skill: u8) -> f32 {
        match skill.min(9) {
            0 => self.polish_quality[0],
            1 => self.polish_quality[1],
            2..=3 => self.polish_quality[2],
            _ => self.polish_quality[3],
        }
    }

    /// Resolves the `OB_<WEAPON>_Fire` variant (`0..=3`) for `(weapon_idx, skill)` from
    /// parsed `Data/Scripts/*.map` bindings, falling back to canonical OG tier defaults.
    pub fn weapon_fire_variant(&self, weapon_idx: usize, skill: u8) -> u8 {
        let s = skill.min(9);
        if let Some(b) = self.weapon_fire_procs.iter().rev()
            .find(|b| b.weapon_idx == weapon_idx && b.matches_skill(s))
        {
            return b.variant;
        }
        match weapon_idx {
            0 | 8 => 0,
            1 | 2 | 3 | 4 | 7 => u8::from(s >= 5),
            6 => if s <= 3 { 0 } else if s <= 7 { 1 } else { 2 },
            5 => if s <= 3 { 0 } else if s <= 7 { 2 } else { 3 },
            _ => 0,
        }
    }
}


/// Default bot names from OG `PTR_s_Gregor_10177d18` in `Bin/ShineEng.dll`.
pub const OG_BOT_DEFAULT_NAMES: &[&str] = &["Gregor", "LR300", "Baster", "Ron", "Mario"];

/// Exact OG `BotChooseRandomUnusedName` (`0x10067780`) name selector.
///
/// Samples `floor((rand & 0x7fff) * 3.051851e-5 * (len - 0.15))` and retries up to
/// 4 times when the chosen name matches an active bot name (`strcmp`).
pub fn og_choose_random_unused_bot_name<F>(used_names: &[&str], mut next_rand15: F) -> &'static str
where
    F: FnMut() -> u32,
{
    let len = OG_BOT_DEFAULT_NAMES.len();
    let mut retries = 0u32;
    loop {
        let r = next_rand15() & 0x7fff;
        let raw = (r as f32 * 3.051851e-5 * (len as f32 - 0.15)).floor() as isize;
        let idx = raw.clamp(0, len as isize - 1) as usize;
        let candidate = OG_BOT_DEFAULT_NAMES[idx];
        let in_use = used_names.iter().any(|&name| name == candidate);
        if !in_use || retries > 3 {
            return candidate;
        }
        retries += 1;
    }
}


/// Bot taunt lines parsed from `Data/Scripts/<bot>.ini` (`AICallback_Say_Init` `0x100c3e10` /
/// `AICallback_Say_event_entry` `0x100c42a0` / `AICallback_C_BotSay_Init` `0x100c4530`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BotSayBank {
    pub kic: Vec<String>,
    pub fuckme: Vec<String>,
}

impl BotSayBank {
    /// Parses `KIC "<text>"` and `FUCKME "<text>"` entries from raw CP1251/ASCII bytes.
    pub fn parse_ini(input: &[u8]) -> Self {
        let parse_quoted = |rest: &[u8]| -> Option<String> {
            let trimmed = rest.trim_ascii();
            let stripped = trimmed.strip_prefix(b"\"").and_then(|s| s.strip_suffix(b"\""))?;
            let s = String::from_utf8_lossy(stripped).trim().to_string();
            (!s.is_empty()).then_some(s)
        };
        let mut kic = Vec::new();
        let mut fuckme = Vec::new();
        for raw_line in input.split(|&b| b == b'\n' || b == b'\r') {
            let line = raw_line.trim_ascii();
            if line.len() >= 4
                && line[..3].eq_ignore_ascii_case(b"KIC")
                && line[3].is_ascii_whitespace()
            {
                if let Some(s) = parse_quoted(&line[3..]) {
                    kic.push(s);
                }
            } else if line.len() >= 7
                && line[..6].eq_ignore_ascii_case(b"FUCKME")
                && line[6].is_ascii_whitespace()
            {
                if let Some(s) = parse_quoted(&line[6..]) {
                    fuckme.push(s);
                }
            }
        }
        Self { kic, fuckme }
    }

    fn try_pick_line(
        lines: &[String],
        now: f32,
        last_say_time: &mut f32,
        burst_count: &mut u32,
        rand_unit: f32,
    ) -> Option<String> {
        if lines.is_empty() {
            return None;
        }
        if now >= *last_say_time + 5.0 {
            *burst_count = 0;
        } else if *burst_count >= 3 {
            return None;
        }
        let idx = ((rand_unit.clamp(0.0, 0.9999) * lines.len() as f32) as usize)
            .min(lines.len() - 1);
        if *burst_count == 0 {
            *last_say_time = now;
        }
        *burst_count = burst_count.saturating_add(1);
        Some(lines[idx].clone())
    }

    /// Selects a kill taunt obeying OG `Say_event_entry` (`0x100c42a0`) throttle:
    /// allowed when `now >= last_say_time + 5.0` OR `burst_count < 3`.
    pub fn try_pick_kill_line(
        &self,
        now: f32,
        last_say_time: &mut f32,
        burst_count: &mut u32,
        rand_unit: f32,
    ) -> Option<String> {
        Self::try_pick_line(&self.kic, now, last_say_time, burst_count, rand_unit)
    }

    /// Selects an Easter Egg `"FUCKME"` line obeying the same OG `Say_event_entry` throttle.
    pub fn try_pick_fuckme_line(
        &self,
        now: f32,
        last_say_time: &mut f32,
        burst_count: &mut u32,
        rand_unit: f32,
    ) -> Option<String> {
        Self::try_pick_line(&self.fuckme, now, last_say_time, burst_count, rand_unit)
    }
}

