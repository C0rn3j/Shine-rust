//! CTF, Domination, and Assault objective scoring and commander role assignment.

/// Active CTF role passed to [`ctf_take_item_score_delta`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtfItemRole {
    MainOnly,
    Carrier,
    BaseDefender,
    CarrierDefender,
    FlagReturn,
}

/// Inputs for exact OG `ShineEng.dll` `S_TakeItem` CTF rule scoring:
/// `AICallback_CTF_R_Main` (`0x10095f20`), `AICallback_CTF_R_Carrier` (`0x100967d0`),
/// `AICallback_CTF_R_BaseDefender` (`0x10096c60`), and `AICallback_CTF_R_FlagReturn` (`0x10097460`).
#[derive(Clone, Copy, Debug)]
pub struct CtfItemScoreParams {
    pub role: CtfItemRole,
    pub item_id: u32,
    pub is_own_flag: bool,
    pub is_enemy_flag: bool,
    pub is_dropped_flag: bool,
    pub own_flag_carried: bool,
    pub own_flag_home: bool,
    pub bot_carries_enemy_flag: bool,
    pub has_usable_weapon: bool,
    pub bot_armor: i32,
    pub carrier_stuck_count: i32,
    pub dist_to_bot: f32,
    pub dist_to_own_flag: f32,
    pub base_defender_active: bool,
    pub base_defender_is_main: bool,
    pub same_cluster_as_own_flag: bool,
    pub adj_cluster_as_own_flag: bool,
}

/// Computes the exact additive CTF `S_TakeItem` rule score delta from `ShineEng.dll`:
/// - `AICallback_CTF_R_Main` (`0x10095f20`): own/enemy flag weights and carry-time distraction gate.
/// - `AICallback_CTF_R_Carrier` (`0x100967d0`): `+4000.0` unarmed weapon boost and both-carried
///   stand-proximity pickup bonuses.
/// - `AICallback_CTF_R_BaseDefender` (`0x10096c60`): `+400.0` within `400u` of own stand,
///   `-(min(d, 1200) - 400) * 12` beyond.
/// - `AICallback_CTF_R_FlagReturn` (`0x10097460`): `+14000.0` for dropped own flag.
pub fn ctf_take_item_score_delta(p: &CtfItemScoreParams) -> f32 {
    let mut score = 0.0f32;

    // `AICallback_CTF_R_Main` (`0x10095f20:239-280`)
    if p.bot_carries_enemy_flag {
        if p.own_flag_carried && p.dist_to_own_flag < 1200.0 {
            if p.dist_to_own_flag > 400.0 {
                let d = p.dist_to_own_flag.min(1000.0);
                score -= (d - 400.0) * 2.0;
            }
        } else {
            // Suppress ALL items while running the enemy flag home (flag deltas follow below).
            score -= 32000.0;
            if (29..=30).contains(&p.item_id) {
                score -= ((p.bot_armor + 10) * 200) as f32;
            }
        }
    }
    if p.is_own_flag {
        if !p.is_dropped_flag {
            score -= 2000.0;
        } else {
            score += 300.0;
            if p.dist_to_bot <= 512.0 {
                score += 450.0;
            }
            if p.dist_to_bot <= 300.0 {
                score += 1450.0;
            }
        }
    }
    if p.is_enemy_flag {
        if p.bot_carries_enemy_flag {
            score -= 2100.0;
        } else {
            score += 200.0;
            if p.dist_to_bot <= 512.0 {
                score += 250.0;
            }
            if p.own_flag_carried {
                score += 5200.0;
            }
        }
    }

    // Role-specific CTF rule evaluators.
    match p.role {
        // `AICallback_CTF_R_Carrier` (`0x100967d0:115-122`)
        CtfItemRole::Carrier => {
            score += (p.carrier_stuck_count * 400) as f32;
            if p.own_flag_home
                && !p.bot_carries_enemy_flag
                && !p.has_usable_weapon
                && (13..=28).contains(&p.item_id)
            {
                score += 4000.0;
            }
            if p.own_flag_carried
                && p.bot_carries_enemy_flag
                && !p.is_own_flag
                && p.dist_to_own_flag <= 1200.0
            {
                let d = p.dist_to_own_flag.min(900.0);
                let mut bonus = (900.0 - d) * 10.0;
                if p.item_id <= 4 {
                    bonus *= 1.5;
                } else if (29..=30).contains(&p.item_id) {
                    bonus *= 2.0;
                }
                score += bonus;
            }
        }
        // `AICallback_CTF_R_BaseDefender` (`0x10096c60`)
        CtfItemRole::BaseDefender if p.base_defender_active => {
            if p.base_defender_is_main {
                score -= 1200.0;
            }
            if p.dist_to_own_flag < 400.0 {
                score += 400.0;
            } else {
                score -= (p.dist_to_own_flag.min(1200.0) - 400.0) * 12.0;
            }
            if p.same_cluster_as_own_flag {
                score += 200.0;
            } else if p.adj_cluster_as_own_flag {
                score += 150.0;
            }
        }
        // `AICallback_CTF_R_FlagReturn` (`0x10097460:55-68`)
        CtfItemRole::FlagReturn => {
            if p.is_own_flag && p.is_dropped_flag {
                score += 14000.0;
            } else {
                score -= 700.0;
            }
        }
        _ => {}
    }

    score
}


