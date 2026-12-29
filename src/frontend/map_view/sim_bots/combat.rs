use super::super::types::*;
use super::super::*;
use super::helpers::{
    bot_apply_og_aim_and_spread, bot_random_aim_offset, bot_turn_toward_yaw,
    bot_usable_weapons_mask, bot_weapon_aim_dot_threshold, bot_weapon_fire_cooldown,
    evaluate_bot_item_goal_score, pickup_kind_to_og_item_id, predict_bot_projectile_aim,
    resolve_projectile_lead_aim_point, rocket_fire_blocked_for_safety,
};
use super::{BotCombatOutcome, BotTickCtx, BotTickOut};

impl LoadedMap {
    pub(super) fn step_bot_combat(
        &self,
        index: usize,
        bot: &mut BotActor,
        start: [f32; 3],
        ctx: &BotTickCtx<'_>,
        snapshot: &[([f32; 3], bool, Option<Vec<u8>>)],
        out: &mut BotTickOut,
    ) -> BotCombatOutcome {
        let humans = ctx.humans;
        let team_game = ctx.team_game;
        let impossible = ctx.impossible;
        let dt = ctx.dt;
        let ctf = ctx.ctf;
        let rules = ctx.rules;
        let snapshot_vel = &ctx.snapshot_vel;
        let snapshot_yaw = &ctx.snapshot_yaw;
        let snapshot_combat = &ctx.snapshot_combat;
        let snapshot_weapons = &ctx.snapshot_weapons;
        let ctf_actors = &ctx.ctf_actors;
        let bot_damage = &mut out.bot_damage;
        let breakable_damage = &mut out.breakable_damage;
        let button_damage = &mut out.button_damage;
        let human_damage = &mut out.human_damage;
        let shots = &mut out.shots;
        let shot_yaws = &mut out.shot_yaws;
        let tick_fire_events = &mut out.tick_fire_events;
        let projectiles = &mut out.projectiles;
        let surface_sounds = &mut out.surface_sounds;
        let own_team = snapshot[index].2.as_deref();
        let own_team_enum = match own_team {
            Some(b"1") => Some(crate::engine::ctf::Team::Blue),
            Some(b"2") => Some(crate::engine::ctf::Team::Red),
            _ => None,
        };
        let find_human = |pid: crate::engine::sim::PlayerId| humans.iter().find(|h| h.id == pid);
            // Collect living enemy humans + bots.
            let mut candidates: Vec<(BotTarget, [f32; 3])> = Vec::new();
            for h in humans {
                if h.notarget || h.health <= 0.0 { continue; }
                let h_team = h.team.unwrap_or(crate::engine::ctf::Team::Blue);
                if team_game && own_team_enum == Some(h_team) { continue; }
                candidates.push((BotTarget::Human(h.id), h.feet));
            }
            for (other, (feet, alive, team)) in snapshot.iter().enumerate() {
                if other == index || !alive { continue; }
                if team_game && own_team.is_some() && own_team == team.as_deref() { continue; }
                candidates.push((BotTarget::Bot(other), *feet));
            }
            // Compute DOM escort/role flags from stateful `DOM_Commander_Think` (`0x100983e0`).
            let bot_dom_team = if own_team == Some(b"2") { 2u8 } else { 1u8 };
            let dom_assignment = if team_game && !self.dom_points.is_empty() {
                Some(self.dom_commander.assignment(bot_dom_team, index + 1))
            } else {
                None
            };
            let dom_escort_owner: Option<usize> = dom_assignment
                .filter(|a| a.role == crate::engine::bot_logic::DomRole::OwnerDefender)
                .and_then(|a| a.escort_owner)
                .and_then(|id| if id == 0 { None } else { Some(id - 1) });
            let dom_escort_owner_id: Option<usize> = dom_assignment
                .filter(|a| a.role == crate::engine::bot_logic::DomRole::OwnerDefender)
                .and_then(|a| a.escort_owner);
            let dom_is_points_defender = dom_assignment
                .is_some_and(|a| a.role == crate::engine::bot_logic::DomRole::PointsDefender);
            let dom_is_other_attacker = dom_assignment
                .is_some_and(|a| a.role == crate::engine::bot_logic::DomRole::OtherAttacker);
            let dom_is_attack_enemy_points = dom_assignment
                .is_some_and(|a| a.role == crate::engine::bot_logic::DomRole::AttackEnemyPoints);
            let dom_defend_points = dom_assignment
                .map_or([None, None], |a| a.defend_points);
            let bot_landing_active = !bot.on_ground && bot.water_level == 0 && bot.velocity[2] < -100.0;
            let bot_ctf_role_info = ctf.and_then(|ctf| {
                let team = match own_team {
                    Some(b"1") => crate::engine::ctf::Team::Blue,
                    Some(b"2") => crate::engine::ctf::Team::Red,
                    _ => return None,
                };
                let actor = crate::engine::ctf::Actor {
                    id: index + 1,
                    team,
                    position: bot.feet,
                    alive: true,
                    deaths: bot.deaths,
                };
                let role = ctf.assign_role(&ctf_actors, actor);
                Some((team, role, ctf.bases[team.index()]))
            });
            let nearest_cluster_for_pos = |pos: [f32; 3]| -> Option<usize> {
                if self.bot_patrol_graph.is_empty() || self.bot_refpoint_clusters.is_empty() {
                    return None;
                }
                let rp_idx = self
                    .bot_patrol_graph
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        let da = (a.origin[0] - pos[0]).powi(2)
                            + (a.origin[1] - pos[1]).powi(2)
                            + (a.origin[2] - pos[2]).powi(2);
                        let db = (b.origin[0] - pos[0]).powi(2)
                            + (b.origin[1] - pos[1]).powi(2)
                            + (b.origin[2] - pos[2]).powi(2);
                        da.total_cmp(&db)
                    })
                    .map(|(i, _)| i)?;
                self.bot_patrol_graph[rp_idx]
                    .cluster_idx
                    .or_else(|| {
                        self.bot_refpoint_clusters
                            .iter()
                            .position(|c| c.points.contains(&rp_idx))
                    })
                    .or_else(|| {
                        self.bot_refpoint_clusters
                            .iter()
                            .enumerate()
                            .min_by(|(_, a), (_, b)| {
                                let da = (a.origin[0] - pos[0]).powi(2)
                                    + (a.origin[1] - pos[1]).powi(2)
                                    + (a.origin[2] - pos[2]).powi(2);
                                let db = (b.origin[0] - pos[0]).powi(2)
                                    + (b.origin[1] - pos[1]).powi(2)
                                    + (b.origin[2] - pos[2]).powi(2);
                                da.total_cmp(&db)
                            })
                            .map(|(i, _)| i)
                    })
            };
            bot.combat_target_elapsed = (bot.combat_target_elapsed + dt).min(10.0);
            let player_targeting_me = humans
                .iter()
                .any(|h| h.health > 0.0 && h.aimed_bot == Some(index));
            let visible_enemies: Vec<(BotTarget, [f32; 3], f32)> = candidates
                .into_iter()
                .filter_map(|(id, feet)| {
                    let target = [feet[0], feet[1], feet[2] + PLAYER_EYE_HEIGHT];
                    let delta: [f32; 3] = std::array::from_fn(|i| target[i] - start[i]);
                    let dist = delta.iter().map(|x| x * x).sum::<f32>().sqrt();
                    if dist <= 1.0
                        || self.trace_ray(start, delta.map(|v| v / dist), dist).is_some()
                    {
                        return None;
                    }
                    Some((id, delta, dist))
                })
                .collect();
            // Update `C_EnemyState` (`0x100a4ba0`/`0x100a50e0`) belief memory.
            let now_es = self.last_time.get();
            for st in bot.ai.enemy_states.values_mut() {
                st.visible_now = false;
                if now_es >= st.attacker_expire_time {
                    st.attacker_target = None;
                }
            }
            for &(eid, edelta, _edist) in &visible_enemies {
                let epos = [start[0] + edelta[0], start[1] + edelta[1], start[2] + edelta[2]];
                let (ehp, e_tgt) = match eid {
                    BotTarget::Bot(oidx) => (snapshot_combat[oidx].0 as f32, snapshot_combat[oidx].1),
                    BotTarget::Human(pid) => match find_human(pid) {
                        Some(h) if h.health > 0.0 => (h.health, h.aimed_bot.map(BotTarget::Bot)),
                        Some(h) => (h.health, None),
                        None => (0.0, None),
                    },
                };
                let st = bot.ai.enemy_states.entry(eid).or_default();
                st.last_seen_pos = epos;
                st.last_visible_time = now_es;
                st.visible_now = true;
                st.estimated_hp = ehp.max(2.0);
                if let Some(et) = e_tgt {
                    st.attacker_target = Some(et);
                    st.attacker_expire_time = now_es + 5.0;
                }
            }
            // `S_CheckAttack` (`0x100c56c0`): turn toward an out-of-LOS attacker when within skill threshold.
            if visible_enemies.is_empty() {
                let (sy, cy) = bot.yaw.to_radians().sin_cos();
                for (oidx, (ofeet, oalive, oteam)) in snapshot.iter().enumerate() {
                    if oidx == index || !*oalive || (team_game && oteam.as_deref() == own_team) {
                        continue;
                    }
                    if snapshot_combat[oidx].1 == Some(BotTarget::Bot(index)) {
                        let dx = ofeet[0] - bot.feet[0];
                        let dy = ofeet[1] - bot.feet[1];
                        let dist = dx.hypot(dy);
                        let dot = if dist > 1e-3 { (dx * cy + dy * sy) / dist } else { 1.0 };
                        if crate::engine::bot_logic::check_attack_awareness(dist, dot) {
                            bot.ai.last_attacker_alert_pos = Some(*ofeet);
                            let st = bot.ai.enemy_states.entry(BotTarget::Bot(oidx)).or_default();
                            st.last_seen_pos = *ofeet;
                            break;
                        }
                    }
                }
            } else {
                bot.ai.last_attacker_alert_pos = None;
            }
            // Per-bot `R_*_Fighting` (`0x10079850`..`0x10091900`, `0x100c26d0`) target-switch hysteresis.
            let curr_entry = bot
                .combat_target
                .and_then(|cid| visible_enemies.iter().find(|e| e.0 == cid).copied());
            let selected = visible_enemies
                .iter().copied()
                .max_by(|a, b| {
                    let score = |cand: &(BotTarget, [f32; 3], f32)| -> f32 {
                        let same_target = Some(cand.0) == bot.combat_target;
                        let mut s = match bot.ideal_profile.fighting_proc {
                            crate::engine::bot_logic::BotItemPersona::Generic => {
                                let mut v = -200.0;
                                if same_target {
                                    v += 300.0;
                                } else if bot.combat_target.is_some() && bot.combat_target_elapsed < 2.0 {
                                    v -= (2.0 - bot.combat_target_elapsed) * 2600.0;
                                }
                                v
                            }
                            crate::engine::bot_logic::BotItemPersona::Mario => {
                                if same_target {
                                    200.0
                                } else {
                                    let mut v = -200.0;
                                    if bot.combat_target.is_some() && bot.combat_target_elapsed < 2.0 {
                                        v -= (2.0 - bot.combat_target_elapsed) * 900.0;
                                    }
                                    v
                                }
                            }
                            _ => -200.0,
                        };
                        let (targeting_me, enemy_hp, enemy_frags) = match cand.0 {
                            BotTarget::Bot(oidx) => {
                                let (ehp, etgt, efrags) = snapshot_combat[oidx];
                                (etgt == Some(BotTarget::Bot(index)), ehp as f32, efrags as i32)
                            }
                            BotTarget::Human(pid) => match find_human(pid) {
                                Some(h) => (h.health > 0.0 && h.aimed_bot == Some(index), h.health, 0),
                                None => (false, 0.0, 0),
                            },
                        };
                        let cand_visible = bot
                            .ai
                            .enemy_states
                            .get(&cand.0)
                            .is_some_and(|st| st.visible_now);
                        if let Some((curr_id, curr_delta, curr_d)) = curr_entry
                            && cand.0 != curr_id
                        {
                            // Exact OG `R_*_Fighting`: penalize/weight switching FROM bot TO human.
                            if matches!((curr_id, cand.0), (BotTarget::Bot(_), BotTarget::Human(_))) {
                                let d1 = bot
                                    .roster
                                    .option(b"s")
                                    .and_then(|v| std::str::from_utf8(v).ok())
                                    .and_then(|v| v.parse::<u8>().ok())
                                    .unwrap_or(5)
                                    .min(9) as f32;
                                s += match bot.ideal_profile.fighting_proc {
                                    crate::engine::bot_logic::BotItemPersona::Baster => d1 * 19.0 - 100.0,
                                    crate::engine::bot_logic::BotItemPersona::Mario => d1 * 25.0 - 100.0,
                                    crate::engine::bot_logic::BotItemPersona::Lr300 => d1 * 5.0 - 50.0,
                                    crate::engine::bot_logic::BotItemPersona::Ron => d1 * 22.0 - 120.0,
                                    crate::engine::bot_logic::BotItemPersona::Gregor => d1 * 28.0 - 100.0,
                                    crate::engine::bot_logic::BotItemPersona::Generic => d1 * 150.0 - 200.0,
                                };
                            }
                            let (curr_targeting_me, curr_frags) = match curr_id {
                                BotTarget::Bot(oidx) => {
                                    let (_, etgt, efrags) = snapshot_combat[oidx];
                                    (etgt == Some(BotTarget::Bot(index)), efrags as i32)
                                }
                                BotTarget::Human(pid) => {
                                    let tgt = find_human(pid).is_some_and(|h| h.health > 0.0 && h.aimed_bot == Some(index));
                                    (tgt, 0)
                                }
                            };
                            let curr_d2 = curr_d * curr_d;
                            let cand_d2 = cand.2 * cand.2;
                            s += crate::engine::bot_logic::fighting_enemy_score_delta_for_persona(
                                bot.ideal_profile.fighting_proc,
                                curr_d2,
                                cand_d2,
                                true,
                                true,
                                curr_targeting_me,
                                targeting_me,
                                curr_frags,
                                enemy_frags,
                            );
                            let resolve_weapons = |eid: BotTarget| -> (usize, [bool; 9], [i32; 9]) {
                                match eid {
                                    BotTarget::Bot(idx) => snapshot_weapons[idx],
                                    BotTarget::Human(pid) => {
                                        let w = find_human(pid).map_or(0, |h| h.active_weapon).min(8);
                                        let mut ow = [false; 9];
                                        let mut am = [0i32; 9];
                                        ow[w] = true;
                                        am[if w == 8 { 6 } else { w }] = 100;
                                        (w, ow, am)
                                    }
                                }
                            };
                            let (cw, cow, cam) = resolve_weapons(curr_id);
                            let (aw, aow, aam) = resolve_weapons(cand.0);
                            let curr_pwr = crate::engine::bot_logic::evaluate_enemy_threat_power(
                                curr_delta, cw, &cow, &cam,
                            );
                            let cand_pwr = crate::engine::bot_logic::evaluate_enemy_threat_power(
                                cand.1, aw, &aow, &aam,
                            );
                            let d_ratio = if curr_d2 > 1e-3 {
                                (cand_d2 / curr_d2).clamp(0.1, 10.0)
                            } else {
                                1.0
                            };
                            s += crate::engine::bot_logic::fighting_enemy_threat_power_delta(
                                curr_pwr, cand_pwr, d_ratio,
                            );
                            let skill_d3 = bot
                                .roster
                                .option(b"s")
                                .and_then(|v| std::str::from_utf8(v).ok())
                                .and_then(|v| v.parse::<u8>().ok())
                                .or(bot.ideal_profile.base_skill_override)
                                .unwrap_or(5)
                                .min(9);
                            s += crate::engine::bot_logic::fighting_skill_hysteresis_delta(
                                bot.ideal_profile.fighting_proc,
                                bot.combat_target_elapsed,
                                skill_d3,
                            );
                            if let (Some(curr_st), Some(cand_st)) = (
                                bot.ai.enemy_states.get(&curr_id),
                                bot.ai.enemy_states.get(&cand.0),
                            ) {
                                s += crate::engine::bot_logic::fighting_eff_hp_delta(
                                    curr_st.estimated_hp,
                                    cand_st.estimated_hp,
                                );
                                s += crate::engine::bot_logic::fighting_non_visible_candidate_penalty(
                                    cand_st.visible_now,
                                );
                                if bot.ideal_profile.fighting_proc == crate::engine::bot_logic::BotItemPersona::Lr300
                                    && let BotTarget::Bot(cand_idx) = cand.0
                                    && let Some(BotTarget::Bot(tidx)) = snapshot_combat[cand_idx].1
                                    && tidx != index
                                {
                                    let cand_pos = snapshot[cand_idx].0;
                                    let tgt_pos = snapshot[tidx].0;
                                    let d_cand_tgt = (cand_pos[0] - tgt_pos[0])
                                        .hypot(cand_pos[1] - tgt_pos[1])
                                        .hypot(cand_pos[2] - tgt_pos[2]);
                                    s += crate::engine::bot_logic::lr300_fighting_third_party_delta(
                                        cand.2,
                                        d_cand_tgt,
                                        false,
                                    );
                                }
                            }
                        }
                        s += crate::engine::bot_logic::fighting_control_enemy_score_delta_for_persona(
                            bot.ideal_profile.fighting_control_proc,
                            targeting_me,
                            bot.health as f32,
                            enemy_hp,
                            bot.frags as i32,
                            enemy_frags,
                            cand.1[2],
                            cand.2,
                            cand_visible,
                        );
                        if let Some(owner_idx) = dom_escort_owner {
                            let (targeting_teammate, targeting_owner) = match cand.0 {
                                BotTarget::Bot(oidx) => match snapshot_combat[oidx].1 {
                                    Some(BotTarget::Bot(tidx)) => {
                                        let same_team = snapshot[tidx].2.as_deref() == own_team;
                                        (same_team, tidx == owner_idx)
                                    }
                                    _ => (false, false),
                                },
                                BotTarget::Human(_) => (false, false),
                            };
                            s += crate::engine::bot_logic::dom_owner_defender_enemy_score_delta(
                                targeting_teammate,
                                targeting_owner,
                                0,
                            );
                        }
                        if dom_is_other_attacker {
                            let targeting_teammate = match cand.0 {
                                BotTarget::Bot(oidx) => matches!(
                                    snapshot_combat[oidx].1,
                                    Some(BotTarget::Bot(tidx)) if snapshot[tidx].2.as_deref() == own_team
                                ),
                                BotTarget::Human(_) => false,
                            };
                            s += crate::engine::bot_logic::dom_other_attacker_score_delta(
                                1,
                                1,
                                targeting_teammate,
                            );
                        }
                        if let (Some(ctf_ref), Some((team, role, own_stand))) = (ctf, bot_ctf_role_info) {
                            let enemy_pos = [start[0] + cand.1[0], start[1] + cand.1[1], start[2] + cand.1[2]];
                            let enemy_idx = if team == crate::engine::ctf::Team::Blue { 1 } else { 0 };
                            let d_enemy_stand = (enemy_pos[0] - own_stand[0])
                                .hypot(enemy_pos[1] - own_stand[1])
                                .hypot(enemy_pos[2] - own_stand[2]);
                            let (same_c, adj_c) = match (
                                nearest_cluster_for_pos(enemy_pos),
                                nearest_cluster_for_pos(own_stand),
                            ) {
                                (Some(ec), Some(sc)) if ec == sc => (true, false),
                                (Some(ec), Some(sc)) => (
                                    false,
                                    self.bot_refpoint_clusters[sc].neighbor_clusters.contains(&ec),
                                ),
                                _ => (false, false),
                            };
                            let enemy_carries_own = matches!(
                                ctf_ref.flags[team.index()],
                                crate::engine::ctf::FlagState::Carried { actor: id, .. }
                                    if cand.0.bot_index().is_some_and(|oidx| id == oidx + 1)
                            );
                            let bot_carries_enemy = matches!(
                                ctf_ref.flags[enemy_idx],
                                crate::engine::ctf::FlagState::Carried { actor: id, .. }
                                    if id == index + 1
                            );
                            if ctf_ref.assault {
                                let flag_pos = ctf_ref.position(team);
                                let d_enemy_flag = (enemy_pos[0] - flag_pos[0])
                                    .hypot(enemy_pos[1] - flag_pos[1])
                                    .hypot(enemy_pos[2] - flag_pos[2]);
                                s += crate::engine::bot_logic::ass_main_enemy_score_delta(
                                    1,
                                    bot_carries_enemy,
                                    enemy_carries_own,
                                    d_enemy_stand,
                                    d_enemy_flag,
                                    same_c,
                                    adj_c,
                                );
                            } else {
                                s += crate::engine::bot_logic::ctf_main_enemy_score_delta(
                                    1,
                                    bot_carries_enemy,
                                    enemy_carries_own,
                                    d_enemy_stand,
                                    same_c,
                                    adj_c,
                                );
                            }
                            match role {
                                crate::engine::ctf::CtfRole::Carrier => {
                                    let (cd, _abort) = crate::engine::bot_logic::ctf_carrier_enemy_score_delta(
                                        1,
                                        targeting_me,
                                        !bot_carries_enemy,
                                        matches!(ctf_ref.flags[team.index()], crate::engine::ctf::FlagState::Carried { .. }),
                                    );
                                    s += if ctf_ref.assault {
                                        crate::engine::bot_logic::ass_carrier_score_delta(1, 1, bot.ai.carrier_stuck_count)
                                    } else {
                                        cd
                                    };
                                }
                                crate::engine::ctf::CtfRole::FlagReturn => {
                                    s += if ctf_ref.assault {
                                        crate::engine::bot_logic::ass_flag_return_score_delta(
                                            1, 1, false, false, false, bot.stuck_time > 0.5,
                                            enemy_carries_own, enemy_carries_own, false, false,
                                        )
                                    } else {
                                        crate::engine::bot_logic::ctf_flag_return_enemy_score_delta(enemy_carries_own)
                                    };
                                }
                                crate::engine::ctf::CtfRole::BaseDefender => {
                                    let d_bot = (bot.feet[0] - own_stand[0])
                                        .hypot(bot.feet[1] - own_stand[1])
                                        .hypot(bot.feet[2] - own_stand[2]);
                                    if ctf_ref.assault {
                                        let unarmed = bot_usable_weapons_mask(bot, rules.sonic_shot_size) == 0;
                                        s += crate::engine::bot_logic::ass_base_defender_enemy_score_delta(
                                            1, d_enemy_stand, d_bot, same_c, adj_c, enemy_carries_own, unarmed,
                                        );
                                    } else {
                                        s += crate::engine::bot_logic::ctf_base_defender_enemy_score_delta(
                                            1,
                                            d_enemy_stand,
                                            d_bot,
                                            same_c,
                                            adj_c,
                                            enemy_carries_own,
                                            bot.owned_weapons[1..].iter().any(|&w| w),
                                        );
                                    }
                                }
                                crate::engine::ctf::CtfRole::CarrierDefender => {
                                    let friendly_carrier_id = match ctf_ref.flags[enemy_idx] {
                                        crate::engine::ctf::FlagState::Carried { actor: id, .. } => Some(id),
                                        _ => None,
                                    };
                                    let enemy_target_id = cand.0.bot_index().and_then(|oidx| snapshot_combat[oidx].1);
                                    let (tgt_teammate, tgt_carrying_enemy_flag, tgt_matches_carrier) =
                                        match enemy_target_id {
                                            Some(BotTarget::Bot(tidx)) => {
                                                let is_tm = snapshot[tidx].2.as_deref() == own_team;
                                                let is_carrier = friendly_carrier_id == Some(tidx + 1);
                                                (is_tm, is_carrier, is_carrier)
                                            }
                                            Some(BotTarget::Human(_)) => {
                                                let is_tm = own_team == Some(b"1");
                                                let is_carrier = friendly_carrier_id == Some(0);
                                                (is_tm, is_carrier, is_carrier)
                                            }
                                            None => (false, false, false),
                                        };
                                    s += if ctf_ref.assault {
                                        crate::engine::bot_logic::ass_carrier_defender_enemy_score_delta(
                                            1,
                                            tgt_teammate,
                                            tgt_carrying_enemy_flag,
                                            tgt_matches_carrier,
                                        )
                                    } else {
                                        crate::engine::bot_logic::ctf_carrier_defender_enemy_score_delta(
                                            1,
                                            tgt_teammate,
                                            tgt_carrying_enemy_flag,
                                            tgt_matches_carrier,
                                        )
                                    };
                                }
                            }
                        }
                        if bot_landing_active {
                            s += crate::engine::bot_logic::r_landing_score_delta(1, 1);
                        }
                        s
                    };
                    score(a)
                        .total_cmp(&score(b))
                        .then_with(|| b.0.bot_index().is_some().cmp(&a.0.bot_index().is_some()))
                });
            if let Some((new_id, _, _)) = selected {
                if bot.combat_target != Some(new_id) {
                    bot.combat_target = Some(new_id);
                    bot.combat_target_elapsed = 0.0;
                    bot.fighting_pros_target = None;
                }
            } else {
                bot.combat_target = None;
                bot.combat_target_elapsed = 2.0;
                bot.fighting_pros_target = None;
            }
            let mut wish = [0.0; 2];
            let trace_wp: Option<[f32; 3]> = None;
            if let Some((target_id, delta, target_dist)) = selected {
                bot.last_enemy_pos = Some([start[0] + delta[0], start[1] + delta[1], start[2] + delta[2]]);
                bot.last_enemy_lost_time = 0.0;
                let horizontal = delta[0].hypot(delta[1]);
                let skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                    .and_then(|s| s.parse::<u8>().ok())
                    .or(bot.ideal_profile.base_skill_override)
                    .unwrap_or(0)
                    .min(9);
                let eval_combat = crate::engine::bot_logic::evaluate_bot_combat_weapons_and_profiles(
                    &crate::engine::bot_logic::CombatWeaponEvalInput {
                        persona: bot.ideal_profile.fighting_check_proc,
                        health: bot.health as f32,
                        distance: target_dist,
                        dz_bot_minus_enemy: -delta[2],
                        visible: true,
                        active_weapon: bot.active_weapon,
                        owned_weapons: bot.owned_weapons,
                        ammo: bot.ammo,
                        skill,
                        gravity: self.gravity,
                        sonic_shot_size: rules.sonic_shot_size,
                        pistol_hspread: rules.pistol_hspread,
                        pistol_vspread: rules.pistol_vspread,
                        shotgun_hspread: rules.shotgun_hspread,
                        shotgun_vspread: rules.shotgun_vspread,
                        max_lead_dist: 4000.0,
                    },
                );
                if horizontal > 1.0 {
                    let target_yaw = delta[1].atan2(delta[0]).to_degrees();
                    // `UpdateBotMovementAndAimControls` (`0x100ce580`): clamp yaw turn rate (`32 deg` / 30Hz tick).
                    let max_turn = (32.0 * (dt * 30.0).max(0.5)).min(180.0);
                    bot.yaw = bot_turn_toward_yaw(bot.yaw, target_yaw, max_turn);
                    // Exact OG `S_DuringSooting` (`+100.0`) vs `S_NewEvas`/`S_NewPros`/`S_NewDuel`
                    // (`0..30`): when `OB_TakeItem` (`R_*_TakeItem` `0x10079460..0x100c23e0`),
                    // `DOM_OB_Check_Point` (`DOM_R_CHECK_POINT` `0x1009be30`, `-6000.0`), or
                    // `CTF_OB_Carrier` (`CTF_R_Carrier` `0x100967d0`, `-700.0`) is active, keep
                    // executing the objective's movement while aiming and shooting at `selected`.
                    let mut combat_move_penalty = 0.0f32;
                    if let Some(prev_pickup) = bot.active_pickup_target {
                        if let Some(p) = self.pickups.iter().find(|p| p.origin == prev_pickup && p.respawn_timer <= 0.0) {
                            let cur_item_id = pickup_kind_to_og_item_id(&p.kind);
                            let cur_dist = (p.origin[0] - bot.feet[0])
                                .hypot(p.origin[1] - bot.feet[1])
                                .hypot(p.origin[2] - bot.feet[2]);
                            let has_usable_weapon = bot_usable_weapons_mask(bot, rules.sonic_shot_size) != 0;
                            let has_any_owned_weapon = bot.owned_weapons[1..].iter().any(|&w| w);
                            let eval_input = crate::engine::bot_logic::BotItemEvalInput {
                                health: bot.health as f32,
                                armor: bot.armor,
                                has_medipack: bot.medipacks > 0,
                                owned_weapons: bot.owned_weapons,
                                ammo: bot.ammo,
                                has_usable_weapon,
                                item_staleness: 0.0,
                                enemy_unseen_time: (self.rotator_time - bot.ai.spawn_time).max(0.0),
                                hurt_damage: 0.0,
                                sonic_shot_size: rules.sonic_shot_size,
                            };
                            let cur_goal_score = bot
                                .ideal_profile
                                .base_get_item_proc
                                .evaluate_item_goal(cur_item_id, &eval_input)
                                .flatten()
                                .unwrap_or_else(|| evaluate_bot_item_goal_score(bot, cur_item_id));
                            let has_valid_nav = !bot.active_nav_path.is_empty()
                                && bot.nav_path_cursor < bot.active_nav_path.len();
                            let rem_hops = bot
                                .active_nav_path
                                .len()
                                .saturating_sub(bot.nav_path_cursor) as i32;
                            combat_move_penalty += crate::engine::bot_logic::take_item_combat_movement_penalty_for_persona(
                                bot.ideal_profile.take_item_proc,
                                cur_dist,
                                cur_goal_score,
                                cur_item_id as i32,
                                bot.health as f32,
                                has_usable_weapon,
                                has_any_owned_weapon,
                                has_valid_nav,
                                bot.active_nav_path.len() <= 1 && has_valid_nav,
                                rem_hops,
                            );
                        }
                    } else if team_game && !self.dom_points.is_empty() && bot.dom_active_point.is_some() {
                        combat_move_penalty -= 6000.0;
                    } else if let Some(ctf_ref) = ctf {
                        if let Some(team) = match own_team {
                            Some(b"1") => Some(crate::engine::ctf::Team::Blue),
                            Some(b"2") => Some(crate::engine::ctf::Team::Red),
                            _ => None,
                        } {
                            let actor = crate::engine::ctf::Actor {
                                id: index + 1,
                                team,
                                position: bot.feet,
                                alive: true,
                                deaths: bot.deaths,
                            };
                            if ctf_ref.assign_role(&ctf_actors, actor) == crate::engine::ctf::CtfRole::Carrier {
                                combat_move_penalty -= 700.0;
                            }
                        }
                    }
                    let skill_for_combat = skill;
                    {
                        let usable_mask = bot_usable_weapons_mask(bot, rules.sonic_shot_size);
                        let enemy_hp = match target_id {
                            BotTarget::Bot(id) => snapshot_combat.get(id).map_or(0.0, |c| c.0 as f32),
                            BotTarget::Human(pid) => find_human(pid).map_or(0.0, |h| h.health),
                        };
                        let submode_bias = crate::engine::bot_logic::base_get_item_combat_score_delta(
                            bot.ideal_profile.base_get_item_proc,
                            2,
                            bot.health as f32,
                            bot.armor,
                            usable_mask,
                            100.0,
                            enemy_hp,
                            100.0,
                            true,
                        );
                        if submode_bias < -500.0 && bot.active_pickup_target.is_some() {
                            combat_move_penalty += submode_bias;
                        }
                    }
                    // Exact OG `R_Baster_BaseOrgCtrl` (`0x1007a100:64-77`): suppress category-1
                    // combat movement subtypes `2..=4` when airborne/falling with main objective.
                    let airborne_with_main_obj = self.is_bot_airborne_or_falling(bot)
                        && (bot.combat_target.is_some()
                            || bot.active_pickup_target.is_some()
                            || bot.ctf_defend_returning);
                    combat_move_penalty += crate::engine::bot_logic::base_org_ctrl_airborne_action_penalty(
                        bot.ideal_profile.base_org_ctrl_proc,
                        1,
                        2,
                        airborne_with_main_obj,
                    );
                    if bot.ai.combat_submode.is_none()
                        || !crate::engine::bot_logic::check_combat_submode_valid(
                            bot.ai.combat_submode.unwrap(),
                            bot.ai.combat_start_dist,
                            target_dist,
                            true,
                            0.0,
                        )
                    {
                        bot.ai.combat_submode = Some(eval_combat.selected_profile);
                        bot.ai.combat_start_dist = target_dist.max(100.0);
                        bot.ai.combat_submode_timer = 0.0;
                    }
                    bot.ai.combat_submode_timer += dt;
                    bot.ai.combat_pros_staleness += dt;
                    if combat_move_penalty >= -70.0 {
                        let prof = &bot.ideal_profile;
                        let active_mode = bot.ai.combat_submode.unwrap_or(eval_combat.selected_profile);
                        let enemy_feet = match target_id {
                            BotTarget::Bot(tid) => snapshot[tid].0,
                            BotTarget::Human(pid) => find_human(pid).map_or([0.0; 3], |h| h.feet),
                        };
                        let enemy_pos_30 = [enemy_feet[0], enemy_feet[1], enemy_feet[2] + 30.0];
                        let enemy_fwd = match target_id {
                            BotTarget::Bot(tid) => {
                                let (sy, cy) = snapshot_yaw[tid].to_radians().sin_cos();
                                [cy, sy, 0.0]
                            }
                            BotTarget::Human(_) => if target_dist > 1e-4 {
                                [-delta[0] / target_dist, -delta[1] / target_dist, -delta[2] / target_dist]
                            } else { [1.0, 0.0, 0.0] },
                        };
                        let mut rng_ev = self.last_time.get().to_bits()
                            ^ (index as u32).wrapping_mul(0x9e37_79b9)
                            ^ (bot.ai.combat_submode_timer.to_bits());
                        // `FightingEvas_Think` (`0x100bcc60`) / `FightingPros_Think` (`0x100bde10`)
                        // timed/6.5% random strafe-side flip.
                        let flip_period = (10.0 - skill_for_combat as f32) * 0.02 + 0.4
                            + if skill_for_combat >= 8 { (lcg_unit_f32(&mut rng_ev) * 2.0 - 1.0) * 0.2 } else { 0.0 };
                        bot.ai.combat_strafe_flip_timer += dt;
                        if bot.ai.combat_strafe_flip_timer >= flip_period && lcg_unit_f32(&mut rng_ev) > 0.935 {
                            bot.strafe_side = !bot.strafe_side;
                            bot.ai.combat_strafe_flip_timer = 0.0;
                        }
                        if active_mode == crate::engine::bot_logic::CombatSubMode::Evas
                            && bot.health < 25 && bot.medipacks == 0
                        {
                            // Per-bot `*_FightingEvas_GetTargetsFild` (`0x100772a0`..`0x100bc760`).
                            let other_enemies: Vec<[f32; 3]> = visible_enemies.iter()
                                .filter(|e| e.0 != target_id)
                                .map(|e| [start[0] + e.1[0], start[1] + e.1[1], start[2] + e.1[2]])
                                .collect();
                            let evas_wp = if !self.bot_patrol_graph.is_empty() {
                                crate::engine::bot_logic::select_fighting_evas_waypoint(
                                    prof.fighting_evas_targets_proc,
                                    &self.bot_patrol_graph,
                                    bot.feet,
                                    bot.water_level > 0,
                                    enemy_feet,
                                    &other_enemies,
                                )
                            } else { None };
                            if let Some(wp) = evas_wp {
                                let wx = wp[0] - bot.feet[0];
                                let wy = wp[1] - bot.feet[1];
                                let wd = wx.hypot(wy);
                                if wd > 24.0 {
                                    wish = [wx / wd, wy / wd];
                                }
                            } else {
                                let back = [-(delta[0] / horizontal), -(delta[1] / horizontal)];
                                if self.bot_strafe_clear(bot.feet, back) {
                                    wish = back;
                                }
                            }
                        } else if active_mode == crate::engine::bot_logic::CombatSubMode::Pros {
                            // Per-bot `*_FightingPros_GetTargetsFild` (`0x100778b0`..`0x100bd5e0`)
                            // with `1.0s` hold & arrival latch to prevent Voronoi oscillation.
                            let cached = bot.fighting_pros_target.map(|(wp, rem)| {
                                let rem = rem - dt;
                                if rem > 0.0 {
                                    bot.fighting_pros_target = Some((wp, rem));
                                    Some(wp)
                                } else {
                                    bot.fighting_pros_target = None;
                                    None
                                }
                            }).flatten();
                            let tactical = match cached {
                                Some(wp_opt) => wp_opt,
                                None => {
                                    if !self.bot_patrol_graph.is_empty() && target_dist > 1e-4 {
                                        let picked = crate::engine::bot_logic::select_fighting_pros_waypoint_for_persona(
                                            prof.fighting_pros_targets_proc,
                                            &self.bot_patrol_graph,
                                            bot.feet,
                                            bot.water_level > 0,
                                            enemy_pos_30,
                                            enemy_fwd,
                                            eval_combat.selected_weapon,
                                            &prof.fighting_pros,
                                        );
                                        if let Some(wp) = picked {
                                            bot.fighting_pros_target = Some((Some(wp), 1.0));
                                        }
                                        picked
                                    } else {
                                        None
                                    }
                                }
                            };
                            if let Some(wp) = tactical {
                                let wx = wp[0] - bot.feet[0];
                                let wy = wp[1] - bot.feet[1];
                                let wd = wx.hypot(wy);
                                if wd > 24.0 {
                                    wish = [wx / wd, wy / wd];
                                } else {
                                    if let Some((_, rem)) = bot.fighting_pros_target {
                                        bot.fighting_pros_target = Some((None, rem));
                                    }
                                    wish = [delta[0] / horizontal, delta[1] / horizontal];
                                }
                            } else {
                                wish = [delta[0] / horizontal, delta[1] / horizontal];
                            }
                        } else if active_mode == crate::engine::bot_logic::CombatSubMode::Duel
                            && horizontal > 256.0
                            && !self.bot_patrol_graph.is_empty()
                        {
                            // Per-bot `*_FightingDuel_GetTargetsFild` (`0x10077fc0`..`0x100be8f0`).
                            let cached = bot.fighting_pros_target.map(|(wp, rem)| {
                                let rem = rem - dt;
                                if rem > 0.0 {
                                    bot.fighting_pros_target = Some((wp, rem));
                                    Some(wp)
                                } else {
                                    bot.fighting_pros_target = None;
                                    None
                                }
                            }).flatten();
                            let duel_wp = match cached {
                                Some(wp_opt) => wp_opt,
                                None => {
                                    let picked = crate::engine::bot_logic::select_fighting_duel_waypoint(
                                        prof.fighting_duel_targets_proc,
                                        &self.bot_patrol_graph,
                                        bot.feet,
                                        bot.water_level > 0,
                                        enemy_feet,
                                        enemy_fwd,
                                        eval_combat.selected_weapon,
                                    );
                                    if let Some(wp) = picked {
                                        bot.fighting_pros_target = Some((Some(wp), 1.0));
                                    }
                                    picked
                                }
                            };
                            if let Some(wp) = duel_wp {
                                let wx = wp[0] - bot.feet[0];
                                let wy = wp[1] - bot.feet[1];
                                let wd = wx.hypot(wy);
                                if wd > 24.0 {
                                    wish = [wx / wd, wy / wd];
                                } else if let Some((_, rem)) = bot.fighting_pros_target {
                                    bot.fighting_pros_target = Some((None, rem));
                                }
                            }
                        }
                        // Exact OG `FightingEvas_Think` (`0x100bcc60`: 50% back bias) /
                        // `FightingPros_Think` (`0x100bde10`: 10% back bias) close-range strafe.
                        if horizontal < 512.0 && bot.on_ground {
                            let enter_ok = bot.ai.combat_evas_active || lcg_unit_f32(&mut rng_ev) > 0.8;
                            if enter_ok {
                                bot.ai.combat_evas_active = true;
                                let fwd = [delta[0] / horizontal, delta[1] / horizontal];
                                let side = if bot.strafe_side { 1.0 } else { -1.0 };
                                let back_prob = if active_mode == crate::engine::bot_logic::CombatSubMode::Evas { 0.5 } else { 0.9 };
                                let blend_bias = if lcg_unit_f32(&mut rng_ev) > back_prob {
                                    -1.0
                                } else if horizontal > 180.0 {
                                    1.0
                                } else if horizontal < 100.0 {
                                    -1.0
                                } else {
                                    0.0
                                };
                                let make_evas = |s: f32| {
                                    let vx = -fwd[1] * s + fwd[0] * blend_bias;
                                    let vy = fwd[0] * s + fwd[1] * blend_bias;
                                    let l = vx.hypot(vy);
                                    if l > 1e-4 { [vx / l, vy / l] } else { [-fwd[1] * s, fwd[0] * s] }
                                };
                                let cand = make_evas(side);
                                let opp = make_evas(-side);
                                if self.bot_strafe_clear(bot.feet, cand) {
                                    wish = cand;
                                } else if self.bot_strafe_clear(bot.feet, opp) {
                                    bot.strafe_side = !bot.strafe_side;
                                    wish = opp;
                                } else {
                                    bot.strafe_side = !bot.strafe_side;
                                }
                            }
                        } else {
                            bot.ai.combat_evas_active = false;
                        }
                    }
                }
                let weapon_idx = eval_combat.selected_weapon;
                let target_pitch = if horizontal > 1.0 {
                    (-delta[2].atan2(horizontal).to_degrees()).clamp(-75.0, 75.0)
                } else {
                    0.0
                };
                let facing_dot = if horizontal > 1.0 {
                    let yaw_rad = bot.yaw.to_radians();
                    (yaw_rad.cos() * delta[0] + yaw_rad.sin() * delta[1]) / horizontal
                } else {
                    1.0
                };
                let aim_aligned = if weapon_idx == 8 {
                    // Exact OG `AICallback_SUPERSONIC_Fire_Check` (`0x100b5840:55-90`):
                    // Euclidean pitch/yaw angle error magnitude < 10.0 degrees.
                    let target_yaw = if horizontal > 1.0 {
                        delta[1].atan2(delta[0]).to_degrees()
                    } else {
                        bot.yaw
                    };
                    let mut dyaw = target_yaw - bot.yaw;
                    while dyaw > 180.0 { dyaw -= 360.0; }
                    while dyaw <= -180.0 { dyaw += 360.0; }
                    let mut dpitch = target_pitch - bot.aim_pitch;
                    while dpitch > 180.0 { dpitch -= 360.0; }
                    while dpitch <= -180.0 { dpitch += 360.0; }
                    dpitch.hypot(dyaw) < 10.0
                } else if crate::engine::bot_logic::legacy_og_bugs_enabled()
                    && weapon_idx == 2
                    && skill <= 4
                {
                    // Exact OG `AICallback_SHOTGUN_Fire_Check_0` (`0x100b0050:76-96`):
                    // subtracts `55.0` eye height from `dir.z` *after* normalizing.
                    let inv = if target_dist > 1e-4 { 1.0 / target_dist } else { 0.0 };
                    let dir = [delta[0] * inv, delta[1] * inv, delta[2] * inv - 55.0];
                    let (sy, cy) = bot.yaw.to_radians().sin_cos();
                    let (sp, cp) = bot.aim_pitch.to_radians().sin_cos();
                    let fwd = [cp * cy, cp * sy, -sp];
                    fwd[0] * dir[0] + fwd[1] * dir[1] + fwd[2] * dir[2] > 0.75
                } else {
                    facing_dot > bot_weapon_aim_dot_threshold(weapon_idx, skill)
                };
                // OG `ClientSelectWeaponAnimationForMovement` (`0x100110f0`) &
                // `ClientUpdateWaistAndTorsoAim` (`0x10010270`): keep aiming stance and
                // track target pitch on Waist/Neck while facing/engaging target.
                bot.aiming = facing_dot > 0.25 || bot.fire_animation_remaining > 0.0;
                bot.aim_pitch = target_pitch;
                if aim_aligned && bot.fire_cooldown <= 0.0 && bot.fire_pause_remaining <= 0.0 {
                    let wdef = WEAPONS[weapon_idx];
                    let ammo_slot = if weapon_idx == 8 { 6 } else { weapon_idx };
                    let ammo_cost = if weapon_idx == 8 { rules.sonic_shot_size } else { wdef.ammo_per_shot };
                    let next_ammo = (bot.ammo[ammo_slot] - ammo_cost.max(0)).max(0);
                    let shot_seed = (self.last_time.get().to_bits())
                        ^ ((index as u32).wrapping_mul(0x45d9_f3b))
                        ^ ((next_ammo as u32).wrapping_mul(0x9e37_79b9))
                        ^ (shots.len() as u32);
                    let fire_variant = bot.ideal_profile.weapon_fire_variant(weapon_idx, skill);
                    let base_dir = if wdef.is_projectile && target_dist > 1e-4 {
                        let (tvel, ton_ground) = target_id
                            .bot_index()
                            .map(|tid| snapshot_vel[tid])
                            .unwrap_or(([0.0; 3], true));
                        let jitter = if skill < 9 { bot_random_aim_offset(shot_seed) } else { [0.0; 3] };
                        let mut target_eye = [
                            start[0] + delta[0] + jitter[0],
                            start[1] + delta[1] + jitter[1],
                            start[2] + delta[2] + jitter[2],
                        ];
                        // Weapon-specific aim Z-offsets (`HB`, `RL_2`, `RL_3` `C_EnemyPredict` blend).
                        if weapon_idx == 6 && target_dist < 160.0 {
                            target_eye[2] -= 6.0;
                        } else if weapon_idx == 5
                            && fire_variant == 3
                            && ton_ground
                            && target_dist / wdef.projectile_speed.max(1.0) > 0.4
                        {
                            let pred_pt = crate::engine::bot_logic::predict_enemy_position(
                                &self.bot_patrol_graph,
                                target_eye,
                                tvel,
                                target_dist / wdef.projectile_speed.max(1.0),
                                skill,
                                0.0,
                            );
                            for c in 0..3 {
                                target_eye[c] = 0.5 * (target_eye[c] + pred_pt[c]);
                            }
                        } else if weapon_idx == 5
                            && fire_variant == 2
                            && ton_ground
                            && target_dist < 512.0
                            && delta[2] > 64.0
                        {
                            target_eye[2] += 10.0;
                        }
                        let ground_vel = if ton_ground {
                            match target_id {
                                BotTarget::Bot(tid) => self.lift_ground_vel(snapshot[tid].0),
                                BotTarget::Human(pid) => find_human(pid)
                                    .map_or([0.0; 3], |h| self.lift_ground_vel(h.feet)),
                            }
                        } else {
                            [0.0; 3]
                        };
                        let predicted_pos = predict_bot_projectile_aim(
                            start,
                            target_eye,
                            tvel,
                            ton_ground,
                            ground_vel,
                            weapon_idx,
                            fire_variant,
                            wdef.projectile_speed,
                            self.gravity,
                            shot_seed,
                        );
                        let resolved = if matches!(
                            (weapon_idx, fire_variant),
                            (3, 1) | (6, 1 | 2) | (5, 1 | 2 | 3)
                        ) {
                            let clamp_target_move = matches!(
                                (weapon_idx, fire_variant),
                                (3, 1) | (6, 2) | (5, 2 | 3)
                            );
                            let hit_tolerance = if (weapon_idx, fire_variant) == (5, 3) {
                                rules.missile_radius * 0.7 + 8.0
                            } else {
                                0.0
                            };
                            resolve_projectile_lead_aim_point(
                                start,
                                target_eye,
                                predicted_pos,
                                clamp_target_move,
                                hit_tolerance,
                                |a, b| {
                                    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                                    let dist = len3(d);
                                    if dist <= 1e-3 {
                                        None
                                    } else {
                                        self.trace_ray(a, [d[0] / dist, d[1] / dist, d[2] / dist], dist)
                                    }
                                },
                            )
                        } else {
                            predicted_pos
                        };
                        let rd = [resolved[0] - start[0], resolved[1] - start[1], resolved[2] - start[2]];
                        let rl = len3(rd).max(1e-6);
                        [rd[0] / rl, rd[1] / rl, rd[2] / rl]
                    } else if target_dist > 1e-4 {
                        delta.map(|v| v / target_dist)
                    } else {
                        [bot.yaw.to_radians().cos(), bot.yaw.to_radians().sin(), 0.0]
                    };
                    let spread_dir = bot_apply_og_aim_and_spread(base_dir, weapon_idx, skill, rules, shot_seed);
                    // `CheckOrRequestBotWeapon` (`0x100af500`): if switching weapons,
                    // start switch animation/sound and return without firing the same tick.
                    if bot.active_weapon != weapon_idx {
                        surface_sounds.push(("weapon/change.wav", start));
                        bot.switch_animation_remaining = 0.35;
                        bot.active_weapon = weapon_idx;
                        bot.fire_cooldown = bot.fire_cooldown.max(0.1);
                    } else {
                    let _fire_variant = bot.ideal_profile.weapon_fire_variant(weapon_idx, skill);
                    if ammo_cost > 0 {
                        bot.ammo[ammo_slot] = next_ammo;
                    }
                    let base_damage = 6 + i32::from(skill) / 3;
                    let weapon_damage = if weapon_idx == 0 {
                        base_damage
                    } else {
                        (rules.damages[weapon_idx] / 3).max(base_damage)
                    };
                    let base_dmg = if impossible { weapon_damage * 3 / 2 } else { weapon_damage };
                    let damage = if bot.boomer_timer > 0.0 { base_dmg * 4 } else { base_dmg };
                    if wdef.is_projectile && target_dist > 1e-4 {
                        let now_sec = self.last_time.get();
                        // InitializeGrenadeProjectile (0x1005e9e0): forward * w_grenade_speed + up * 100.
                        let ref_up = if spread_dir[2].abs() < 0.99 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
                        let right = normalize3_or(cross3(spread_dir, ref_up), [1.0, 0.0, 0.0]);
                        let up = cross3(right, spread_dir);
                        projectiles.push(Projectile::launch(
                            weapon_idx, start, spread_dir, up, rules.sonic_speed, now_sec, Some(index),
                        ));
                    } else {
                        let max_dist = hitscan_max_distance(weapon_idx, rules);
                        let brk_hit = self.trace_breakable_ray(start, spread_dir, max_dist);
                        let btn_hit = self.trace_button_ray(start, spread_dir, max_dist);
                        let actor_hit_dist = match target_id {
                            BotTarget::Bot(target) => {
                                player_ray_distance(start, spread_dir, snapshot[target].0, (target_dist + 48.0).min(max_dist))
                            }
                            BotTarget::Human(pid) => find_human(pid).and_then(|h| {
                                player_ray_distance(start, spread_dir, h.feet, (target_dist + 48.0).min(max_dist))
                            }),
                        };
                        let obj_dist = match (brk_hit, btn_hit) {
                            (Some((_, d1, _)), Some((_, d2, _))) => Some(d1.min(d2)),
                            (Some((_, d1, _)), None) => Some(d1),
                            (None, Some((_, d2, _))) => Some(d2),
                            (None, None) => None,
                        };
                        let hit_object_first = match (obj_dist, actor_hit_dist) {
                            (Some(od), Some(ad)) => od < ad,
                            (Some(_), None) => true,
                            _ => false,
                        };
                        if hit_object_first {
                            if let Some((idx, d, pos)) = brk_hit && btn_hit.is_none_or(|(_, bd, _)| d <= bd) {
                                let (scaled, _) = hitscan_damage_and_knockback(weapon_idx, d, damage, 0, rules);
                                let eff = if scaled == 0 { 0.1 } else { scaled as f32 };
                                breakable_damage.push((idx, pos, spread_dir, eff));
                            } else if let Some((idx, d, _)) = btn_hit {
                                let (scaled, _) = hitscan_damage_and_knockback(weapon_idx, d, damage, 0, rules);
                                let eff = if scaled == 0 { 0.1 } else { scaled as f32 };
                                button_damage.push((idx, eff));
                            }
                        } else if let Some(hit_dist) = actor_hit_dist {
                            let (scaled, _) = hitscan_damage_and_knockback(weapon_idx, hit_dist, damage, 0, rules);
                            if scaled > 0 {
                                match target_id {
                                    BotTarget::Bot(target) => {
                                        bot_damage.push((index, target, scaled));
                                    }
                                    BotTarget::Human(pid) => {
                                        human_damage.push((
                                            index,
                                            pid,
                                            scaled,
                                            [
                                                start[0] + spread_dir[0] * hit_dist,
                                                start[1] + spread_dir[1] * hit_dist,
                                                start[2] + spread_dir[2] * hit_dist,
                                            ],
                                        ));
                                    }
                                }
                            }
                        }
                    }
                    shots.push((start, weapon_idx));
                    shot_yaws.push(bot.yaw);
                    let (sy, cy) = bot.yaw.to_radians().sin_cos();
                    let (sp, cp) = bot.aim_pitch.to_radians().sin_cos();
                    tick_fire_events.push((index, start, [cp * cy, cp * sy, -sp]));
                    // OG `AICallback_*_Fire_Check*` (`0x100af630`–`0x100b6360`) + `CheckBotWeaponFireConditions` (`0x100af3b0`):
                    // bots obey both the weapon's own fire interval and the skill-scaled cooldown / burst-pause cycle.
                    bot.fire_cooldown = bot_weapon_fire_cooldown(
                        weapon_idx,
                        skill,
                        wdef.fire_interval,
                        rules.rifle_delay,
                        fire_variant,
                        true,
                        &mut bot.fire_burst_elapsed,
                        &mut bot.fire_pause_remaining,
                    );
                    bot.fire_animation_remaining = 0.132;
                    // OG `ThinkWeaponShotgun` (`0x1011c9d0` -> `0x1011c950`) and
                    // `PlayGrenadePostFireReloadAnim` (`0x1011c520`): emit reload sound via
                    // `ServerObjectAddSoundEvent` after fire animation ends if ammo remains.
                    if weapon_idx == 2 && bot.ammo[2] > 0 {
                        let ft = self.view_weapon_frame_time(2);
                        bot.reload_sound_timer = Some((2, "weapon/shotgun/shotgun_reload.wav", 13.0 * ft));
                    } else if weapon_idx == 3 && bot.ammo[3] > 0 {
                        let ft = self.view_weapon_frame_time(3);
                        bot.reload_sound_timer = Some((3, "weapon/gl/reload.wav", 9.0 * ft));
                    } else if weapon_idx == 6 {
                        // OG `WeaponUse_Hyperblaster` (`0x1011d6f0`): emit `start_1.wav` on spin-up.
                        if bot.hyperblaster_stop_timer.is_none() {
                            surface_sounds.push(("weapon/hyperblaster/start_1.wav", start));
                        }
                        bot.hyperblaster_stop_timer = Some(0.25);
                    }
                    }
                }
            } else {
                // Exact OG post-LOS suppression durations (`0x100afa60`, `0x100b0e60`..`0x100b6360`).
                bot.last_enemy_lost_time += dt;
                let skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                    .and_then(|s| s.parse::<u8>().ok())
                    .or(bot.ideal_profile.base_skill_override)
                    .unwrap_or(0)
                    .min(9);
                let widx = bot.active_weapon;
                let fire_variant = bot.ideal_profile.weapon_fire_variant(widx, skill);
                let max_suppress = match (widx, fire_variant) {
                    (1, 1) | (7, 1) => 0.5,
                    (6, 0) => 0.3,
                    (6, 1 | 2) => 0.6,
                    (5, 1) => 0.6,
                    (5, 2) => 1.5,
                    (5, 3) => if bot.ammo[5] >= 3 { 32.0 } else { 3.0 },
                    _ => 0.0,
                };
                if max_suppress > 0.0 && bot.last_enemy_lost_time <= max_suppress {
                    bot.aiming = true;
                } else {
                    bot.fire_burst_elapsed = 0.0;
                    bot.aiming = bot.fire_animation_remaining > 0.0;
                    if !bot.aiming {
                        bot.aim_pitch *= 1.0 - (dt * 6.0).min(1.0);
                        if bot.aim_pitch.abs() < 0.1 {
                            bot.aim_pitch = 0.0;
                        }
                    }
                }
                let rocket_ladder_blocked = widx == 5
                    && rocket_fire_blocked_for_safety(self.player_on_ladder(bot.feet), true);
                if max_suppress > 0.0
                    && !rocket_ladder_blocked
                    && bot.last_enemy_lost_time <= max_suppress
                    && bot.fire_cooldown <= 0.0
                    && bot.fire_pause_remaining <= 0.0
                    && let Some(lpos) = bot.last_enemy_pos
                {
                    let delta = [lpos[0] - start[0], lpos[1] - start[1], lpos[2] - start[2]];
                    let dist = len3(delta);
                    let wdef = WEAPONS[widx];
                    let ammo_slot = if widx == 8 { 6 } else { widx };
                    let ammo_cost = if widx == 8 { rules.sonic_shot_size } else { wdef.ammo_per_shot };
                    if dist > 48.0 && dist < 1200.0 && bot.ammo[ammo_slot] >= ammo_cost {
                        let target_yaw = delta[1].atan2(delta[0]).to_degrees();
                        let max_turn = (32.0 * (dt * 30.0).max(0.5)).min(180.0);
                        bot.yaw = bot_turn_toward_yaw(bot.yaw, target_yaw, max_turn);
                        let dir = [delta[0] / dist, delta[1] / dist, delta[2] / dist];
                        let now_sec = self.last_time.get();
                        bot.ammo[ammo_slot] = (bot.ammo[ammo_slot] - ammo_cost.max(0)).max(0);
                        if wdef.is_projectile {
                            // Suppressive projectile fire uses a straight, non-bouncing shot.
                            let mut shot = Projectile::from_motion(
                                widx, start, dir.map(|x| x * wdef.projectile_speed), now_sec, Some(index),
                            );
                            shot.bounce = false;
                            projectiles.push(shot);
                        } else {
                            // Hitscan suppression (`MG_1` / `ELEKTRA_1`): never spawn a zero-speed Projectile.
                            let max_dist = hitscan_max_distance(widx, rules);
                            let base_damage = 6 + i32::from(skill) / 3;
                            let weapon_damage = (rules.damages[widx] / 3).max(base_damage);
                            let damage = if bot.boomer_timer > 0.0 { weapon_damage * 4 } else { weapon_damage };
                            if let Some((bidx, d, pos)) = self.trace_breakable_ray(start, dir, max_dist) {
                                let (scaled, _) = hitscan_damage_and_knockback(widx, d, damage, 0, rules);
                                breakable_damage.push((bidx, pos, dir, if scaled == 0 { 0.1 } else { scaled as f32 }));
                            } else if let Some((bidx, d, _)) = self.trace_button_ray(start, dir, max_dist) {
                                let (scaled, _) = hitscan_damage_and_knockback(widx, d, damage, 0, rules);
                                button_damage.push((bidx, if scaled == 0 { 0.1 } else { scaled as f32 }));
                            }
                        }
                        shots.push((start, widx));
                        shot_yaws.push(bot.yaw);
                        tick_fire_events.push((index, start, dir));
                        bot.fire_cooldown = bot_weapon_fire_cooldown(
                            widx, skill, wdef.fire_interval, rules.rifle_delay, fire_variant, false,
                            &mut bot.fire_burst_elapsed, &mut bot.fire_pause_remaining,
                        );
                        bot.fire_animation_remaining = 0.132;
                        if widx == 6 {
                            if bot.hyperblaster_stop_timer.is_none() {
                                surface_sounds.push(("weapon/hyperblaster/start_1.wav", start));
                            }
                            bot.hyperblaster_stop_timer = Some(0.25);
                        }
                    }
                } else if bot.last_enemy_lost_time > max_suppress.max(1.0) {
                    bot.last_enemy_pos = None;
                }
            }

        BotCombatOutcome {
            dom_escort_owner,
            dom_escort_owner_id,
            dom_is_points_defender,
            dom_is_other_attacker,
            dom_is_attack_enemy_points,
            dom_defend_points,
            bot_landing_active,
            bot_ctf_role_info,
            player_targeting_me,
            visible_enemies,
            selected,
            wish,
            trace_wp,
        }
    }
}
