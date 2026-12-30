//! Portable reimplementation of the 43 ambient / Easter Egg (`EE_*`) AI callbacks
//! from `Bin/ShineEng.dll` (`0x1009fcf0..0x100a4760`, plus helpers `0x100a1930`,
//! `0x100a19b0`, `0x100a1a20`, `0x100a1a50`, `0x100a1b00`, `0x100a3fa0`).
//!
//! Activation gate (`AICallback_EE_Main_Think` `0x100a1c00`):
//!   `sv_GameType` equals `"sex"` (case-insensitive) AND `|Developer - PI| < 0.0001`.

use super::bot_logic::PatrolPoint;

/// `EE_Main_Init` (`0x100a1db0`) `THINK_DELAY` table (`0x1017b9c8`).
pub const EE_MAIN_THINK_DELAY: f32 = 0.2;
/// `EE_R_LOVE_Process` (`0x100a1dd0`) suppression penalty (`0x10159880`).
pub const EE_LOVE_PROCESS_PENALTY: f32 = -40000.0;
/// `EE_Main_Think` (`0x100a1c00`) `Developer` tolerance around `PI` (`0x10156830`).
pub const EE_DEVELOPER_PI_EPSILON: f32 = 0.0001;

/// Exact OG `EE_Main_Think` (`0x100a1c00`) activation gate.
pub fn ee_is_active(sv_game_type: &str, developer: f32) -> bool {
    sv_game_type.eq_ignore_ascii_case("sex")
        && (developer - std::f32::consts::PI).abs() < EE_DEVELOPER_PI_EPSILON
}

/// Extracts uppercase basename of a player model path stripped at `.SMD`
/// (matching `CheckBotPlayerWomanModelAndMarkObjectives` `0x100a1b00` and
/// `AICallback_EE_MAN_Control_CheckChild` `0x1009ff90`).
pub fn ee_model_basename(model_path: &[u8]) -> String {
    let mut s = String::from_utf8_lossy(model_path).to_ascii_uppercase();
    if let Some(pos) = s.find(".SMD") {
        s.truncate(pos);
    }
    let start = s.rfind(['/', '\\']).map_or(0, |i| i + 1);
    s[start..].to_string()
}

/// Exact OG `CheckBotPlayerWomanModelAndMarkObjectives` (`0x100a1b00`) model check
/// against table `0x1017ba38` (`["cat", "robo.smd"]`).
pub fn ee_is_woman_model(model_path: &[u8]) -> bool {
    let base = ee_model_basename(model_path);
    base.eq_ignore_ascii_case("cat") || base.eq_ignore_ascii_case("robo.smd")
}

/// Exact OG `AICallback_EE_MAN_Control_CheckChild` (`0x1009ff90`) LR300 check.
pub fn ee_is_lr300_model(model_path: &[u8]) -> bool {
    ee_model_basename(model_path).eq_ignore_ascii_case("LR300")
}

/// Exact OG `EvalTrigWeightCurve` (`0x100a3fa0`).
pub fn eval_trig_weight_curve(angle: f32) -> f32 {
    let c = angle.cos() - 1.0;
    let s = (angle.sin() + 1.02).max(0.0).sqrt();
    (c * c * 0.1 + s) * 0.7
}

/// Exact OG `EE_R_LOVE_Process` (`0x100a1dd0`) sentence score modifier.
pub fn ee_r_love_process_score_delta(grounded: bool, process_active: bool, category: u8) -> f32 {
    if grounded && process_active && matches!(category, 1 | 2 | 6) {
        EE_LOVE_PROCESS_PENALTY
    } else {
        0.0
    }
}

/// Exact OG `AICallback_EE_WOMAN_Go_GetTargetsFild` (`0x100a2870`) waypoint selection.
pub fn ee_woman_select_target_waypoint(
    graph: &[PatrolPoint],
    self_pos: [f32; 3],
    prev_target: Option<usize>,
) -> Option<usize> {
    if graph.is_empty() {
        return None;
    }
    let has_any_trigger = |pt: &PatrolPoint| {
        pt.has_trigger_hurt || pt.has_teleport || pt.has_jumppad || pt.has_door_trigger
    };
    let dist3 = |a: [f32; 3], b: [f32; 3]| {
        let dx = a[0] - b[0];
        let dy = a[1] - b[1];
        let dz = a[2] - b[2];
        (dx * dx + dy * dy + dz * dz).sqrt()
    };
    let mut best_idx = None;
    let mut best_score = -1.0e6f32;
    for (i, pt) in graph.iter().enumerate() {
        if pt.neighbors.is_empty() || pt.poi_type == 7 || has_any_trigger(pt) {
            continue;
        }
        if pt.neighbors.iter().any(|&nb| graph.get(nb).is_some_and(has_any_trigger)) {
            continue;
        }
        let mut score = (pt.env_point_count as f32) * 4.0;
        if !pt.has_breakaway {
            score += 800.0;
        }
        let dz_term = ((pt.origin[2] - self_pos[2]) * 0.5).clamp(-400.0, 400.0);
        let d_self = (dist3(pt.origin, self_pos) * 0.2).min(500.0);
        score += dz_term + d_self;
        if let Some(prev_i) = prev_target.filter(|&pi| pi < graph.len()) {
            score += (dist3(pt.origin, graph[prev_i].origin) * 0.2).min(500.0);
        }
        if score > best_score {
            best_score = score;
            best_idx = Some(i);
        }
    }
    best_idx
}