/// Exact OG `AICallback_DOM_R_PointsDefender` (`0x1009b8d0`) item pickup scoring modifier.
pub fn dom_points_defender_item_score_delta(dist_to_defended_point: f32) -> f32 {
    if dist_to_defended_point < 400.0 {
        200.0
    } else {
        -(dist_to_defended_point.min(1000.0) - 400.0) * 14.0
    }
}


/// Exact OG `AICallback_DOM_R_OWNER_DEFENDER` (`0x1009bee0`) enemy target scoring modifier.
///
/// Exact OG `AICallback_DOM_FREE_WALKER_Think` (`0x100995b0`) score for a candidate
/// unowned/enemy `team_cpoint` (`DOM_S_Check_Point`) competing against `OB_FindItem` (`S_TakeItem`)
/// when `DOM_OB_Check_Point` is not yet active (`DOM_R_CHECK_POINT` `0x1009be30` suppresses
/// category-6 actions by `-36000.0` only while `DOM_OB_Check_Point` is active).
pub fn dom_free_walker_point_score(
    own_owned: usize,
    unowned_count: usize,
    is_neutral: bool,
    dist3: f32,
    hops_if_visible: Option<u8>,
    is_recent: bool,
    hurt_damage: i32,
) -> f32 {
    let mut score = if own_owned < unowned_count { 1500.0 } else { 500.0 };
    if is_neutral {
        score += 300.0;
    }
    if dist3 <= 1024.0 {
        score += dist3 * 2.0;
    }
    if dist3 <= 512.0 {
        score += 1200.0;
    }
    if dist3 <= 260.0 {
        score += 5800.0;
    }
    if let Some(hops) = hops_if_visible {
        score += (64i32 - i32::from(hops)).max(0) as f32 * 180.0;
    }
    if is_recent {
        score -= 1000.0;
    }
    if hurt_damage > 1 {
        score -= hurt_damage as f32 * 800.0;
    }
    score
}

/// Category 1 (enemy): `+200` if targeting any teammate, `+800` if targeting the escorted
/// owner else `-300`; optional combat subtype adjustments (`2 => +200` owner, `3 => +300` owner,
/// `4 => -300`).
pub fn dom_owner_defender_enemy_score_delta(
    targeting_teammate: bool,
    targeting_owner: bool,
    subtype: u8,
) -> f32 {
    let mut score = if targeting_teammate { 200.0 } else { 0.0 };
    score += if targeting_owner { 800.0 } else { -300.0 };
    match subtype {
        2 if targeting_owner => score += 200.0,
        3 if targeting_owner => score += 300.0,
        4 => score -= 300.0,
        _ => {}
    }
    score
}

/// Exact OG `AICallback_DOM_R_OWNER_DEFENDER` (`0x1009bee0:69-77`) item pickup penalty (`senttype == 6`).
pub const DOM_OWNER_DEFENDER_ITEM_PENALTY: f32 = -800.0;
/// Exact OG `AICallback_DOM_R_OWNER_DEFENDER` (`0x1009bee0:69-77`) walk penalty (`senttype == 2`).
pub const DOM_OWNER_DEFENDER_WALK_PENALTY: f32 = -900.0;


