use super::super::sim::{
    NavPathMode, compute_og_fasttrace_path_steps_with_start,
    compute_og_recursive_path_steps_with_start, compute_reverse_dijkstra_path,
    find_og_jump_path_to_target_with_mode, find_og_ledge_drop_path_with_mode,
    select_og_start_waypoint_index, RecursivePathStep,
};
use super::super::types::*;
use super::super::*;

impl MapWorld {
    /// Apply the same approximate trigger rules used by the local player.
    pub(in crate::frontend::map_view) fn step_bot_triggers(&self, bot: &mut BotActor, dt: f32, tactical: bool) -> Vec<(&'static str, [f32; 3])> {
        let mut sounds = Vec::new();
        bot.teleport_cooldown = (bot.teleport_cooldown - dt).max(0.0);
        bot.jumppad_cooldown = (bot.jumppad_cooldown - dt).max(0.0);
        bot.hurt_cooldown = (bot.hurt_cooldown - dt).max(0.0);
        if bot.teleport_cooldown <= 0.0 {
            if let Some(tp) = self.check_teleport(bot.feet) {
                let old_pos = bot.feet;
                bot.feet = tp.dest_origin;
                bot.yaw = tp.dest_yaw;
                bot.on_ground = false;
                bot.velocity = if let Some(max_speed) = tp.max_speed.filter(|&s| s > 0.0) {
                    let speed = bot.velocity.iter().map(|v| v * v).sum::<f32>().sqrt().min(max_speed);
                    let yaw = tp.dest_yaw.to_radians();
                    [yaw.cos() * speed, yaw.sin() * speed, 0.0]
                } else { [0.0; 3] };
                bot.teleport_cooldown = 0.25;
                bot.patrol_target = None;
                bot.patrol_previous = None;
                sounds.push(("misc/tele_in.wav", old_pos));
                sounds.push(("misc/tele_out.wav", tp.dest_origin));
            }
        }
        if let Some(jp) = self.check_jumppad(bot.feet) {
            if jp.continuous_push {
                let blend = (dt * 6.0).min(1.0);
                for i in 0..3 {
                    bot.velocity[i] += (jp.velocity[i] - bot.velocity[i]) * blend;
                }
                bot.on_ground = false;
            } else if bot.jumppad_cooldown <= 0.0 {
                bot.velocity = jp.velocity;
                bot.on_ground = false;
                bot.jumppad_cooldown = 0.15;
                sounds.push(("misc/jumppad_1.wav", bot.feet));
            }
        }
        if bot.hurt_cooldown <= 0.0 {
            let hit = self.touch_hurt(bot.feet, self.hurt_clock, &mut bot.armor, tactical)
                .map(|damage| (damage, 0.0)).or_else(|| {
                    let damage = self.liquid_hazard_at(bot.feet, self.player_water_level(bot.feet));
                    (damage > 0).then_some((damage, 0.7))
                });
            if let Some((damage, interval)) = hit {
                let previous = bot.health;
                if damage < 0 {
                    // ApplyEntityDamageAndKnockback (0x101131e0): negative dmg heals up to 2 * max_health.
                    bot.health = (bot.health - damage).min(200);
                } else {
                    bot.health = (bot.health - damage).max(0);
                    bot.queue_damage_voice(previous);
                }
                bot.hurt_cooldown = interval;
                if bot.health == 0 {
                    bot.respawn_timer = BOT_RESPAWN_DELAY;
                    bot.deaths = bot.deaths.saturating_add(1);
                    bot.frags = bot.frags.saturating_sub(1);
                }
            }
        }
        sounds
    }

    /// Basic fallback behavior, not an interpreter for the loaded AI records.
    /// Team mode currently assumes the local player belongs to team 1.
    pub fn set_sim_time(&self, t: f32) {
        self.last_time.set(t);
    }

    pub fn step_bots(&mut self, player_feet: [f32; 3], team_game: bool, impossible: bool, dt: f32, ctf: Option<&crate::engine::ctf::CtfMatch>) -> BotStepResult {
        self.step_bots_with_rules(player_feet, team_game, impossible, dt, ctf, &WeaponRulesOverrides::default())
    }

    pub fn step_bots_with_rules(&mut self, player_feet: [f32; 3], team_game: bool, impossible: bool, dt: f32, ctf: Option<&crate::engine::ctf::CtfMatch>, rules: &WeaponRulesOverrides) -> BotStepResult {
        self.step_bots_with_rules_and_projectiles(player_feet, 100.0, team_game, impossible, dt, ctf, rules, &[])
    }

    /// Check `CheckBotEvasionStrafePosClear` (`0x100bda90`):
    /// step up 18 units, verify 32-unit midpoint and 64-unit endpoint horizontal clearance,
    /// and require solid floor within 80 units below so bots do not strafe off ledges.
    /// Returns true when `pos` lies inside a lift/elevator shaft (`func_plat` / entity type `0x46`
    /// in OG `AdvanceBotWaypointIndex` `0x100de9f0`), so waypoint advancement only holds for vertical
    /// floor changes on real elevators and never freezes bots on static ramps or stairs.
    pub(in crate::frontend::map_view) fn waypoint_on_lift(&self, pos: [f32; 3]) -> bool {
        self.lifts.iter().any(|l| {
            // Only vertical elevators/lifts carry bots between floors; horizontal sliding gates/doors
            // (e.g. `dem`/`dem_dom` `gate` with `dir=[1,0,0]`) must never trigger lift holds.
            let travel_z = l.direction[2] * l.distance;
            if travel_z.abs() < 32.0 {
                return false;
            }
            let height = l.bounds_max[2] - l.bounds_min[2];
            let z0 = l.bounds_min[2].min(l.bounds_min[2] + travel_z) - 64.0;
            let z1 = (l.bounds_min[2] + height)
                .max(l.bounds_min[2] + height + travel_z)
                + 64.0;
            pos[0] >= l.bounds_min[0] - 24.0
                && pos[0] <= l.bounds_max[0] + 24.0
                && pos[1] >= l.bounds_min[1] - 24.0
                && pos[1] <= l.bounds_max[1] + 24.0
                && pos[2] >= z0
                && pos[2] <= z1
        })
    }