/// Queued AI event delivered between bots for the `EE_*` state machines.
/// - `kind == 0x27`: man -> woman (`subtype 0`=accept, `5`=impulse/say)
/// - `kind == 0x28`: woman -> man (`0`=invite, `1`=follow, `2`=play, `3`=deer, `4`=bill, `5`=impulse, `6`=skheta)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeEvent {
    pub target_bot: usize,
    pub source_bot: usize,
    pub kind: u8,
    pub subtype: u8,
    pub weight: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeRole {
    Inactive,
    Woman,
    Man,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWomanPhase {
    Idle,
    Inviting,
    Going,
    Waiting,
    Playing,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWomanPlayAct {
    DrinkingDeer = 0,
    Monika = 1,
    Skheta = 2,
    BackSkheta = 3,
}

impl EeWomanPlayAct {
    fn from_u32(v: u32) -> Self {
        match v {
            0 => Self::DrinkingDeer,
            1 => Self::Monika,
            2 => Self::Skheta,
            _ => Self::BackSkheta,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeManControlState {
    Idle = 0,
    Invited = 1,
    Paired = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeManPlayAct {
    Deer = 0,
    Bill = 1,
    Skheta = 2,
}

/// Per-bot state for the 43 `EE_*` callbacks (`EE_Main`, `EE_WOMAN_*`, `EE_MAN_*`).
#[derive(Clone, Debug)]
pub struct BotEeState {
    pub role: EeRole,
    pub main_next_think: f32,
    pub control_next_think: f32,
    pub process_next_think: f32,
    pub play_next_think: f32,
    pub sub_act_next_think: f32,
    pub woman_cooldown_until: f32,
    pub woman_phase: EeWomanPhase,
    pub woman_partners: [Option<usize>; 2],
    pub woman_target_wp: Option<usize>,
    pub woman_prev_target_wp: Option<usize>,
    pub woman_go_stuck_time: f32,
    pub woman_wait_timeout: f32,
    pub woman_play_timeout: f32,
    pub woman_play_act: EeWomanPlayAct,
    pub woman_sub_act_timeout: f32,
    pub man_state: EeManControlState,
    pub man_invited_at: f32,
    pub man_partner: Option<usize>,
    pub man_last_msg_time: f32,
    pub man_playing: bool,
    pub man_play_act: EeManPlayAct,
    pub man_go_next_think: f32,
    pub man_partner_cluster: Option<usize>,
    // Shared sinusoidal animation storage slots (matching `CIdealObject` slots 0..6)
    pub slot0: i32,
    pub slot1: i32,
    pub slot2: i32,
    pub slot3: i32,
    pub slot4: i32,
    pub slot5: u32,
    pub slot6: i32,
}

impl Default for BotEeState {
    fn default() -> Self {
        Self {
            role: EeRole::Inactive,
            main_next_think: 0.0,
            control_next_think: 0.0,
            process_next_think: 0.0,
            play_next_think: 0.0,
            sub_act_next_think: 0.0,
            woman_cooldown_until: 0.0,
            woman_phase: EeWomanPhase::Idle,
            woman_partners: [None, None],
            woman_target_wp: None,
            woman_prev_target_wp: None,
            woman_go_stuck_time: 0.0,
            woman_wait_timeout: 0.0,
            woman_play_timeout: 0.0,
            woman_play_act: EeWomanPlayAct::DrinkingDeer,
            woman_sub_act_timeout: 0.0,
            man_state: EeManControlState::Idle,
            man_invited_at: 0.0,
            man_partner: None,
            man_last_msg_time: 0.0,
            man_playing: false,
            man_play_act: EeManPlayAct::Deer,
            man_go_next_think: 0.0,
            man_partner_cluster: None,
            slot0: 0,
            slot1: 0,
            slot2: 0,
            slot3: 0,
            slot4: 0,
            slot5: 0,
            slot6: 0,
        }
    }
}

impl BotEeState {
    pub fn is_process_active(&self) -> bool {
        match self.role {
            EeRole::Inactive => false,
            EeRole::Woman => matches!(
                self.woman_phase,
                EeWomanPhase::Inviting
                    | EeWomanPhase::Going
                    | EeWomanPhase::Waiting
                    | EeWomanPhase::Playing
            ),
            EeRole::Man => self.man_state == EeManControlState::Paired,
        }
    }

    pub fn reset_to_inactive(&mut self) {
        *self = Self::default();
    }

    fn reset_slots(&mut self) {
        self.slot0 = 0;
        self.slot1 = 0;
        self.slot2 = 0;
        self.slot3 = 0;
        self.slot4 = 0;
        self.slot5 = 0;
        self.slot6 = 0;
    }
}

/// Snapshot of one bot passed into `step_ee_bot`.
#[derive(Clone, Copy, Debug)]
pub struct EeActorSnapshot {
    pub feet: [f32; 3],
    pub yaw: f32,
    pub alive: bool,
    pub on_ground: bool,
    pub current_wp: Option<usize>,
    pub current_cluster: Option<usize>,
    pub hull_radius: f32,
    pub hull_min_z: f32,
}

/// Per-tick side-effect directives returned by `step_ee_bot`.
#[derive(Clone, Debug, Default)]
pub struct EeBotOutput {
    pub active: bool,
    pub suppress_combat: bool,
    pub grant_full_weapons: bool,
    pub nav_target: Option<[f32; 3]>,
    pub nav_repath: bool,
    pub hold_position: bool,
    pub aim_target: Option<[f32; 3]>,
    pub disallow_jump: bool,
    pub no_knockback: bool,
    pub hull_radius_override: Option<f32>,
    pub hull_min_z_offset: f32,
    pub velocity_pull: Option<([f32; 3], f32, bool)>,
    pub force_weapon_slot: Option<usize>,
    /// True when OG writes `ps->stats[2] = 13` (`ammo_cells`, `handsIndex == 0`),
    /// hiding the third-person held weapon while falling back to pistol arms.
    pub hide_held_weapon: bool,
    /// Target bot indices hit by OG `ApplyBotImpulseDamageAtPosition` (`radius = 8.0`,
    /// `ignore = self`, `points > 5.0`).
    pub impulse_pain_targets: Vec<usize>,
    pub clear_pain_debounce: bool,
    /// True when OG sets `bot->aiDistanceLimit = 511` (`EE_WOMAN_Wait` / `DrinkingDeer` /
    /// `Monika` / `Skheta` / `BackSkheta`), lowering client pain throttle from `0.5s` to `0.3s`.
    pub fast_pain_sound: bool,
    pub trigger_gibs: bool,
    pub trigger_fuckme_chat: bool,
    pub outgoing_events: Vec<EeEvent>,
}

impl EeBotOutput {
    /// True when the EE state machine actively controls movement or aim this tick.
    /// Unpaired men and cooling-down women return `false` so they keep roaming
    /// normally without combat (matching OG `MarkBotCombatObjectivesInactive`).
    pub fn controls_movement_or_aim(&self) -> bool {
        self.hold_position || self.nav_target.is_some() || self.aim_target.is_some()
    }
}

fn dist_within(a: [f32; 3], b: [f32; 3], limit: f32) -> bool {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx.abs() <= limit
        && dy.abs() <= limit
        && dz.abs() <= limit
        && dx * dx + dy * dy + dz * dz <= limit * limit
}

/// Exact OG `ApplyBotImpulseDamageAtPosition` (`0x100a1a50`) -> `ApplyRadiusDamageToEntities`
/// (`radius = 8.0`, `ignore = attacker_idx`) filtered by `ApplyEntityDamageAndKnockback`'s
/// `damage > 5.0` pain feedback gate.
fn collect_ee_impulse_pain_targets(
    attacker_idx: usize,
    point: [f32; 3],
    damage: f32,
    snapshots: &[EeActorSnapshot],
    out_targets: &mut Vec<usize>,
) {
    const RADIUS: f32 = 8.0;
    const RADIUS_SQ: f32 = RADIUS * RADIUS;
    if damage <= 5.0 {
        return;
    }
    for (i, snap) in snapshots.iter().enumerate() {
        if i == attacker_idx || !snap.alive {
            continue;
        }
        let r = snap.hull_radius.clamp(4.0, 16.0);
        let min_x = snap.feet[0] - r;
        let max_x = snap.feet[0] + r;
        let min_y = snap.feet[1] - r;
        let max_y = snap.feet[1] + r;
        let min_z = snap.feet[2] + snap.hull_min_z.clamp(-32.0, 32.0);
        let max_z = snap.feet[2] + 64.0;
        let dx = if point[0] < min_x {
            min_x - point[0]
        } else if point[0] > max_x {
            point[0] - max_x
        } else {
            0.0
        };
        let dy = if point[1] < min_y {
            min_y - point[1]
        } else if point[1] > max_y {
            point[1] - max_y
        } else {
            0.0
        };
        let dz = if point[2] < min_z {
            min_z - point[2]
        } else if point[2] > max_z {
            point[2] - max_z
        } else {
            0.0
        };
        let dist_sq = dx * dx + dy * dy + dz * dz;
        if dist_sq < RADIUS_SQ {
            let points = (RADIUS_SQ - dist_sq) / RADIUS_SQ * damage;
            if points > 5.0 && !out_targets.contains(&i) {
                out_targets.push(i);
            }
        }
    }
}

fn update_oscillator_man(
    state: &mut BotEeState,
    now: f32,
    amp_target: i32,
    rand01: &mut dyn FnMut() -> f32,
) {
    if state.slot1 < amp_target {
        state.slot1 = (state.slot1 as f32 + rand01() * 18.0 - 6.0) as i32;
    } else {
        state.slot1 = (state.slot1 as f32 - rand01() * 18.0 + 6.0) as i32;
    }
    let target = (now * 6.0 + (state.slot2 as f32) * 0.02).sin() * (state.slot1 as f32);
    let mut current = state.slot0 as f32;
    if current > target {
        current -= (current - target) * 0.3 + 18.0;
        if current < target {
            current = target;
        }
    } else {
        current += (target - current) * 0.3 + 18.0;
        if current > target {
            current = target;
        }
    }
    state.slot0 = current as i32;
    if state.slot2 < 0 {
        state.slot2 = (state.slot2 as f32 + rand01() * 28.0 - 12.0) as i32;
    } else {
        state.slot2 = (state.slot2 as f32 - rand01() * 28.0 + 12.0) as i32;
    }
    if (state.slot4 as f32) * 0.1 < now {
        state.slot4 = ((now + rand01() * 7.0 + 2.0) * 10.0) as i32;
        state.slot3 = ((rand01() * 6.0 + 2.0) * 10.0) as i32;
    }
}

fn update_oscillator_woman_sine(
    state: &mut BotEeState,
    now: f32,
    amp_target: i32,
    freq: f32,
    rand01: &mut dyn FnMut() -> f32,
) {
    if state.slot1 < amp_target {
        state.slot1 = (state.slot1 as f32 + rand01() * 8.0 - 2.0) as i32;
    } else {
        state.slot1 = (state.slot1 as f32 - rand01() * 8.0 + 2.0) as i32;
    }
    let target = (now * freq + (state.slot2 as f32) * 0.02).sin() * (state.slot1 as f32);
    let mut current = state.slot0 as f32;
    if current > target {
        current -= (current - target) * 0.25 + 15.0;
        if current < target {
            current = target;
        }
    } else {
        current += (target - current) * 0.25 + 15.0;
        if current > target {
            current = target;
        }
    }
    state.slot0 = current as i32;
    if state.slot2 < 0 {
        state.slot2 = (state.slot2 as f32 + rand01() * 28.0 - 12.0) as i32;
    } else {
        state.slot2 = (state.slot2 as f32 - rand01() * 28.0 + 12.0) as i32;
    }
}

fn update_oscillator_woman_skheta(
    state: &mut BotEeState,
    now: f32,
    rand01: &mut dyn FnMut() -> f32,
) -> f32 {
    let mut amp = (state.slot1 as f32) * 0.1;
    if amp < 25.0 {
        amp += rand01() * 4.0 - 1.2;
    } else {
        amp -= rand01() * 4.0 - 1.2;
    }
    state.slot1 = (amp * 10.0) as i32;
    let target = eval_trig_weight_curve(now * 9.0 + (state.slot2 as f32) * 0.02) * amp;
    let mut current = state.slot0 as f32;
    if current > target {
        current -= (current - target) * 0.25 + 8.0;
        if current < target {
            current = target;
        }
    } else {
        current += (target - current) * 0.25 + 8.0;
        if current > target {
            current = target;
        }
    }
    state.slot0 = current as i32;
    if state.slot2 < 0 {
        state.slot2 = (state.slot2 as f32 + rand01() * 7.0 - 3.0) as i32;
    } else {
        state.slot2 = (state.slot2 as f32 - rand01() * 7.0 + 3.0) as i32;
    }
    if rand01() > 0.93 && (state.slot6 as f32) * 0.1 < now {
        state.slot6 = ((now + 2.5) * 10.0) as i32;
        state.slot5 = u32::from(state.slot5 == 0);
    }
    target
}

/// Steps one bot's `EE_*` state machine for the current simulation tick.
#[allow(clippy::too_many_arguments)]
pub fn step_ee_bot(
    bot_idx: usize,
    model_path: &[u8],
    has_ee_main: bool,
    active: bool,
    now: f32,
    state: &mut BotEeState,
    snapshots: &[EeActorSnapshot],
    graph: &[PatrolPoint],
    incoming: &[EeEvent],
    rand01: &mut dyn FnMut() -> f32,
) -> EeBotOutput {
    let mut out = EeBotOutput::default();
    if !has_ee_main {
        if state.role != EeRole::Inactive {
            state.reset_to_inactive();
        }
        return out;
    }

    // `AICallback_EE_Main_Think` (`0x100a1c00`) runs every `0.2s` (`THINK_DELAY`).
    if now >= state.main_next_think {
        state.main_next_think = now + EE_MAIN_THINK_DELAY;
        if !active {
            if state.role != EeRole::Inactive {
                state.reset_to_inactive();
            }
            return out;
        }
        let target_role = if ee_is_woman_model(model_path) {
            EeRole::Woman
        } else {
            EeRole::Man
        };
        if state.role != target_role {
            state.reset_to_inactive();
            state.role = target_role;
            state.main_next_think = now + EE_MAIN_THINK_DELAY;
        }
        out.grant_full_weapons = true;
    }

    if !active || state.role == EeRole::Inactive {
        return out;
    }

    let me = snapshots[bot_idx];
    out.active = true;
    out.suppress_combat = true;

    if !me.alive {
        // Exit current process cleanly on bot death.
        match state.role {
            EeRole::Woman => {
                state.woman_phase = EeWomanPhase::Idle;
                state.woman_partners = [None, None];
                state.woman_cooldown_until = now + 20.0;
                state.reset_slots();
            }
            EeRole::Man => {
                state.man_state = EeManControlState::Idle;
                state.man_partner = None;
                state.man_playing = false;
                state.reset_slots();
            }
            EeRole::Inactive => {}
        }
        return out;
    }

    match state.role {
        EeRole::Woman => step_ee_woman(bot_idx, now, state, snapshots, graph, incoming, rand01, &mut out),
        EeRole::Man => step_ee_man(bot_idx, model_path, now, state, snapshots, incoming, rand01, &mut out),
        EeRole::Inactive => {}
    }

    out
}

#[allow(clippy::too_many_arguments)]
fn step_ee_woman(
    bot_idx: usize,
    now: f32,
    state: &mut BotEeState,
    snapshots: &[EeActorSnapshot],
    graph: &[PatrolPoint],
    incoming: &[EeEvent],
    rand01: &mut dyn FnMut() -> f32,
    out: &mut EeBotOutput,
) {
    let me = snapshots[bot_idx];

    // Process incoming events (`EE_WOMAN_Process_EventEntry` `0x100a23d0` + `Say_event_entry` `0x100c42a0`).
    for ev in incoming {
        if ev.kind != 0x27 {
            continue;
        }
        match ev.subtype {
            0 if state.woman_phase == EeWomanPhase::Inviting => {
                if state.woman_partners[0].is_none() && ev.source_bot != bot_idx {
                    state.woman_partners[0] = Some(ev.source_bot);
                } else if state.woman_partners[1].is_none()
                    && ev.source_bot != bot_idx
                    && state.woman_partners[0] != Some(ev.source_bot)
                {
                    state.woman_partners[1] = Some(ev.source_bot);
                }
            }
            5 => {
                // Exact OG `Say_event_entry` (`0x100c42a0`) + `SelectValueWithRandomProbability`
                // (`0x100c3e60`): `rand() > 0.9` (10% chance) picks `"FUCKME"`.
                if rand01() > 0.9 {
                    out.trigger_fuckme_chat = true;
                }
                let partner_pos = state.woman_partners[0]
                    .and_then(|p| snapshots.get(p))
                    .map_or(me.feet, |s| s.feet);
                if dist_within(me.feet, partner_pos, 80.0) {
                    // Exact OG `EE_WOMAN_Process_EventEntry` (`0x100a23d0`):
                    // `ApplyBotImpulseDamageAtPosition` projects `front` (`0.2 * weight`) and
                    // `back` (`weight`) from the woman with `ignore = self`, hitting the partner.
                    let yaw_rad = me.yaw.to_radians();
                    let fwd = [yaw_rad.cos(), yaw_rad.sin()];
                    let offset = me.hull_radius.clamp(4.0, 16.0) * 2.0 + 8.0;
                    let front = [
                        me.feet[0] + fwd[0] * offset,
                        me.feet[1] + fwd[1] * offset,
                        me.feet[2] + 32.0,
                    ];
                    let back = [
                        me.feet[0] - fwd[0] * offset,
                        me.feet[1] - fwd[1] * offset,
                        me.feet[2] + 32.0,
                    ];
                    collect_ee_impulse_pain_targets(
                        bot_idx,
                        front,
                        ev.weight * 0.2,
                        snapshots,
                        &mut out.impulse_pain_targets,
                    );
                    collect_ee_impulse_pain_targets(
                        bot_idx,
                        back,
                        ev.weight,
                        snapshots,
                        &mut out.impulse_pain_targets,
                    );
                    state.slot0 = -30;
                }
            }
            _ => {}
        }
    }

    // `EE_WOMAN_Control_Think` (`0x100a1e20`).
    if state.woman_phase == EeWomanPhase::Idle && now >= state.woman_cooldown_until {
        state.woman_phase = EeWomanPhase::Inviting;
        state.woman_partners = [None, None];
        state.woman_target_wp = None;
        state.woman_go_stuck_time = 0.0;
        state.process_next_think = now;
        state.control_next_think = now + 5.0;
    }

    // `EE_WOMAN_Process_Think` (`0x100a1fa0`, `1.3s` cadence).
    if now >= state.process_next_think {
        state.process_next_think = now + 1.3;
        match state.woman_phase {
            EeWomanPhase::Inviting => {
                // If we already broadcast on an earlier tick, evaluate acceptances now.
                if state.woman_partners[0].is_some() || state.woman_partners[1].is_some() {
                    for &p in state.woman_partners.iter().flatten() {
                        out.outgoing_events.push(EeEvent {
                            target_bot: p,
                            source_bot: bot_idx,
                            kind: 0x28,
                            subtype: 1,
                            weight: 1.0,
                        });
                    }
                    state.woman_prev_target_wp = state.woman_target_wp;
                    state.woman_target_wp = ee_woman_select_target_waypoint(graph, me.feet, state.woman_prev_target_wp);
                    state.woman_go_stuck_time = 0.0;
                    state.woman_phase = EeWomanPhase::Going;
                } else if state.control_next_think <= now + 3.8 {
                    // No man responded after invite window -> `WOMANPROCESS_END_NO_MAN` (`5`).
                    state.woman_phase = EeWomanPhase::Done;
                } else {
                    // State 0: broadcast `(0x28, 0)` invite to all other bots.
                    for (other_idx, other) in snapshots.iter().enumerate() {
                        if other_idx != bot_idx && other.alive {
                            out.outgoing_events.push(EeEvent {
                                target_bot: other_idx,
                                source_bot: bot_idx,
                                kind: 0x28,
                                subtype: 0,
                                weight: 1.0,
                            });
                        }
                    }
                }
            }
            EeWomanPhase::Going | EeWomanPhase::Waiting => {
                for &p in state.woman_partners.iter().flatten() {
                    out.outgoing_events.push(EeEvent {
                        target_bot: p,
                        source_bot: bot_idx,
                        kind: 0x28,
                        subtype: 1,
                        weight: 1.0,
                    });
                }
            }
            EeWomanPhase::Playing => {
                if let Some(p1) = state.woman_partners[0] {
                    out.outgoing_events.push(EeEvent {
                        target_bot: p1,
                        source_bot: bot_idx,
                        kind: 0x28,
                        subtype: 1,
                        weight: 1.0,
                    });
                }
                if let Some(p2) = state.woman_partners[1] {
                    out.outgoing_events.push(EeEvent {
                        target_bot: p2,
                        source_bot: bot_idx,
                        kind: 0x28,
                        subtype: 2,
                        weight: 1.0,
                    });
                }
            }
            EeWomanPhase::Done => {
                state.woman_phase = EeWomanPhase::Idle;
                state.woman_partners = [None, None];
                state.woman_cooldown_until = now + 20.0;
                state.hull_reset_hint();
                out.hull_radius_override = Some(5.0);
                out.hull_min_z_offset = 0.0;
            }
            EeWomanPhase::Idle => {}
        }
    }

    match state.woman_phase {
        EeWomanPhase::Going => {
            out.hull_radius_override = Some(5.0);
            out.hull_min_z_offset = 0.0;
            if let Some(wp_idx) = state.woman_target_wp.filter(|&i| i < graph.len()) {
                let wp_origin = graph[wp_idx].origin;
                let eye_feet = [me.feet[0], me.feet[1], me.feet[2] + 30.0];
                if me.current_wp == Some(wp_idx)
                    || dist_within(me.feet, wp_origin, 48.0)
                    || dist_within(eye_feet, wp_origin, 48.0)
                {
                    state.woman_phase = EeWomanPhase::Waiting;
                    state.woman_wait_timeout = now + 20.0;
                    state.woman_go_stuck_time = 0.0;
                    out.hold_position = true;
                } else {
                    out.nav_target = Some(wp_origin);
                }
            } else {
                state.woman_phase = EeWomanPhase::Waiting;
                state.woman_wait_timeout = now + 20.0;
                state.woman_go_stuck_time = 0.0;
                out.hold_position = true;
            }
        }
        EeWomanPhase::Waiting => {
            out.hull_radius_override = Some(5.0);
            out.hull_min_z_offset = 0.0;
            out.hold_position = true;
            out.fast_pain_sound = true;
            if now >= state.woman_wait_timeout {
                state.woman_phase = EeWomanPhase::Playing;
                state.woman_play_timeout = now + 60.0 + rand01() * 40.0;
                state.woman_play_act = EeWomanPlayAct::from_u32(((rand01() * 4.0) as u32).min(3));
                state.woman_sub_act_timeout = now + 18.0 + rand01() * 15.0;
                state.play_next_think = now;
                state.sub_act_next_think = now;
                state.reset_slots();
                return;
            }
            let all_arrived = state.woman_partners.iter().flatten().all(|&p| {
                let Some(ps) = snapshots.get(p) else { return true };
                if !ps.alive {
                    return true;
                }
                (me.current_wp.is_some() && ps.current_wp == me.current_wp)
                    || dist_within(me.feet, ps.feet, 64.0)
            });
            if all_arrived {
                state.woman_phase = EeWomanPhase::Playing;
                state.woman_play_timeout = now + 60.0 + rand01() * 40.0;
                state.woman_play_act = EeWomanPlayAct::from_u32(((rand01() * 4.0) as u32).min(3));
                state.woman_sub_act_timeout = now + 18.0 + rand01() * 15.0;
                state.play_next_think = now;
                state.sub_act_next_think = now;
                state.reset_slots();
            }
        }
        EeWomanPhase::Playing => {
            out.hold_position = true;
            out.disallow_jump = true;
            out.no_knockback = true;
            out.fast_pain_sound = true;
            if now >= state.woman_play_timeout {
                state.woman_phase = EeWomanPhase::Done;
                return;
            }
            if now >= state.woman_sub_act_timeout {
                state.woman_play_act = EeWomanPlayAct::from_u32(((rand01() * 4.0) as u32).min(3));
                state.woman_sub_act_timeout = now + 18.0 + rand01() * 15.0;
                state.reset_slots();
            }
            // `EE_WOMAN_Play_Think` (`0x100a2f50`): every `0.5s`, send `(0x28, 2)`.
            if now >= state.play_next_think {
                state.play_next_think = now + 0.5;
                for &p in state.woman_partners.iter().flatten() {
                    out.outgoing_events.push(EeEvent {
                        target_bot: p,
                        source_bot: bot_idx,
                        kind: 0x28,
                        subtype: 2,
                        weight: 1.0,
                    });
                }
            }
            let p1_snap = state.woman_partners[0].and_then(|p| snapshots.get(p)).copied();
            match state.woman_play_act {
                EeWomanPlayAct::DrinkingDeer => {
                    out.hull_radius_override = Some(4.0);
                    out.hull_min_z_offset = 0.0;
                    if let Some(p1) = p1_snap.filter(|p| dist_within(me.feet, p.feet, 256.0)) {
                        let dx = p1.feet[0] - me.feet[0];
                        let dy = p1.feet[1] - me.feet[1];
                        out.aim_target = Some([
                            me.feet[0] - dx * 8.0,
                            me.feet[1] - dy * 8.0,
                            me.feet[2] - 130.0 + state.slot0 as f32,
                        ]);
                    }
                    if now >= state.sub_act_next_think {
                        state.sub_act_next_think = now + 0.1;
                        if let Some(p1) = state.woman_partners[0] {
                            out.outgoing_events.push(EeEvent {
                                target_bot: p1, source_bot: bot_idx, kind: 0x28, subtype: 3, weight: 1.0,
                            });
                        }
                        if let Some(p2) = state.woman_partners[1] {
                            out.outgoing_events.push(EeEvent {
                                target_bot: p2, source_bot: bot_idx, kind: 0x28, subtype: 4, weight: 1.0,
                            });
                        }
                        update_oscillator_woman_sine(state, now, 70, 5.0, rand01);
                        if (state.slot4 as f32) * 0.1 < now {
                            state.slot4 = ((now + rand01() * 7.0 + 2.0) * 10.0) as i32;
                            state.slot3 = ((rand01() * 12.0 + 4.0) * 10.0) as i32;
                        }
                        let freq = (state.slot3 as f32) * 0.1;
                        if (now * freq).sin() > 0.7 && let Some(p1) = state.woman_partners[0] {
                            out.outgoing_events.push(EeEvent {
                                target_bot: p1,
                                source_bot: bot_idx,
                                kind: 0x28,
                                subtype: 5,
                                weight: 20.0 + rand01() * 100.0,
                            });
                        }
                        out.clear_pain_debounce = true;
                    }
                }
                EeWomanPlayAct::Monika => {
                    out.hull_radius_override = Some(13.0);
                    if let Some(p1) = p1_snap.filter(|p| dist_within(me.feet, p.feet, 256.0)) {
                        let dx = p1.feet[0] - me.feet[0];
                        let dy = p1.feet[1] - me.feet[1];
                        out.aim_target = Some([
                            me.feet[0] + dx - dy * 0.35,
                            me.feet[1] + dy + dx * 0.35,
                            me.feet[2] - 35.0 + state.slot0 as f32,
                        ]);
                    }
                    if now >= state.sub_act_next_think {
                        state.sub_act_next_think = now + 0.1;
                        for &p in state.woman_partners.iter().flatten() {
                            out.outgoing_events.push(EeEvent {
                                target_bot: p, source_bot: bot_idx, kind: 0x28, subtype: 4, weight: 1.0,
                            });
                        }
                        update_oscillator_woman_sine(state, now, 55, 10.0, rand01);
                    }
                }
                EeWomanPlayAct::Skheta => {
                    out.hull_radius_override = Some(5.0);
                    out.hide_held_weapon = true;
                    if let Some(p1) = p1_snap.filter(|p| dist_within(me.feet, p.feet, 256.0)) {
                        let dx = p1.feet[0] - me.feet[0];
                        let dy = p1.feet[1] - me.feet[1];
                        let (ax, ay) = if state.slot5 == 0 {
                            (dx + dy * 0.1, dy - dx * 0.1)
                        } else {
                            (dx - dy * 0.5, dy + dx * 0.5)
                        };
                        out.aim_target = Some([
                            me.feet[0] + ax,
                            me.feet[1] + ay,
                            me.feet[2] + 50.0 - state.slot0 as f32,
                        ]);
                        if dist_within(me.feet, p1.feet, 55.0)
                            && dx.abs() <= 20.0
                            && dy.abs() <= 20.0
                            && dx * dx + dy * dy <= 400.0
                        {
                            let h = ((state.slot0 + 20) as f32 * 0.4).clamp(4.0, 20.0) as i32;
                            out.hull_min_z_offset = -(h as f32);
                        }
                    }
                    if now >= state.sub_act_next_think {
                        state.sub_act_next_think = now + 0.1;
                        for &p in state.woman_partners.iter().flatten() {
                            out.outgoing_events.push(EeEvent {
                                target_bot: p, source_bot: bot_idx, kind: 0x28, subtype: 6, weight: 1.0,
                            });
                        }
                        let target_z = update_oscillator_woman_skheta(state, now, rand01);
                        if target_z < 6.0 && let Some(p1) = state.woman_partners[0] {
                            out.outgoing_events.push(EeEvent {
                                target_bot: p1,
                                source_bot: bot_idx,
                                kind: 0x28,
                                subtype: 5,
                                weight: 20.0 + rand01() * 100.0,
                            });
                        }
                    }
                }
                EeWomanPlayAct::BackSkheta => {
                    out.hull_radius_override = Some(4.0);
                    out.hide_held_weapon = true;
                    if let Some(p1) = p1_snap.filter(|p| dist_within(me.feet, p.feet, 256.0)) {
                        let dx = me.feet[0] - p1.feet[0];
                        let dy = me.feet[1] - p1.feet[1];
                        out.aim_target = Some([
                            me.feet[0] + dx + dy * 0.1,
                            me.feet[1] + dy - dx * 0.1,
                            me.feet[2] + 55.0 + state.slot0 as f32,
                        ]);
                        if dist_within(me.feet, p1.feet, 55.0)
                            && dx.abs() <= 20.0
                            && dy.abs() <= 20.0
                            && dx * dx + dy * dy <= 400.0
                        {
                            let h = ((state.slot0 + 18) as f32 * 0.2).clamp(4.0, 20.0) as i32;
                            out.hull_min_z_offset = -(h as f32);
                        }
                    }
                    if now >= state.sub_act_next_think {
                        state.sub_act_next_think = now + 0.1;
                        for &p in state.woman_partners.iter().flatten() {
                            out.outgoing_events.push(EeEvent {
                                target_bot: p, source_bot: bot_idx, kind: 0x28, subtype: 6, weight: 1.0,
                            });
                        }
                        let target_z = update_oscillator_woman_skheta(state, now, rand01);
                        if target_z < 6.0 && let Some(p1) = state.woman_partners[0] {
                            out.outgoing_events.push(EeEvent {
                                target_bot: p1,
                                source_bot: bot_idx,
                                kind: 0x28,
                                subtype: 5,
                                weight: 20.0 + rand01() * 100.0,
                            });
                        }
                    }
                }
            }
        }
        EeWomanPhase::Idle | EeWomanPhase::Inviting | EeWomanPhase::Done => {}
    }
}

impl BotEeState {
    fn hull_reset_hint(&mut self) {
        self.reset_slots();
    }
}

#[allow(clippy::too_many_arguments)]
fn step_ee_man(
    bot_idx: usize,
    model_path: &[u8],
    now: f32,
    state: &mut BotEeState,
    snapshots: &[EeActorSnapshot],
    incoming: &[EeEvent],
    rand01: &mut dyn FnMut() -> f32,
    out: &mut EeBotOutput,
) {
    let me = snapshots[bot_idx];

    for ev in incoming {
        if ev.kind == 0x27 && ev.subtype == 5 && rand01() > 0.9 {
            out.trigger_fuckme_chat = true;
            continue;
        }
        if ev.kind != 0x28 {
            continue;
        }
        match ev.subtype {
            0 if state.man_state == EeManControlState::Idle => {
                state.man_state = EeManControlState::Invited;
                state.man_invited_at = now;
                out.outgoing_events.push(EeEvent {
                    target_bot: ev.source_bot,
                    source_bot: bot_idx,
                    kind: 0x27,
                    subtype: 0,
                    weight: 1.0,
                });
            }
            1 => {
                if matches!(state.man_state, EeManControlState::Idle | EeManControlState::Invited) {
                    state.man_state = EeManControlState::Paired;
                    state.man_partner = Some(ev.source_bot);
                    state.man_last_msg_time = now + 1.0;
                    state.man_playing = false;
                    state.man_play_act = EeManPlayAct::Deer;
                    state.man_partner_cluster = None;
                    state.reset_slots();
                    out.outgoing_events.push(EeEvent {
                        target_bot: ev.source_bot,
                        source_bot: bot_idx,
                        kind: 0x27,
                        subtype: 0,
                        weight: 1.0,
                    });
                } else if state.man_partner == Some(ev.source_bot) {
                    state.man_last_msg_time = now;
                    if !state.man_playing {
                        state.man_playing = false;
                    }
                }
            }
            2 if state.man_state == EeManControlState::Paired && state.man_partner == Some(ev.source_bot) => {
                state.man_last_msg_time = now;
                if let Some(ps) = snapshots.get(ev.source_bot)
                    && dist_within(me.feet, ps.feet, 160.0)
                {
                    state.man_playing = true;
                }
            }
            3 if state.man_state == EeManControlState::Paired && state.man_partner == Some(ev.source_bot) => {
                state.man_last_msg_time = now;
                state.man_play_act = EeManPlayAct::Deer;
            }
            4 if state.man_state == EeManControlState::Paired && state.man_partner == Some(ev.source_bot) => {
                state.man_last_msg_time = now;
                state.man_play_act = EeManPlayAct::Bill;
            }
            5 if state.man_state == EeManControlState::Paired && state.man_partner == Some(ev.source_bot) => {
                state.man_last_msg_time = now;
                if let Some(ps) = snapshots.get(ev.source_bot)
                    && dist_within(me.feet, ps.feet, 80.0)
                {
                    let yaw_rad = me.yaw.to_radians();
                    let fwd = [yaw_rad.cos(), yaw_rad.sin()];
                    let offset = me.hull_radius.clamp(4.0, 16.0) * 2.0 + 4.0;
                    let point = [
                        me.feet[0] + fwd[0] * offset,
                        me.feet[1] + fwd[1] * offset,
                        me.feet[2] + 32.0,
                    ];
                    collect_ee_impulse_pain_targets(
                        bot_idx,
                        point,
                        ev.weight,
                        snapshots,
                        &mut out.impulse_pain_targets,
                    );
                    if state.man_play_act == EeManPlayAct::Deer {
                        state.slot0 = 120;
                    }
                }
            }
            6 if state.man_state == EeManControlState::Paired && state.man_partner == Some(ev.source_bot) => {
                state.man_last_msg_time = now;
                state.man_play_act = EeManPlayAct::Skheta;
            }
            _ => {}
        }
    }

    // `EE_MAN_Control_Think` (`0x1009fcf0`): invited state expires after `5.0s`.
    if state.man_state == EeManControlState::Invited && now > state.man_invited_at + 5.0 {
        state.man_state = EeManControlState::Idle;
    }

    if state.man_state != EeManControlState::Paired {
        return;
    }

    // `EE_MAN_Process_Check` (`0x100a03e0`).
    let Some(partner_idx) = state.man_partner else {
        state.man_state = EeManControlState::Idle;
        return;
    };
    let Some(partner) = snapshots.get(partner_idx).copied() else {
        state.man_state = EeManControlState::Idle;
        state.man_partner = None;
        return;
    };
    if !partner.alive {
        state.man_state = EeManControlState::Idle;
        state.man_partner = None;
        state.man_playing = false;
        return;
    }
    if state.man_last_msg_time < now - 2.0 {
        let was_playing = state.man_playing;
        state.man_state = EeManControlState::Idle;
        state.man_partner = None;
        state.man_playing = false;
        state.reset_slots();
        // `EE_MAN_Control_CheckChild` (`0x1009ff90`): exit code 6 (`MANPROCESS_END_ORGASM`).
        if was_playing && ee_is_lr300_model(model_path) {
            out.trigger_gibs = true;
        }
        return;
    }

    if !state.man_playing {
        // `EE_MAN_Go_*` (`0x100a0560..0x100a0680`).
        if now >= state.man_go_next_think {
            state.man_go_next_think = now + 1.0;
            if partner.current_cluster != state.man_partner_cluster {
                state.man_partner_cluster = partner.current_cluster;
                out.nav_repath = true;
            }
        }
        out.nav_target = Some(partner.feet);
        return;
    }

    // `EE_MAN_Play_*` (`0x100a06d0..0x100a14a0`).
    out.hold_position = true;
    out.disallow_jump = true;
    out.no_knockback = true;
    match state.man_play_act {
        EeManPlayAct::Deer => {
            out.hull_radius_override = Some(4.0);
            out.hull_min_z_offset = 0.0;
            out.aim_target = Some([partner.feet[0], partner.feet[1], me.feet[2] + 100.0 + state.slot0 as f32]);
            if now >= state.sub_act_next_think {
                state.sub_act_next_think = now + 0.1;
                out.velocity_pull = Some((partner.feet, 200.0, false));
                update_oscillator_man(state, now, 50, rand01);
                let freq = (state.slot3 as f32) * 0.1;
                if (now * freq).sin() > 0.8 {
                    out.outgoing_events.push(EeEvent {
                        target_bot: partner_idx,
                        source_bot: bot_idx,
                        kind: 0x27,
                        subtype: 5,
                        weight: 20.0 + rand01() * 100.0,
                    });
                }
            }
        }
        EeManPlayAct::Bill => {
            out.hull_radius_override = Some(14.0);
            out.aim_target = Some([partner.feet[0], partner.feet[1], me.feet[2] + 145.0 + state.slot0 as f32]);
            if now >= state.sub_act_next_think {
                state.sub_act_next_think = now + 0.1;
                out.velocity_pull = Some((partner.feet, 200.0, false));
                update_oscillator_man(state, now, 45, rand01);
                let freq = (state.slot3 as f32) * 0.1;
                if (now * freq).sin() > 0.8 {
                    out.outgoing_events.push(EeEvent {
                        target_bot: partner_idx,
                        source_bot: bot_idx,
                        kind: 0x27,
                        subtype: 5,
                        weight: 2.0 + rand01() * 80.0,
                    });
                }
            }
        }
        EeManPlayAct::Skheta => {
            out.hull_radius_override = Some(4.0);
            out.hull_min_z_offset = 0.0;
            out.force_weapon_slot = Some(3);
            out.aim_target = Some([partner.feet[0], partner.feet[1], me.feet[2] + 145.0 + state.slot0 as f32]);
            if now >= state.sub_act_next_think {
                state.sub_act_next_think = now + 0.1;
                out.velocity_pull = Some((partner.feet, 160.0, true));
                update_oscillator_man(state, now, 45, rand01);
                let freq = (state.slot3 as f32) * 0.1;
                if (now * freq).sin() > 0.8 {
                    out.outgoing_events.push(EeEvent {
                        target_bot: partner_idx,
                        source_bot: bot_idx,
                        kind: 0x27,
                        subtype: 5,
                        weight: 2.0 + rand01() * 80.0,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ee_activation_gate_matches_shineeng() {
        assert!(ee_is_active("sex", std::f32::consts::PI));
        assert!(ee_is_active("SEX", 3.14159));
        assert!(!ee_is_active("DM", std::f32::consts::PI));
        assert!(!ee_is_active("sex", 0.0));
        assert!(!ee_is_active("sex", 3.141));
    }

    #[test]
    fn ee_model_classification_matches_shineeng() {
        assert!(ee_is_woman_model(b"cat"));
        assert!(ee_is_woman_model(b"models/players/cat.smd"));
        assert!(ee_is_woman_model(b"CAT.SMD"));
        // Exact OG quirk (`0x100a1b00`): `.SMD` is stripped before comparing against `"robo.smd"`.
        assert!(!ee_is_woman_model(b"robo.smd"));
        assert!(!ee_is_woman_model(b"Baster"));
        assert!(!ee_is_woman_model(b"models/players/LR300.smd"));
        assert!(ee_is_lr300_model(b"models/players/LR300.smd"));
        assert!(ee_is_lr300_model(b"lr300"));
        assert!(!ee_is_lr300_model(b"cat"));
    }

    #[test]
    fn eval_trig_weight_curve_matches_formula() {
        // At angle = 0: ((1 - 1)^2 * 0.1 + sqrt(1.02)) * 0.7
        let v0 = eval_trig_weight_curve(0.0);
        assert!((v0 - 1.02f32.sqrt() * 0.7).abs() < 1e-5, "got {v0}");
        // At angle = PI: ((-2)^2 * 0.1 + sqrt(1.02)) * 0.7
        let vpi = eval_trig_weight_curve(std::f32::consts::PI);
        assert!((vpi - (0.4 + 1.02f32.sqrt()) * 0.7).abs() < 1e-5, "got {vpi}");
    }

    #[test]
    fn ee_woman_target_selection_skips_triggers_and_ladders() {
        let graph = vec![
            PatrolPoint {
                origin: [0.0, 0.0, 0.0],
                neighbors: vec![1],
                has_trigger_hurt: true,
                env_point_count: 100,
                ..Default::default()
            },
            PatrolPoint {
                origin: [200.0, 0.0, 0.0],
                neighbors: vec![2],
                poi_type: 7, // ladder
                env_point_count: 100,
                ..Default::default()
            },
            PatrolPoint {
                origin: [400.0, 0.0, 20.0],
                neighbors: vec![3],
                env_point_count: 10,
                has_breakaway: false,
                ..Default::default()
            },
            PatrolPoint {
                origin: [500.0, 0.0, 0.0],
                neighbors: vec![2],
                env_point_count: 5,
                has_breakaway: true,
                ..Default::default()
            },
        ];
        assert_eq!(ee_woman_select_target_waypoint(&graph, [0.0; 3], None), Some(2));
    }

    #[test]
    fn ee_r_love_process_applies_minus_40000_when_grounded() {
        assert_eq!(ee_r_love_process_score_delta(true, true, 1), -40000.0);
        assert_eq!(ee_r_love_process_score_delta(true, true, 2), -40000.0);
        assert_eq!(ee_r_love_process_score_delta(true, true, 6), -40000.0);
        assert_eq!(ee_r_love_process_score_delta(true, true, 8), 0.0);
        assert_eq!(ee_r_love_process_score_delta(false, true, 1), 0.0);
        assert_eq!(ee_r_love_process_score_delta(true, false, 1), 0.0);
    }

    #[test]
    fn ee_full_pair_go_wait_play_timeout_gibs_and_deactivate() {
        let graph = vec![
            PatrolPoint { origin: [0.0, 0.0, 0.0], neighbors: vec![1], env_point_count: 10, ..Default::default() },
            PatrolPoint { origin: [50.0, 0.0, 0.0], neighbors: vec![0], env_point_count: 10, ..Default::default() },
        ];
        let mut s_woman = BotEeState::default();
        let mut s_man = BotEeState::default();
        let mut queue: Vec<EeEvent> = Vec::new();
        let mut rand01 = || 0.5f32;
        let mut saw_playing = false;
        let mut saw_gibs = false;
        let mut saw_chat = false;

        let mut t = 0.0f32;
        for _ in 0..1200 {
            t += 0.1;
            let snaps = [
                EeActorSnapshot { feet: [0.0, 0.0, 0.0], yaw: 0.0, alive: true, on_ground: true, current_wp: Some(1), current_cluster: Some(0), hull_radius: 4.0, hull_min_z: 0.0 },
                EeActorSnapshot { feet: [16.0, 0.0, 0.0], yaw: 180.0, alive: true, on_ground: true, current_wp: Some(1), current_cluster: Some(0), hull_radius: 4.0, hull_min_z: 0.0 },
            ];
            let in_w: Vec<EeEvent> = queue.iter().copied().filter(|e| e.target_bot == 0).collect();
            let in_m: Vec<EeEvent> = queue.iter().copied().filter(|e| e.target_bot == 1).collect();
            queue.clear();
            let ow = step_ee_bot(0, b"cat", true, true, t, &mut s_woman, &snaps, &graph, &in_w, &mut rand01);
            let om = step_ee_bot(1, b"LR300", true, true, t, &mut s_man, &snaps, &graph, &in_m, &mut rand01);
            if s_woman.woman_phase == EeWomanPhase::Playing && s_man.man_playing {
                saw_playing = true;
            }
            if om.trigger_gibs {
                saw_gibs = true;
            }
            if ow.trigger_fuckme_chat || om.trigger_fuckme_chat {
                saw_chat = true;
            }
            queue.extend(ow.outgoing_events);
            queue.extend(om.outgoing_events);
            if saw_playing && t > 85.0 && s_woman.woman_phase == EeWomanPhase::Idle && saw_gibs {
                break;
            }
        }
        assert!(saw_playing, "expected woman and man to enter Playing phase");
        assert!(saw_gibs, "expected LR300 to trigger gibs on MANPROCESS_END_ORGASM");
        let _ = saw_chat; // depends on sin() threshold crossing

        // Deactivating resets both bots cleanly.
        let snaps = [
            EeActorSnapshot { feet: [0.0; 3], yaw: 0.0, alive: true, on_ground: true, current_wp: Some(0), current_cluster: Some(0), hull_radius: 4.0, hull_min_z: 0.0 },
            EeActorSnapshot { feet: [16.0, 0.0, 0.0], yaw: 180.0, alive: true, on_ground: true, current_wp: Some(0), current_cluster: Some(0), hull_radius: 4.0, hull_min_z: 0.0 },
        ];
        step_ee_bot(0, b"cat", true, false, t + 1.0, &mut s_woman, &snaps, &graph, &[], &mut rand01);
        assert_eq!(s_woman.role, EeRole::Inactive);
    }

    #[test]
    fn ee_oscillators_track_large_swings_and_skheta_matches_og() {
        let mut s_man = BotEeState::default();
        s_man.role = EeRole::Man;
        let mut r = || 0.7f32;
        let mut max_abs_man = 0;
        for i in 0..40 {
            update_oscillator_man(&mut s_man, i as f32 * 0.1, 50, &mut r);
            max_abs_man = max_abs_man.max(s_man.slot0.abs());
        }
        assert!(max_abs_man >= 25, "expected OG man oscillator swing >= 25, got {max_abs_man}");

        let mut s_woman = BotEeState::default();
        s_woman.role = EeRole::Woman;
        let mut max_abs_woman = 0;
        for i in 0..40 {
            update_oscillator_woman_sine(&mut s_woman, i as f32 * 0.1, 70, 5.0, &mut r);
            max_abs_woman = max_abs_woman.max(s_woman.slot0.abs());
        }
        assert!(max_abs_woman >= 25, "expected OG woman sine oscillator swing >= 25, got {max_abs_woman}");

        // Verify Skheta vs BackSkheta negative hullMinZ and weapon-13 hide flag.
        let graph = vec![PatrolPoint { origin: [0.0; 3], neighbors: vec![], env_point_count: 1, ..Default::default() }];
        let snaps = [
            EeActorSnapshot { feet: [0.0, 0.0, 0.0], yaw: 0.0, alive: true, on_ground: true, current_wp: Some(0), current_cluster: Some(0), hull_radius: 5.0, hull_min_z: 0.0 },
            EeActorSnapshot { feet: [10.0, 0.0, 0.0], yaw: 180.0, alive: true, on_ground: true, current_wp: Some(0), current_cluster: Some(0), hull_radius: 4.0, hull_min_z: 0.0 },
        ];
        for (act, expected_min_z) in [
            (EeWomanPlayAct::Skheta, -20.0f32),
            (EeWomanPlayAct::BackSkheta, -10.0f32),
        ] {
            let mut st = BotEeState {
                role: EeRole::Woman,
                main_next_think: 100.0,
                process_next_think: 100.0,
                play_next_think: 100.0,
                sub_act_next_think: 100.0,
                woman_phase: EeWomanPhase::Playing,
                woman_partners: [Some(1), None],
                woman_play_timeout: 100.0,
                woman_sub_act_timeout: 100.0,
                woman_play_act: act,
                slot0: 32,
                ..Default::default()
            };
            let out = step_ee_bot(0, b"cat", true, true, 1.0, &mut st, &snaps, &graph, &[], &mut r);
            assert!(out.hide_held_weapon, "expected hide_held_weapon in {act:?}");
            assert_eq!(out.force_weapon_slot, None, "must not force slot 13->8 in {act:?}");
            assert_eq!(out.hull_min_z_offset, expected_min_z, "wrong hull_min_z_offset for {act:?}");
        }
    }

    #[test]
    fn ee_fuckme_probability_and_say_bank_parsing() {
        let bank = crate::engine::bot_logic::BotSayBank::parse_ini(
            b"KIC \"Boom\"\r\nFUCKME \"Oh yeah\"\r\nfuckme \"More\"\n",
        );
        assert_eq!(bank.kic, vec!["Boom"]);
        assert_eq!(bank.fuckme, vec!["Oh yeah", "More"]);

        let mut last = 0.0;
        let mut burst = 0;
        assert_eq!(bank.try_pick_fuckme_line(1.0, &mut last, &mut burst, 0.1).as_deref(), Some("Oh yeah"));
        assert_eq!(bank.try_pick_fuckme_line(1.5, &mut last, &mut burst, 0.9).as_deref(), Some("More"));
        assert_eq!(bank.try_pick_fuckme_line(2.0, &mut last, &mut burst, 0.1).as_deref(), Some("Oh yeah"));
        assert_eq!(bank.try_pick_fuckme_line(2.5, &mut last, &mut burst, 0.1), None);
        assert_eq!(bank.try_pick_fuckme_line(6.5, &mut last, &mut burst, 0.1).as_deref(), Some("Oh yeah"));

        let graph = Vec::new();
        let snaps = [
            EeActorSnapshot { feet: [0.0; 3], yaw: 0.0, alive: true, on_ground: true, current_wp: None, current_cluster: None, hull_radius: 4.0, hull_min_z: 0.0 },
            EeActorSnapshot { feet: [16.0, 0.0, 0.0], yaw: 180.0, alive: true, on_ground: true, current_wp: None, current_cluster: None, hull_radius: 4.0, hull_min_z: 0.0 },
        ];
        let ev = [EeEvent { target_bot: 0, source_bot: 1, kind: 0x27, subtype: 5, weight: 50.0 }];
        let make_woman = || BotEeState {
            role: EeRole::Woman,
            main_next_think: 100.0,
            process_next_think: 100.0,
            woman_phase: EeWomanPhase::Playing,
            woman_partners: [Some(1), None],
            woman_play_timeout: 100.0,
            woman_sub_act_timeout: 100.0,
            ..Default::default()
        };
        let mut low_rng = || 0.89f32;
        let mut high_rng = || 0.95f32;
        let out_low = step_ee_bot(0, b"cat", true, true, 1.0, &mut make_woman(), &snaps, &graph, &ev, &mut low_rng);
        let out_high = step_ee_bot(0, b"cat", true, true, 1.0, &mut make_woman(), &snaps, &graph, &ev, &mut high_rng);
        assert!(!out_low.trigger_fuckme_chat, "OG triggers FUCKME only when rand > 0.9");
        assert!(out_high.trigger_fuckme_chat, "expected FUCKME trigger when rand > 0.9");
        assert!(out_low.fast_pain_sound, "expected fast_pain_sound in Playing phase");
        // Woman at x=0 yaw=0 with r=4 projects front (+16) and back (-16); man at x=16 r=4 is hit.
        assert_eq!(out_low.impulse_pain_targets, vec![1], "expected woman impulse to hit partner, not self");
    }

    #[test]
    fn ee_impulse_targets_partner_respects_radius_and_damage_gate() {
        let graph = Vec::new();
        let make_woman = || BotEeState {
            role: EeRole::Woman,
            main_next_think: 100.0,
            process_next_think: 100.0,
            woman_phase: EeWomanPhase::Playing,
            woman_partners: [Some(1), None],
            woman_play_timeout: 100.0,
            woman_sub_act_timeout: 100.0,
            ..Default::default()
        };
        let make_man = || BotEeState {
            role: EeRole::Man,
            main_next_think: 100.0,
            man_state: EeManControlState::Paired,
            man_partner: Some(0),
            man_last_msg_time: 1.0,
            man_playing: true,
            ..Default::default()
        };
        let mut r = || 0.5f32;

        // 1. Woman facing +X projects front (+16, 0.2*weight) and back (-16, weight).
        //    Man behind at x=-16 is hit with full weight; man far away at x=60 is missed.
        let snaps_back = [
            EeActorSnapshot { feet: [0.0, 0.0, 0.0], yaw: 0.0, alive: true, on_ground: true, current_wp: None, current_cluster: None, hull_radius: 4.0, hull_min_z: 0.0 },
            EeActorSnapshot { feet: [-16.0, 0.0, 0.0], yaw: 0.0, alive: true, on_ground: true, current_wp: None, current_cluster: None, hull_radius: 4.0, hull_min_z: 0.0 },
        ];
        let ev_w = [EeEvent { target_bot: 0, source_bot: 1, kind: 0x27, subtype: 5, weight: 10.0 }];
        let ow_back = step_ee_bot(0, b"cat", true, true, 1.0, &mut make_woman(), &snaps_back, &graph, &ev_w, &mut r);
        assert_eq!(ow_back.impulse_pain_targets, vec![1]);

        // Weak front hit (0.2 * 10 = 2 <= 5.0) must NOT trigger pain voice.
        let snaps_front = [
            EeActorSnapshot { feet: [0.0, 0.0, 0.0], yaw: 0.0, alive: true, on_ground: true, current_wp: None, current_cluster: None, hull_radius: 4.0, hull_min_z: 0.0 },
            EeActorSnapshot { feet: [16.0, 0.0, 0.0], yaw: 180.0, alive: true, on_ground: true, current_wp: None, current_cluster: None, hull_radius: 4.0, hull_min_z: 0.0 },
        ];
        let ow_weak = step_ee_bot(0, b"cat", true, true, 1.0, &mut make_woman(), &snaps_front, &graph, &ev_w, &mut r);
        assert!(ow_weak.impulse_pain_targets.is_empty(), "0.2 * 10 = 2 <= 5 must not trigger pain");

        // Strong front hit (0.2 * 50 = 10 > 5.0) DOES trigger pain voice on partner.
        let ev_w_strong = [EeEvent { target_bot: 0, source_bot: 1, kind: 0x27, subtype: 5, weight: 50.0 }];
        let ow_strong = step_ee_bot(0, b"cat", true, true, 1.0, &mut make_woman(), &snaps_front, &graph, &ev_w_strong, &mut r);
        assert_eq!(ow_strong.impulse_pain_targets, vec![1]);

        // Partner within 80u event gate but outside radius=8 around projected point (+16) must miss.
        let snaps_far = [
            EeActorSnapshot { feet: [0.0, 0.0, 0.0], yaw: 0.0, alive: true, on_ground: true, current_wp: None, current_cluster: None, hull_radius: 4.0, hull_min_z: 0.0 },
            EeActorSnapshot { feet: [50.0, 0.0, 0.0], yaw: 180.0, alive: true, on_ground: true, current_wp: None, current_cluster: None, hull_radius: 4.0, hull_min_z: 0.0 },
        ];
        let ow_far = step_ee_bot(0, b"cat", true, true, 1.0, &mut make_woman(), &snaps_far, &graph, &ev_w_strong, &mut r);
        assert!(ow_far.impulse_pain_targets.is_empty(), "partner outside radius=8 must not be hit");

        // 2. Man facing -X (yaw=180) with r=4 projects point = man + fwd * (2*4+4) = (16-12, 0, 32) = (4, 0, 32), hitting woman at x=0 (r=4).
        let ev_m = [EeEvent { target_bot: 1, source_bot: 0, kind: 0x28, subtype: 5, weight: 50.0 }];
        let om_hit = step_ee_bot(1, b"LR300", true, true, 1.0, &mut make_man(), &snaps_front, &graph, &ev_m, &mut r);
        assert_eq!(om_hit.impulse_pain_targets, vec![0], "expected man impulse to hit woman, not self");
        assert!(!om_hit.fast_pain_sound, "men do not set aiDistanceLimit = 511");

        // Man facing away (yaw=0) projects to +28, missing woman at x=0.
        let snaps_away = [
            EeActorSnapshot { feet: [0.0, 0.0, 0.0], yaw: 0.0, alive: true, on_ground: true, current_wp: None, current_cluster: None, hull_radius: 4.0, hull_min_z: 0.0 },
            EeActorSnapshot { feet: [16.0, 0.0, 0.0], yaw: 0.0, alive: true, on_ground: true, current_wp: None, current_cluster: None, hull_radius: 4.0, hull_min_z: 0.0 },
        ];
        let om_miss = step_ee_bot(1, b"LR300", true, true, 1.0, &mut make_man(), &snaps_away, &graph, &ev_m, &mut r);
        assert!(om_miss.impulse_pain_targets.is_empty(), "man facing away must miss woman");
    }
}