/// Evaluates `AICallback_CTF_R_BaseDefender` (`0x10096c60`) for `sent_type == 1` combat operations.
pub fn ctf_base_defender_enemy_score_delta(
    sent_subtype: i32,
    dist_enemy_to_own_flag: f32,
    dist_bot_to_own_flag: f32,
    same_cluster: bool,
    adj_cluster: bool,
    enemy_carries_own_flag: bool,
    bot_has_owned_weapons: bool,
) -> f32 {
    let mut delta = 0.0f32;
    if dist_enemy_to_own_flag < 1000.0 {
        delta += dist_enemy_to_own_flag * 0.35;
    }
    if same_cluster {
        delta += 200.0;
    } else if adj_cluster {
        delta += 150.0;
    }
    if enemy_carries_own_flag {
        delta += 1000.0;
    }
    match sent_subtype {
        1 => {
            if !bot_has_owned_weapons {
                delta -= 100.0;
            }
        }
        2 => {
            if dist_enemy_to_own_flag > 700.0 {
                let d = (dist_enemy_to_own_flag - 700.0) * 0.5;
                delta += if d > 300.0 { 300.0 - d } else { d };
            }
        }
        3 => {
            if dist_enemy_to_own_flag < 1000.0 {
                delta += dist_enemy_to_own_flag * 0.2;
            }
        }
        4 => {
            if dist_bot_to_own_flag > 600.0 {
                delta += ((dist_bot_to_own_flag - 600.0) * 0.5).min(700.0);
            }
        }
        _ => {}
    }
    delta
}

/// Evaluates `AICallback_CTF_R_CarrierDefender` (`0x10097280`) for `sent_type == 1` operations.
///
/// Rewards escorting teammates (`+200`), opposing-flag carriers (`+200`), and the assigned
/// friendly flag carrier (`+600` matching, `-300` otherwise), with subtype bonuses (`+200` for
/// subtype 2 when non-matching, `+200` for subtype 3 when matching).
pub fn ctf_carrier_defender_enemy_score_delta(
    sent_subtype: i32,
    is_teammate: bool,
    carrying_enemy_flag: bool,
    matches_assigned_carrier: bool,
) -> f32 {
    let mut delta = 0.0;
    if is_teammate {
        delta += 200.0;
    }
    if carrying_enemy_flag {
        delta += 200.0;
    }
    if matches_assigned_carrier {
        delta += 600.0;
    } else {
        delta -= 300.0;
    }
    if sent_subtype == 2 && !matches_assigned_carrier {
        delta += 200.0;
    } else if sent_subtype == 3 && matches_assigned_carrier {
        delta += 200.0;
    }
    delta
}

/// Evaluates `AICallback_DOM_R_OtherAttacker` (`0x1009c080`).
///
/// Boosts the assigned enemy (`+500` vs `-150` for subtype 1), subtypes 2 (`+200`) and 3
/// (`+300`), and penalizes subtype 4 (`-300`), `sent_type == 2` (`-300`), and `sent_type == 6`
/// (`-500`).
pub fn dom_other_attacker_score_delta(
    sent_type: i32,
    sent_subtype: i32,
    is_assigned_enemy: bool,
) -> f32 {
    match sent_type {
        1 => match sent_subtype {
            1 => {
                if is_assigned_enemy {
                    500.0
                } else {
                    -150.0
                }
            }
            2 => 200.0,
            3 => 300.0,
            4 => -300.0,
            _ => 0.0,
        },
        2 => -300.0,
        6 => -500.0,
        _ => 0.0,
    }
}


/// Evaluates `AICallback_ASS_R_Carrier` (`0x1009ef50`).
///
/// Penalizes enemy objectives (`-50` for subtype 1, `-700` for subtypes 2..=4), adjusts
/// `sent_type == 2` by `-200 + nav_stuck_count * 200`, and boosts `sent_type == 6` by
/// `nav_stuck_count * 400`.
pub fn ass_carrier_score_delta(sent_type: i32, sent_subtype: i32, nav_stuck_count: i32) -> f32 {
    match sent_type {
        1 => match sent_subtype {
            1 => -50.0,
            2..=4 => -700.0,
            _ => 0.0,
        },
        2 => -200.0 + (nav_stuck_count.saturating_mul(200)) as f32,
        6 => (nav_stuck_count.saturating_mul(400)) as f32,
        _ => 0.0,
    }
}