    /// Resolve a serialized moving-ground refpoint against its named mover.
    /// Ambiguous coordinates or mover names are left unchanged rather than
    /// attributing a waypoint to the wrong entity.
    ///
    /// Matches OG `EntityMoveAttachedChildren` (`0x1004bee0:82-104`) and
    /// `CWaypointCluster::RecomputeWaypointClusterCenter` (`0x10110a10:49-54`):
    /// `live_pos = pGround_obj->aOrigin + node->aCargo_origin` (`lift.translation() + cargo_origin`).
    pub(in crate::frontend::map_view) fn live_waypoint_position(&self, pos: [f32; 3]) -> [f32; 3] {
        if self.lifts.is_empty() { return pos; }
        let mut points = self.bot_patrol_graph.iter().filter(|point| point.origin == pos);
        let Some(point) = points.next() else { return pos };
        if points.next().is_some() { return pos; }
        let Some(name) = point.ground_target_name.as_deref() else { return pos };
        let mut lifts = self.lifts.iter().filter(|lift| {
            lift.targetname.as_deref().is_some_and(|target| target.as_bytes().eq_ignore_ascii_case(name))
        });
        let Some(lift) = lifts.next() else { return pos };
        if lifts.next().is_some() { return pos; }
        let base = point.cargo_origin.unwrap_or(pos);
        let delta = lift.translation();
        std::array::from_fn(|i| base[i] + delta[i])
    }

    /// Current position-only cursor heuristic, not the original
    /// `AdvanceBotWaypointIndex` (`0x100de9f0`). The original tracks refpoint
    /// identities, mover associations and descriptor types; the positional
    /// height hold below can retain a stale lower-floor node on a moving lift.
    /// Matches OG `HasBotReachedPathDescriptor` (`ideal_path_transitions.cpp:160`):
    /// classify a waypoint as a ladder node by its RMP `poi_type == 7` (`LadderPoi`),
    /// falling back to `CONTENTS_LADDER` only when `wp` is not within 16u of a graph node.
    fn is_ladder_waypoint(&self, wp: [f32; 3]) -> bool {
        let mut best: Option<(f32, u8)> = None;
        for n in &self.bot_patrol_graph {
            let d2 = (n.origin[0] - wp[0]).powi(2)
                + (n.origin[1] - wp[1]).powi(2)
                + (n.origin[2] - wp[2]).powi(2);
            if d2 <= 16.0 * 16.0 && best.is_none_or(|(bd2, _)| d2 < bd2) {
                best = Some((d2, n.poi_type));
            }
        }
        match best {
            Some((_, poi_type)) => poi_type == 7,
            None => self.player_on_ladder(wp),
        }
    }

    fn is_fly_point(bot: &BotActor, wp: [f32; 3]) -> bool {
        bot.ai.nav_fly_point.is_some_and(|fp| {
            (wp[0] - fp[0]).hypot(wp[1] - fp[1]) < 8.0 && (wp[2] - fp[2]).abs() < 8.0
        })
    }

    pub(in crate::frontend::map_view) fn advance_nav_path_cursor(&self, bot: &mut BotActor) {
        if bot.on_ground
            && bot.active_nav_path.get(bot.nav_path_cursor).is_some_and(|&wp| {
                (wp[2] - bot.feet[2]).abs() > 160.0
                    && !self.waypoint_on_lift(self.live_waypoint_position(wp))
                    && !self.is_ladder_waypoint(wp)
            })
        {
            bot.active_nav_path.clear();
            bot.nav_path_cursor = 0;
            bot.nav_path_target = None;
            bot.ai.nav_jump_point = None;
            bot.ai.nav_fly_point = None;
            return;
        }
        while bot.nav_path_cursor + 1 < bot.active_nav_path.len() {
            let stored_wp = bot.active_nav_path[bot.nav_path_cursor];
            let wp = self.live_waypoint_position(stored_wp);
            let next_wp = self.live_waypoint_position(bot.active_nav_path[bot.nav_path_cursor + 1]);
            let wp_on_lift = self.waypoint_on_lift(wp);
            let next_floor_reached = (next_wp[2] - bot.feet[2]).abs() < 64.0;
            let hold_for_lift = wp_on_lift && !next_floor_reached;
            let d_xy = (wp[0] - bot.feet[0]).hypot(wp[1] - bot.feet[1]);
            let lift_exit_ready = wp_on_lift && next_floor_reached && d_xy <= 96.0;
            // Long-range jump-pad / teleporter edges (e.g. `blade` `#460 -> #505`,
            // `d_xy = 1373u, dz = +222u`): do not mark the launch node reached while
            // still 48u away or 50u below it, which otherwise advances to the landing
            // node and immediately wipes the path on `|dz| > 160u`.
            let edge_xy = (next_wp[0] - wp[0]).hypot(next_wp[1] - wp[1]);
            let edge_dz = (next_wp[2] - wp[2]).abs();
            // Exact OG `HasBotReachedPathDescriptor` (`0x100d6fd0:149-163`): for downward
            // `CHANGE_BY_POINT_AND_FLY` ledge-drop descriptors, advance only once airborne
            // (or already past halfway / at landing floor height).
            let is_fly_wp = Self::is_fly_point(bot, wp);
            let is_drop_edge = is_fly_wp || (!wp_on_lift && next_wp[2] < wp[2] - 96.0);
            let is_jump_wp = bot.ai.nav_jump_point.is_some_and(|jp| {
                (wp[0] - jp[0]).hypot(wp[1] - jp[1]) < 8.0 && (wp[2] - jp[2]).abs() < 8.0
            });
            let is_transit_edge = !wp_on_lift && !is_drop_edge && (edge_xy > 400.0 || edge_dz > 160.0);
            let next_d_xy = (next_wp[0] - bot.feet[0]).hypot(next_wp[1] - bot.feet[1]);
            let bot_on_ladder = self.player_on_ladder(bot.feet);
            let wp_on_ladder = self.is_ladder_waypoint(wp);
            let reached_wp = if is_jump_wp {
                // Hold the jump launch waypoint until airborne so the `<= 40u` jump trigger fires.
                (!bot.on_ground && d_xy <= 48.0) || next_d_xy < edge_xy * 0.5
            } else if is_drop_edge {
                (!bot.on_ground && (d_xy <= 40.0 || bot.feet[2] < wp[2] - 48.0))
                    || next_d_xy < edge_xy * 0.5
                    || (bot.feet[2] - next_wp[2]).abs() < 64.0
            } else if is_transit_edge {
                (d_xy <= 16.0 && (wp[2] - bot.feet[2]).abs() < 32.0)
                    || next_d_xy < edge_xy * 0.5
            } else if wp_on_ladder {
                (bot_on_ladder || bot.on_ground) && d_xy <= 48.0 && (wp[2] - bot.feet[2]).abs() < 64.0
            } else if !bot.on_ground && bot_on_ladder && bot.feet[2] < wp[2] - 26.0 {
                // Exact OG `HasBotReachedPathDescriptor` (`0x100d6fd0:50-59`): do not mark a
                // higher non-ladder waypoint reached while still climbing airborne on a ladder.
                false
            } else {
                crate::engine::bot_logic::og_has_bot_reached_nav_point(
                    bot.feet,
                    bot.velocity,
                    wp,
                    bot.on_ground,
                    bot.water_level > 0,
                    bot.partial_ground,
                )
            };
            // Match OG `AdvanceBotWaypointIndex` (`0x100de9f0:318-323`): if the bot
            // dropped past a descending intermediate waypoint and is already grounded
            // on `next_wp`'s lower floor while `wp` sits unreachable overhead, advance
            // directly to `next_wp`.
            let dropped_past_wp = bot.on_ground
                && !wp_on_lift
                && !wp_on_ladder
                && !bot_on_ladder
                && !is_jump_wp
                && !is_transit_edge
                && (wp[2] - 30.0) - bot.feet[2] > 36.0
                && next_wp[2] < wp[2] - 24.0
                && ((next_wp[2] - 30.0) - bot.feet[2]).abs() <= 24.0;
            if (reached_wp || dropped_past_wp || lift_exit_ready) && !hold_for_lift {
                bot.nav_path_cursor += 1;
            } else {
                break;
            }
        }
    }

