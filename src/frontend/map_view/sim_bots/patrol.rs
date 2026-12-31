use super::super::types::*;
use super::super::*;
use super::helpers::{bot_turn_toward_yaw, maybe_bot_rocket_jump};
use super::{BotCombatOutcome, BotObjectiveState, BotTickCtx, BotTickOut};

impl MapWorld {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn step_bot_dom_and_patrol(
        &mut self,
        index: usize,
        bot: &mut BotActor,
        start: [f32; 3],
        ctx: &BotTickCtx<'_>,
        snapshot: &[([f32; 3], bool, Option<Vec<u8>>)],
        combat: &mut BotCombatOutcome,
        obj: &mut BotObjectiveState,
        out: &mut BotTickOut,
    ) {
        let humans = ctx.humans;
        let team_game = ctx.team_game;
        let dt = ctx.dt;
        let rules = ctx.rules;
        let projectiles = &mut out.projectiles;
        let shots = &mut out.shots;
        let shot_yaws = &mut out.shot_yaws;
        let own_team = snapshot[index].2.as_deref();
        let dom_escort_owner = combat.dom_escort_owner;
        let dom_escort_owner_id = combat.dom_escort_owner_id;
        let dom_is_points_defender = combat.dom_is_points_defender;
        let dom_is_attack_enemy_points = combat.dom_is_attack_enemy_points;
        let dom_defend_points = combat.dom_defend_points;
        let bot_ctf_role_info = combat.bot_ctf_role_info;
        let selected = combat.selected;
        let mut wish = combat.wish;
        let mut trace_wp = combat.trace_wp;
        let mut nav_handled = obj.nav_handled;
        let ran_find_item_think = obj.ran_find_item_think;
        let cached_bot_rp = obj.cached_bot_rp;
        let mut trace_role = obj.trace_role;
        let mut trace_branch = obj.trace_branch;
        let mut trace_target = obj.trace_target;
            if !nav_handled && team_game && !self.dom_points.is_empty() && let Some((pt_idx, target_point)) = {
                let bot_team = if own_team == Some(b"2") { 2u8 } else { 1u8 };
                let escort_pos = dom_escort_owner_id.and_then(|id| {
                    if id == 0 {
                        humans
                            .first()
                            .filter(|h| !h.notarget && h.health > 0.0)
                            .map(|h| h.feet)
                    } else {
                        snapshot.get(id - 1).filter(|(_, alive, _)| *alive).map(|(f, _, _)| *f)
                    }
                });
                if let Some(owner_feet) = escort_pos {
                    let near_point = self
                        .dom_points
                        .iter()
                        .enumerate()
                        .filter(|(_, pt)| pt.owner_team != bot_team)
                        .find(|(_, pt)| {
                            crate::engine::bot_logic::dom_owner_defender_point_in_range(owner_feet, pt.origin)
                        })
                        .map(|(i, pt)| (i, pt.origin));
                    let owner_dist3 = (owner_feet[0] - bot.feet[0])
                        .hypot(owner_feet[1] - bot.feet[1])
                        .hypot(owner_feet[2] - bot.feet[2]);
                    let keep_escort = bot.ctf_carrier_defend_target.is_some() && owner_dist3 > 180.0;
                    if near_point.is_some() {
                        bot.ctf_carrier_defend_target = None;
                        near_point
                    } else if owner_dist3 > 300.0 || keep_escort {
                        bot.ctf_defend_timer -= dt;
                        if bot.ctf_carrier_defend_target.is_none() || bot.ctf_defend_timer <= 0.0 {
                            bot.ctf_defend_timer = 1.0;
                            let snapped = self.bot_patrol_graph.iter()
                                .min_by(|a, b| {
                                    let da = (a.origin[0] - owner_feet[0]).powi(2)
                                        + (a.origin[1] - owner_feet[1]).powi(2)
                                        + (a.origin[2] - owner_feet[2]).powi(2);
                                    let db = (b.origin[0] - owner_feet[0]).powi(2)
                                        + (b.origin[1] - owner_feet[1]).powi(2)
                                        + (b.origin[2] - owner_feet[2]).powi(2);
                                    da.total_cmp(&db)
                                })
                                .map_or(owner_feet, |n| n.origin);
                            bot.ctf_carrier_defend_target = Some(snapped);
                        }
                        bot.ctf_carrier_defend_target.map(|p| (usize::MAX, p))
                    } else {
                        bot.ctf_carrier_defend_target = None;
                        None
                    }
                } else if dom_is_points_defender
                    && let Some(def_pt) = dom_defend_points[0]
                        .or(dom_defend_points[1])
                        .filter(|&i| i < self.dom_points.len())
                {
                    let pt = &self.dom_points[def_pt];
                    let d_xy = (pt.origin[0] - bot.feet[0]).hypot(pt.origin[1] - bot.feet[1]);
                    if pt.owner_team != bot_team || d_xy > 1000.0 {
                        Some((def_pt, pt.origin))
                    } else if let Some(alt) = dom_defend_points[1].filter(|&i| i < self.dom_points.len() && i != def_pt) {
                        let apt = &self.dom_points[alt];
                        if apt.owner_team != bot_team || d_xy < 200.0 {
                            Some((alt, apt.origin))
                        } else {
                            Some((def_pt, pt.origin))
                        }
                    } else {
                        Some((def_pt, pt.origin))
                    }
                } else if let Some(active_idx) = bot.dom_active_point.filter(|&i| {
                    self.dom_points.get(i).is_some_and(|p| p.owner_team != bot_team)
                }) {
                    Some((active_idx, self.dom_points[active_idx].origin))
                } else if !obj.dom_think_fired {
                    // Match OG `DOM_ATTACK_ENEMY_POINTS_Think` (`0x1009b150`, 1.0s) /
                    // `DOM_FREE_WALKER_Think` (`0x100995b0`, 1.5s): only emit a new
                    // `DOM_S_Check_Point` when the DOM think timer fires.
                    None
                } else {
                let own_owned = self.dom_points.iter().filter(|p| p.owner_team == bot_team).count();
                let unowned_count = self.dom_points.len().saturating_sub(own_owned);
                let dist_sq = |a: [f32; 3], b: [f32; 3]| {
                    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
                };
                let skip_failed = if unowned_count > 1 {
                    bot.dom_last_failed_point
                        .filter(|&(_, fpos)| dist_sq(bot.feet, fpos) <= 96.0 * 96.0)
                        .map(|(fi, _)| fi)
                } else {
                    None
                };
                self.dom_points.iter()
                    .enumerate()
                    .filter(|(pt_idx, pt)| pt.owner_team != bot_team && skip_failed != Some(*pt_idx))
                    .max_by(|(ia, a), (ib, b)| {
                        let mut score = |pt_idx: usize, pt: &DominationPoint| {
                            let my_dist = dist_sq(pt.origin, bot.feet).sqrt();
                            let hops = if !self.bot_patrol_graph.is_empty() {
                                self.cached_nearest_rp(pt.origin, &mut obj.rp_cache).and_then(|rp| bot.visible_wp_cache.hops.get(&rp).copied())
                            } else {
                                None
                            };
                            let is_recent = bot.dom_recent_points.contains(&Some(pt_idx));
                            let is_last_failed = bot.dom_last_failed_point.is_some_and(|(fi, _)| fi == pt_idx);
                            let hurt_dmg = self.check_hurt(pt.origin).map_or(0, |(dmg, _)| dmg);
                            let crowded_count = snapshot.iter().enumerate().filter(|(other_i, (other_feet, other_alive, other_team))| {
                                *other_i != index
                                    && *other_alive
                                    && other_team.as_deref() == own_team
                                    && dist_sq(pt.origin, *other_feet) < dist_sq(pt.origin, bot.feet)
                            }).count();
                            if dom_is_attack_enemy_points {
                                crate::engine::bot_logic::dom_attack_enemy_points_score(
                                    hops,
                                    my_dist,
                                    pt.owner_team == 0,
                                    crowded_count,
                                    is_recent,
                                    is_last_failed,
                                    own_owned < unowned_count,
                                    hurt_dmg,
                                )
                            } else {
                                crate::engine::bot_logic::dom_free_walker_point_score(
                                    own_owned,
                                    unowned_count,
                                    pt.owner_team == 0,
                                    my_dist,
                                    hops,
                                    is_recent,
                                    hurt_dmg,
                                ) - crowded_count as f32 * 250.0
                            }
                        };
                        score(*ia, a)
                            .total_cmp(&score(*ib, b))
                            .then_with(|| dist_sq(b.origin, bot.feet).total_cmp(&dist_sq(a.origin, bot.feet)))
                    })
                    .map(|(i, pt)| (i, pt.origin))
                }
            } {
                // Record visited control points in the 3-slot ring buffer when reached.
                let pt_dist = (target_point[0] - bot.feet[0]).hypot(target_point[1] - bot.feet[1]);
                if pt_idx != usize::MAX && pt_dist < 96.0 && (target_point[2] - bot.feet[2]).abs() < 80.0
                    && !bot.dom_recent_points.contains(&Some(pt_idx))
                {
                    let slot = bot.dom_recent_cursor % 3;
                    bot.dom_recent_points[slot] = Some(pt_idx);
                    bot.dom_recent_cursor = (slot + 1) % 3;
                }
                // Compute & cache the full waypoint path once per target change, matching OG
                // `ReconstructWaypointPathDescriptors` (`0x10108610`: `pPathResult+0x28`, cursor `+0x528`).
                // `SHINE_AI_PATHING=og|dijkstra` selects `OgRecursive` (default) or `ReverseDijkstra`.
                let goal = if !self.bot_patrol_graph.is_empty() {
                    let target_changed = bot.nav_path_target.is_none_or(|t| {
                        (t[0] - target_point[0]).powi(2)
                            + (t[1] - target_point[1]).powi(2)
                            + (t[2] - target_point[2]).powi(2)
                            > 24.0 * 24.0
                    });
                    if target_changed || bot.nav_path_cursor >= bot.active_nav_path.len() {
                        let mut fr = self.fast_rand_idx;
                        let (path, jump_pt, fly_pt) = self.compute_bot_nav_path(
                            index,
                            bot.feet,
                            bot.health,
                            bot.patrol_turn,
                            &bot.visible_wp_cache.hops,
                            target_point,
                            &mut fr,
                        );
                        self.fast_rand_idx = fr;
                        bot.active_nav_path = path;
                        bot.nav_path_cursor = 0;
                        bot.nav_path_target = Some(target_point);
                        bot.ai.nav_jump_point = jump_pt;
                        bot.ai.nav_fly_point = fly_pt;
                        crate::engine::bot_logic::slim_polish_trigger_hurt_detour(
                            &self.bot_patrol_graph,
                            &mut bot.active_nav_path,
                            bot.nav_path_cursor,
                        );
                        if bot.ai.nav_jump_point.is_none() && bot.ai.nav_fly_point.is_none() {
                            let p_skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                                .and_then(|s| s.parse::<u8>().ok()).unwrap_or(0).min(9);
                            let p_qual = bot.ideal_profile.polish_quality_for_skill(p_skill);
                            let p_proc = bot.ideal_profile.polish_check_proc;
                            crate::engine::bot_logic::polish_nav_path_nodes(
                                p_proc,
                                p_qual,
                                &self.bot_patrol_graph,
                                &mut bot.active_nav_path,
                                bot.nav_path_cursor,
                                |a, b| {
                                    self.trace_world_box(
                                        a,
                                        b,
                                        [-16.0, -16.0, -24.0],
                                        [16.0, 16.0, 32.0],
                                    )
                                    .is_ok_and(|h| !h.start_solid && h.fraction >= 1.0)
                                },
                            );
                        }
                    }
                    self.advance_nav_los_lookahead(bot, true);
                    self.advance_nav_path_cursor(bot);
                    self.insert_og_portal_waypoint_if_drop_or_blocked(bot);
                    let wp = bot
                        .active_nav_path
                        .get(bot.nav_path_cursor)
                        .copied()
                        .map(|wp| self.live_waypoint_position(wp));
                    match wp {
                        Some(p) => Some(p),
                        None => {
                            // Match OG `DOM_OB_Check_Point` `result = 1 (NO_TRACE)` (verified on
                            // `tmm_dom` `LR300*.log` frame `00006.0`): when no path exists to a
                            // distant/different-floor DOM point, mark it recent and abort instead
                            // of walking blindly into a wall or pit.
                            let d_xy = (target_point[0] - bot.feet[0]).hypot(target_point[1] - bot.feet[1]);
                            let d_z = (target_point[2] - bot.feet[2]).abs();
                            if d_xy > 288.0 || d_z > 96.0 {
                                if pt_idx != usize::MAX {
                                    bot.dom_last_failed_point = Some((pt_idx, bot.feet));
                                    if !bot.dom_recent_points.contains(&Some(pt_idx)) {
                                        let slot = bot.dom_recent_cursor % 3;
                                        bot.dom_recent_points[slot] = Some(pt_idx);
                                        bot.dom_recent_cursor = (slot + 1) % 3;
                                    }
                                }
                                bot.dom_active_point = None;
                                bot.nav_path_target = None;
                                None
                            } else {
                                Some(target_point)
                            }
                        }
                    }
                } else {
                    Some(target_point)
                };
                if let Some(goal) = goal {
                nav_handled = true;
                // Exact OG `AICallback_Walk_Check` (`0x100bb420`): `OB_Walk` terminates with
                // `NOT_MAIN` whenever `DOM_OB_Check_Point` takes over `pMain_objective`.
                bot.patrol_target = None;
                if bot.stuck_time == 0.0
                    && let Some(active_pickup) = bot.active_pickup_target
                    && let Some(st) = bot.item_states.get_mut(&item_state_key(active_pickup))
                {
                    st.fail_count = 0;
                }
                if pt_idx != usize::MAX {
                    if bot.dom_active_point != Some(pt_idx) {
                        bot.dom_stuck_count = 0;
                    }
                    bot.dom_active_point = Some(pt_idx);
                }
                trace_role = if dom_escort_owner.is_some() {
                    "DOM_OB_OWNER_DEFENDER"
                } else {
                    "DOM_OB_Check_Point"
                };
                trace_branch = trace_role;
                trace_target = Some(target_point);
                trace_wp = Some(goal);
                let delta = [goal[0] - bot.feet[0], goal[1] - bot.feet[1]];
                let distance = delta[0].hypot(delta[1]);
                if distance > 20.0 {
                    let target_yaw = delta[1].atan2(delta[0]).to_degrees();
                    let skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                        .and_then(|s| s.parse::<u8>().ok()).unwrap_or(0).min(9);
                    let max_turn = if selected.is_some() {
                        (32.0 * (dt * 30.0).max(0.5)).min(180.0)
                    } else {
                        (crate::engine::bot_logic::og_nav_applied_turn_deg(
                            skill,
                            bot.partial_ground && bot.on_ground && bot.water_level == 0,
                        ) * (dt * 10.0))
                            .min(180.0)
                    };
                    bot.yaw = bot_turn_toward_yaw(bot.yaw, target_yaw, max_turn);
                    let desired = [delta[0] / distance, delta[1] / distance];
                    wish = self.select_bot_nav_8way_wish(bot, desired, goal);
                    if bot.stuck_time >= 0.75 {
                        let side = if bot.strafe_side { 1.0 } else { -1.0 };
                        let perp = [-desired[1] * side, desired[0] * side];
                        if self.bot_strafe_clear(bot.feet, perp) {
                            wish = perp;
                        } else if self.bot_strafe_clear(bot.feet, [-perp[0], -perp[1]]) {
                            bot.strafe_side = !bot.strafe_side;
                            wish = [-perp[0], -perp[1]];
                        } else if self.bot_strafe_clear(bot.feet, [-desired[0], -desired[1]]) {
                            wish = [-desired[0], -desired[1]];
                        }
                    }
                    maybe_bot_rocket_jump(bot, index, start, goal, distance, self.last_time.get(), rules, projectiles, shots, shot_yaws);
                } else if bot.stuck_time >= 0.75 {
                    let dir = if bot.strafe_side { [1.0, 0.0] } else { [-1.0, 0.0] };
                    if self.bot_strafe_clear(bot.feet, dir) {
                        wish = dir;
                    } else {
                        bot.strafe_side = !bot.strafe_side;
                        wish = [-dir[0], -dir[1]];
                    }
                }
                }
            }
            if !nav_handled && !self.bot_patrol_graph.is_empty() {
                nav_handled = true;
                // Exact OG `AICallback_Walk_GetTargetsFild` (`0x100bb610`) +
                // `AICallback_S_Walk` (`0x100c5be0`, 15.0s timeout).
                trace_branch = "OB_Walk";
                bot.walk_timeout = (bot.walk_timeout - dt).max(0.0);
                let graph = &self.bot_patrol_graph;
                let clusters = &self.bot_refpoint_clusters;
                let cluster_of = |idx: usize| {
                    graph
                        .get(idx)
                        .and_then(|pt| pt.cluster_idx)
                        .or_else(|| clusters.iter().position(|c| c.points.contains(&idx)))
                };
                let need_new_target = match bot.patrol_target {
                    None => true,
                    Some(t) if t >= graph.len() || bot.walk_timeout <= 0.0 => true,
                    Some(t) => {
                        // Exact OG `AICallback_Walk_Check` (`0x100bb420:50`): AT_TARGET_POI when
                        // `nNav_stuck_flag == 0` AND 3D distance from `(bot.x, bot.y, bot.z + 30.0) <= 80.0u`.
                        let o = graph[t].origin;
                        let dx = o[0] - bot.feet[0];
                        let dy = o[1] - bot.feet[1];
                        let dz = o[2] - (bot.feet[2] + 30.0);
                        bot.stuck_time == 0.0
                            && dx.abs() <= 80.0
                            && dy.abs() <= 80.0
                            && dz.abs() <= 80.0
                            && dx * dx + dy * dy + dz * dz <= 6400.0
                    }
                };
                let mut walk_active = true;
                if need_new_target {
                    // Exact OG `AICallback_Walk_Check` (`0x100bb420`): clear completed/expired
                    // `OB_Walk` state before deciding whether a new `S_Walk` can start.
                    bot.patrol_target = None;
                    bot.active_nav_path.clear();
                    bot.nav_path_cursor = 0;
                    bot.nav_path_target = None;
                    bot.ai.nav_jump_point = None;
                    bot.ai.nav_fly_point = None;
                    // Exact OG `S_Walk` emission (`0x100b7c90:117`, `0x1007b350:106`,
                    // `0x10081800:98`): only `OB_FindItem` emits `S_Walk` on its `4.0s` think
                    // cadence. And `AICallback_CTF_R_BaseDefender` (`0x10096c60:74-91`) applies
                    // `-2000.0` to `S_Walk` when `> 200.0u` from own flag stand.
                    let base_def_blocks_walk = bot_ctf_role_info.is_some_and(|(_, role, own_stand)| {
                        role == crate::engine::ctf::CtfRole::BaseDefender && {
                            let d_stand = (bot.feet[0] - own_stand[0])
                                .hypot(bot.feet[1] - own_stand[1])
                                .hypot(bot.feet[2] - own_stand[2]);
                            crate::engine::bot_logic::ctf_base_defender_walk_score_delta(d_stand) < 0.0
                        }
                    });
                    if (!ran_find_item_think && bot.find_item_think_timer > 0.0)
                        || base_def_blocks_walk
                    {
                        walk_active = false;
                        trace_branch = "none";
                        // Exact OG `GoKuda_Nito_Autorun` (`0x100bef70`) on non-movement main objectives
                        // (`CTF_OB_Main`, `ASS_OB_Main`, `OB_FindItem`, `OB_Respawn`): emits
                        // event `0x1b/0x03` (`Internal/NecessaryToGo_Kuda_Nito`), which
                        // `AICallback_FindItem_event_entry` (`0x100b86b0`) handles by clamping `OB_FindItem`'s
                        // next think to `<= 0.2s` (also covering `OB_Walk` `AT_TARGET_POI` via
                        // `AICallback_FindItem_CheckChild` `0x100b85c0` without causing 60 Hz ping-pong).
                        // DOM role objectives (`DOM_OB_FREE_WALKER`, `DOM_OB_ATTACK_ENEMY_POINTS`,
                        // `DOM_OB_POINTS_DEFENDER`, `DOM_OB_OWNER_DEFENDER`, `DOM_OB_OTHER_ATTACKER`)
                        // do NOT bind `GoKuda_Nito_Autorun` in `Data/Scripts/*.map`, so `OB_FindItem`
                        // keeps decaying on its `4.0s` timer while waiting for the `1.0s`/`1.5s` DOM think.
                        let in_dom_role = ctx.ctf.is_none() && team_game && !self.dom_points.is_empty();
                        if !in_dom_role {
                            bot.find_item_think_timer = bot.find_item_think_timer.min(0.2);
                        }
                    } else {
                    if !ran_find_item_think {
                        bot.find_item_think_timer = 4.0;
                    }
                    let bot_rp = cached_bot_rp;
                    let cur_cluster = bot_rp.and_then(cluster_of);
                    let history_cap = (clusters.len() / 3).min(8);
                    let mut rng = (bot.patrol_turn as u32)
                        .wrapping_mul(0x9e37_79b9)
                        ^ (index as u32).wrapping_mul(0x85eb_ca6b)
                        ^ self.rotator_time.to_bits();
                    let mut isolated_fallback = false;
                    let mut cands: Vec<(usize, u8)> = bot
                        .visible_wp_cache
                        .hops
                        .iter()
                        .map(|(&idx, &h)| (idx, h))
                        .collect();
                    cands.sort_unstable_by_key(|&(idx, h)| (h, idx));
                    // Exact OG `AICallback_Walk_GetTargetsFild` (`0x100bb610`): when the 256-node
                    // visible BFS finds `< 10` nodes (isolated ledge/island like Site667 #297/#301),
                    // pick a random non-adjacent cluster (up to 20 tries) and run a 512-node / 18-hop
                    // BFS from a random refpoint in that cluster.
                    if cands.len() < 10 && !clusters.is_empty() {
                        isolated_fallback = true;
                        let mut picked_cluster = None;
                        let mut last_ci: Option<usize> = None;
                        for _ in 0..20 {
                            let ci = (lcg_unit_f32(&mut rng) * clusters.len() as f32) as usize % clusters.len();
                            if !clusters[ci].points.is_empty() {
                                last_ci = Some(ci);
                            }
                            let excluded = cur_cluster.is_some_and(|cc| {
                                ci == cc || clusters[cc].neighbor_clusters.contains(&ci)
                            });
                            if !excluded
                                && !clusters[ci].neighbor_clusters.is_empty()
                                && !clusters[ci].points.is_empty()
                            {
                                picked_cluster = Some(ci);
                                break;
                            }
                        }
                        if picked_cluster.is_none() {
                            if crate::engine::bot_logic::legacy_og_bugs_enabled() {
                                // Exact OG bug (`AICallback_Walk_GetTargetsFild` `0x100bb610`):
                                // keeps whatever non-null `pCVar13` was tested on the 20th try.
                                picked_cluster = last_ci;
                            } else {
                                let start_ci = last_ci.unwrap_or(0);
                                for off in 0..clusters.len() {
                                    let ci = (start_ci + off) % clusters.len();
                                    let excluded = cur_cluster.is_some_and(|cc| {
                                        ci == cc || clusters[cc].neighbor_clusters.contains(&ci)
                                    });
                                    if !excluded
                                        && !clusters[ci].neighbor_clusters.is_empty()
                                        && !clusters[ci].points.is_empty()
                                    {
                                        picked_cluster = Some(ci);
                                        break;
                                    }
                                }
                                if picked_cluster.is_none() {
                                    picked_cluster = last_ci;
                                }
                            }
                        }
                        if let Some(ci) = picked_cluster {
                            let pts = &clusters[ci].points;
                            let seed_rp = pts[(lcg_unit_f32(&mut rng) * pts.len() as f32) as usize % pts.len()];
                            if seed_rp < graph.len() {
                                let mut visited = std::collections::HashSet::with_capacity(512);
                                let mut q = std::collections::VecDeque::new();
                                visited.insert(seed_rp);
                                q.push_back((seed_rp, 0u8));
                                let mut expanded = Vec::with_capacity(512);
                                expanded.push((seed_rp, 0u8));
                                while let Some((u, d)) = q.pop_front() {
                                    if expanded.len() >= 512 || d >= 18 {
                                        continue;
                                    }
                                    for &nb in &graph[u].neighbors {
                                        if nb < graph.len() && visited.insert(nb) {
                                            expanded.push((nb, d + 1));
                                            q.push_back((nb, d + 1));
                                            if expanded.len() >= 512 {
                                                break;
                                            }
                                        }
                                    }
                                }
                                cands = expanded;
                            }
                        }
                    }
                    let count = cands.len();
                    let mut urge = count as f32 * 0.015_625;
                    if urge > 1.0 {
                        urge = (urge - 1.0) * 0.3 + 1.0;
                    }
                    if urge > 2.0 {
                        urge = (urge - 2.0) * 0.3 + 2.0;
                    }
                    let mut top: [(usize, f32); 4] = [(usize::MAX, -100_000.0); 4];
                    for &(idx, hops) in &cands {
                        if idx >= graph.len() {
                            continue;
                        }
                        let pt = &graph[idx];
                        let mut score = (3.0 - urge) * (f32::from(hops) * 25.0);
                        if pt.has_trigger_hurt {
                            score -= 1_000_000.0;
                        }
                        let cl = cluster_of(idx);
                        if cl.is_some() && cl == cur_cluster {
                            score -= 1_300.0;
                        } else if isolated_fallback {
                            let dx = pt.origin[0] - bot.feet[0];
                            let dy = pt.origin[1] - bot.feet[1];
                            let dz = pt.origin[2] - bot.feet[2];
                            score -= dx.hypot(dy) - dz * dz * 0.1;
                        }
                        if let Some(c) = cl
                            && bot.walk_recent_clusters.contains(&c)
                        {
                            score -= 500.0;
                        }
                        score += (3.0 - urge) * (pt.origin[2] - (bot.feet[2] + 40.0));
                        if bot.water_level > 0 {
                            let dz_w = (pt.origin[2] - (bot.feet[2] + 40.0)).clamp(0.0, 256.0);
                            score += dz_w * 4.0;
                        }
                        score += (pt.neighbors.len() as f32) * 20.0;
                        score += (pt.env_point_count as f32) * 0.5;
                        for pos in 0..4 {
                            if score > top[pos].1 {
                                for shift in (pos + 1..4).rev() {
                                    top[shift] = top[shift - 1];
                                }
                                top[pos] = (idx, score);
                                break;
                            }
                        }
                    }
                    let picked = if top[0].0 != usize::MAX {
                        let best_score = top[0].1;
                        let mut pool = 1usize;
                        for slot in &top[1..] {
                            if slot.0 != usize::MAX && slot.1 > best_score * 0.5 {
                                pool += 1;
                            }
                        }
                        let pick_i = (lcg_unit_f32(&mut rng) * pool as f32) as usize % pool;
                        top[pick_i].0
                    } else if !cands.is_empty() {
                        cands[(lcg_unit_f32(&mut rng) * cands.len() as f32) as usize % cands.len()].0
                    } else {
                        bot_rp.unwrap_or(0)
                    };
                    if let Some(c) = cluster_of(picked)
                        && history_cap > 0
                    {
                        bot.walk_recent_clusters.insert(0, c);
                        bot.walk_recent_clusters.truncate(history_cap);
                    }
                    bot.patrol_previous = bot.patrol_target;
                    bot.patrol_target = Some(picked);
                    bot.patrol_turn = bot.patrol_turn.wrapping_add(1);
                    bot.walk_timeout = 15.0;
                    bot.active_nav_path.clear();
                    bot.nav_path_cursor = 0;
                    bot.nav_path_target = None;
                    bot.ai.nav_jump_point = None;
                    bot.ai.nav_fly_point = None;
                    }
                }
                if walk_active {
                let target_point = graph[bot.patrol_target.unwrap_or(0)].origin;
                let target_changed = bot.nav_path_target.is_none_or(|t| {
                    (t[0] - target_point[0]).powi(2)
                        + (t[1] - target_point[1]).powi(2)
                        + (t[2] - target_point[2]).powi(2)
                        > 24.0 * 24.0
                });
                if target_changed || bot.nav_path_cursor >= bot.active_nav_path.len() {
                    let mut fr = self.fast_rand_idx;
                    let (path, jump_pt, fly_pt) = self.compute_bot_nav_path(
                        index,
                        bot.feet,
                        bot.health,
                        bot.patrol_turn,
                        &bot.visible_wp_cache.hops,
                        target_point,
                        &mut fr,
                    );
                    self.fast_rand_idx = fr;
                    let no_trace_clear = if path.is_empty() {
                        let eye = [bot.feet[0], bot.feet[1], bot.feet[2] + 32.0];
                        let tpos = [target_point[0], target_point[1], target_point[2] + 16.0];
                        let d = [tpos[0] - eye[0], tpos[1] - eye[1], tpos[2] - eye[2]];
                        let dist = len3(d);
                        (target_point[2] - bot.feet[2]).abs() > 96.0
                            || (dist > 1.0
                                && self
                                    .trace_ray(eye, [d[0] / dist, d[1] / dist, d[2] / dist], dist)
                                    .is_some())
                    } else {
                        false
                    };
                    if no_trace_clear {
                        bot.active_nav_path.clear();
                        bot.nav_path_cursor = 0;
                        bot.nav_path_target = None;
                        bot.ai.nav_jump_point = None;
                        bot.ai.nav_fly_point = None;
                        bot.patrol_target = None;
                        bot.patrol_turn = bot.patrol_turn.wrapping_add(1);
                    } else {
                        bot.active_nav_path = path;
                        bot.nav_path_cursor = 0;
                        bot.nav_path_target = Some(target_point);
                        bot.ai.nav_jump_point = jump_pt;
                        bot.ai.nav_fly_point = fly_pt;
                        crate::engine::bot_logic::slim_polish_trigger_hurt_detour(
                            &self.bot_patrol_graph,
                            &mut bot.active_nav_path,
                            bot.nav_path_cursor,
                        );
                        if bot.ai.nav_jump_point.is_none() && bot.ai.nav_fly_point.is_none() {
                            let p_skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                                .and_then(|s| s.parse::<u8>().ok()).unwrap_or(0).min(9);
                            let p_qual = bot.ideal_profile.polish_quality_for_skill(p_skill);
                            let p_proc = bot.ideal_profile.polish_check_proc;
                            crate::engine::bot_logic::polish_nav_path_nodes(
                                p_proc,
                                p_qual,
                                &self.bot_patrol_graph,
                                &mut bot.active_nav_path,
                                bot.nav_path_cursor,
                                |a, b| {
                                    self.trace_world_box(
                                        a,
                                        b,
                                        [-16.0, -16.0, -24.0],
                                        [16.0, 16.0, 32.0],
                                    )
                                    .is_ok_and(|h| !h.start_solid && h.fraction >= 1.0)
                                },
                            );
                        }
                    }
                }
                self.advance_nav_los_lookahead(bot, false);
                self.advance_nav_path_cursor(bot);
                self.insert_og_portal_waypoint_if_drop_or_blocked(bot);
                let goal = bot
                    .active_nav_path
                    .get(bot.nav_path_cursor)
                    .copied()
                    .map(|wp| self.live_waypoint_position(wp))
                    .unwrap_or(target_point);
                trace_target = Some(target_point);
                trace_wp = Some(goal);
                let delta = [goal[0] - bot.feet[0], goal[1] - bot.feet[1]];
                let distance = delta[0].hypot(delta[1]);
                if distance > 1.0 {
                    let target_yaw = delta[1].atan2(delta[0]).to_degrees();
                    let skill = bot.roster.option(b"s").and_then(|s| std::str::from_utf8(s).ok())
                        .and_then(|s| s.parse::<u8>().ok()).unwrap_or(0).min(9);
                    let max_turn = if selected.is_some() {
                        (32.0 * (dt * 30.0).max(0.5)).min(180.0)
                    } else {
                        (crate::engine::bot_logic::og_nav_applied_turn_deg(
                            skill,
                            bot.partial_ground && bot.on_ground && bot.water_level == 0,
                        ) * (dt * 10.0))
                            .min(180.0)
                    };
                    bot.yaw = bot_turn_toward_yaw(bot.yaw, target_yaw, max_turn);
                    let desired = [delta[0] / distance, delta[1] / distance];
                    wish = self.select_bot_nav_8way_wish(bot, desired, goal);
                    if bot.stuck_time >= 0.75 {
                        let side = if bot.strafe_side { 1.0 } else { -1.0 };
                        let perp = [-desired[1] * side, desired[0] * side];
                        if self.bot_strafe_clear(bot.feet, perp) {
                            wish = perp;
                        } else if self.bot_strafe_clear(bot.feet, [-perp[0], -perp[1]]) {
                            bot.strafe_side = !bot.strafe_side;
                            wish = [-perp[0], -perp[1]];
                        } else if self.bot_strafe_clear(bot.feet, [-desired[0], -desired[1]]) {
                            wish = [-desired[0], -desired[1]];
                        }
                    }
                    maybe_bot_rocket_jump(bot, index, start, goal, distance, self.last_time.get(), rules, projectiles, shots, shot_yaws);
                }
                }
            }
            if !nav_handled && !self.bot_spawns.is_empty() {
                trace_branch = "patrol_spawns";
                // Fallback patrol, not the original navigation graph.
                bot.patrol_index %= self.bot_spawns.len();
                let goal = self.bot_spawns[bot.patrol_index].0;
                trace_target = Some(goal);
                trace_wp = Some(goal);
                let delta = [goal[0] - bot.feet[0], goal[1] - bot.feet[1]];
                let distance = delta[0].hypot(delta[1]);
                if distance < 48.0 {
                    bot.patrol_index = (bot.patrol_index + 1) % self.bot_spawns.len();
                } else {
                    wish = [delta[0] / distance, delta[1] / distance];
                    bot.yaw = delta[1].atan2(delta[0]).to_degrees();
                }
            }
        if let Some(yaw) = obj.combat_yaw {
            bot.yaw = yaw;
        }
        bot.ai.nearest_rp_cache = std::mem::take(&mut obj.rp_cache);
        combat.wish = wish;
        combat.trace_wp = trace_wp;
        obj.nav_handled = nav_handled;
        obj.trace_role = trace_role;
        obj.trace_branch = trace_branch;
        obj.trace_target = trace_target;
    }
}