/// Evaluates `AICallback_ASS_R_CarrierDefender` (`0x1009f6d0`) for `sent_type == 1` operations.
///
/// Uses the same scoring formula as `AICallback_CTF_R_CarrierDefender` (`0x10097280`), with
/// Assault's team powerup slots (`TEAM_RED => 2`, `TEAM_BLUE => 3`).
pub fn ass_carrier_defender_enemy_score_delta(
    sent_subtype: i32,
    is_teammate: bool,
    carrying_enemy_flag: bool,
    matches_assigned_carrier: bool,
) -> f32 {
    ctf_carrier_defender_enemy_score_delta(
        sent_subtype,
        is_teammate,
        carrying_enemy_flag,
        matches_assigned_carrier,
    )
}

/// Evaluates `AICallback_ASS_R_FlagReturn` (`0x1009f860`).
///
/// Covers `sent_type == 1` (enemy flag carrier/target), `sent_type == 2` (walk/navigation),
/// and `sent_type == 6` (item/dropped flag pickup) branches.
#[allow(clippy::too_many_arguments)]
pub fn ass_flag_return_score_delta(
    sent_type: i32,
    sent_subtype: i32,
    overlay_mode_active: bool,
    is_main_objective: bool,
    is_fighting_pros: bool,
    nav_stuck: bool,
    carrying_target_flag: bool,
    matches_assigned_enemy: bool,
    is_own_dropped_flag: bool,
    is_enemy_flag_on_stand: bool,
) -> f32 {
    let mut delta = 0.0;
    match sent_type {
        1 => {
            if carrying_target_flag && sent_subtype == 3 {
                delta += 4800.0;
            } else {
                delta -= 1100.0;
            }
            if is_fighting_pros && matches_assigned_enemy {
                delta += if nav_stuck { 400.0 } else { -4000.0 };
            }
            if !nav_stuck {
                delta += if matches_assigned_enemy { 800.0 } else { -800.0 };
            }
        }
        2 => {
            if overlay_mode_active {
                delta -= 3100.0;
            }
            if is_main_objective {
                delta -= if nav_stuck { 300.0 } else { 1100.0 };
            }
            if is_fighting_pros {
                delta -= if nav_stuck { 400.0 } else { 1400.0 };
            }
        }
        6 => {
            if overlay_mode_active {
                if is_enemy_flag_on_stand {
                    delta -= 3100.0;
                } else if matches_assigned_enemy {
                    if is_fighting_pros && !nav_stuck {
                        delta -= 5400.0;
                    } else if is_own_dropped_flag {
                        delta += 15400.0;
                    } else {
                        delta -= 14000.0;
                    }
                }
            }
        }
        _ => {}
    }
    delta
}


/// Exact OG `AICallback_CTF_R_Main` (`0x10095f20`) `senttype 1` combat score delta.
#[allow(clippy::too_many_arguments)]
pub fn ctf_main_enemy_score_delta(
    subtype: i32,
    carrying_enemy_flag: bool,
    enemy_carries_own_flag: bool,
    dist_enemy_to_own_flag: f32,
    same_cluster: bool,
    adj_cluster: bool,
) -> f32 {
    let mut s = if enemy_carries_own_flag {
        350.0
    } else if dist_enemy_to_own_flag < 400.0 {
        (400.0 - dist_enemy_to_own_flag) * 0.35 + 100.0
    } else {
        0.0
    };
    if same_cluster {
        s += 200.0;
    } else if adj_cluster {
        s += 150.0;
    }
    match subtype {
        2 => {
            if carrying_enemy_flag {
                s -= 3000.0;
            }
        }
        3 => {
            if carrying_enemy_flag {
                s -= 3450.0;
            }
            if enemy_carries_own_flag {
                s += 450.0;
            }
        }
        4 => {
            if carrying_enemy_flag {
                s -= 2550.0;
            }
            if enemy_carries_own_flag {
                s -= 450.0;
            }
        }
        _ => {}
    }
    s
}

/// Exact OG `AICallback_CTF_R_Main` (`0x10095f20`) `senttype 2` (`S_Walk`) penalty.
pub fn ctf_main_walk_score_delta(carrying_enemy_flag: bool, subtype: i32) -> f32 {
    if carrying_enemy_flag && subtype != 6 { -5000.0 } else { 0.0 }
}