    /// Exact OG `StepBotNavigationPath` `NearDrop`/`MidpointDrop` (`ideal_bot_step_wip.cpp:395-425`)
    /// + `CheckBotNavigationObstacleAndTrace` (`ideal_bot_obstacle.cpp:62-160`): when the direct
    /// chord to `to` crosses a drop or hits a wall, insert adjacent `(from.envPoints[j],
    /// to.envPoints[i])` portal points before `to`.
    pub(in crate::frontend::map_view) fn insert_og_portal_waypoint_if_drop_or_blocked(
        &self,
        bot: &mut BotActor,
    ) {
        let swimming = bot.water_level > 0;
        if (!bot.on_ground && !swimming)
            || self.player_on_ladder(bot.feet)
            || bot.active_nav_path.len() >= 60
            || bot.nav_path_cursor >= bot.active_nav_path.len()
        {
            return;
        }
        let raw_wp = bot.active_nav_path[bot.nav_path_cursor];
        let wp = self.live_waypoint_position(raw_wp);
        if self.waypoint_on_lift(wp) {
            return;
        }
        if bot.ai.nav_jump_point.is_some_and(|jp| {
            (wp[0] - jp[0]).hypot(wp[1] - jp[1]) < 8.0 && (wp[2] - jp[2]).abs() < 8.0
        }) || Self::is_fly_point(bot, wp)
        {
            return;
        }
        // Intentional ledge drop (land only).
        if !swimming && wp[2] < bot.feet[2] - 64.0 {
            return;
        }
        let dx = wp[0] - bot.feet[0];
        let dy = wp[1] - bot.feet[1];
        let d_xy = dx.hypot(dy);
        if d_xy < 48.0 || d_xy > 400.0 {
            return;
        }
        let probe_drop = |t: f32| -> bool {
            let sx = bot.feet[0] + dx * t;
            let sy = bot.feet[1] + dy * t;
            let sz = bot.feet[2] + ((wp[2] - 30.0) - bot.feet[2]) * t + 18.0;
            self.trace_world_box(
                [sx, sy, sz],
                [sx, sy, sz - 54.0],
                [-15.5, -15.5, 0.5],
                [15.5, 15.5, 63.5],
            )
            .is_ok_and(|h| !h.start_solid && !h.all_solid && h.fraction >= 1.0)
        };
        let has_drop = !swimming && (probe_drop((32.0 / d_xy).min(0.5)) || probe_drop(0.5));
        let wp_trace_z = if swimming {
            bot.feet[2].max(wp[2] - 12.0)
        } else {
            wp[2] - 12.0
        };
        let wall_end = [wp[0], wp[1], wp_trace_z];
        let wall_trace = self.trace_world_box(
            [bot.feet[0], bot.feet[1], bot.feet[2] + 18.0],
            wall_end,
            [-15.5, -15.5, 0.5],
            [15.5, 15.5, 63.5],
        );
        let wall_trace = match wall_trace {
            Ok(h) if h.start_solid => self.trace_world_box(
                bot.feet,
                wall_end,
                [-15.5, -15.5, 0.5],
                [15.5, 15.5, 63.5],
            ),
            other => other,
        };
        let blocked_wall = wall_trace
            .is_ok_and(|h| !h.start_solid && !h.all_solid && h.fraction < 0.95);
        if !has_drop && !blocked_wall {
            return;
        }

        let find_node_near = |pos: [f32; 3], max_dist: f32| -> Option<usize> {
            let max_d2 = max_dist * max_dist;
            self.bot_patrol_graph
                .iter()
                .enumerate()
                .filter_map(|(i, n)| {
                    let d2 = (n.origin[0] - pos[0]).powi(2)
                        + (n.origin[1] - pos[1]).powi(2)
                        + (n.origin[2] - pos[2]).powi(2);
                    (d2 <= max_d2).then_some((d2, i))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, i)| i)
        };
        // If `raw_wp` is not a graph node origin (already an inserted portal or pickup target),
        // do not re-insert (matches OG's `type == 1` guard).
        let Some(to_idx) = find_node_near(raw_wp, 16.0) else {
            return;
        };
        // Match OG `CheckBotNavigationObstacleAndTrace` (`ideal_bot_obstacle.cpp:72`):
        // if the previous path descriptor is already an inserted portal (`type == 1` or `2`,
        // i.e. not a graph node origin), do not re-insert duplicate portals before `to`.
        let from_idx = if let Some(prev) = bot.nav_path_cursor.checked_sub(1) {
            let Some(prev_idx) = find_node_near(bot.active_nav_path[prev], 16.0) else {
                return;
            };
            prev_idx
        } else {
            let Some(near_idx) = find_node_near(bot.feet, 160.0) else {
                return;
            };
            near_idx
        };
        if from_idx == to_idx {
            return;
        }
        let from = &self.bot_patrol_graph[from_idx];
        let to = &self.bot_patrol_graph[to_idx];
        if from.poi_type == 7
            || to.poi_type == 7
            || from.env_points.is_empty()
            || to.env_points.is_empty()
        {
            return;
        }

        let mut limit = ((to.origin[0] - from.origin[0]).powi(2)
            + (to.origin[1] - from.origin[1]).powi(2))
        .min(192.0 * 192.0);
        if from.radius > 0.0 {
            limit = limit.min((from.radius + 40.0).powi(2));
        }

        let mut best_unflagged: Option<([f32; 3], [f32; 3])> = None;
        let mut best_flagged: Option<([f32; 3], [f32; 3])> = None;
        let mut best_blocked_unflagged: Option<([f32; 3], [f32; 3])> = None;
        let mut best_blocked_flagged: Option<([f32; 3], [f32; 3])> = None;
        'outer: for &(dest, dest_flags) in &to.env_points {
            let dest_d2 =
                (dest[0] - from.origin[0]).powi(2) + (dest[1] - from.origin[1]).powi(2);
            if dest_d2 > limit {
                continue;
            }
            for &(src, src_flags) in &from.env_points {
                if (dest[0] - src[0]).abs() > 35.2 || (dest[1] - src[1]).abs() > 35.2 {
                    continue;
                }
                let dz = dest[2] - src[2];
                if !(dz < 18.0 && dz > -32.0) {
                    continue;
                }
                if (src[0] - bot.feet[0]).hypot(src[1] - bot.feet[1]) < 24.0
                    && (swimming || ((src[2] - 30.0) - bot.feet[2]).abs() < 16.0)
                {
                    continue;
                }
                let src_end = [
                    src[0],
                    src[1],
                    if swimming {
                        bot.feet[2].max(src[2] - 12.0)
                    } else {
                        src[2] - 12.0
                    },
                ];
                let sweep = self.trace_world_box(
                    [bot.feet[0], bot.feet[1], bot.feet[2] + 18.0],
                    src_end,
                    [-15.5, -15.5, 0.5],
                    [15.5, 15.5, 63.5],
                );
                let sweep = match sweep {
                    Ok(h) if h.start_solid => self.trace_world_box(
                        bot.feet,
                        src_end,
                        [-15.5, -15.5, 0.5],
                        [15.5, 15.5, 63.5],
                    ),
                    other => other,
                };
                if !sweep.is_ok_and(|h| !h.start_solid && h.fraction >= 1.0) {
                    if swimming && (dest[0] - src[0]).hypot(dest[1] - src[1]) <= 24.0 {
                        if (src_flags & 3) == 0 && (dest_flags & 3) == 0 {
                            if best_blocked_unflagged.is_none() {
                                best_blocked_unflagged = Some((src, dest));
                            }
                        } else if best_blocked_flagged.is_none() {
                            best_blocked_flagged = Some((src, dest));
                        }
                    }
                    continue;
                }
                if !swimming {
                    let mid_x = (bot.feet[0] + src[0]) * 0.5;
                    let mid_y = (bot.feet[1] + src[1]) * 0.5;
                    let mid_z = (bot.feet[2] + (src[2] - 30.0)) * 0.5 + 18.0;
                    let mid_drop = self
                        .trace_world_box(
                            [mid_x, mid_y, mid_z],
                            [mid_x, mid_y, mid_z - 54.0],
                            [-15.5, -15.5, 0.5],
                            [15.5, 15.5, 63.5],
                        )
                        .is_ok_and(|h| !h.start_solid && !h.all_solid && h.fraction >= 1.0);
                    if mid_drop {
                        continue;
                    }
                }
                if (src_flags & 3) == 0 && (dest_flags & 3) == 0 {
                    best_unflagged = Some((src, dest));
                    break 'outer;
                } else if best_flagged.is_none() {
                    best_flagged = Some((src, dest));
                }
            }
        }
        if let Some((src, dest)) = best_unflagged
            .or(best_flagged)
            .or(best_blocked_unflagged)
            .or(best_blocked_flagged)
        {
            if (dest[0] - wp[0]).hypot(dest[1] - wp[1]) > 24.0 {
                bot.active_nav_path.insert(bot.nav_path_cursor, dest);
            }
            bot.active_nav_path.insert(bot.nav_path_cursor, src);
        }
    }

    /// Matches OG `UpdateBotMovementAndAimControls` (`ideal_bot_aim_wip.cpp:218`):
    /// returns `true` when the graph refpoint at `wp` has an edge/breakaway primary
    /// environment flag (`(env_points[0].1 & 3) != 0`), triggering `SpeedButton` slow walk.
    pub(super) fn is_waypoint_edge_slow(&self, wp: [f32; 3]) -> bool {
        self.bot_patrol_graph.iter().any(|n| {
            (n.origin[0] - wp[0]).powi(2)
                + (n.origin[1] - wp[1]).powi(2)
                + (n.origin[2] - wp[2]).powi(2)
                <= 16.0 * 16.0
                && n.env_points.first().is_some_and(|&(_, f)| (f & 3) != 0)
        })
    }

    pub(in crate::frontend::map_view) fn select_bot_nav_8way_wish(
        &self,
        bot: &BotActor,
        desired: [f32; 2],
        goal: [f32; 3],
    ) -> [f32; 2] {
        let on_ladder = self.player_on_ladder(bot.feet);
        let on_lift = self.waypoint_on_lift(bot.feet);
        let next_is_drop = bot
            .active_nav_path
            .get(bot.nav_path_cursor)
            .zip(bot.active_nav_path.get(bot.nav_path_cursor + 1))
            .is_some_and(|(&wp, &next_wp)| Self::is_fly_point(bot, wp) || next_wp[2] < wp[2] - 96.0);
        let enable_step_probe = bot.on_ground
            && bot.stuck_time < 0.75
            && !on_ladder
            && !on_lift
            && !bot.active_nav_path.is_empty()
            && bot.ai.nav_jump_point.is_none()
            && !next_is_drop
            && goal[2] >= bot.feet[2] - 48.0;
        let slow_mode = bot.on_ground
            && bot.water_level == 0
            && (bot.partial_ground || self.is_waypoint_edge_slow(goal));
        if !enable_step_probe {
            return crate::engine::bot_logic::og_select_8way_move_wish(
                bot.yaw,
                desired,
                bot.velocity,
                !bot.on_ground,
                slow_mode,
                self.movement.acceleration,
            );
        }
        crate::engine::bot_logic::og_select_8way_move_wish_with_step_probe(
            bot.yaw,
            desired,
            bot.velocity,
            !bot.on_ground,
            slow_mode,
            self.movement.acceleration,
            |cand| {
                let (probe_start, down_end) =
                    crate::engine::bot_logic::og_trace_and_slide_step_segment(
                        bot.feet,
                        bot.velocity,
                        cand,
                        self.movement.acceleration,
                        self.movement.max_speed,
                        self.gravity,
                        bot.partial_ground,
                    );
                let trace_end = |s: [f32; 3], e: [f32; 3], f: f32| {
                    [s[0] + (e[0] - s[0]) * f, s[1] + (e[1] - s[1]) * f, s[2] + (e[2] - s[2]) * f]
                };
                match self.trace_world_box(
                    probe_start,
                    down_end,
                    [-16.0, -16.0, 0.0],
                    [16.0, 16.0, 64.0],
                ) {
                    Ok(hit) if !hit.start_solid && !hit.all_solid => hit.fraction < 1.0,
                    Ok(_) if bot.partial_ground && bot.on_ground => {
                        // Exact OG `TraceAndSlideBotStep` (`ideal_jump.cpp:197-214`):
                        // when partial-ground downward probe starts inside a solid wall,
                        // trace horizontally from `origin + [0,0,18]`, clip velocity with
                        // overbounce `1.001`, nudge `0.1s`, and re-probe downward.
                        let start = [bot.feet[0], bot.feet[1], bot.feet[2] + 18.0];
                        let depth = probe_start[2] - down_end[2];
                        let probe_vel = [
                            (probe_start[0] - start[0]) / 0.8,
                            (probe_start[1] - start[1]) / 0.8,
                            (probe_start[2] - start[2]) / 0.8,
                        ];
                        match self.trace_world_box(
                            start,
                            probe_start,
                            [-16.0, -16.0, 0.0],
                            [16.0, 16.0, 64.0],
                        ) {
                            Ok(h) if !h.start_solid => {
                                let mut pt = trace_end(start, probe_start, h.fraction);
                                if h.fraction < 1.0 {
                                    let backoff = (probe_vel[0] * h.normal[0]
                                        + probe_vel[1] * h.normal[1]
                                        + probe_vel[2] * h.normal[2])
                                        * 1.001;
                                    pt = [
                                        pt[0] + (probe_vel[0] - h.normal[0] * backoff) * 0.1,
                                        pt[1] + (probe_vel[1] - h.normal[1] * backoff) * 0.1,
                                        pt[2] + (probe_vel[2] - h.normal[2] * backoff) * 0.1,
                                    ];
                                }
                                let down2 = [pt[0], pt[1], pt[2] - depth];
                                !self
                                    .trace_world_box(
                                        pt,
                                        down2,
                                        [-16.0, -16.0, 0.0],
                                        [16.0, 16.0, 64.0],
                                    )
                                    .is_ok_and(|d| !d.start_solid && d.fraction >= 1.0)
                            }
                            _ => true,
                        }
                    }
                    _ => true,
                }
            },
        )
    }

    /// Matches OG `CIdealWorld::UpdateBotAimAndMovementVectors` (`mfStayIfAheadHole`,
    /// `ideal_bot_steering.cpp:144-252`): called at 10 Hz when grounded out of water.
    pub(in crate::frontend::map_view) fn apply_og_stay_if_ahead_hole(
        &self,
        bot: &mut BotActor,
        active_wp: [f32; 3],
        on_ladder_now: bool,
    ) {
        if bot.stuck_time >= 0.5
            || !bot.on_ground
            || bot.water_level > 0
            || on_ladder_now
            || bot.ai.nav_jump_point.is_some()
            || Self::is_fly_point(bot, active_wp)
            || self.waypoint_on_lift(bot.feet)
            || active_wp[2] < bot.feet[2] - 48.0
        {
            return;
        }
        let next_is_drop = bot
            .active_nav_path
            .get(bot.nav_path_cursor)
            .zip(bot.active_nav_path.get(bot.nav_path_cursor + 1))
            .is_some_and(|(&wp, &next_wp)| Self::is_fly_point(bot, wp) || next_wp[2] < wp[2] - 96.0);
        if next_is_drop {
            return;
        }
        let nearest_node = self.bot_patrol_graph.iter().min_by(|a, b| {
            let da = (a.origin[0] - bot.feet[0]).powi(2)
                + (a.origin[1] - bot.feet[1]).powi(2)
                + (a.origin[2] - (bot.feet[2] + 30.0)).powi(2);
            let db = (b.origin[0] - bot.feet[0]).powi(2)
                + (b.origin[1] - bot.feet[1]).powi(2)
                + (b.origin[2] - (bot.feet[2] + 30.0)).powi(2);
            da.total_cmp(&db)
        });
        if nearest_node.is_some_and(|n| n.poi_type == 7 || n.has_breakaway) {
            return;
        }
        let new_vel = crate::engine::bot_logic::og_stay_if_ahead_hole_velocity(
            bot.feet,
            active_wp,
            bot.velocity,
            bot.on_ground,
            on_ladder_now,
            bot.water_level > 0,
            bot.partial_ground,
            |start, end| {
                self.trace_world_box(
                    start,
                    end,
                    [-15.5, -15.5, 0.5],
                    [15.5, 15.5, 63.5],
                )
                .ok()
                .map(|hit| {
                    let end_pos = [
                        start[0] + (end[0] - start[0]) * hit.fraction,
                        start[1] + (end[1] - start[1]) * hit.fraction,
                        start[2] + (end[2] - start[2]) * hit.fraction,
                    ];
                    (hit.start_solid, hit.fraction, end_pos, hit.normal)
                })
            },
        );
        bot.velocity = new_vel;
    }

    /// OG `AdvanceBotWaypointIndex` (`0x100de9f0`): jump forward to the highest-index
    /// same-floor node within 256u with clear LOS and continuous floor support along the
    /// shortcut chord so wall-only LOS sweeps cannot skip corner landings over chasms.
    pub(in crate::frontend::map_view) fn advance_nav_los_lookahead(
        &self,
        bot: &mut BotActor,
        use_box_sweep: bool,
    ) {
        if crate::engine::bot_logic::legacy_og_bugs_enabled() {
            return;
        }
        if bot.nav_path_cursor + 1 >= bot.active_nav_path.len()
            || !bot.on_ground
            || self.player_on_ladder(bot.feet)
        {
            return;
        }
        let is_jump_pt = |p: [f32; 3]| {
            bot.ai.nav_jump_point.is_some_and(|jp| {
                (p[0] - jp[0]).hypot(p[1] - jp[1]) < 8.0 && (p[2] - jp[2]).abs() < 8.0
            }) || Self::is_fly_point(bot, p)
        };
        let same_floor = |p: [f32; 3]| (p[2] - bot.feet[2]).abs() < 64.0;
        let mut safe_limit = bot.nav_path_cursor;
        while safe_limit + 1 < bot.active_nav_path.len() {
            let wp = bot.active_nav_path[safe_limit];
            let next_wp = bot.active_nav_path[safe_limit + 1];
            if is_jump_pt(wp)
                || is_jump_pt(next_wp)
                || self.player_on_ladder(wp)
                || self.player_on_ladder(next_wp)
            {
                break;
            }
            if same_floor(wp) && same_floor(next_wp) {
                safe_limit += 1;
            } else {
                break;
            }
        }
        let sweep_start = [bot.feet[0], bot.feet[1], bot.feet[2] + 18.0];
        let eye = [bot.feet[0], bot.feet[1], bot.feet[2] + 32.0];
        let trace_depth = self.gravity * 0.05 + 36.0;
        for j in (bot.nav_path_cursor + 1..=safe_limit).rev() {
            let wp = bot.active_nav_path[j];
            let d_xy = (wp[0] - bot.feet[0]).hypot(wp[1] - bot.feet[1]);
            if d_xy <= 256.0 && same_floor(wp) {
                let wall_clear = if use_box_sweep {
                    let sweep_end = [wp[0], wp[1], wp[2] - 12.0];
                    d_xy <= 1.0
                        || self
                            .trace_world_box(
                                sweep_start,
                                sweep_end,
                                [-16.0, -16.0, 0.0],
                                [16.0, 16.0, 46.0],
                            )
                            .is_ok_and(|h| !h.start_solid && h.fraction >= 1.0)
                } else {
                    let d = [wp[0] - bot.feet[0], wp[1] - bot.feet[1], wp[2] - bot.feet[2]];
                    let dist = len3(d);
                    dist <= 1.0
                        || self
                            .trace_ray(eye, [d[0] / dist, d[1] / dist, d[2] / dist], dist)
                            .is_none()
                };
                if !wall_clear {
                    continue;
                }
                let target_floor_z = wp[2] - 30.0;
                let steps = ((d_xy / 48.0).ceil() as usize).clamp(2, 6);
                let floor_ok = d_xy <= 32.0
                    || (1..steps).all(|k| {
                        let t = k as f32 / steps as f32;
                        let sx = bot.feet[0] + (wp[0] - bot.feet[0]) * t;
                        let sy = bot.feet[1] + (wp[1] - bot.feet[1]) * t;
                        let sz = bot.feet[2] + (target_floor_z - bot.feet[2]) * t + 18.0;
                        self.trace_world_box(
                            [sx, sy, sz],
                            [sx, sy, sz - trace_depth],
                            [-8.0, -8.0, 0.0],
                            [8.0, 8.0, 2.0],
                        )
                        .map_or(true, |h| {
                            !h.start_solid && !h.all_solid && h.fraction < 1.0 && h.normal[2] >= 0.7
                        })
                    });
                if floor_ok {
                    bot.nav_path_cursor = j;
                    break;
                }
            }
        }
    }

    /// Exact OG `SearchReachableWaypointGraph` (`0x1010d5e0:106-110`) +
    /// `IsWaypointLinkAvailableAtTime` (`0x1010c6e0`, `waypoint_helpers.cpp:375-400`)
    /// live mover check for `func_door` (`0x4d`) waypoints.
    pub(in crate::frontend::map_view) fn mover_allows_waypoint_link(
        &self,
        cand: &crate::engine::bot_logic::PatrolPoint,
        frame_idx: i32,
        arrival_delta: f32,
    ) -> bool {
        let is_func_door = cand
            .ground_class
            .as_deref()
            .is_some_and(|c| c.eq_ignore_ascii_case(b"func_door"));
        if !is_func_door || frame_idx < 0 {
            return true;
        }
        let frame_idx = frame_idx as usize;
        let Some(frame) = cand.moving_ground_frames.get(frame_idx) else {
            return false;
        };
        let lift = cand
            .ground_target_name
            .as_deref()
            .and_then(|raw_name| std::str::from_utf8(raw_name).ok())
            .and_then(|name| {
                self.lifts
                    .iter()
                    .filter(|l| {
                        l.targetname
                            .as_deref()
                            .is_some_and(|t| t.eq_ignore_ascii_case(name))
                    })
                    .min_by(|a, b| {
                        let dist = |l: &Lift| {
                            let cx = (l.bounds_min[0] + l.bounds_max[0]) * 0.5;
                            let cy = (l.bounds_min[1] + l.bounds_max[1]) * 0.5;
                            let cz = (l.bounds_min[2] + l.bounds_max[2]) * 0.5;
                            let base = cand.cargo_origin.unwrap_or(cand.origin);
                            (cx - base[0]).powi(2) + (cy - base[1]).powi(2) + (cz - base[2]).powi(2)
                        };
                        dist(a).total_cmp(&dist(b))
                    })
            });
        let Some(lift) = lift else {
            return frame.state == 1;
        };
        // `waypoint_graph_search.cpp:106-110`: vertical `func_door` mover links require
        // `frame.state == 1` and live mover state `Down (3)` or `Bottom (1)`.
        if lift.direction[2].abs() > 1e-3
            && (frame.state != 1 || !matches!(lift.phase, LiftPhase::Bottom | LiftPhase::Down))
        {
            return false;
        }
        // `waypoint_helpers.cpp:388-399` (`IsWaypointLinkAvailableAtTime`).
        let speed = lift.speed.max(1.0);
        let travel = lift.distance / speed;
        if lift.wait >= 0.0 && arrival_delta > travel * 2.0 + lift.wait {
            return true;
        }
        if frame.state != 1 {
            return true;
        }
        match lift.phase {
            LiftPhase::Bottom => true,
            LiftPhase::Waiting(rem) => lift.wait >= 0.0 && (travel + rem) < arrival_delta,
            LiftPhase::Down => (lift.offset / speed) < arrival_delta,
            LiftPhase::Up => false,
        }
    }

    pub(in crate::frontend::map_view) fn compute_bot_nav_path(
        &self,
        bot_idx: usize,
        bot_feet: [f32; 3],
        bot_health: i32,
        patrol_turn: usize,
        visible_hops: &std::collections::HashMap<usize, u8>,
        target_point: [f32; 3],
        fast_rand_idx: &mut u8,
    ) -> (Vec<[f32; 3]>, Option<[f32; 3]>, Option<[f32; 3]>) {
        let mode = NavPathMode::from_env();
        let mut seed = (bot_idx as u32).wrapping_mul(0x9e37_79b9)
            ^ self.rotator_time.to_bits()
            ^ (patrol_turn as u32);
        let mover_ok = |cand: &crate::engine::bot_logic::PatrolPoint, frame_idx: i32, arrival_delta: f32| {
            self.mover_allows_waypoint_link(cand, frame_idx, arrival_delta)
        };
        let steps_to_points = |steps: Vec<RecursivePathStep>| -> Vec<[f32; 3]> {
            steps
                .into_iter()
                .map(|step| match step {
                    RecursivePathStep::RefPoint(i) => self.bot_patrol_graph[i].origin,
                    RecursivePathStep::Destination(p) => p,
                })
                .collect()
        };
        let start_eye = [bot_feet[0], bot_feet[1], bot_feet[2] + 30.0];
        let start_idx = select_og_start_waypoint_index(&self.bot_patrol_graph, bot_feet, &|wp| {
            let d = [wp[0] - start_eye[0], wp[1] - start_eye[1], wp[2] - start_eye[2]];
            let dist = len3(d);
            dist <= 1.0
                || self
                    .trace_ray(start_eye, [d[0] / dist, d[1] / dist, d[2] / dist], dist)
                    .is_none()
        });
        let path = match mode {
            NavPathMode::OgFastTrace => steps_to_points(compute_og_fasttrace_path_steps_with_start(
                &self.bot_patrol_graph,
                bot_feet,
                start_idx,
                target_point,
                fast_rand_idx,
                &mover_ok,
            )),
            NavPathMode::OgRecursive => steps_to_points(compute_og_recursive_path_steps_with_start(
                &self.bot_patrol_graph,
                bot_feet,
                start_idx,
                target_point,
                &mut seed,
                &mover_ok,
            )),
            NavPathMode::ReverseDijkstra => compute_reverse_dijkstra_path(
                &self.bot_patrol_graph,
                bot_feet,
                target_point,
                |a, b| {
                    let start = [a[0], a[1], a[2] + 32.0];
                    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                    let dist = len3(d);
                    dist <= 1.0
                        || self
                            .trace_ray(start, [d[0] / dist, d[1] / dist, d[2] / dist], dist)
                            .is_none()
                },
            ),
        };
        if matches!(mode, NavPathMode::OgRecursive | NavPathMode::OgFastTrace)
            && !self.bot_patrol_graph.is_empty()
            && (path.is_empty() || path.len() > 15)
        {
            let dist_sq = |a: [f32; 3], b: [f32; 3]| {
                (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
            };
            let need_drop = if path.is_empty() {
                true
            } else {
                let start_rp_z = self
                    .bot_patrol_graph
                    .iter()
                    .min_by(|a, b| dist_sq(a.origin, bot_feet).total_cmp(&dist_sq(b.origin, bot_feet)))
                    .map_or(bot_feet[2], |p| p.origin[2]);
                let target_rp_z = self
                    .bot_patrol_graph
                    .iter()
                    .min_by(|a, b| {
                        dist_sq(a.origin, target_point).total_cmp(&dist_sq(b.origin, target_point))
                    })
                    .map_or(target_point[2], |p| p.origin[2]);
                target_rp_z + 100.0 < start_rp_z
            };
            // Exact OG `UpdateBotIdealNavigationAndCombat` (`0x100cb570:404-411`).
            if need_drop {
                let (drop_path, fly_pt) = find_og_ledge_drop_path_with_mode(
                    &self.bot_patrol_graph,
                    visible_hops,
                    bot_feet,
                    start_idx,
                    target_point,
                    bot_health,
                    self.gravity,
                    self.movement.max_speed,
                    self.movement.max_air_speed,
                    self.movement.air_acceleration,
                    &mut seed,
                    mode,
                    fast_rand_idx,
                    &mover_ok,
                    |a, b| {
                        self.trace_world_box(a, b, [-16.0, -16.0, -30.0], [16.0, 16.0, 30.0])
                            .is_ok_and(|h| !h.start_solid && h.fraction >= 1.0)
                    },
                );
                if !drop_path.is_empty() && (path.is_empty() || drop_path.len() < path.len()) {
                    return (drop_path, None, fly_pt);
                }
            }
            // Exact OG `UpdateBotIdealNavigationAndCombat` (`0x100cb570:481-514`):
            // when neither recursive nor ledge-drop finds a path, try `FindBotJumpPathToTarget`.
            if path.is_empty() {
                let (jump_path, jump_pt) = find_og_jump_path_to_target_with_mode(
                    &self.bot_patrol_graph,
                    visible_hops,
                    bot_feet,
                    start_idx,
                    target_point,
                    self.movement.jump_speed,
                    self.movement.max_speed,
                    self.gravity,
                    &mut seed,
                    mode,
                    fast_rand_idx,
                    &mover_ok,
                    |a, b| {
                        self.trace_world_box(a, b, [-16.0, -16.0, -30.0], [16.0, 16.0, 30.0])
                            .map_or((true, 0.0), |h| (h.start_solid, h.fraction))
                    },
                );
                if !jump_path.is_empty() {
                    return (jump_path, jump_pt, None);
                }
            }
        }
        (path, None, None)
    }

    /// Exact OG `IsBotAirborneOrFalling` (`0x100da6c0`) ground-probe check.
    pub(super) fn is_bot_airborne_or_falling(&self, bot: &BotActor) -> bool {
        if bot.on_ground || bot.water_level != 0 {
            return false;
        }
        let probe = self.gravity * 0.1 + 18.0;
        let hit_ground = self.trace_ray(
            [bot.feet[0], bot.feet[1], bot.feet[2] + 1.0],
            [0.0, 0.0, -1.0],
            probe + 1.0,
        );
        match hit_ground {
            None => true,
            Some(hit) => {
                let dist = (bot.feet[2] + 1.0) - hit[2];
                let speed_sq = bot.velocity[0] * bot.velocity[0]
                    + bot.velocity[1] * bot.velocity[1]
                    + bot.velocity[2] * bot.velocity[2];
                let thresh = self.gravity * 0.33 + 320.0;
                dist > probe * 0.5 && speed_sq <= thresh * thresh
            }
        }
    }

    pub(in crate::frontend::map_view) fn bot_strafe_clear(&self, feet: [f32; 3], dir_xy: [f32; 2]) -> bool {
        let len = dir_xy[0].hypot(dir_xy[1]);
        if len < 1e-4 {
            return false;
        }
        let dx = dir_xy[0] / len;
        let dy = dir_xy[1] / len;
        let raised = [feet[0], feet[1], feet[2] + 18.0];
        let mid = [raised[0] + dx * 32.0, raised[1] + dy * 32.0, raised[2]];
        let probe = [raised[0] + dx * 64.0, raised[1] + dy * 64.0, raised[2]];
        if self.box_solid(mid, PLAYER_RADIUS, PLAYER_HEIGHT)
            || self.box_solid(probe, PLAYER_RADIUS, PLAYER_HEIGHT)
            || self.trace_ray(raised, [dx, dy, 0.0], 64.0).is_some()
        {
            return false;
        }
        let floor_probe = [probe[0], probe[1], probe[2] - 80.0];
        self.trace_ray(probe, [0.0, 0.0, -1.0], 80.0).is_some() || self.box_solid(floor_probe, PLAYER_RADIUS, 4.0)
    }

    pub fn step_bots_with_rules_and_projectiles(
        &mut self,
        player_feet: [f32; 3],
        player_health: f32,
        team_game: bool,
        impossible: bool,
        dt: f32,
        ctf: Option<&crate::engine::ctf::CtfMatch>,
        rules: &WeaponRulesOverrides,
        active_projectiles: &[Projectile],
    ) -> BotStepResult {
        self.step_bots_with_player_aim(player_feet, player_health, team_game, impossible, dt,
            ctf, rules, active_projectiles, None, false, self.hurt_clock + dt)
    }



    pub(super) fn lift_ground_vel(&self, feet: [f32; 3]) -> [f32; 3] {
            for lift in &self.lifts {
                let [dx, dy, dz] = lift.displacement();
                let on_top = feet[0] >= lift.bounds_min[0] + dx - PLAYER_RADIUS
                    && feet[0] <= lift.bounds_max[0] + dx + PLAYER_RADIUS
                    && feet[1] >= lift.bounds_min[1] + dy - PLAYER_RADIUS
                    && feet[1] <= lift.bounds_max[1] + dy + PLAYER_RADIUS
                    && (feet[2] - (lift.bounds_max[2] + dz)).abs() <= 8.0;
                if on_top {
                    return match lift.phase {
                        LiftPhase::Up => [
                            lift.direction[0] * lift.speed,
                            lift.direction[1] * lift.speed,
                            lift.direction[2] * lift.speed,
                        ],
                        LiftPhase::Down => [
                            -lift.direction[0] * lift.speed,
                            -lift.direction[1] * lift.speed,
                            -lift.direction[2] * lift.speed,
                        ],
                        LiftPhase::Bottom | LiftPhase::Waiting(_) => [0.0; 3],
                    };
                }
            }
            [0.0; 3]
    }

    pub(super) fn cached_nearest_rp(
        &self,
        pos: [f32; 3],
        rp_cache: &mut std::collections::HashMap<[u32; 3], usize>,
    ) -> Option<usize> {
        if self.bot_patrol_graph.is_empty() {
            return None;
        }
        let key = [pos[0].to_bits(), pos[1].to_bits(), pos[2].to_bits()];
        if let Some(&idx) = rp_cache.get(&key) {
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
        rp_cache.insert(key, idx);
        Some(idx)
    }
}
