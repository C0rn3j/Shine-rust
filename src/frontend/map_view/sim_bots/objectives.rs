use super::super::sim::NavPathMode;
use super::super::types::*;
use super::super::*;
use super::helpers::{
    ai_trace_enabled, bot_turn_toward_yaw, bot_usable_weapons_mask, evaluate_bot_item_goal_score,
    maybe_bot_rocket_jump, pickup_kind_to_og_item_id,
};
use super::{BotCombatOutcome, BotObjectiveState, BotTickCtx, BotTickOut};

impl MapWorld {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn step_bot_item_and_ctf_objectives(
        &mut self,
        index: usize,
        bot: &mut BotActor,
        start: [f32; 3],
        ctx: &BotTickCtx<'_>,
        snapshot: &[([f32; 3], bool, Option<Vec<u8>>)],
        combat: &mut BotCombatOutcome,
        out: &mut BotTickOut,
    ) -> BotObjectiveState {
        let humans = ctx.humans;
        let team_game = ctx.team_game;
        let dt = ctx.dt;
        let ctf = ctx.ctf;
        let rules = ctx.rules;
        let snapshot_combat = &ctx.snapshot_combat;
        let now_es = self.last_time.get();
        let ctf_actors = &ctx.ctf_actors;
        let projectiles = &mut out.projectiles;
        let shots = &mut out.shots;
        let shot_yaws = &mut out.shot_yaws;
        let own_team = snapshot[index].2.as_deref();
        let dom_escort_owner = combat.dom_escort_owner;
        let dom_is_points_defender = combat.dom_is_points_defender;
        let dom_is_other_attacker = combat.dom_is_other_attacker;
        let dom_is_attack_enemy_points = combat.dom_is_attack_enemy_points;
        let bot_landing_active = combat.bot_landing_active;
        let _player_targeting_me = combat.player_targeting_me;
        let selected = combat.selected;
        let mut wish = combat.wish;
        let mut trace_wp = combat.trace_wp;
        let trace_on = ai_trace_enabled();
        let mut trace_top_items = String::new();
        let mut trace_role: &'static str = "none";
        let mut trace_branch: &'static str;
        let mut trace_target: Option<[f32; 3]> = None;
                let combat_yaw = selected.map(|_| bot.yaw);
                // Real OG behavior confirmed from `captures/KC37.log` and `captures/LR30037.log`:
                // - When unarmed (pistol only), unowned weapons score ~+4000 higher than armor/ammo
                //   so both `Carrier` and `BaseDefender` grab a real weapon before rushing objectives.
                // - When both flags are carried (`CTF_Carrier_Check` `0x10094650`), the carrier also
                //   opportunistically grabs pickups within `400 + 100*unarmed + 2*(100-hp)`.
                // Exact OG `GetEntityUsableWeaponsMask` (`0x100c0c80`): non-pistol weapon with ammo > 0.
                let has_usable_weapon = bot_usable_weapons_mask(bot, rules.sonic_shot_size) != 0;
                let unarmed = !has_usable_weapon;
                // Refresh per-bot 256-node / 32-hop BFS cache (`RefreshBotVisibleWaypoints` `0x100e2610`).
                let cached_bot_rp = if !self.bot_patrol_graph.is_empty() {
                    let brp = self.bot_patrol_graph.iter().enumerate().min_by(|(_, a), (_, b)| {
                        let da = (a.origin[0] - bot.feet[0]).powi(2) + (a.origin[1] - bot.feet[1]).powi(2) + (a.origin[2] - bot.feet[2]).powi(2);
                        let db = (b.origin[0] - bot.feet[0]).powi(2) + (b.origin[1] - bot.feet[1]).powi(2) + (b.origin[2] - bot.feet[2]).powi(2);
                        da.total_cmp(&db)
                    }).map(|(i, _)| i);
                    let is_ctf_base_defender = ctf.is_some_and(|ctf| {
                        let Some(team) = (match own_team {
                            Some(b"1") => Some(crate::engine::ctf::Team::Blue),
                            Some(b"2") => Some(crate::engine::ctf::Team::Red),
                            _ => None,
                        }) else {
                            return false;
                        };
                        let actor = crate::engine::ctf::Actor {
                            id: index + 1,
                            team,
                            position: bot.feet,
                            alive: true,
                            deaths: bot.deaths,
                        };
                        ctf.assign_role(ctf_actors, actor) == crate::engine::ctf::CtfRole::BaseDefender
                    });
                    // In OG `CTF_Main_Think` (`ideal_assault_callbacks.cpp:2215`), bots start as
                    // `CTF_OB_Carrier` on frame 3 while `currentWaypoint == NULL`, and only demote
                    // to `CTF_OB_BaseDefender` at frame 10 after `currentWaypoint` is initialized.
                    // Because `ShineNative` skips that transient dual-commander race, avoid wiping
                    // `visible_wp_cache` for `BaseDefender` on spawn or `CTF_R_BaseDefender`'s
                    // `-1200` penalty (`ideal_assault_callbacks.cpp:2466`) rejects spawn armor.
                    let skip_spawn_wp_cache = crate::engine::bot_logic::legacy_og_bugs_enabled()
                        && !bot.ai.spawn_waypoint_initialized
                        && !is_ctf_base_defender;
                    if skip_spawn_wp_cache {
                        bot.visible_wp_cache = Default::default();
                    } else if let Some(bot_rp) = brp {
                        bot.visible_wp_cache.refresh(&self.bot_patrol_graph, bot_rp);
                    }
                    brp
                } else {
                    None
                };
                if bot.ai.nearest_rp_cache_graph_len != self.bot_patrol_graph.len() {
                    bot.ai.nearest_rp_cache.clear();
                    bot.ai.nearest_rp_cache_graph_len = self.bot_patrol_graph.len();
                }
                let rp_cache = std::cell::RefCell::new(std::mem::take(&mut bot.ai.nearest_rp_cache));
                let visible_wp_count = if self.bot_patrol_graph.is_empty() {
                    0
                } else {
                    bot.visible_wp_cache.count
                };
                let now_time = self.rotator_time;
                bot.find_item_think_timer = (bot.find_item_think_timer - dt).max(0.0);
                let nearest_rp = |pos: [f32; 3]| -> Option<usize> {
                    if self.bot_patrol_graph.is_empty() {
                        return None;
                    }
                    let key = [pos[0].to_bits(), pos[1].to_bits(), pos[2].to_bits()];
                    if let Some(&idx) = rp_cache.borrow().get(&key) {
                        return Some(idx);
                    }
                    let idx = self.bot_patrol_graph
                        .iter()
                        .enumerate()
                        .min_by(|(_, a), (_, b)| {
                            let da = (a.origin[0] - pos[0]).powi(2) + (a.origin[1] - pos[1]).powi(2) + (a.origin[2] - pos[2]).powi(2);
                            let db = (b.origin[0] - pos[0]).powi(2) + (b.origin[1] - pos[1]).powi(2) + (b.origin[2] - pos[2]).powi(2);
                            da.total_cmp(&db)
                        })
                        .map(|(i, _)| i)?;
                    rp_cache.borrow_mut().insert(key, idx);
                    Some(idx)
                };
                let mut chosen_pickup_target: Option<[f32; 3]> = None;
                let mut ran_find_item_think = false;
                let mut deferred_find_item_while_taking = false;
                let mut take_item_just_completed = false;
                let mut find_best_item = |b: &BotActor, max_dist: f32, min_score: f32, role_ctx: Option<(crate::engine::bot_logic::CtfItemRole, bool, bool, bool, [f32; 3], bool, bool)>| -> Option<[f32; 3]> {
                    let base_def_is_main =
                        role_ctx.is_some_and(|(_, _, _, _, _, _, is_main)| is_main);
                    // Exact OG `AICallback_FindItem_Think` (`ai_weapon_helpers.cpp:1244-1248`),
                    // `Lr300_FindItem_Think` (`ai_combat.cpp:188-192`), `Mario_FindItem_Think`
                    // (`ai_decisions.cpp:210-214`): when `OB_TakeItem` is the active main objective,
                    // do NOT re-score or switch pickups on timer expiry; sleep `+3.0s` and keep
                    // pursuing it until `AICallback_TakeItem_Check` (`ideal_weapon_decisions.cpp:192-265`)
                    // terminates it (`TIME_OUT`, `ITEMRESPAWN_TOO_FAR`, `!CheckEntityNeedsItemOrAmmo`,
                    // `BOT_IN_BAD_POI`, or `NOT_MAIN`).
                    if let Some(prev) = b.active_pickup_target
                        && (!base_def_is_main || b.find_item_think_timer > 0.0)
                    {
                        let timed_out = b.ai.take_item_timeout > 0.0
                            && now_time > b.ai.take_item_timeout;
                        let prev_dist = (prev[0] - b.feet[0])
                            .hypot(prev[1] - b.feet[1])
                            .hypot(prev[2] - b.feet[2]);
                        if !timed_out
                            && let Some(p) = self.pickups.iter().find(|p| {
                                p.origin == prev
                                    && (p.respawn_timer <= 0.0
                                        || (p.respawn_timer <= 4.0 && prev_dist > 64.0))
                            })
                        {
                            let item_id = pickup_kind_to_og_item_id(&p.kind);
                            let eval_input = crate::engine::bot_logic::BotItemEvalInput {
                                health: b.health as f32,
                                armor: b.armor,
                                has_medipack: b.medipacks > 0,
                                owned_weapons: b.owned_weapons,
                                ammo: b.ammo,
                                has_usable_weapon,
                                item_staleness: 0.0,
                                enemy_unseen_time: (now_time - b.ai.spawn_time).max(0.0),
                                hurt_damage: 0.0,
                                sonic_shot_size: rules.sonic_shot_size,
                            };
                            if crate::engine::bot_logic::check_entity_needs_item_or_ammo(
                                item_id,
                                &eval_input,
                            ) {
                                if !base_def_is_main && b.find_item_think_timer <= 0.0 {
                                    deferred_find_item_while_taking = true;
                                }
                                chosen_pickup_target = Some(prev);
                                return Some(prev);
                            }
                        }
                        take_item_just_completed = true;
                        return None;
                    }
                    // Exact OG `AICallback_FindItem_Think` (`0x100b7c90`): never fall through
                    // the 4.0s cooldown while `OB_FindItem` is waiting to re-think.
                    if b.find_item_think_timer > 0.0 {
                        return None;
                    }
                    ran_find_item_think = true;
                    let mut candidates: Vec<(f32, f32, _)> = self.pickups
                        .iter()
                        // Exact OG `AICallback_C_NearstItems` (`0x100a57d0`): include spawned items
                        // and items respawning within `20.0s` (penalized by `R_*_BaseGetItem`).
                        .filter(|p| p.respawn_timer <= 20.0)
                        .filter_map(|p| {
                            let d_xy = (p.origin[0] - b.feet[0]).hypot(p.origin[1] - b.feet[1]);
                            let dz = p.origin[2] - b.feet[2];
                            let d = d_xy.hypot(dz);
                            if d > max_dist { return None; }
                            // Exact OG `TakeItem_Check` (`0x100b7520:104`): avoid camping on empty pads.
                            let respawn_ok = p.respawn_timer <= 0.0
                                || (p.respawn_timer <= 4.0 && d / 320.0 >= p.respawn_timer)
                                || (b.ideal_profile.base_get_item_proc
                                    == crate::engine::bot_logic::BotItemPersona::Mario
                                    && p.respawn_timer <= 20.0
                                    && d / 320.0 >= p.respawn_timer - 1.0);
                            if !respawn_ok {
                                return None;
                            }
                            let item_state = b.item_states.get(&item_state_key(p.origin));
                            // Exact OG `AICallback_FindItem_Think` (`0x100b7c90`): skip items within 64u
                            // of any recorded failed/blocked position in `C_ItemState`.
                            if item_state.is_some_and(|st| st.is_bad_position(b.feet)) {
                                return None;
                            }
                            if let Some(st) = item_state {
                                let p_skip = crate::engine::bot_logic::nearest_items_fail_skip_prob(
                                    st.fail_count,
                                    (now_time - st.last_visited).max(0.0),
                                );
                                if p_skip > 0.0 {
                                    let mut r = now_time.to_bits()
                                        ^ (index as u32).wrapping_mul(0x9e37_79b9)
                                        ^ p.origin[0].to_bits();
                                    if lcg_unit_f32(&mut r) < p_skip {
                                        return None;
                                    }
                                }
                            }
                            // Exact OG `SortItemEntitiesByDistance` (`0x100a56a0`): Z delta weighted by 1.25.
                            let dz_sort = dz * 1.25;
                            let d_sort_sq = d_xy * d_xy + dz_sort * dz_sort;
                            Some((d_sort_sq, d, p))
                        })
                        .collect();
                    // Exact OG `AICallback_C_NearstItems` (`0x100a57d0`): sort all valid items by
                    // Z-weighted distance from bot and keep up to 24 nearest (`0x17 < index`).
                    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
                    candidates.truncate(24);
                    let nearest_cluster = |pos: [f32; 3]| -> Option<usize> {
                        let rp_idx = nearest_rp(pos)?;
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
                                        let da = (a.origin[0] - pos[0]).powi(2) + (a.origin[1] - pos[1]).powi(2) + (a.origin[2] - pos[2]).powi(2);
                                        let db = (b.origin[0] - pos[0]).powi(2) + (b.origin[1] - pos[1]).powi(2) + (b.origin[2] - pos[2]).powi(2);
                                        da.total_cmp(&db)
                                    })
                                    .map(|(i, _)| i)
                            })
                    };
                    let own_stand_cluster = role_ctx.and_then(|(_, _, _, _, own_stand, base_def_active, _)| {
                        if base_def_active && !self.bot_refpoint_clusters.is_empty() {
                            nearest_cluster(own_stand)
                        } else {
                            None
                        }
                    });
                    let mut scored: Vec<(f32, u32, f32, f32, f32, [f32; 3])> = candidates
                        .into_iter()
                        .filter_map(|(_, d, p)| {
                            let d_xy = (p.origin[0] - b.feet[0]).hypot(p.origin[1] - b.feet[1]);
                            let item_id = pickup_kind_to_og_item_id(&p.kind);
                            let item_state = b.item_states.get(&item_state_key(p.origin));
                            let item_rp = if !self.bot_patrol_graph.is_empty() {
                                let rp_idx = nearest_rp(p.origin)?;
                                let rp = &self.bot_patrol_graph[rp_idx];
                                // Exact OG `C_Nearst_Items` / `FindItem_Think` (`0x100b7c90`) filter:
                                // skip if item is > 288u from its linked refpoint on X/Y, > 144u on Z
                                // (`2*dz > 288`), or `dx^2 + dy^2 + (2*dz)^2 > 82944.0` (`288^2`).
                                // Mario (`0x1007b350`) and Lr300 (`0x10081800`) do NOT apply this filter.
                                if !matches!(
                                    b.ideal_profile.find_item_think_proc,
                                    crate::engine::bot_logic::BotItemPersona::Mario
                                        | crate::engine::bot_logic::BotItemPersona::Lr300
                                ) {
                                    let rdx = p.origin[0] - rp.origin[0];
                                    let rdy = p.origin[1] - rp.origin[1];
                                    let rdz2 = (p.origin[2] - rp.origin[2]) * 2.0;
                                    if rdx.abs() > 288.0 || rdy.abs() > 288.0 || rdz2.abs() > 288.0
                                        || rdx * rdx + rdy * rdy + rdz2 * rdz2 > 82944.0
                                    {
                                        return None;
                                    }
                                }
                                Some(rp_idx)
                            } else {
                                None
                            };
                            // Exact OG `FindItem_Think` (`0x100b7c90`): pass `Some(hops)` when inside
                            // the 256-node BFS cache, or `None` when outside (triggers the
                            // `urge * 0.7 + clamp(((bot.z - 100) - item.z) * 0.006, 0, 3.072)` branch).
                            let hops = item_rp
                                .and_then(|rp_idx| b.visible_wp_cache.hops.get(&rp_idx))
                                .map(|&h| f32::from(h));
                            // Intentional non-OG patch (ReverseDijkstra mode only): when BFS completed
                            // below the 256-node cap, skip items absent from `hops` so reverse-Dijkstra
                            // does not route to a disconnected node across a solid wall.
                            // Exact OG `FindItem_Think` (`0x100b7c90`) does NOT skip them — it relies on
                            // the `else` branch below (`clamp(((bot.z - 100) - item.z) * 0.006, 0, 3.072)`)
                            // so bots can drop off isolated high ledges like `enter` cluster 15.
                            if NavPathMode::from_env() == NavPathMode::ReverseDijkstra
                                && hops.is_none()
                                && item_rp.is_some()
                                && (4..256).contains(&b.visible_wp_cache.count)
                            {
                                return None;
                            }
                            let item_z = item_rp.map_or(p.origin[2], |rp_idx| {
                                self.bot_patrol_graph[rp_idx].origin[2]
                            });
                            // OG `FindItem_Think` (`ai_weapon_helpers.cpp:1338`, `ai_combat.cpp:337`,
                            // `ai_decisions.cpp:340`) compares `node->origin[2]` against `owner->origin[2]`
                            // (`b.feet[2] + 32.0`, hull center) rather than feet Z.
                            let mut fp = crate::engine::bot_logic::find_item_fp_factor_for_persona(
                                b.ideal_profile.find_item_think_proc,
                                visible_wp_count,
                                b.feet[2] + 32.0,
                                item_z,
                                hops,
                            );
                            // Exact OG `FindItem_Think` (`0x100b7c90`): initial `flScore` checks `> 10`
                            // while `ScoreBotItemGoal*` subtracts `damage * 800.0` for any `damage > 0`.
                            let hurt_damage_any = item_rp.and_then(|rp_idx| {
                                let pt = &self.bot_patrol_graph[rp_idx];
                                self.hurts.iter().find(|h| {
                                    h.active && h.damage > 0 && (0..3).all(|a| {
                                        pt.origin[a] >= h.bounds_min[a] && pt.origin[a] <= h.bounds_max[a]
                                    })
                                }).map(|h| h.damage)
                            });
                            let hurt_damage_gt10 = hurt_damage_any.filter(|&d| d > 10);
                            let last_visited = item_state.map_or(0.0, |st| st.last_visited);
                            let mut score_init = if let Some(dmg) = hurt_damage_gt10 {
                                dmg as f32 * -800.0
                            } else {
                                let fail_count = item_state.map_or(0, |st| st.fail_count);
                                let freshness = (now_time - last_visited).clamp(0.0, 300.0) * 2.0;
                                let fail_pen = match b.ideal_profile.find_item_think_proc {
                                    crate::engine::bot_logic::BotItemPersona::Mario
                                    | crate::engine::bot_logic::BotItemPersona::Lr300 => -30.0,
                                    _ => -50.0,
                                };
                                f32::from(fail_count) * fail_pen + freshness
                            };
                            if matches!(
                                b.ideal_profile.find_item_think_proc,
                                crate::engine::bot_logic::BotItemPersona::Mario
                                    | crate::engine::bot_logic::BotItemPersona::Lr300
                            ) && hurt_damage_gt10.is_none()
                            {
                                // Exact OG `AICallback_Lr300_FindItem_Think` (`ai_combat.cpp:249-291`)
                                // and `AICallback_Mario_FindItem_Think` (`ai_decisions.cpp:265-305`):
                                // compute `distances[i]` from live `enemy->origin`, but item danger `d`
                                // from `C_EnemyState.points[0]` (`last_seen_pos`, zero-initialized in
                                // `C_EnemyState_Init` `ideal_actor_callbacks.cpp:624-647` until spotted).
                                // Default mode skips unseen enemies rather than emulating the `(0,0,0)` bug.
                                let legacy_zero_unseen =
                                    crate::engine::bot_logic::legacy_og_bugs_enabled();
                                let mut enemies_prox: Vec<([f32; 3], [f32; 3], bool, bool)> =
                                    Vec::new();
                                for (oi, o) in snapshot.iter().enumerate() {
                                    if oi == index
                                        || !o.1
                                        || (team_game && o.2.as_deref() == own_team)
                                    {
                                        continue;
                                    }
                                    let tid = BotTarget::Bot(oi);
                                    let st_opt = b.ai.enemy_states.get(&tid);
                                    let known_pos = match st_opt {
                                        Some(st) if st.estimated_hp > 0.0 => st.last_seen_pos,
                                        Some(_) => continue,
                                        None if legacy_zero_unseen => [0.0, 0.0, 0.0],
                                        None => continue,
                                    };
                                    let live_pos = [o.0[0], o.0[1], o.0[2] + 32.0];
                                    let is_cur = b.combat_target == Some(tid);
                                    let targets_me = st_opt.is_some_and(|st| {
                                        st.attacker_target == Some(BotTarget::Bot(index))
                                    });
                                    enemies_prox.push((live_pos, known_pos, is_cur, targets_me));
                                }
                                for h in humans {
                                    let h_team = h.team.unwrap_or(crate::engine::ctf::Team::Blue);
                                    if !h.notarget
                                        && h.health > 0.0
                                        && (!team_game || own_team != Some(match h_team {
                                            crate::engine::ctf::Team::Blue => &b"1"[..],
                                            crate::engine::ctf::Team::Red => &b"2"[..],
                                        }))
                                    {
                                        let tid = BotTarget::Human(h.id);
                                        let st_opt = b.ai.enemy_states.get(&tid);
                                        let known_pos = match st_opt {
                                            Some(st) if st.estimated_hp > 0.0 => st.last_seen_pos,
                                            Some(_) => continue,
                                            None if legacy_zero_unseen => [0.0, 0.0, 0.0],
                                            None => continue,
                                        };
                                        let live_pos = [h.feet[0], h.feet[1], h.feet[2] + 32.0];
                                        let is_cur = b.combat_target == Some(tid);
                                        let targets_me = st_opt.is_some_and(|st| {
                                            st.attacker_target == Some(BotTarget::Bot(index))
                                        });
                                        enemies_prox.push((live_pos, known_pos, is_cur, targets_me));
                                    }
                                }
                                score_init += crate::engine::bot_logic::find_item_enemy_proximity_score_with_known_pos(
                                    b.ideal_profile.find_item_think_proc,
                                    b.health as f32,
                                    b.armor,
                                    has_usable_weapon,
                                    b.owned_weapons[5] && b.ammo[5] > 0,
                                    b.owned_weapons[4] && b.ammo[4] > 0,
                                    [b.feet[0], b.feet[1], b.feet[2] + 32.0],
                                    p.origin,
                                    &enemies_prox,
                                );
                            }
                            // Exact OG `FindItem_Think` (`0x100b7c90` / `0x1007b350` / `0x10081800`):
                            // require clear LOS (`C_ItemState.flLast_value > 0`). Mario uses `|dz| < 32`
                            // and `fp *= 5.0` only; others use `|dz| < 48`, `+100.0`, and `fp *= 5.0`.
                            let is_mario_fi = b.ideal_profile.find_item_think_proc
                                == crate::engine::bot_logic::BotItemPersona::Mario;
                            let z_lim = if is_mario_fi { 32.0 } else { 48.0 };
                            if b.on_ground
                                && (p.origin[0] - b.feet[0]).abs() <= 128.0
                                && (p.origin[1] - b.feet[1]).abs() <= 128.0
                                && d_xy <= 128.0
                                && (p.origin[2] - b.feet[2]).abs() < z_lim
                            {
                                let it_pos = [p.origin[0], p.origin[1], p.origin[2] + 16.0];
                                let idelta = [it_pos[0] - start[0], it_pos[1] - start[1], it_pos[2] - start[2]];
                                let idist = len3(idelta);
                                let los_clear = idist <= 1.0
                                    || self.trace_ray(start, idelta.map(|v| v / idist), idist).is_none();
                                if los_clear {
                                    if !is_mario_fi {
                                        score_init += 100.0;
                                    }
                                    fp *= 5.0;
                                }
                            }
                            // Per-bot `R_*_BaseGetItem` dispatch (`Data/Scripts/*.map` → `ShineEng.dll`):
                            // `Baster` (`0x100790a0`/`0x100786e0`), `Mario` (`0x1007f4e0`/`0x1007ec00`),
                            // `Lr300` (`0x10085e60`/`0x10085450`), `Ron` (`0x1008b4d0`/`0x1008ab50`),
                            // `Gregor` (`0x10091190`/`0x10090640`), fallback `AICallback_R_BaseGetItem`.
                            let eval_input = crate::engine::bot_logic::BotItemEvalInput {
                                health: b.health as f32,
                                armor: b.armor,
                                has_medipack: b.medipacks > 0,
                                owned_weapons: b.owned_weapons,
                                ammo: b.ammo,
                                has_usable_weapon,
                                item_staleness: (now_time - last_visited).max(0.0),
                                enemy_unseen_time: (now_time - b.ai.spawn_time).max(0.0),
                                hurt_damage: hurt_damage_any.unwrap_or(0) as f32,
                                sonic_shot_size: rules.sonic_shot_size,
                            };
                            let (dfp_mario, dscore_mario) =
                                if b.ideal_profile.base_get_item_proc == crate::engine::bot_logic::BotItemPersona::Mario
                                    && p.respawn_timer > 0.0
                                {
                                    let travel = d / 320.0;
                                    crate::engine::bot_logic::mario_find_item_respawn_arrival_boost(
                                        p.respawn_timer,
                                        travel,
                                    )
                                } else {
                                    (0.0, 0.0)
                                };
                            let fp = fp + dfp_mario;
                            let (raw, base_score, cand_needed) = match b.ideal_profile.base_get_item_proc.evaluate_item_goal(item_id, &eval_input) {
                                Some(Some(v)) => {
                                    let is_dropped = p.despawn_timer.is_some();
                                    let adj = crate::engine::bot_logic::apply_dropped_item_goal_modifier(
                                        b.ideal_profile.base_get_item_proc,
                                        item_id,
                                        is_dropped,
                                        true,
                                        &b.owned_weapons,
                                        &b.ammo,
                                        v,
                                    ) + crate::engine::bot_logic::ctf_flag_item_goal_score(
                                        item_id,
                                        if own_team == Some(b"2") { 2 } else { 1 },
                                    );
                                    (adj, (fp + 1.0) * adj + dscore_mario, true)
                                }
                                Some(None) => {
                                    let pen = match b.ideal_profile.base_get_item_proc {
                                        crate::engine::bot_logic::BotItemPersona::Mario
                                        | crate::engine::bot_logic::BotItemPersona::Gregor => -1000.0,
                                        _ => -100.0,
                                    };
                                    (0.0, pen, false)
                                }
                                None => {
                                    let v = evaluate_bot_item_goal_score(b, item_id);
                                    (v, (fp + 1.0) * v + dscore_mario, v > 0.0)
                                }
                            };
                            let ctf_delta = if let Some((role, own_carried, own_home, i_carry, own_stand, base_def_active, base_def_is_main)) = role_ctx {
                                let d_stand = (p.origin[0] - own_stand[0])
                                    .hypot(p.origin[1] - own_stand[1])
                                    .hypot(p.origin[2] - own_stand[2]);
                                // Exact OG lookup (`R_BaseDefender` `0x10096c60`):
                                // `cluster = *(int *)(entity->refpoint + 0xd4)` via `refpoint` membership.
                                let (same_cluster, adj_cluster) = if base_def_active && !self.bot_refpoint_clusters.is_empty() {
                                    match (nearest_cluster(p.origin), own_stand_cluster) {
                                        (Some(ic), Some(sc)) if ic == sc => (true, false),
                                        (Some(ic), Some(sc)) => (false, self.bot_refpoint_clusters[sc].neighbor_clusters.contains(&ic)),
                                        _ => (false, false),
                                    }
                                } else {
                                    (false, false)
                                };
                                crate::engine::bot_logic::ctf_take_item_score_delta(
                                    &crate::engine::bot_logic::CtfItemScoreParams {
                                        role,
                                        item_id,
                                        is_own_flag: false,
                                        is_enemy_flag: false,
                                        is_dropped_flag: false,
                                        own_flag_carried: own_carried,
                                        own_flag_home: own_home,
                                        bot_carries_enemy_flag: i_carry,
                                        has_usable_weapon,
                                        bot_armor: b.armor,
                                        carrier_stuck_count: b.ai.carrier_stuck_count,
                                        dist_to_bot: d,
                                        dist_to_own_flag: d_stand,
                                        base_defender_active: base_def_active,
                                        base_defender_is_main: base_def_is_main,
                                        same_cluster_as_own_flag: same_cluster,
                                        adj_cluster_as_own_flag: adj_cluster,
                                    },
                                )
                            } else {
                                // Exact OG: the +4000.0 unarmed weapon boost exists strictly inside
                                // `AICallback_CTF_R_Carrier` (`0x100967d0`), not non-CTF modes.
                                // `EvaluateBotItemGoalScore` (`0x100c0d20`) already adds the unarmed
                                // weapon bonus (+120..+220) in TDM/DM/Domination.
                                0.0
                            };
                            let base_org_delta = {
                                let bad_pos_near = item_state.is_some_and(|st| {
                                    st.bad_positions.iter().any(|bp| {
                                        let dx = bp[0] - b.feet[0];
                                        let dy = bp[1] - b.feet[1];
                                        let dz = bp[2] - b.feet[2];
                                        dx.abs() <= 64.0 && dy.abs() <= 64.0 && dz.abs() <= 64.0
                                            && dx * dx + dy * dy + dz * dz <= 4096.0
                                    })
                                });
                                let item_has_water = item_rp.is_some_and(|idx| self.bot_patrol_graph[idx].has_water);
                                let item_free_water_surface =
                                    item_rp.is_some_and(|idx| self.bot_patrol_graph[idx].free_water_surface);
                                let bot_rp = cached_bot_rp;
                                let same_rp = item_rp.is_some() && item_rp == bot_rp;
                                // Match OG `IsBotAirborneOrFalling` (`0x100da6c0`): only suppress
                                // category-6 items when the bot has no solid ground within
                                // `gravity * 0.1 + 18.0` units below (prevents 4u step-down lips
                                // on `af` from triggering `-20000.0`).
                                let airborne_with_main_obj = self.is_bot_airborne_or_falling(b)
                                    && (b.active_pickup_target.is_some() || b.ctf_defend_returning);
                                crate::engine::bot_logic::base_org_ctrl_item_score_delta_for_persona(
                                    b.ideal_profile.base_org_ctrl_proc,
                                    d,
                                    bad_pos_near,
                                    item_has_water,
                                    b.water_level > 0,
                                    item_free_water_surface,
                                    same_rp,
                                ) + crate::engine::bot_logic::base_org_ctrl_airborne_item_penalty(
                                    b.ideal_profile.base_org_ctrl_proc,
                                    airborne_with_main_obj,
                                )
                            };
                            let active_enemy_ctx = if let Some((target_id, enemy_delta, _)) = selected {
                                let enemy_hp = match target_id {
                                    BotTarget::Bot(id) => snapshot_combat.get(id).map_or(0.0, |c| c.0 as f32),
                                    BotTarget::Human(pid) => humans.iter().find(|h| h.id == pid).map_or(0.0, |h| h.health),
                                };
                                let st_opt = b.ai.enemy_states.get(&target_id);
                                let vis_now = st_opt.map_or(true, |st| st.visible_now);
                                let dt_vis = st_opt.map_or(0.0, |st| (now_es - st.last_visible_time).max(0.0));
                                Some((enemy_delta, enemy_hp, vis_now, dt_vis))
                            } else {
                                b.ai.enemy_states
                                    .iter()
                                    .filter(|(_, st)| (now_es - st.last_visible_time) <= 5.0)
                                    .max_by(|a, c| a.1.last_visible_time.total_cmp(&c.1.last_visible_time))
                                    .map(|(_, st)| {
                                        let ed = [
                                            st.last_seen_pos[0] - start[0],
                                            st.last_seen_pos[1] - start[1],
                                            st.last_seen_pos[2] - start[2],
                                        ];
                                        (ed, st.estimated_hp, st.visible_now, (now_es - st.last_visible_time).max(0.0))
                                    })
                            };
                            let has_any_owned_weapon = b.owned_weapons[1..].iter().any(|&w| w);
                            let evas_delta = if let Some((enemy_delta, enemy_hp, vis_now, dt_vis)) = active_enemy_ctx {
                                let e_dist = (enemy_delta[0] * enemy_delta[0]
                                    + enemy_delta[1] * enemy_delta[1]
                                    + enemy_delta[2] * enemy_delta[2])
                                    .sqrt();
                                let to_item = [
                                    p.origin[0] - b.feet[0],
                                    p.origin[1] - b.feet[1],
                                    p.origin[2] - b.feet[2],
                                ];
                                let dot = if d > 1e-3 && e_dist > 1e-3 {
                                    (to_item[0] * enemy_delta[0]
                                        + to_item[1] * enemy_delta[1]
                                        + to_item[2] * enemy_delta[2])
                                        / (d * e_dist)
                                } else {
                                    0.0
                                };
                                let engage_dist = (b.ideal_profile.enemy_critical_dist * 0.45).clamp(160.0, 480.0);
                                let pros_vis_window = match b.ideal_profile.fighting_pros_proc {
                                    crate::engine::bot_logic::BotItemPersona::Generic => !vis_now && dt_vis <= 3.0,
                                    crate::engine::bot_logic::BotItemPersona::Mario => vis_now && dt_vis <= 5.0,
                                    _ => vis_now && dt_vis <= 3.0,
                                };
                                let duel_vis_window = match b.ideal_profile.fighting_duel_proc {
                                    crate::engine::bot_logic::BotItemPersona::Generic => !vis_now && dt_vis <= 3.0,
                                    _ => vis_now && dt_vis <= 3.0,
                                };
                                let fighting_base = crate::engine::bot_logic::fighting_item_score_delta_for_persona(
                                    b.ideal_profile.fighting_proc,
                                    item_id,
                                    enemy_hp,
                                    b.active_weapon,
                                    &b.owned_weapons,
                                    has_usable_weapon,
                                    &b.ammo,
                                );
                                fighting_base + if b.health < 25 && b.medipacks == 0 {
                                    let mario_evas_pen = if b.ideal_profile.fighting_evas_proc
                                        == crate::engine::bot_logic::BotItemPersona::Mario
                                    {
                                        crate::engine::bot_logic::mario_fighting_evas_hp_armor_penalty(
                                            b.health as f32,
                                            b.armor,
                                        )
                                    } else {
                                        0.0
                                    };
                                    mario_evas_pen + crate::engine::bot_logic::fighting_evas_item_score_delta_for_persona(
                                        b.ideal_profile.fighting_evas_proc,
                                        item_id,
                                        b.health as f32,
                                        b.medipacks > 0,
                                        has_any_owned_weapon,
                                        d,
                                        e_dist,
                                        dot,
                                        fp,
                                    )
                                } else if e_dist > engage_dist {
                                    crate::engine::bot_logic::fighting_pros_item_score_delta_for_persona(
                                        b.ideal_profile.fighting_pros_proc,
                                        raw,
                                        b.health as f32,
                                        b.armor,
                                        enemy_hp,
                                        pros_vis_window,
                                        d,
                                        e_dist,
                                        dot,
                                        fp,
                                    )
                                } else {
                                    crate::engine::bot_logic::fighting_duel_item_score_delta_for_persona(
                                        b.ideal_profile.fighting_duel_proc,
                                        duel_vis_window,
                                        d,
                                        e_dist,
                                        dot,
                                        fp,
                                    )
                                }
                            } else {
                                0.0
                            };
                            let dom_def_delta = if team_game && !self.dom_points.is_empty() {
                                let bot_team = if own_team == Some(b"2") { 2u8 } else { 1u8 };
                                let usable_mask = bot_usable_weapons_mask(b, rules.sonic_shot_size);
                                let nearest_owned_dist = if dom_is_points_defender {
                                    self.dom_points
                                        .iter()
                                        .filter(|pt| pt.owner_team == bot_team)
                                        .map(|pt| {
                                            let dx = p.origin[0] - pt.origin[0];
                                            let dy = p.origin[1] - pt.origin[1];
                                            let dz = p.origin[2] - pt.origin[2];
                                            (dx * dx + dy * dy + dz * dz).sqrt()
                                        })
                                        .min_by(f32::total_cmp)
                                } else {
                                    None
                                };
                                let mario_dom = if b.ideal_profile.base_get_item_proc
                                    == crate::engine::bot_logic::BotItemPersona::Mario
                                {
                                    crate::engine::bot_logic::mario_base_get_item_dom_delta(
                                        usable_mask,
                                        b.armor,
                                        b.health as f32,
                                    )
                                } else {
                                    0.0
                                };
                                let take_dom = if b.active_pickup_target.is_some() {
                                    crate::engine::bot_logic::take_item_dom_score_delta(
                                        b.ideal_profile.take_item_proc,
                                        raw,
                                        usable_mask,
                                        b.armor,
                                        b.health as f32,
                                    )
                                } else {
                                    0.0
                                };
                                nearest_owned_dist
                                    .map(|dist| {
                                        crate::engine::bot_logic::dom_points_defender_full_score_delta(
                                            6,
                                            0,
                                            dist,
                                            dist,
                                            dist < 256.0,
                                            false,
                                            b.dom_active_point.is_some(),
                                            !has_usable_weapon,
                                        )
                                    })
                                    .unwrap_or(0.0)
                                    + mario_dom
                                    + take_dom
                                    + if dom_escort_owner.is_some() {
                                        crate::engine::bot_logic::DOM_OWNER_DEFENDER_ITEM_PENALTY
                                    } else {
                                        0.0
                                    }
                                    + if dom_is_other_attacker {
                                        crate::engine::bot_logic::dom_other_attacker_score_delta(6, 0, false)
                                    } else {
                                        0.0
                                    }
                            } else {
                                0.0
                            };
                            let landing_delta = if bot_landing_active {
                                crate::engine::bot_logic::r_landing_score_delta(6, 0)
                            } else {
                                0.0
                            };
                            let take_item_delta = if let Some(prev) = b.active_pickup_target {
                                if p.origin != prev {
                                    if let Some(cur_p) = self.pickups.iter().find(|cp| cp.origin == prev && cp.respawn_timer <= 0.0) {
                                        let cur_id = pickup_kind_to_og_item_id(&cur_p.kind);
                                        let cur_eval_input = crate::engine::bot_logic::BotItemEvalInput {
                                            health: b.health as f32,
                                            armor: b.armor,
                                            has_medipack: b.medipacks > 0,
                                            owned_weapons: b.owned_weapons,
                                            ammo: b.ammo,
                                            has_usable_weapon,
                                            item_staleness: 0.0,
                                            enemy_unseen_time: (now_time - b.ai.spawn_time).max(0.0),
                                            hurt_damage: hurt_damage_any.unwrap_or(0) as f32,
                                            sonic_shot_size: rules.sonic_shot_size,
                                        };
                                        let cur_goal = match b
                                            .ideal_profile
                                            .base_get_item_proc
                                            .evaluate_item_goal(cur_id, &cur_eval_input)
                                        {
                                            Some(Some(v)) => v,
                                            Some(None) => 0.0,
                                            None => evaluate_bot_item_goal_score(b, cur_id),
                                        };
                                        let cur_d = ((prev[0] - b.feet[0]).powi(2)
                                            + (prev[1] - b.feet[1]).powi(2)
                                            + (prev[2] - b.feet[2]).powi(2))
                                            .sqrt();
                                        let cur_is_health = cur_id <= 4;
                                        let has_valid_nav = !b.active_nav_path.is_empty()
                                            && b.nav_path_cursor < b.active_nav_path.len();
                                        let direct_path = b.active_nav_path.len() <= 1 && has_valid_nav;
                                        let rem_hops = b
                                            .active_nav_path
                                            .len()
                                            .saturating_sub(b.nav_path_cursor) as i32;
                                        crate::engine::bot_logic::take_item_score_delta_for_persona(
                                            b.ideal_profile.take_item_proc,
                                            cur_d,
                                            cur_goal,
                                            cur_is_health,
                                            b.health as f32,
                                            d,
                                            cand_needed,
                                            raw,
                                            fp,
                                            p.respawn_timer.max(0.0),
                                            has_valid_nav,
                                            direct_path,
                                            rem_hops,
                                        )
                                    } else {
                                        0.0
                                    }
                                } else {
                                    0.0
                                }
                            } else {
                                0.0
                            };
                            let respawn_delta = if cand_needed {
                                crate::engine::bot_logic::base_get_item_respawn_penalty(
                                    p.respawn_timer,
                                )
                            } else {
                                0.0
                            };
                            let weighted = base_score
                                + score_init
                                + respawn_delta
                                + ctf_delta
                                + base_org_delta
                                + evas_delta
                                + dom_def_delta
                                + landing_delta
                                + take_item_delta;
                            Some((weighted, item_id, raw, fp, ctf_delta, p.origin))
                        })
                        .collect();
                    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
                    if trace_on && !scored.is_empty() {
                        use std::fmt::Write;
                        trace_top_items.clear();
                        trace_top_items.push('[');
                        for (i, (tot, id, raw, fp, ctf_d, orig)) in scored.iter().take(3).enumerate() {
                            if i > 0 { trace_top_items.push(','); }
                            let _ = write!(
                                trace_top_items,
                                "id={id}:tot={tot:.0}(r={raw:.0},fp={fp:.1},c={ctf_d:.0}@({:.0},{:.0},{:.0}))",
                                orig[0], orig[1], orig[2]
                            );
                        }
                        trace_top_items.push(']');
                    }
                    let chosen = scored.first().filter(|x| x.0 > min_score).map(|x| x.5);
                    if chosen.is_some() {
                        chosen_pickup_target = chosen;
                    }
                    chosen
                };
                // Exact OG Domination arbitration (`AICallback_DOM_FREE_WALKER_Think` `0x100995b0`
                // + `AICallback_DOM_R_CHECK_POINT` `0x1009be30`):
                // - While `DOM_OB_Check_Point` is active (`dom_active_point` is still unowned by our
                //   team), `DOM_R_CHECK_POINT` applies `-36000.0` to all category-6 actions including
                //   `S_TakeItem`, locking the bot onto capturing that point until done or `NO_TRACE`.
                // - When `DOM_OB_Check_Point` is NOT active (at spawn, after capture, or after
                //   `NO_TRACE`), `OB_FindItem` (`S_TakeItem`) competes head-to-head against
                //   `DOM_S_Check_Point` (e.g. `tmm_dom` Baster grabbing `weapon_rocketlauncher`
                //   `plus=5011.6` over `DOM_S_Check_Point` `plus=1800..2886`).
                let mut dom_think_fired = false;
                if ctf.is_none() && team_game && !self.dom_points.is_empty() {
                    let bot_team = if own_team == Some(b"2") { 2u8 } else { 1u8 };
                    if let Some(active_idx) = bot.dom_active_point {
                        if !self.dom_points.get(active_idx).is_some_and(|p| p.owner_team != bot_team) {
                            bot.dom_active_point = None;
                            bot.dom_last_failed_point = None;
                            // `AICallback_DOM_CHECK_POINT_Check` (`ideal_assault_callbacks.cpp:469`)
                            // returns control to its `parentGoal` (`DOM_OB_ATTACK_ENEMY_POINTS` /
                            // `DOM_OB_FREE_WALKER`), which do NOT bind `GoKuda_Nito_Autorun` in
                            // `Data/Scripts/*.map` (unlike `CTF_BaseDefender_Check`, which calls
                            // `SetIdealMainObjective(CTF_OB_Main)`). Leave `find_item_think_timer`
                            // intact so `OB_FindItem` stays on its normal cadence.
                        }
                    }
                    if !bot.ai.dom_think_initialized {
                        bot.ai.dom_think_initialized = true;
                        bot.ai.dom_think_timer = 0.05;
                    } else {
                        bot.ai.dom_think_timer -= dt;
                        if bot.ai.dom_think_timer <= 0.0 {
                            dom_think_fired = true;
                            bot.ai.dom_think_timer = if dom_is_attack_enemy_points { 1.0 } else { 1.5 };
                        }
                    }
                }
                let opportunistic_pickup = if ctf.is_none() && self.dom_points.is_empty() {
                    find_best_item(bot, f32::INFINITY, 0.0, None)
                } else if ctf.is_none() && team_game && !self.dom_points.is_empty() && bot.dom_active_point.is_none() {
                    let bot_team = if own_team == Some(b"2") { 2u8 } else { 1u8 };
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
                    let best_dom_score = self
                        .dom_points
                        .iter()
                        .enumerate()
                        .filter(|(pt_idx, pt)| pt.owner_team != bot_team && skip_failed != Some(*pt_idx))
                        .map(|(pt_idx, pt)| {
                            let d3 = dist_sq(pt.origin, bot.feet).sqrt();
                            let hops = if !self.bot_patrol_graph.is_empty() {
                                nearest_rp(pt.origin).and_then(|rp| bot.visible_wp_cache.hops.get(&rp).copied())
                            } else {
                                None
                            };
                            let is_recent = bot.dom_recent_points.contains(&Some(pt_idx));
                            let is_last_failed = bot.dom_last_failed_point.is_some_and(|(fi, _)| fi == pt_idx);
                            let hurt_dmg = self.check_hurt(pt.origin).map_or(0, |(dmg, _)| dmg);
                            if dom_is_attack_enemy_points {
                                let crowded_count = snapshot.iter().enumerate().filter(|(other_i, (other_feet, other_alive, other_team))| {
                                    *other_i != index
                                        && *other_alive
                                        && other_team.as_deref() == own_team
                                        && dist_sq(pt.origin, *other_feet) < dist_sq(pt.origin, bot.feet)
                                }).count();
                                crate::engine::bot_logic::dom_attack_enemy_points_score(
                                    hops,
                                    d3,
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
                                    d3,
                                    hops,
                                    is_recent,
                                    hurt_dmg,
                                )
                            }
                        })
                        .fold(0.0f32, f32::max);
                    // Exact OG DOM think cadences: `DOM_ATTACK_ENEMY_POINTS_Think` (`0x1009b150:274`)
                    // runs every `1.0s`, `DOM_FREE_WALKER_Think` (`0x100995b0:220`) runs every `1.5s`,
                    // and `DOM_OB_Main_Think` schedules the first think at `now + 0.05s`. While
                    // `OB_TakeItem` is active, a positive `DOM_S_Check_Point` preempts `OB_TakeItem`
                    // (`TAKEITEM_END_NOT_MAIN`). Skip when `DOM_OB_OWNER_DEFENDER` is active.
                    let dom_preempts_take_item = bot.active_pickup_target.is_some()
                        && dom_think_fired
                        && best_dom_score > 0.0
                        && dom_escort_owner.is_none();
                    if dom_preempts_take_item {
                        None
                    } else {
                        let min_score = if dom_think_fired { best_dom_score } else { 0.0 };
                        find_best_item(bot, f32::INFINITY, min_score, None)
                    }
                } else {
                    None
                };
                // `AICallback_CTF_BaseDefender_Check` (`0x10094ef0`) / `Think` (`0x10095130`) /
                // `R_BaseDefender` (`0x10096c60`):
                // - `returning = true` (`pMain_objective == CTF_OB_BaseDefender`): navigate back to
                //   own flag stand via the waypoint graph; release at 3D dist < 250u (or stuck > 1.5s).
                // - `returning = false` (released to `OB_FindItem`): every 2.0s check if 3D dist > 450u
                //   and re-engage `BaseDefender`.
                trace_branch = if opportunistic_pickup.is_some() { "opportunistic_pickup" } else { "none" };
                let target_point = opportunistic_pickup.or_else(|| ctf.and_then(|ctf| {
                let team = match own_team { Some(b"1") => crate::engine::ctf::Team::Blue, Some(b"2") => crate::engine::ctf::Team::Red, _ => return None };
                let actor = crate::engine::ctf::Actor { id: index + 1, team, position: bot.feet, alive: true, deaths: bot.deaths };
                let role = ctf.assign_role(&ctf_actors, actor);
                let goal = ctf.goal_for_team(&ctf_actors, actor);
                if trace_on {
                    trace_role = match role {
                        crate::engine::ctf::CtfRole::Carrier => "CTF_OB_Carrier",
                        crate::engine::ctf::CtfRole::BaseDefender => "CTF_OB_BaseDefender",
                        crate::engine::ctf::CtfRole::CarrierDefender => "CTF_OB_CarrierDefender",
                        crate::engine::ctf::CtfRole::FlagReturn => "CTF_OB_FlagReturn",
                    };
                }
                if role == crate::engine::ctf::CtfRole::BaseDefender {
                    if !bot.ai.ctf_base_defender_active {
                        bot.ai.ctf_base_defender_active = true;
                        bot.ctf_defend_returning = true;
                    }
                    let dx = goal[0] - bot.feet[0];
                    let dy = goal[1] - bot.feet[1];
                    let dz = goal[2] - bot.feet[2];
                    let dist3 = (dx * dx + dy * dy + dz * dz).sqrt();
                    let own_carried = matches!(ctf.flags[team.index()], crate::engine::ctf::FlagState::Carried { .. });
                    let own_home = matches!(ctf.flags[team.index()], crate::engine::ctf::FlagState::Home);
                    let enemy_idx = if team == crate::engine::ctf::Team::Blue { 1 } else { 0 };
                    let i_carry = matches!(ctf.flags[enemy_idx], crate::engine::ctf::FlagState::Carried { actor: id, .. } if id == index + 1);
                    let own_stand = ctf.bases[team.index()];
                    let chasing_flag_within_800 = bot.active_pickup_target.is_some_and(|t| {
                        let is_flag = if ctf.assault {
                            match ctf.flags[1] {
                                crate::engine::ctf::FlagState::Dropped { position: fpos, .. } => {
                                    (t[0] - fpos[0]).hypot(t[1] - fpos[1]) < 32.0
                                        && (t[2] - fpos[2]).abs() < 64.0
                                }
                                _ => false,
                            }
                        } else {
                            bot.stuck_time <= 0.5
                                && [crate::engine::ctf::Team::Blue, crate::engine::ctf::Team::Red]
                                    .into_iter()
                                    .filter(|&ft| !matches!(ctf.flags[ft.index()], crate::engine::ctf::FlagState::Carried { .. }))
                                    .any(|ft| {
                                        let fpos = ctf.position(ft);
                                        (t[0] - fpos[0]).hypot(t[1] - fpos[1]) < 32.0
                                            && (t[2] - fpos[2]).abs() < 64.0
                                    })
                        };
                        if !is_flag {
                            return false;
                        }
                        let fx = t[0] - bot.feet[0];
                        let fy = t[1] - bot.feet[1];
                        let fz = t[2] - bot.feet[2];
                        fx.abs() <= 800.0 && fy.abs() <= 800.0 && fz.abs() <= 800.0
                            && (fx * fx + fy * fy + fz * fz) <= 640_000.0
                    });
                    if bot.ctf_defend_returning {
                        // Exact OG `AICallback_CTF_BaseDefender_Check` (`0x10094ef0`):
                        // only release back to parent (`OB_FindItem`) when `nNav_stuck_flag != 0`
                        // (path completed / arrived or stuck) AND `dist3 < 250.0`.
                        let nav_done_or_arrived = dist3 < 96.0
                            || bot.stuck_time >= 0.5
                            || (!bot.active_nav_path.is_empty()
                                && bot.nav_path_target.is_some_and(|t| {
                                    (t[0] - goal[0]).hypot(t[1] - goal[1]) < 32.0
                                })
                                && bot.nav_path_cursor >= bot.active_nav_path.len());
                        if dist3 < 250.0 && nav_done_or_arrived && bot.active_pickup_target.is_none() {
                            bot.ctf_defend_returning = false;
                            bot.ctf_defend_timer = 2.0;
                            // Exact OG `CTF_BaseDefender_Check` (`0x10094ef0`) -> `SetIdealMainObjective(CTF_OB_Main)`
                            // (`0x100d1b20`) + `GoKuda_Nito_Autorun` (`0x100bef70`, event `0x1b/0x03`) ->
                            // `AICallback_FindItem_event_entry` (`0x100b86b0`): wake `OB_FindItem` within `<= 0.2s`
                            // instead of sitting idle until the `4.0s` cadence expires.
                            bot.find_item_think_timer = bot.find_item_think_timer.min(0.2);
                        } else {
                            // Exact OG `AICallback_CTF_R_BaseDefender` (`0x10096c60`) +
                            // `AICallback_FindItem_CheckChild` (`0x100b85c0`): evaluate
                            // `OB_FindItem` with the `-1200.0` main-objective penalty before
                            // canceling an active `OB_TakeItem`, so high-value pickups do not
                            // trigger a 0.2s blind 180-degree turnaround toward base every 2.0s.
                            if let Some(p) = find_best_item(
                                bot,
                                f32::INFINITY,
                                0.0,
                                Some((crate::engine::bot_logic::CtfItemRole::BaseDefender, own_carried, own_home, i_carry, own_stand, true, true)),
                            ) {
                                bot.ctf_defend_timer = 2.0;
                                trace_branch = "OB_FindItem";
                                return Some(p);
                            }
                            if bot.active_pickup_target.take().is_some() {
                                bot.find_item_think_timer = bot.find_item_think_timer.min(0.2);
                            }
                            trace_branch = "CTF_BaseDefender_Return";
                            return Some(goal);
                        }
                    } else {
                        bot.ctf_defend_timer -= dt;
                        if bot.ctf_defend_timer <= 0.0 {
                            bot.ctf_defend_timer = if ctf.assault { 4.0 } else { 2.0 };
                            let should_ret = if ctf.assault {
                                crate::engine::bot_logic::ass_base_defender_should_return(
                                    dist3,
                                    bot.stuck_time > 0.5,
                                    chasing_flag_within_800,
                                )
                            } else {
                                dist3 > 450.0 && !chasing_flag_within_800
                            };
                            if should_ret {
                                bot.ctf_defend_returning = true;
                                if bot.active_pickup_target.is_some() {
                                    // Force immediate re-score under `base_def_is_main = true`
                                    // (`-1200.0`) below instead of blindly dropping the target
                                    // for 0.2s.
                                    bot.find_item_think_timer = 0.0;
                                }
                            }
                        }
                    }
                    // Apply exact OG `AICallback_CTF_R_BaseDefender` (`0x10096c60`) stand-distance
                    // scoring (`+400` inside `400u`, `-(min(d, 1200) - 400) * 12` beyond, plus
                    // `-1200.0` when `CTF_OB_BaseDefender` is active main objective).
                    let is_main = bot.ctf_defend_returning;
                    if let Some(p) = find_best_item(
                        bot,
                        f32::INFINITY,
                        0.0,
                        Some((crate::engine::bot_logic::CtfItemRole::BaseDefender, own_carried, own_home, i_carry, own_stand, true, is_main)),
                    ) {
                        trace_branch = "OB_FindItem";
                        return Some(p);
                    }
                    // Exact OG `AICallback_CTF_R_BaseDefender` (`0x10096c60:74-91`) +
                    // `AICallback_CTF_BaseDefender_Think` (`0x10095130`): when no item is wanted
                    // and the defender is already past its return leash, return to base instead of
                    // falling through to `OB_Walk` and wandering across the map.
                    let should_ret_when_idle = if ctf.assault {
                        crate::engine::bot_logic::ass_base_defender_should_return(
                            dist3,
                            bot.stuck_time > 0.5,
                            chasing_flag_within_800,
                        )
                    } else {
                        dist3 > 450.0 && !chasing_flag_within_800
                    };
                    if is_main || should_ret_when_idle {
                        bot.ctf_defend_returning = true;
                        if bot.active_pickup_target.take().is_some() {
                            bot.find_item_think_timer = bot.find_item_think_timer.min(0.2);
                        }
                        trace_branch = "CTF_BaseDefender_Return";
                        return Some(goal);
                    }
                    // FindItem also submits S_Walk (0x100b8427), even when
                    // every item scores poorly. Let the normal walk fallback
                    // run instead of clearing its target every frame.
                    return None;
                }
                bot.ai.ctf_base_defender_active = false;
                bot.ctf_defend_returning = false;
                if role == crate::engine::ctf::CtfRole::Carrier {
                    if bot.stuck_time > 0.5 {
                        bot.ai.carrier_stuck_count = (bot.ai.carrier_stuck_count + 1).min(20);
                    } else if bot.stuck_time <= 0.0 {
                        bot.ai.carrier_stuck_count = 0;
                    }
                    let own_carried = matches!(ctf.flags[team.index()], crate::engine::ctf::FlagState::Carried { .. });
                    let own_home = matches!(ctf.flags[team.index()], crate::engine::ctf::FlagState::Home);
                    let enemy_idx = if team == crate::engine::ctf::Team::Blue { 1 } else { 0 };
                    let i_carry = matches!(ctf.flags[enemy_idx], crate::engine::ctf::FlagState::Carried { actor: id, .. } if id == index + 1);
                    let own_stand = ctf.bases[team.index()];
                    if i_carry && own_carried {
                        let radius = 400.0
                            + if unarmed { 100.0 } else { 0.0 }
                            + if bot.health < 55 { 2.0 * (100 - bot.health) as f32 } else { 0.0 };
                        let dist3_to_stand = (bot.feet[0] - own_stand[0])
                            .hypot(bot.feet[1] - own_stand[1])
                            .hypot(bot.feet[2] - own_stand[2]);
                        if dist3_to_stand <= radius
                            && let Some(p) = find_best_item(
                                bot,
                                f32::INFINITY,
                                0.0,
                                Some((crate::engine::bot_logic::CtfItemRole::Carrier, own_carried, own_home, i_carry, own_stand, false, false)),
                            )
                        {
                            trace_branch = "CTF_Carrier_Pickup";
                            return Some(p);
                        }
                    // When `!i_carry`, `AICallback_CTF_Carrier_Check` (`0x10094650`) emits
                    // `S_TakeItem(enemy_flag)` (`+1700.0`, `ExRu=3`) on every AI tick unless
                    // `OB_Landing` is active or `pMain_objective` is already
                    // `OB_TakeItem(enemy_flag)`. Even though `AICallback_CTF_R_Carrier` (`0x100967d0`)
                    // adds `+4000.0` for weapons while unarmed, `AICallback_FindItem_Think`
                    // (`0x100b7c90`) only runs once per `4.0s` cooldown and is immediately
                    // overridden on the next AI tick (0.1s later) by `CTF_OB_Carrier` heading
                    // straight for the enemy flag.
                    }
                }
                if role == crate::engine::ctf::CtfRole::CarrierDefender
                    || role == crate::engine::ctf::CtfRole::FlagReturn
                {
                    // Exact OG `AICallback_CTF_CarrierDefender_Think/GetTargetsFild` (`0x100954e0` /
                    // `0x10095670`) and `AICallback_CTF_FlagReturn_Think/GetTargetsFild` (`0x10095950` /
                    // `0x10095c40`): refresh every 1.0s and target the carrier's refpoint origin
                    // (`move_to = 2 RPOINT`), never chasing exact millimeter coordinates every frame.
                    bot.ctf_defend_returning = false;
                    bot.ctf_defend_timer -= dt;
                    if bot.ctf_carrier_defend_target.is_none() || bot.ctf_defend_timer <= 0.0 {
                        bot.ctf_defend_timer = 1.0;
                        let snapped = self.bot_patrol_graph.iter()
                            .min_by(|a, b| {
                                let da = (a.origin[0] - goal[0]).powi(2)
                                    + (a.origin[1] - goal[1]).powi(2)
                                    + (a.origin[2] - goal[2]).powi(2);
                                let db = (b.origin[0] - goal[0]).powi(2)
                                    + (b.origin[1] - goal[1]).powi(2)
                                    + (b.origin[2] - goal[2]).powi(2);
                                da.total_cmp(&db)
                            })
                            .map_or(goal, |n| n.origin);
                        bot.ctf_carrier_defend_target = Some(snapped);
                    }
                    trace_branch = trace_role;
                    return bot.ctf_carrier_defend_target;
                }
                bot.ctf_carrier_defend_target = None;
                trace_branch = trace_role;
                Some(goal)
            }));
                if bot.active_pickup_target != chosen_pickup_target {
                    bot.ai.take_item_timeout = if chosen_pickup_target.is_some() {
                        now_time + 30.0
                    } else {
                        0.0
                    };
                }
                bot.active_pickup_target = chosen_pickup_target;
                if ran_find_item_think {
                    // Exact OG `AICallback_S_TakeItem` (`0x100c47ee`): write `g_flServer_game_time`
                    // to `C_ItemState` float slot 3 (`last_visited`) when `S_TakeItem` commits to a
                    // target, NOT only on physical pickup. This drops freshness from +600 to 0 so
                    // failing at point A and point B naturally rotates the bot to fresh items
                    // instead of looping A <-> B.
                    if let Some(chosen) = chosen_pickup_target {
                        let st = bot.item_states.entry(item_state_key(chosen)).or_default();
                        st.last_visited = now_time;
                    }
                    // Exact OG `AICallback_FindItem_Think` (`0x100b7c90`): re-evaluate every 4.0s.
                    bot.find_item_think_timer = 4.0;
                } else if deferred_find_item_while_taking {
                    // Exact OG `AICallback_FindItem_Think` (`ai_weapon_helpers.cpp:1244`),
                    // `Lr300_FindItem_Think` (`ai_combat.cpp:188`), `Mario_FindItem_Think`
                    // (`ai_decisions.cpp:210`): defer re-think by `+3.0s` while `OB_TakeItem`
                    // remains the active main objective.
                    bot.find_item_think_timer = 3.0;
                } else if take_item_just_completed {
                    // Exact OG `AICallback_FindItem_CheckChild` (`ai_weapon_helpers.cpp:140`) ->
                    // `ScheduleNextThink(now + 0.2)` (`ideal_values.cpp:19`).
                    bot.find_item_think_timer = 0.2;
                }
                bot.ai.spawn_waypoint_initialized = true;
                let mut nav_handled = false;
                if let Some(target_point) = target_point {
                // OG `CTF_Carrier_Check` (`0x10094650`), `CTF_BaseDefender_Check` (`0x10094ef0`),
                // `CTF_CarrierDefender_Check` (`0x10095410`), and `CTF_FlagReturn_Check` (`0x10095880`)
                // delegate movement to the Ideal World waypoint graph (`SearchWaypointPathRecursive`
                // `0x100d1f10`) rather than walking in a straight line into walls.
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
                    let mut preserved_walk_path = false;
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
                        if path.is_empty()
                            && bot.active_pickup_target.is_none()
                            && bot.patrol_target.is_some()
                            && !bot.active_nav_path.is_empty()
                        {
                            // Do not clobber an active OB_Walk path when the higher-level
                            // CTF/DOM target returns NO_TRACE (fixes 30 Hz path thrashing on PONR).
                            preserved_walk_path = true;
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
                    if !preserved_walk_path {
                        self.advance_nav_los_lookahead(bot, true);
                        self.advance_nav_path_cursor(bot);
                        self.insert_og_portal_waypoint_if_drop_or_blocked(bot);
                    }
                    let wp = if preserved_walk_path {
                        None
                    } else {
                        bot.active_nav_path
                            .get(bot.nav_path_cursor)
                            .copied()
                            .map(|wp| self.live_waypoint_position(wp))
                    };
                    // Exact OG `UpdateBotIdealNavigationAndCombat` (`0x100cb570`): when
                    // `SearchWaypointPathRecursive` (`0x100d1f10`) returns no path, OG sets
                    // `*(short*)(this + 0xe96) = 0xffff` (nav-stuck) and returns 0 instead of
                    // falling back to cluster centroids or walking blindly across walls/lava.
                    match wp {
                        Some(p) => Some(p),
                        None if preserved_walk_path => None,
                        None => {
                            let d_xy = (target_point[0] - bot.feet[0]).hypot(target_point[1] - bot.feet[1]);
                            let d_z = (target_point[2] - bot.feet[2]).abs();
                            if d_xy <= 288.0 && d_z <= 96.0 {
                                Some(target_point)
                            } else {
                                if let Some(prev_pickup) = bot.active_pickup_target.take() {
                                    let st = bot.item_states.entry(item_state_key(prev_pickup)).or_default();
                                    st.fail_count = st.fail_count.saturating_add(1);
                                    st.record_bad_position(bot.feet);
                                    // Exact OG `AICallback_FindItem_GetTargetsFild` (`0x100b8560`):
                                    // immediately re-evaluate `OB_FindItem` after `TAKEITEM_END_BOT_IN_BAD_POI`
                                    // so the bot picks the next reachable item (e.g. `enter` DM `LR300`
                                    // frames 00002..00004: mega -> GL -> MG).
                                    bot.find_item_think_timer = 0.0;
                                }
                                bot.nav_path_target = None;
                                None
                            }
                        }
                    }
                } else {
                    Some(target_point)
                };
                if let Some(goal) = goal {
                nav_handled = true;
                // Exact OG `AICallback_Walk_Check` (`0x100bb420`): `OB_Walk` terminates with
                // `NOT_MAIN` whenever another objective takes over `pMain_objective`.
                bot.patrol_target = None;
                if bot.stuck_time == 0.0
                    && let Some(active_pickup) = bot.active_pickup_target
                    && let Some(st) = bot.item_states.get_mut(&item_state_key(active_pickup))
                {
                    st.fail_count = 0;
                }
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
                trace_target = Some(target_point);
                trace_wp = Some(goal);
                }
                }

        combat.wish = wish;
        combat.trace_wp = trace_wp;
        BotObjectiveState {
            combat_yaw,
            cached_bot_rp,
            rp_cache: rp_cache.into_inner(),
            nav_handled,
            ran_find_item_think,
            dom_think_fired,
            trace_on,
            trace_top_items,
            trace_role,
            trace_branch,
            trace_target,
        }
    }
}