/// Exact OG `AICallback_CTF_R_Carrier` (`0x100967d0`) `senttype 1` combat delta + abort flag.
pub fn ctf_carrier_enemy_score_delta(
    subtype: i32,
    targeting_self: bool,
    pursuing_enemy_flag: bool,
    own_flag_carried: bool,
) -> (f32, bool) {
    if !own_flag_carried && pursuing_enemy_flag && subtype != 1 {
        return (0.0, true);
    }
    let delta = match subtype {
        1 => -50.0 + if targeting_self { 150.0 } else { 0.0 },
        2..=4 => -700.0,
        _ => 0.0,
    };
    (delta, false)
}

/// Exact OG `AICallback_CTF_R_Carrier` (`0x100967d0`) `senttype 2` (`S_Walk`) delta.
pub fn ctf_carrier_walk_score_delta(stuck_count: i32) -> f32 {
    -200.0 + stuck_count.clamp(0, 20) as f32 * 200.0
}

/// Exact OG `AICallback_CTF_R_FlagReturn` (`0x10097460`) `senttype 1` enemy carrier delta.
pub fn ctf_flag_return_enemy_score_delta(matches_assigned_carrier: bool) -> f32 {
    if matches_assigned_carrier { 800.0 } else { -800.0 }
}

/// Exact OG `AICallback_CTF_R_BaseDefender` `senttype 2` walk penalty when `> 200u` from own stand.
pub fn ctf_base_defender_walk_score_delta(dist_to_own_stand: f32) -> f32 {
    if dist_to_own_stand > 200.0 { -2000.0 } else { 0.0 }
}

/// Exact OG `AICallback_CTF_Main_event_entry` (`0x10093940`) dropped-flag BFS priority boost.
pub fn ctf_main_event_dropped_flag_boost(hops: usize) -> (f32, f32) {
    let fp = (64.0 - hops.min(64) as f32).sqrt() * 8.0 * 0.07;
    (250.0, fp)
}

/// DOM commander roles matching `DOM_Commander_Think` (`0x100983e0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DomRole {
    FreeWalker,
    PointsDefender,
    OwnerDefender,
    OtherAttacker,
    AttackEnemyPoints,
}

/// Per-actor snapshot fed into `DomCommanderState::step`.
#[derive(Clone, Copy, Debug)]
pub struct DomActorSnapshot {
    pub id: usize,
    pub team: u8,
    pub alive: bool,
    pub health: f32,
    pub armor: i32,
    pub has_usable_weapon: bool,
}

/// Assignment output produced by `DomCommanderState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DomRoleAssignment {
    pub role: DomRole,
    pub escort_owner: Option<usize>,
    pub defend_points: [Option<usize>; 2],
}

/// Stateful DOM commander matching OG `AICallback_DOM_Commander_Think` (`0x100983e0`)
/// and `DOM_C_TeamState`.
#[derive(Clone, Debug, Default)]
pub struct DomCommanderState {
    assignments: std::collections::BTreeMap<(u8, usize), DomRoleAssignment>,
    leader_by_team: std::collections::BTreeMap<u8, usize>,
}

impl DomCommanderState {
    pub fn assignment(&self, team: u8, actor_id: usize) -> DomRoleAssignment {
        self.assignments
            .get(&(team, actor_id))
            .copied()
            .unwrap_or(DomRoleAssignment {
                role: DomRole::FreeWalker,
                escort_owner: None,
                defend_points: [None, None],
            })
    }

    pub fn update_team(
        &mut self,
        team: u8,
        actors: &[DomActorSnapshot],
        owned_points: &[usize],
        unowned_points: usize,
    ) {
        // Demote dead actors to FreeWalker and drop stale leader.
        for a in actors {
            if !a.alive {
                self.assignments.insert(
                    (team, a.id),
                    DomRoleAssignment {
                        role: DomRole::FreeWalker,
                        escort_owner: None,
                        defend_points: [None, None],
                    },
                );
                if self.leader_by_team.get(&team) == Some(&a.id) {
                    self.leader_by_team.remove(&team);
                }
            }
        }
        let alive: Vec<&DomActorSnapshot> = actors.iter().filter(|a| a.alive).collect();
        if alive.is_empty() {
            return;
        }
        if alive.len() == 1 {
            let a = alive[0];
            self.assignments.insert(
                (team, a.id),
                DomRoleAssignment {
                    role: if unowned_points > 0 {
                        DomRole::AttackEnemyPoints
                    } else {
                        DomRole::FreeWalker
                    },
                    escort_owner: None,
                    defend_points: [None, None],
                },
            );
            if unowned_points > 0 {
                self.leader_by_team.insert(team, a.id);
            } else {
                self.leader_by_team.remove(&team);
            }
            return;
        }

        // Preserve valid alive leader or elect one from priority order [2, 0, 1, 3].
        let mut leader = self
            .leader_by_team
            .get(&team)
            .copied()
            .filter(|id| alive.iter().any(|a| a.id == *id));
        if unowned_points > 0 && leader.is_none() {
            let role_prio = [
                DomRole::OwnerDefender,
                DomRole::FreeWalker,
                DomRole::PointsDefender,
                DomRole::OtherAttacker,
            ];
            'pick: for prio in role_prio {
                for a in &alive {
                    let cur = self.assignment(team, a.id).role;
                    if cur == prio && a.health > 0.0 {
                        leader = Some(a.id);
                        break 'pick;
                    }
                }
            }
            if leader.is_none() {
                leader = Some(alive[0].id);
            }
        } else if unowned_points == 0 {
            leader = None;
        }
        if let Some(lid) = leader {
            self.leader_by_team.insert(team, lid);
            self.assignments.insert(
                (team, lid),
                DomRoleAssignment {
                    role: DomRole::AttackEnemyPoints,
                    escort_owner: None,
                    defend_points: [None, None],
                },
            );
        } else {
            self.leader_by_team.remove(&team);
        }

        // Preserve alive PointsDefenders with 2 assigned friendly points; promote healthy FreeWalkers to OwnerDefender.
        let mut defender_count = 0usize;
        let max_defenders = (alive.len() / 3).max(usize::from(!owned_points.is_empty()));
        let mut escort_assigned = false;
        let mut pt_cursor = 0usize;
        for a in &alive {
            if Some(a.id) == leader {
                continue;
            }
            let prev = self.assignment(team, a.id);
            let effective = a.health + a.armor as f32 + if a.has_usable_weapon { 40.0 } else { 0.0 };
            if prev.role == DomRole::PointsDefender && !owned_points.is_empty() {
                let p0 = prev.defend_points[0].filter(|p| owned_points.contains(p)).or_else(|| {
                    let idx = owned_points[pt_cursor % owned_points.len()];
                    pt_cursor += 1;
                    Some(idx)
                });
                let p1 = prev.defend_points[1].filter(|p| owned_points.contains(p)).or_else(|| {
                    if owned_points.len() > 1 {
                        let idx = owned_points[pt_cursor % owned_points.len()];
                        pt_cursor += 1;
                        Some(idx)
                    } else {
                        p0
                    }
                });
                defender_count += 1;
                self.assignments.insert(
                    (team, a.id),
                    DomRoleAssignment {
                        role: DomRole::PointsDefender,
                        escort_owner: None,
                        defend_points: [p0, p1],
                    },
                );
            } else if prev.role == DomRole::FreeWalker
                && !escort_assigned
                && let Some(lid) = leader
                && a.health > 25.0
                && effective > 70.0
            {
                escort_assigned = true;
                self.assignments.insert(
                    (team, a.id),
                    DomRoleAssignment {
                        role: DomRole::OwnerDefender,
                        escort_owner: Some(lid),
                        defend_points: [None, None],
                    },
                );
            } else if defender_count < max_defenders && !owned_points.is_empty() && prev.role == DomRole::FreeWalker {
                let p0 = Some(owned_points[pt_cursor % owned_points.len()]);
                pt_cursor += 1;
                let p1 = if owned_points.len() > 1 {
                    let v = Some(owned_points[pt_cursor % owned_points.len()]);
                    pt_cursor += 1;
                    v
                } else {
                    p0
                };
                defender_count += 1;
                self.assignments.insert(
                    (team, a.id),
                    DomRoleAssignment {
                        role: DomRole::PointsDefender,
                        escort_owner: None,
                        defend_points: [p0, p1],
                    },
                );
            } else if prev.role == DomRole::OwnerDefender && leader.is_some() {
                escort_assigned = true;
                self.assignments.insert(
                    (team, a.id),
                    DomRoleAssignment {
                        role: DomRole::OwnerDefender,
                        escort_owner: leader,
                        defend_points: [None, None],
                    },
                );
            } else {
                self.assignments.insert(
                    (team, a.id),
                    DomRoleAssignment {
                        role: if unowned_points > 0 {
                            DomRole::OtherAttacker
                        } else {
                            DomRole::FreeWalker
                        },
                        escort_owner: None,
                        defend_points: [None, None],
                    },
                );
            }
        }
    }
}

/// Exact OG `DOM_ATTACK_ENEMY_POINTS_Think` (`0x1009b150`) candidate point score.
/// Exact OG `AICallback_DOM_ATTACK_ENEMY_POINTS_Think` (`0x1009b150:151-245`) control-point score.
#[allow(clippy::too_many_arguments)]
pub fn dom_attack_enemy_points_score(
    hops_if_visible: Option<u8>,
    dist3: f32,
    is_neutral: bool,
    assigned_teammates: usize,
    in_recent_ring: bool,
    is_last_failed_point: bool,
    more_enemy_than_own: bool,
    hurt_damage: i32,
) -> f32 {
    if let Some(hops) = hops_if_visible {
        // When `pCVar14->nSearch_gen == g_nWaypoint_search_gen`, OG overwrites `flScore`
        // with `(64 - hops) * 180`, then applies teammate spread and recent-ring penalties.
        let mut s = (64i32 - i32::from(hops).min(64)) as f32 * 180.0;
        if assigned_teammates == 0 {
            s += 250.0;
        } else {
            s -= assigned_teammates as f32 * 200.0;
        }
        if in_recent_ring {
            s -= 350.0;
        }
        return s;
    }
    let mut s = 1000.0;
    if is_last_failed_point {
        s -= 1000.0;
    }
    if hurt_damage > 10 {
        s = -(hurt_damage as f32) * 800.0;
    }
    if more_enemy_than_own {
        s += 1000.0;
    }
    if is_neutral {
        s += 500.0;
    }
    if dist3 <= 1024.0 {
        s += dist3 * 2.0;
    }
    if dist3 <= 260.0 {
        s += 5800.0;
    }
    s
}

/// Exact OG `DOM_R_PointsDefender` (`0x1009b8d0`) full enemy + item score delta.
#[allow(clippy::too_many_arguments)]
pub fn dom_points_defender_full_score_delta(
    sent_type: i32,
    sent_subtype: i32,
    dist_to_defended_point: f32,
    bot_dist_to_point: f32,
    same_cluster: bool,
    adj_cluster: bool,
    is_main_or_parent_obj: bool,
    unarmed: bool,
) -> f32 {
    match sent_type {
        1 => {
            let mut s = if dist_to_defended_point < 1000.0 {
                dist_to_defended_point * 0.35
            } else {
                0.0
            };
            if same_cluster {
                s += 200.0;
            } else if adj_cluster {
                s += 150.0;
            }
            match sent_subtype {
                1 if unarmed => s -= 100.0,
                2 if dist_to_defended_point > 700.0 => {
                    let d = (dist_to_defended_point - 700.0) * 0.5;
                    s += if d > 300.0 { 300.0 - d } else { d };
                }
                3 if dist_to_defended_point < 1000.0 => {
                    s += dist_to_defended_point * 0.2;
                }
                4 if bot_dist_to_point > 600.0 => {
                    s += ((bot_dist_to_point - 600.0) * 0.5).min(700.0);
                }
                _ => {}
            }
            s
        }
        2 => -6000.0,
        6 => {
            let mut s = if is_main_or_parent_obj { -2500.0 } else { 0.0 };
            if dist_to_defended_point < 400.0 {
                s += 200.0;
            } else {
                s -= (dist_to_defended_point.min(1000.0) - 400.0) * 14.0;
            }
            if same_cluster {
                s += 200.0;
            } else if adj_cluster {
                s += 150.0;
            }
            s
        }
        _ => 0.0,
    }
}

/// Exact OG `DOM_OWNER_DEFENDER_Think` (`0x1009a580`) 3D distance check (`<= 500u`).
pub fn dom_owner_defender_point_in_range(owner_pos: [f32; 3], point_pos: [f32; 3]) -> bool {
    let dx = owner_pos[0] - point_pos[0];
    let dy = owner_pos[1] - point_pos[1];
    let dz = owner_pos[2] - point_pos[2];
    dx.abs() <= 500.0 && dy.abs() <= 500.0 && dz.abs() <= 500.0
        && dx * dx + dy * dy + dz * dz <= 250_000.0
}

/// Exact OG `ASS_R_Main` (`0x1009e850`) enemy score delta (`senttype 1`).
#[allow(clippy::too_many_arguments)]
pub fn ass_main_enemy_score_delta(
    subtype: i32,
    carrying_enemy_flag: bool,
    enemy_carries_own_flag: bool,
    dist_enemy_to_stand: f32,
    dist_enemy_to_flag: f32,
    same_cluster: bool,
    adj_cluster: bool,
) -> f32 {
    let mut s = if enemy_carries_own_flag { 250.0 } else { 0.0 };
    if dist_enemy_to_stand < 200.0 {
        s += dist_enemy_to_stand * 0.35;
    }
    if dist_enemy_to_flag < 300.0 {
        s += dist_enemy_to_flag * 0.35;
    }
    if same_cluster {
        s += 200.0;
    } else if adj_cluster {
        s += 150.0;
    }
    match subtype {
        2 if carrying_enemy_flag => s -= 3000.0,
        3 => {
            if carrying_enemy_flag { s -= 3450.0; }
            if enemy_carries_own_flag { s += 4500.0; }
        }
        4 => {
            if carrying_enemy_flag { s -= 2550.0; }
            if enemy_carries_own_flag { s -= 450.0; }
        }
        _ => {}
    }
    s
}

/// Exact OG `ASS_R_Main` (`0x1009e850`) `senttype 2` walk penalty.
pub fn ass_main_walk_score_delta(carrying_enemy_flag: bool, subtype: i32) -> f32 {
    if carrying_enemy_flag && subtype != 6 { -5000.0 } else { 0.0 }
}

/// Exact OG `ASS_R_BaseDefender` (`0x1009f040`) `senttype 1` combat delta.
/// Note subtype 4 is **negative** (`-min((d - 600) * 0.5, 700)`).
#[allow(clippy::too_many_arguments)]
pub fn ass_base_defender_enemy_score_delta(
    subtype: i32,
    dist_enemy_to_stand: f32,
    dist_bot_to_stand: f32,
    same_cluster: bool,
    adj_cluster: bool,
    enemy_carries_flag: bool,
    unarmed: bool,
) -> f32 {
    let mut s = if dist_enemy_to_stand < 1200.0 {
        (1200.0 - dist_enemy_to_stand) * 4.35
    } else {
        0.0
    };
    if same_cluster {
        s += 400.0;
    } else if adj_cluster {
        s += 250.0;
    }
    if enemy_carries_flag {
        s += 11_500.0;
    }
    match subtype {
        1 if unarmed => s -= 100.0,
        2 if dist_enemy_to_stand > 700.0 => {
            let d = (dist_enemy_to_stand - 700.0) * 0.5;
            s += if d > 300.0 { 300.0 - d } else { d };
        }
        3 if dist_enemy_to_stand < 1000.0 => {
            s += (1000.0 - dist_enemy_to_stand) * 2.0;
        }
        4 if dist_bot_to_stand > 600.0 => {
            s -= ((dist_bot_to_stand - 600.0) * 0.5).min(700.0);
        }
        _ => {}
    }
    s
}

/// Exact OG `ASS_BaseDefender_Think` (`0x1009db40`): return when `> 900u` and nav-stuck
/// (unless already pursuing dropped flag within `800u`).
pub fn ass_base_defender_should_return(
    dist_to_own_flag: f32,
    nav_stuck: bool,
    chasing_dropped_flag_within_800: bool,
) -> bool {
    dist_to_own_flag > 900.0 && nav_stuck && !chasing_dropped_flag_within_800
}

/// Exact OG `ASS_Carrier_Check` (`0x1009d3d0`) 4.0s cooldown.
pub fn ass_carrier_check_ready(last_time: f32, now: f32) -> bool {
    now - last_time >= 4.0
}

