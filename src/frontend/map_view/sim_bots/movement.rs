use super::super::types::*;
use super::super::*;
use super::helpers::{ai_trace_enabled, ai_trace_step_sec, write_ai_trace_line};
use super::{BotCombatOutcome, BotTickCtx, BotTickOut};

impl MapWorld {
    pub(super) fn step_ee_bots(
        &mut self,
        bots: &mut [BotActor],
        now: f32,
    ) -> Vec<crate::engine::ee_logic::EeBotOutput> {
        let ee_active = self.ee_mode_active();
        let any_ee_state = ee_active
            || !self.ee_event_queue.is_empty()
            || bots.iter().any(|b| b.ai.ee.role != crate::engine::ee_logic::EeRole::Inactive);
        let ee_outputs: Vec<crate::engine::ee_logic::EeBotOutput> = if any_ee_state {
            let incoming = std::mem::take(&mut self.ee_event_queue);
            let now_ee = self.last_time.get().max(self.rotator_time).max(now);
            let ee_snaps: Vec<crate::engine::ee_logic::EeActorSnapshot> = bots
                .iter()
                .map(|b| {
                    let cur_wp = if self.bot_patrol_graph.is_empty() {
                        None
                    } else {
                        self.bot_patrol_graph
                            .iter()
                            .enumerate()
                            .min_by(|(_, a), (_, c)| {
                                let da = (a.origin[0] - b.feet[0]).powi(2)
                                    + (a.origin[1] - b.feet[1]).powi(2)
                                    + (a.origin[2] - (b.feet[2] + 30.0)).powi(2);
                                let dc = (c.origin[0] - b.feet[0]).powi(2)
                                    + (c.origin[1] - b.feet[1]).powi(2)
                                    + (c.origin[2] - (b.feet[2] + 30.0)).powi(2);
                                da.total_cmp(&dc)
                            })
                            .map(|(i, _)| i)
                    };
                    let cur_cluster = cur_wp.and_then(|i| self.bot_patrol_graph[i].cluster_idx);
                    crate::engine::ee_logic::EeActorSnapshot {
                        feet: b.feet,
                        yaw: b.yaw,
                        alive: b.health > 0,
                        on_ground: b.on_ground,
                        current_wp: cur_wp,
                        current_cluster: cur_cluster,
                        hull_radius: b
                            .ai
                            .ee_hull_radius_override
                            .unwrap_or(PLAYER_RADIUS)
                            .clamp(4.0, PLAYER_RADIUS),
                        hull_min_z: b.ai.ee_hull_min_z_offset.clamp(-32.0, 32.0),
                    }
                })
                .collect();
            let mut next_queue = Vec::new();
            let mut outputs = Vec::with_capacity(bots.len());
            for (i, b) in bots.iter_mut().enumerate() {
                let model_bytes = b.roster.option(b"m").unwrap_or(&b.roster.logic);
                let per_bot_in: Vec<crate::engine::ee_logic::EeEvent> = incoming
                    .iter()
                    .copied()
                    .filter(|e| e.target_bot == i)
                    .collect();
                let mut rng_seed = now_ee.to_bits()
                    ^ (i as u32).wrapping_mul(0x9e37_79b9)
                    ^ (b.ai.ee.slot0 as u32);
                let mut r01 = || lcg_unit_f32(&mut rng_seed);
                let out = crate::engine::ee_logic::step_ee_bot(
                    i,
                    model_bytes,
                    b.ideal_profile.has_ee_main,
                    ee_active,
                    now_ee,
                    &mut b.ai.ee,
                    &ee_snaps,
                    &self.bot_patrol_graph,
                    &per_bot_in,
                    &mut r01,
                );
                next_queue.extend(out.outgoing_events.iter().copied());
                outputs.push(out);
            }
            self.ee_event_queue = next_queue;
            outputs
        } else {
            Vec::new()
        };
        ee_outputs
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn step_dead_bot(
        &mut self,
        index: usize,
        bot: &mut BotActor,
        ctx: &BotTickCtx<'_>,
        snapshot: &mut [([f32; 3], bool, Option<Vec<u8>>)],
        out: &mut BotTickOut,
    ) {
        let dt = ctx.dt;
        let humans = ctx.humans;
        let team_game = ctx.team_game;
        let bot_damage = &mut out.bot_damage;
        let surface_sounds = &mut out.surface_sounds;
        let spawns = &mut out.spawns;
        let pending_corpses = &mut out.pending_corpses;
                // Removing the model on a gib does not stop dead-player
                // movement. ApplyPlayerGroundFriction (10121710) subtracts
                // 20 units/s per grounded dead-player command.
                // ThinkBotObject runs every 100 ms. A deadline inside a
                // movement dispatch creates two distinct dead-player commands.
                let start = self.entity_slots.time;
                let deadline = ((start + 0.001) * 10.).floor() * 0.1 + 0.1;
                let first = if deadline < start + dt - 0.001 { deadline - start } else { dt };
                for (part, slice) in [first, dt - first].into_iter().enumerate() {
                    if slice <= 0. { continue; }
                    if bot.on_ground && (part > 0 || bot.respawn_timer < BOT_RESPAWN_DELAY) {
                        let speed = bot.velocity.iter().map(|v| v * v).sum::<f32>().sqrt();
                        bot.velocity = if speed > 20. {
                            bot.velocity.map(|v| v / speed * (speed - 20.))
                        } else { [0.; 3] };
                    }
                    if !bot.on_ground || bot.velocity != [0.; 3] {
                        self.step_player_with_actors(
                            &mut bot.feet, &mut bot.velocity, &mut bot.on_ground,
                            [0.; 2], false, false, 0., slice, &[],
                            &mut bot.knockback_time, &mut bot.landing_time,
                        );
                    }
                }
                // Fallback until objective/event execution is ported: treat the
                // S_Respawn attack request as held while dead. Button encoding
                // and the server deadline check are based on the original.
                crate::engine::bot_logic::update_command_button(&mut bot.respawn_button_state, true);
                let command = crate::engine::bot_logic::consume_attack_command(&mut bot.respawn_button_state);
                bot.respawn_timer -= dt;
                if bot.respawn_timer < 0.0 && command & 1 != 0 {
                    if !bot.gibbed {
                        pending_corpses.push((
                            bot.feet,
                            bot.velocity,
                            bot.on_ground,
                            bot.yaw,
                            (bot.death_variant % 6) as u8,
                            bot.death_raw_health,
                            bot.is_robotic(),
                            index,
                            bot.body_group_levels,
                            bot.active_weapon,
                        ));
                    }
                    let mut occupied: Vec<[f32; 3]> = humans.iter().filter(|h| h.health > 0.0).map(|h| h.feet).collect();
                    occupied.extend(snapshot.iter().filter(|(_, alive, _)| *alive).map(|(feet, _, _)| *feet));
                    (bot.feet, bot.yaw) = self.choose_spawn(team_game, bot.roster.option(b"t"), &occupied);
                    for (other_idx, (ofeet, oalive, _)) in snapshot.iter().enumerate() {
                        if other_idx != index && *oalive
                            && (ofeet[0] - bot.feet[0]).abs() < PLAYER_RADIUS * 2.0
                            && (ofeet[1] - bot.feet[1]).abs() < PLAYER_RADIUS * 2.0
                            && ofeet[2] < bot.feet[2] + PLAYER_HEIGHT
                            && ofeet[2] + PLAYER_HEIGHT > bot.feet[2]
                        {
                            bot_damage.push((index, other_idx, 10_000));
                        }
                    }
                    spawns.push(bot.feet);
                    snapshot[index].0 = bot.feet;
                    snapshot[index].1 = true;
                    bot.health = 100;
                    bot.death_raw_health = 0;
                    bot.armor = 0;
                    bot.reset_body_damage();
                    bot.owned_weapons = [true, false, false, false, false, false, false, false, false];
                    bot.ammo = [999, 0, 0, 0, 0, 0, 0, 0, 0];
                    bot.velocity = [0.0; 3];
                    bot.on_ground = false;
                    bot.partial_ground = false;
                    bot.ai.cmd_think_timer = 0.0;
                    bot.ai.cmd_latched = false;
                    bot.ai.latched_target = None;
                    bot.ai.prev_move_bits = 0;
                    bot.ai.stay_ahead_hole_timer = 0.0;
                    bot.ai.spawn_boot_timer = 0.0;
                    bot.ai.spawn_boot_initialized = false;
                    bot.fire_cooldown = 1.0;
                    bot.fire_burst_elapsed = 0.0;
                    bot.fire_pause_remaining = 0.0;
                    bot.fire_animation_remaining = 0.0;
                    bot.aiming = false;
                    bot.aim_pitch = 0.0;
                    bot.switch_animation_remaining = 0.0;
                    bot.reload_sound_timer = None;
                    bot.hyperblaster_stop_timer = None;
                    bot.active_weapon = 0;
                    bot.pain_animation_remaining = 0.0;
                    bot.anim.reset(0, bot.yaw);
                    bot.pain_voice_cooldown = 0.0;
                    bot.client_pain_sound_cooldown = 0.0;
                    bot.stuck_time = 0.0;
                    bot.patrol_target = None;
                    bot.patrol_previous = None;
                    bot.last_enemy_pos = None;
                    bot.ctf_defend_returning = false;
                    bot.dom_active_point = None;
                    bot.dom_last_failed_point = None;
                    bot.dom_stuck_count = 0;
                    bot.ctf_defend_timer = 0.0;
                    bot.ctf_carrier_defend_target = None;
                    bot.last_enemy_lost_time = 0.0;
                    bot.deviation = Default::default();
                    bot.teleport_cooldown = 0.0;
                    bot.jumppad_cooldown = 0.0;
                    bot.hurt_cooldown = 0.0;
                    bot.respawn_button_state = 0;
                    bot.hit_location_damage = [0; 4];
                    bot.hit_location_bleed = [0; 4];
                    bot.bleed_drop_timer = 0.0;
                    bot.bleed_accum = 0.0;
                    bot.boomer_timer = 0.0;
                    bot.protector_timer = 0.0;
                    bot.protector_regen_timer = 0.0;
                    bot.fatality_timer = 0.0;
                    bot.medipacks = 0;
                    bot.gibbed = false;
                    bot.water_level = 0;
                    bot.air_timer = 20.0;
                    bot.drown_tick_timer = 0.0;
                    bot.underwater_sound_timer = 0.0;
                    bot.step_sound_cooldown = 0.0;
                    bot.bob_cycle = 0.0;
                    bot.active_pickup_target = None;
                    bot.active_nav_path.clear();
                    bot.nav_path_cursor = 0;
                    bot.nav_path_target = None;
                    bot.find_item_think_timer = 0.0;
                    bot.walk_timeout = 0.0;
                    bot.combat_target = None;
                    bot.combat_target_elapsed = 0.0;
                    bot.fighting_pros_target = None;
                    let say_bank = std::mem::take(&mut bot.ai.say_bank);
                    bot.ai = crate::frontend::map_view::types::BotAiRuntimeState {
                        say_bank,
                        spawn_time: self.rotator_time,
                        ..Default::default()
                    };
                    surface_sounds.push(("misc/spawn.wav", bot.feet));
                }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_ee_bot_output(
        &mut self,
        index: usize,
        bot: &mut BotActor,
        ctx: &BotTickCtx<'_>,
        snapshot: &mut [([f32; 3], bool, Option<Vec<u8>>)],
        out: &mut BotTickOut,
    ) -> bool {
        let ee_out = match ctx.ee_outputs.get(index) {
            Some(o) => o,
            None => return false,
        };
        let dt = ctx.dt;
        let humans = ctx.humans;
        let death_splatters = &mut out.death_splatters;
        let surface_sounds = &mut out.surface_sounds;
        let bot_chat = &mut out.bot_chat;
        bot.ai.ee_hull_radius_override = ee_out.hull_radius_override;
        bot.ai.ee_hull_min_z_offset = ee_out.hull_min_z_offset;
        bot.ai.ee_no_knockback = ee_out.no_knockback;
        bot.ai.ee_hide_held_weapon = ee_out.hide_held_weapon;
        if ee_out.grant_full_weapons {
            // `GrantPlayerFullWeaponsAndAmmo` (`0x100a1a20`).
            bot.owned_weapons = [true; 9];
            bot.ammo = [200; 9];
        }
        if ee_out.trigger_gibs {
            // `EE_MAN_Control_CheckChild` (`0x1009ff90`): `SNAP_EVENT_PLAYER_GIBS` for LR300.
            // Emits gib particles/sound without killing the living bot.
            bot.gibbed_now = true;
            death_splatters.push((bot.feet, bot.is_robotic()));
        }
        if ee_out.trigger_fuckme_chat {
            let now_say = self.last_time.get().max(self.rotator_time).max(ctx.now);
            let mut say_rng = now_say.to_bits()
                ^ (index as u32).wrapping_mul(0x9e37_79b9)
                ^ (bot.ai.ee.slot0 as u32);
            let ru = lcg_unit_f32(&mut say_rng);
            if let Some(line) = bot.ai.say_bank.try_pick_fuckme_line(
                now_say,
                &mut bot.ai.say_last_time,
                &mut bot.ai.say_burst_count,
                ru,
            ) {
                let name = String::from_utf8_lossy(
                    bot.roster.option(b"n").unwrap_or(&bot.roster.logic),
                )
                .into_owned();
                bot_chat.push((name, line));
            }
        }
        // Unpaired men and cooling-down women keep roaming normally without combat
        // (matching OG `MarkBotCombatObjectivesInactive`).
        if !ee_out.suppress_combat || !ee_out.controls_movement_or_aim() {
            return false;
        }
        if let Some(slot) = ee_out.force_weapon_slot {
            bot.active_weapon = slot.min(WEAPONS.len() - 1);
        }
        bot.aiming = false;
        if ee_out.no_knockback {
            bot.knockback_time = 0.0;
        }
        let previous = bot.feet;
        let was_on_ground = bot.on_ground;
        let on_ladder_now = self.player_on_ladder(bot.feet);
        let mut wish = [0.0f32; 2];
        let mut ee_jump = false;
        let mut move_pitch = 0.0f32;
        let mut ee_pitch = 0.0f32;
        if let Some(aim) = ee_out.aim_target {
            let dx = aim[0] - bot.feet[0];
            let dy = aim[1] - bot.feet[1];
            let dz = aim[2] - (bot.feet[2] + PLAYER_EYE_HEIGHT);
            let horiz = dx.hypot(dy);
            if horiz > 1e-3 {
                bot.yaw = dy.atan2(dx).to_degrees();
            }
            ee_pitch = (-dz.atan2(horiz.max(1e-3)).to_degrees()).clamp(-89.0, 89.0);
        }
        bot.aim_pitch = ee_pitch;
        let mut active_wp = None;
        if !ee_out.hold_position
            && let Some(target_pt) = ee_out.nav_target
        {
            self.advance_nav_path_cursor(bot);
            let dist_to_target = (target_pt[0] - bot.feet[0])
                .hypot(target_pt[1] - bot.feet[1]);
            let target_changed = ee_out.nav_repath
                || bot.nav_path_target.is_none_or(|t| {
                    (t[0] - target_pt[0]).hypot(t[1] - target_pt[1]) > 48.0
                });
            let need_repath = target_changed
                || (bot.nav_path_cursor >= bot.active_nav_path.len() && dist_to_target > 48.0);
            if need_repath && !self.bot_patrol_graph.is_empty() {
                let mut fr = self.fast_rand_idx;
                let vis = bot.visible_wp_cache.hops.clone();
                let (path, jump_pt, fly_pt) = self.compute_bot_nav_path(
                    index,
                    bot.feet,
                    bot.health,
                    1,
                    &vis,
                    target_pt,
                    &mut fr,
                );
                self.fast_rand_idx = fr;
                bot.active_nav_path = path;
                bot.nav_path_cursor = 0;
                bot.nav_path_target = Some(target_pt);
                bot.ai.nav_jump_point = jump_pt;
                bot.ai.nav_fly_point = fly_pt;
            }
            let steer = bot
                .active_nav_path
                .get(bot.nav_path_cursor)
                .copied()
                .unwrap_or(target_pt);
            active_wp = Some(steer);
            let dx = steer[0] - bot.feet[0];
            let dy = steer[1] - bot.feet[1];
            let dxy = dx.hypot(dy);
            if dxy <= 24.0 && bot.nav_path_cursor < bot.active_nav_path.len() {
                bot.nav_path_cursor += 1;
            }
            if dxy > 4.0 {
                let desired_yaw = dy.atan2(dx).to_degrees();
                if ee_out.aim_target.is_none() {
                    bot.yaw = desired_yaw;
                }
                wish = [dx / dxy, dy / dxy];
            }
            // Ladder navigation (matching `step_bot_physics_and_watchdogs`).
            let ladder_nodes = &ctx.ladder_nodes;
            if let Some(wp) = bot.active_nav_path.get(bot.nav_path_cursor).copied().or(active_wp) {
                let find_ladder = |p: [f32; 3]| {
                    ladder_nodes.iter().find_map(|&idx| {
                        let n = &self.bot_patrol_graph[idx];
                        ((n.origin[0] - p[0]).hypot(n.origin[1] - p[1]) <= 24.0
                            && (n.origin[2] - p[2]).abs() <= 48.0)
                            .then_some(n)
                    })
                };
                let ladder_node = find_ladder(wp);
                let next_ladder = bot.active_nav_path.get(bot.nav_path_cursor + 1).and_then(|&nwp| find_ladder(nwp));
                let prev_ladder = bot
                    .nav_path_cursor
                    .checked_sub(1)
                    .and_then(|prev_idx| bot.active_nav_path.get(prev_idx))
                    .and_then(|&pwp| find_ladder(pwp));
                let feet_ladder = on_ladder_now.then(|| {
                    ladder_nodes
                        .iter()
                        .filter_map(|&idx| {
                            let n = &self.bot_patrol_graph[idx];
                            let d_xy_n = (n.origin[0] - bot.feet[0]).hypot(n.origin[1] - bot.feet[1]);
                            let dz_n = (n.origin[2] - bot.feet[2]).abs();
                            (d_xy_n <= 32.0 && dz_n <= 140.0).then_some((d_xy_n + dz_n * 0.25, n))
                        })
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                        .map(|(_, n)| n)
                }).flatten();
                let active_ladder = if on_ladder_now {
                    ladder_node.or(prev_ladder).or(feet_ladder).or(next_ladder)
                } else {
                    ladder_node.or(next_ladder)
                };
                let ldir_xy = active_ladder
                    .and_then(|n| n.ladder_dir)
                    .map(|d| {
                        let l = d[0].hypot(d[1]);
                        if l > 1e-4 { [d[0] / l, d[1] / l] } else { [0.0, 0.0] }
                    })
                    .filter(|&d| d != [0.0, 0.0]);
                let dz = wp[2] - bot.feet[2];
                let d_xy = (wp[0] - bot.feet[0]).hypot(wp[1] - bot.feet[1]);
                if on_ladder_now {
                    if ladder_node.is_none()
                        && let Some(n) = next_ladder
                        && (n.origin[0] - bot.feet[0]).hypot(n.origin[1] - bot.feet[1]) <= 32.0
                        && n.origin[2] > bot.feet[2] + 16.0
                    {
                        bot.nav_path_cursor += 1;
                    }
                    let climb_dz = next_ladder.map_or(dz, |n| dz.max(n.origin[2] - bot.feet[2]));
                    let ladder_hug_wish = |d: [f32; 2], cur_wish: [f32; 2]| -> [f32; 2] {
                        let lat_src = if cur_wish == [0.0, 0.0] && d_xy > 2.0 {
                            [(wp[0] - bot.feet[0]) / d_xy, (wp[1] - bot.feet[1]) / d_xy]
                        } else {
                            cur_wish
                        };
                        let perp = [-d[1], d[0]];
                        let lat = (lat_src[0] * perp[0] + lat_src[1] * perp[1]).clamp(-0.6, 0.6);
                        let wx = d[0] + perp[0] * lat;
                        let wy = d[1] + perp[1] * lat;
                        let wl = wx.hypot(wy);
                        if wl > 1e-4 { [wx / wl, wy / wl] } else { d }
                    };
                    if climb_dz > 16.0 {
                        if !ee_out.disallow_jump {
                            ee_jump = true;
                        }
                        move_pitch = -45.0;
                        if !bot.on_ground && climb_dz > 26.0
                            && let Some(d) = ldir_xy
                        {
                            wish = ladder_hug_wish(d, wish);
                        }
                    } else if dz < -16.0 || (active_ladder.is_none() && d_xy > 32.0) {
                        move_pitch = 45.0;
                    } else if d_xy <= 32.0 && bot.nav_path_cursor + 1 < bot.active_nav_path.len() {
                        bot.nav_path_cursor += 1;
                    }
                    if wish == [0.0, 0.0] {
                        if let Some(d) = ldir_xy {
                            wish = ladder_hug_wish(d, wish);
                        } else if d_xy > 1e-2 {
                            wish = [(wp[0] - bot.feet[0]) / d_xy, (wp[1] - bot.feet[1]) / d_xy];
                        }
                    }
                } else if (active_ladder.is_some() || self.player_on_ladder(wp))
                    && d_xy <= 36.0
                    && wish == [0.0, 0.0]
                {
                    if let Some(d) = ldir_xy {
                        wish = d;
                        if ee_out.aim_target.is_none() {
                            bot.yaw = d[1].atan2(d[0]).to_degrees();
                        }
                    } else if d_xy > 1e-2 {
                        wish = [(wp[0] - bot.feet[0]) / d_xy, (wp[1] - bot.feet[1]) / d_xy];
                        if ee_out.aim_target.is_none() {
                            bot.yaw = wish[1].atan2(wish[0]).to_degrees();
                        }
                    }
                    if dz > 8.0 {
                        if !ee_out.disallow_jump {
                            ee_jump = true;
                        }
                        move_pitch = -45.0;
                    } else if dz < -8.0 {
                        move_pitch = 45.0;
                    }
                }
            }
            // Jump-path edge launch (`FindBotJumpPathToTarget` `0x100e0500`, `ideal_bot_step_wip.cpp:768-792`).
            if !ee_out.disallow_jump
                && bot.on_ground
                && let Some(jp) = bot.ai.nav_jump_point
                && bot.nav_path_cursor + 1 < bot.active_nav_path.len()
                && bot.active_nav_path.get(bot.nav_path_cursor).is_some_and(|&wp| {
                    (wp[0] - jp[0]).hypot(wp[1] - jp[1]) < 8.0 && (wp[2] - jp[2]).abs() < 8.0
                })
                && (jp[0] - bot.feet[0]).hypot(jp[1] - bot.feet[1]) <= 40.0
                && ((jp[2] - 30.0) - bot.feet[2]).abs() <= 32.0
            {
                let next_wp = self.live_waypoint_position(bot.active_nav_path[bot.nav_path_cursor + 1]);
                let jdx = next_wp[0] - jp[0];
                let jdy = next_wp[1] - jp[1];
                let jlen = jdx.hypot(jdy);
                if jlen > 1e-4 {
                    let jdir = [jdx / jlen, jdy / jlen];
                    bot.velocity[0] = jdir[0] * self.movement.max_speed;
                    bot.velocity[1] = jdir[1] * self.movement.max_speed;
                    wish = jdir;
                }
                ee_jump = true;
            }
            // Unstuck jump when blocked laterally on flat ground.
            if !ee_out.disallow_jump
                && bot.on_ground
                && !on_ladder_now
                && bot.water_level == 0
                && bot.stuck_time >= 0.85
                && wish != [0.0, 0.0]
                && !self.waypoint_on_lift(bot.feet)
                && !self.bot_strafe_clear(bot.feet, [-wish[1], wish[0]])
                && !self.bot_strafe_clear(bot.feet, [wish[1], -wish[0]])
            {
                ee_jump = true;
            }
        }
        if bot.on_ground
            && let Some((partner_pos, scale, xy_only)) = ee_out.velocity_pull
        {
            let mut dx = partner_pos[0] - bot.feet[0];
            let mut dy = partner_pos[1] - bot.feet[1];
            let mut dz = if xy_only { 0.0 } else { partner_pos[2] - bot.feet[2] };
            let len = (dx * dx + dy * dy + dz * dz).sqrt();
            if len > 1e-4 {
                dx /= len;
                dy /= len;
                dz /= len;
            }
            if xy_only {
                if dx.abs() > dy.abs() + 0.01 {
                    dy *= 1.5;
                } else if dy.abs() > dx.abs() + 0.01 {
                    dx *= 1.5;
                }
            } else if dx.abs() <= dy.abs() {
                dx *= 2.0;
            } else {
                dy *= 2.0;
            }
            bot.velocity[0] = (bot.velocity[0] + dx * scale) * 0.5;
            bot.velocity[1] = (bot.velocity[1] + dy * scale) * 0.5;
            bot.velocity[2] = (bot.velocity[2] + (dz - 0.3) * scale) * 0.5;
        }
        // Build per-actor shrunk hulls (`SetPlayerMovementBounds` `0x101221a0`):
        // OG NEVER disables actor collision during EE mode; it shrinks `nHullRadius` to
        // `4/5/13/14` and sets `nHullMinZ` to `-20..0`.
        let self_r = ee_out.hull_radius_override.unwrap_or(PLAYER_RADIUS).clamp(4.0, PLAYER_RADIUS);
        let self_min_z = ee_out.hull_min_z_offset.clamp(-32.0, 32.0);
        let solid_actor_hulls: Vec<([f32; 3], f32, f32)> = humans
            .iter()
            .filter(|h| h.health > 0.0)
            .map(|h| (h.feet, PLAYER_RADIUS, 0.0))
            .chain(
                snapshot
                    .iter()
                    .enumerate()
                    .filter(|&(i, (_, alive, _))| i != index && *alive)
                    .map(|(i, (feet, _, _))| {
                        let (other_r, other_min_z) = ctx
                            .ee_outputs
                            .get(i)
                            .map(|o| {
                                (
                                    o.hull_radius_override.unwrap_or(PLAYER_RADIUS).clamp(4.0, PLAYER_RADIUS),
                                    o.hull_min_z_offset.clamp(-32.0, 32.0),
                                )
                            })
                            .unwrap_or((PLAYER_RADIUS, 0.0));
                        (*feet, other_r, other_min_z)
                    }),
            )
            .collect();
        // When `hold_position` is active and `hullRadius` expands (e.g. `4 -> 13/14`
        // switching from Deer to Monika/Bill), gently push overlapping bots apart to
        // their exact `r1 + r2` spacing instead of remaining stuck inside each other.
        if ee_out.hold_position && bot.on_ground {
            for &(ofeet, other_r, other_min_z) in &solid_actor_hulls {
                if ofeet[2] + PLAYER_HEIGHT <= bot.feet[2] + self_min_z
                    || bot.feet[2] + PLAYER_HEIGHT <= ofeet[2] + other_min_z
                {
                    continue;
                }
                let dx = bot.feet[0] - ofeet[0];
                let dy = bot.feet[1] - ofeet[1];
                let min_sep = self_r + other_r - 1.0;
                if dx.abs() < min_sep && dy.abs() < min_sep {
                    let len = dx.hypot(dy);
                    let (nx, ny) = if len > 1e-3 {
                        (dx / len, dy / len)
                    } else if index & 1 == 0 {
                        (1.0, 0.0)
                    } else {
                        (-1.0, 0.0)
                    };
                    let pen = (min_sep - dx.abs().max(dy.abs())).max(0.0);
                    let sep_speed = (pen * 8.0).clamp(20.0, 80.0);
                    bot.velocity[0] += nx * sep_speed;
                    bot.velocity[1] += ny * sep_speed;
                }
            }
        }
        self.step_player_with_actor_hulls(
            &mut bot.feet,
            &mut bot.velocity,
            &mut bot.on_ground,
            wish,
            ee_jump,
            false,
            move_pitch,
            dt,
            self_r,
            self_min_z,
            &solid_actor_hulls,
            &mut bot.knockback_time,
            &mut bot.landing_time,
        );
        if ee_out.no_knockback {
            bot.knockback_time = 0.0;
        }
        if bot.health > 0 {
            surface_sounds.extend(self.step_bot_triggers(bot, dt, ctx.rules.tactical_mode));
        }
        let new_wl = self.player_water_level(bot.feet);
        let old_wl = bot.water_level;
        if (old_wl == 0 && new_wl > 0) || (old_wl < 3 && new_wl == 3) {
            surface_sounds.push(("player/water_in.wav", bot.feet));
        } else if (old_wl > 0 && new_wl == 0) || (old_wl == 3 && new_wl < 3) {
            surface_sounds.push(("player/water_out.wav", bot.feet));
        }
        bot.water_level = new_wl;
        bot.step_sound_cooldown = (bot.step_sound_cooldown - dt).max(0.0);
        if self.player_on_ladder(bot.feet) {
            if bot.step_sound_cooldown <= 0.0 && (wish != [0.0, 0.0] || bot.velocity[2].abs() > 40.0) {
                surface_sounds.push(("Player/StepLadder.wav", bot.feet));
                bot.step_sound_cooldown = 0.35;
            }
        } else if bot.on_ground {
            let vel_speed = (bot.velocity[0] * bot.velocity[0]
                + bot.velocity[1] * bot.velocity[1]
                + bot.velocity[2] * bot.velocity[2])
                .sqrt();
            let moved_speed = ((bot.feet[0] - previous[0]).powi(2)
                + (bot.feet[1] - previous[1]).powi(2)
                + (bot.feet[2] - previous[2]).powi(2))
                .sqrt()
                / dt.max(1e-4);
            let step_speed = vel_speed.min(moved_speed);
            if step_speed < 5.0 {
                bot.bob_cycle = 0.0;
            } else {
                let prev_half = (bot.bob_cycle * 2.0).floor() as u32 & 1;
                bot.bob_cycle = (bot.bob_cycle + step_speed * dt * 0.0055).fract();
                let new_half = (bot.bob_cycle * 2.0).floor() as u32 & 1;
                if prev_half != new_half && step_speed >= 120.0 && bot.step_sound_cooldown <= 0.0 {
                    if new_wl >= 1 {
                        surface_sounds.push(("player/stepwade.wav", bot.feet));
                        bot.step_sound_cooldown = if new_wl >= 2 {
                            0.6
                        } else if step_speed < 210.0 {
                            0.4
                        } else {
                            0.3
                        };
                    } else {
                        let mat = if bot.is_robotic() {
                            Some(SurfaceMaterial::Metal)
                        } else {
                            self.ground_surface_material(bot.feet)
                        };
                        if let Some(mat) = mat {
                            let sounds = mat.footstep_sounds();
                            surface_sounds.push((sounds[(new_half as usize) & 1], bot.feet));
                            bot.step_sound_cooldown = if step_speed < 210.0 { 0.5 } else { 0.3 };
                        }
                    }
                }
            }
        } else {
            bot.bob_cycle = 0.0;
        }
        // Step animation every tick so bots animate walking/idle and apply oscillating
        // Waist/Neck pitch overrides (`ClientUpdateWaistAndTorsoAim`: `-viewAngles[0] * 0.75`).
        let jumped_this_tick = (ee_jump && was_on_ground)
            || (was_on_ground && !bot.on_ground && bot.velocity[2] > 140.0);
        bot.anim.step(
            PlayerAnimInput {
                velocity: bot.velocity,
                yaw_deg: bot.yaw,
                aim_pitch_deg: -bot.aim_pitch,
                active_weapon: if bot.ai.ee_hide_held_weapon { 0 } else { bot.active_weapon },
                aiming: false,
                fired: false,
                switching: false,
                switch_progress: None,
                on_ground: bot.on_ground,
                jumped: jumped_this_tick,
                crouching: false,
                water_level: bot.water_level,
            },
            dt,
        );
        // Track stuck time while navigating and recover cleanly if a high/distant
        // `EE_WOMAN_Go` waypoint is unreachable.
        let moved_xy = (bot.feet[0] - previous[0]).hypot(bot.feet[1] - previous[1]);
        let moved_z = (bot.feet[2] - previous[2]).abs();
        let vertical_ride = (((bot.on_ground && self.waypoint_on_lift(bot.feet))
            || bot.velocity[2].abs() > 320.0)
            && moved_z >= dt * 20.0)
            || (self.player_on_ladder(bot.feet) && moved_z >= dt * 20.0);
        if !ee_out.hold_position && wish != [0.0, 0.0] && moved_xy < dt * 20.0 && !vertical_ride {
            bot.stuck_time += dt;
            if bot.ai.ee.role == crate::engine::ee_logic::EeRole::Woman
                && bot.ai.ee.woman_phase == crate::engine::ee_logic::EeWomanPhase::Going
            {
                bot.ai.ee.woman_go_stuck_time += dt;
                if bot.ai.ee.woman_go_stuck_time >= 4.0 {
                    bot.ai.ee.woman_target_wp = None;
                    bot.ai.ee.woman_go_stuck_time = 0.0;
                    bot.active_nav_path.clear();
                    bot.nav_path_cursor = 0;
                    bot.nav_path_target = None;
                }
            }
            if bot.stuck_time >= 1.5 {
                bot.active_nav_path.clear();
                bot.nav_path_cursor = 0;
                bot.nav_path_target = None;
                bot.strafe_side = !bot.strafe_side;
                bot.stuck_time = 0.0;
            }
        } else {
            bot.stuck_time = (bot.stuck_time - dt * 0.5).max(0.0);
        }
        snapshot[index].0 = bot.feet;
        snapshot[index].1 = bot.health > 0;
        if ai_trace_enabled() {
            let t_now = self.last_time.get();
            let step_sec = ai_trace_step_sec();
            let emit_this_tick = if step_sec > 0.0 {
                let prev_bucket = ((t_now - dt) / step_sec + 1e-4).floor();
                let cur_bucket = (t_now / step_sec + 1e-4).floor();
                cur_bucket > prev_bucket
            } else {
                true
            };
            if emit_this_tick {
                let bot_name = String::from_utf8_lossy(
                    bot.roster.option(b"n").unwrap_or(&bot.roster.logic),
                );
                let team_s = bot
                    .roster
                    .option(b"t")
                    .and_then(|v| std::str::from_utf8(v).ok())
                    .unwrap_or("0");
                let ee_obj = match bot.ai.ee.role {
                    crate::engine::ee_logic::EeRole::Woman => {
                        format!("EE_WOMAN_{:?}/{:?}", bot.ai.ee.woman_phase, bot.ai.ee.woman_play_act)
                    }
                    crate::engine::ee_logic::EeRole::Man => {
                        format!(
                            "EE_MAN_{:?}/play={}/{:?}",
                            bot.ai.ee.man_state, bot.ai.ee.man_playing, bot.ai.ee.man_play_act
                        )
                    }
                    crate::engine::ee_logic::EeRole::Inactive => "EE_Inactive".to_string(),
                };
                let fmt_pt = |p: Option<[f32; 3]>| match p {
                    Some(v) => format!("({:.0},{:.0},{:.0})", v[0], v[1], v[2]),
                    None => "none".to_string(),
                };
                write_ai_trace_line(&format!(
                    "[AI_TRACE] t={t_now:.2} bot={bot_name} idx={index} team={team_s} pos=({:.1},{:.1},{:.1}) vel=({:.1},{:.1},{:.1}) yaw={:.1} pitch={:.1} r={:.0} minz={:.0} weap={} hide_w={} stuck={:.2} nav={}/{} obj={ee_obj} target={} wp={} wish=({:.2},{:.2})",
                    bot.feet[0], bot.feet[1], bot.feet[2],
                    bot.velocity[0], bot.velocity[1], bot.velocity[2],
                    bot.yaw, bot.aim_pitch, self_r, self_min_z,
                    bot.active_weapon, bot.ai.ee_hide_held_weapon as u8,
                    bot.stuck_time, bot.nav_path_cursor, bot.active_nav_path.len(),
                    fmt_pt(ee_out.nav_target), fmt_pt(active_wp),
                    wish[0], wish[1],
                ));
            }
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::frontend::map_view) fn step_bot_physics_and_watchdogs(
        &mut self,
        index: usize,
        bot: &mut BotActor,
        prev_shots_len: usize,
        ctx: &BotTickCtx<'_>,
        snapshot: &mut [([f32; 3], bool, Option<Vec<u8>>)],
        combat: &BotCombatOutcome,
        in_spawn_boot: bool,
        trace_on: bool,
        trace_top_items: &str,
        trace_role: &'static str,
        mut trace_branch: &'static str,
        trace_target: Option<[f32; 3]>,
        out: &mut BotTickOut,
    ) {
        let dt = ctx.dt;
        let humans = ctx.humans;
        let ctf = ctx.ctf;
        let rules = ctx.rules;
        let active_projectiles = ctx.active_projectiles;
        let ladder_nodes = &ctx.ladder_nodes;
        let threats = &ctx.threats;
        let snapshot_weapons = &ctx.snapshot_weapons;
        let own_team = snapshot[index].2.as_deref();
        let visible_enemies = &combat.visible_enemies;
        let mut wish = combat.wish;
        let trace_wp = combat.trace_wp;
        let shots = &out.shots;
        let surface_sounds = &mut out.surface_sounds;
        let death_splatters = &mut out.death_splatters;
        let bot_env_deaths = &mut out.bot_env_deaths;
            let on_ladder_now = self.player_on_ladder(bot.feet);
            let mut bot_jump = false;
            if !in_spawn_boot && !on_ladder_now && bot.water_level < 2 {
                let now_sec = self.last_time.get();
                bot.deviation.prune_expired_attackers(now_sec);
                let danger = visible_enemies.iter().map(|&(id, _, dist)| {
                    let (targeting, weapon) = match id {
                        BotTarget::Bot(j) => (bot.deviation.is_attacked_by(j, now_sec), Some(snapshot_weapons[j].0)),
                        BotTarget::Human(pid) => match humans.iter().find(|h| h.id == pid && h.health > 0.0) {
                            Some(h) => (h.aimed_bot == Some(index), Some(h.active_weapon)),
                            None => return 0.0,
                        },
                    };
                    bot.ideal_profile.deviation_danger(dist, targeting, weapon)
                }).sum();
                // `GL/RL_Deviation_EventEntry` (`0x100a8f20`/`0x100abfd0`): wake deviation think on
                // fresh rocket/grenade spawn events; weapon-fire wake-ups (`0x100add90`) fire below.
                if active_projectiles.iter().any(|p| {
                    p.owner_bot != Some(index)
                        && matches!(p.weapon_idx, 3 | 5)
                        && (now_sec - p.spawn_time).abs() <= dt + 1e-4
                }) {
                    bot.deviation.notify_threat_event();
                }
                let mut fr = self.fast_rand_idx;
                let dev_out = self.bot_deviation(bot, index, wish, danger, dt, &mut fr,
                    || threats.get_or_init(|| self.predict_threats(active_projectiles, self.last_time.get())));
                self.fast_rand_idx = fr;
                if let Some((dir, jump)) = dev_out {
                    wish = dir;
                    bot_jump = jump;
                    trace_branch = "Deviation";
                }
            } else {
                bot.deviation.held = None;
            }
            if trace_on {
                let t_now = self.last_time.get();
                let step_sec = ai_trace_step_sec();
                let emit_this_tick = if step_sec > 0.0 {
                    // Emit on ticks aligned with `step_sec` (e.g. 0.10s = 10 Hz matching OG ThinkBotObject).
                    let prev_bucket = ((t_now - dt) / step_sec + 1e-4).floor();
                    let cur_bucket = (t_now / step_sec + 1e-4).floor();
                    cur_bucket > prev_bucket
                } else {
                    true
                };
                if emit_this_tick {
                    let bot_name_bytes = bot.roster.option(b"n").unwrap_or(&bot.roster.logic);
                    let bot_name = String::from_utf8_lossy(bot_name_bytes).replace(' ', "_");
                    let team_s = match own_team {
                        Some(b"1") => "B",
                        Some(b"2") => "R",
                        _ => "N",
                    };
                    let mut own_w: u16 = 0;
                    for (w_idx, &owned) in bot.owned_weapons.iter().enumerate() {
                        if owned && w_idx < 16 {
                            own_w |= 1u16 << w_idx;
                        }
                    }
                    let fmt_pt = |p: Option<[f32; 3]>| match p {
                        Some(v) => format!("({:.1},{:.1},{:.1})", v[0], v[1], v[2]),
                        None => "none".to_string(),
                    };
                    let target_cls = trace_target.and_then(|tp| {
                        if let Some(c) = ctf {
                            for (fi, &base) in c.bases.iter().enumerate() {
                                let fp = match c.flags[fi] {
                                    crate::engine::ctf::FlagState::Home => base,
                                    crate::engine::ctf::FlagState::Dropped { position, .. } => position,
                                    crate::engine::ctf::FlagState::Carried { .. } => continue,
                                };
                                if (tp[0] - fp[0]).hypot(tp[1] - fp[1]).hypot(tp[2] - fp[2]) < 32.0 {
                                    return Some(if fi == 0 { "team_ctf_blueflag" } else { "team_ctf_redflag" });
                                }
                            }
                        }
                        self.pickups
                            .iter()
                            .find(|p| (tp[0] - p.origin[0]).hypot(tp[1] - p.origin[1]).hypot(tp[2] - p.origin[2]) < 16.0)
                            .map(|p| p.kind.og_classname())
                    });
                    let cls_suffix = match target_cls {
                        Some(cls) => format!(" target_cls={cls}"),
                        None => String::new(),
                    };
                    let items_suffix = if trace_top_items.is_empty() {
                        String::new()
                    } else {
                        format!(" top={trace_top_items}")
                    };
                    let nav_cur = bot.nav_path_cursor;
                    let nav_len = bot.active_nav_path.len();
                    write_ai_trace_line(&format!(
                        "[AI_TRACE] t={t_now:.2} bot={bot_name} idx={index} team={team_s} pos=({:.1},{:.1},{:.1}) vel=({:.1},{:.1},{:.1}) yaw={:.1} hp={} arm={} weap={} own_w={own_w:#06x} stuck={:.2} role={trace_role} nav={nav_cur}/{nav_len} obj={trace_branch} target={} wp={} wish=({:.2},{:.2}){cls_suffix}{items_suffix}",
                        bot.feet[0], bot.feet[1], bot.feet[2],
                        bot.velocity[0], bot.velocity[1], bot.velocity[2],
                        bot.yaw, bot.health, bot.armor, bot.active_weapon, bot.stuck_time,
                        fmt_pt(trace_target), fmt_pt(trace_wp),
                        wish[0], wish[1],
                    ));
                }
            }
            let previous = bot.feet;
            let was_on_ground = bot.on_ground;
            let pre_step_vel = bot.velocity;
            let pre_step_water = bot.water_level;
            let mut solid_actors: Vec<[f32; 3]> = humans.iter().filter(|h| h.health > 0.0).map(|h| h.feet).collect();
            solid_actors.extend(snapshot.iter().enumerate()
                .filter(|(other, (_, alive, _))| *other != index && *alive)
                .map(|(_, (feet, _, _))| *feet));
            // OG `GetActiveLadderOrJumpDir` (`0x100f71a0`) + `StepBotNavigationPath` (`0x100d2a20`):
            // when the bot is on a ladder (`FL_ONLADDER` `0x100000`) or parked at a `poitype == 7`
            // ladder waypoint, steer along `ladder_dir` and climb up/down instead of stalling
            // with `wish = [0.0, 0.0]` at `d_xy <= 20.0`.
            let mut bot_pitch = 0.0f32;
            let active_wp = bot.active_nav_path.get(bot.nav_path_cursor).copied().or(trace_wp);
            if let Some(wp) = active_wp {
                let find_ladder = |p: [f32; 3]| {
                    ladder_nodes.iter().find_map(|&idx| {
                        let n = &self.bot_patrol_graph[idx];
                        ((n.origin[0] - p[0]).hypot(n.origin[1] - p[1]) <= 24.0
                            && (n.origin[2] - p[2]).abs() <= 48.0)
                            .then_some(n)
                    })
                };
                let ladder_node = find_ladder(wp);
                let next_ladder = bot.active_nav_path.get(bot.nav_path_cursor + 1).and_then(|&nwp| find_ladder(nwp));
                let prev_ladder = bot
                    .nav_path_cursor
                    .checked_sub(1)
                    .and_then(|prev_idx| bot.active_nav_path.get(prev_idx))
                    .and_then(|&pwp| find_ladder(pwp));
                let feet_ladder = on_ladder_now.then(|| {
                    ladder_nodes
                        .iter()
                        .filter_map(|&idx| {
                            let n = &self.bot_patrol_graph[idx];
                            let d_xy_n = (n.origin[0] - bot.feet[0]).hypot(n.origin[1] - bot.feet[1]);
                            let dz_n = (n.origin[2] - bot.feet[2]).abs();
                            (d_xy_n <= 32.0 && dz_n <= 140.0).then_some((d_xy_n + dz_n * 0.25, n))
                        })
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                        .map(|(_, n)| n)
                }).flatten();
                let active_ladder = if on_ladder_now {
                    ladder_node.or(prev_ladder).or(feet_ladder).or(next_ladder)
                } else {
                    ladder_node.or(next_ladder)
                };
                let ldir_xy = active_ladder
                    .and_then(|n| n.ladder_dir)
                    .map(|d| {
                        let l = d[0].hypot(d[1]);
                        if l > 1e-4 { [d[0] / l, d[1] / l] } else { [0.0, 0.0] }
                    })
                    .filter(|&d| d != [0.0, 0.0]);
                let dz = wp[2] - bot.feet[2];
                let d_xy = (wp[0] - bot.feet[0]).hypot(wp[1] - bot.feet[1]);
                if on_ladder_now {
                    // Already standing on the ladder face directly under `next_ladder`: advance
                    // past the pre-ladder floor node so climbing does not step back into mid-air.
                    if ladder_node.is_none()
                        && let Some(n) = next_ladder
                        && (n.origin[0] - bot.feet[0]).hypot(n.origin[1] - bot.feet[1]) <= 32.0
                        && n.origin[2] > bot.feet[2] + 16.0
                    {
                        bot.nav_path_cursor += 1;
                    }
                    let climb_dz = next_ladder.map_or(dz, |n| dz.max(n.origin[2] - bot.feet[2]));
                    let ladder_hug_wish = |d: [f32; 2], cur_wish: [f32; 2]| -> [f32; 2] {
                        let lat_src = if cur_wish == [0.0, 0.0] && d_xy > 2.0 {
                            [(wp[0] - bot.feet[0]) / d_xy, (wp[1] - bot.feet[1]) / d_xy]
                        } else {
                            cur_wish
                        };
                        let perp = [-d[1], d[0]];
                        let lat = (lat_src[0] * perp[0] + lat_src[1] * perp[1]).clamp(-0.6, 0.6);
                        let wx = d[0] + perp[0] * lat;
                        let wy = d[1] + perp[1] * lat;
                        let wl = wx.hypot(wy);
                        if wl > 1e-4 { [wx / wl, wy / wl] } else { d }
                    };
                    // OG `StepBotNavigationPath` (`0x100d2a20`): climb when target is above,
                    // descend (`0x400`) when target is below, and do not stall at a ladder
                    // waypoint whose Z is already reached — complete/advance the path instead.
                    if climb_dz > 16.0 {
                        bot_jump = true;
                        bot_pitch = -45.0;
                        // OG `UpdateBotMovementAndAimControls` (`0x100ce580:1405-1445`, `local_76 = 0`):
                        // hug `ladder_dir` while climbing airborne below the upper floor so `wish`
                        // toward the exit node does not pull the bot horizontally off the ladder face.
                        if !bot.on_ground && climb_dz > 26.0 {
                            if let Some(d) = ldir_xy {
                                let dot = wish[0] * d[0] + wish[1] * d[1];
                                if dot < 0.25
                                    || ladder_node.is_some()
                                    || prev_ladder.is_some()
                                    || next_ladder.is_some()
                                {
                                    wish = ladder_hug_wish(d, wish);
                                }
                            }
                        }
                    } else if dz < -16.0 || (active_ladder.is_none() && d_xy > 32.0) {
                        bot_pitch = 45.0;
                    } else if d_xy <= 32.0 {
                        if bot.nav_path_cursor + 1 < bot.active_nav_path.len() {
                            bot.nav_path_cursor += 1;
                        } else {
                            // Reached final ladder node (`0xe95 = 1`): clear stale nav target
                            // and descend off the ladder instead of hanging against its face.
                            bot.active_nav_path.clear();
                            bot.nav_path_cursor = 0;
                            bot.nav_path_target = None;
                            bot.ai.nav_jump_point = None;
                            bot.ai.nav_fly_point = None;
                            bot.patrol_target = None;
                            bot_pitch = 45.0;
                        }
                    }
                    if wish == [0.0, 0.0] {
                        if let Some(d) = ldir_xy {
                            wish = ladder_hug_wish(d, wish);
                        } else if d_xy > 1e-2 {
                            wish = [(wp[0] - bot.feet[0]) / d_xy, (wp[1] - bot.feet[1]) / d_xy];
                        }
                    }
                } else if (active_ladder.is_some() || self.player_on_ladder(wp))
                    && d_xy <= 36.0
                    && wish == [0.0, 0.0]
                {
                    if let Some(d) = ldir_xy {
                        wish = d;
                        bot.yaw = d[1].atan2(d[0]).to_degrees();
                    } else if d_xy > 1e-2 {
                        wish = [(wp[0] - bot.feet[0]) / d_xy, (wp[1] - bot.feet[1]) / d_xy];
                        bot.yaw = wish[1].atan2(wish[0]).to_degrees();
                    }
                    if dz > 8.0 {
                        bot_jump = true;
                        bot_pitch = -45.0;
                    } else if dz < -8.0 {
                        bot_pitch = 45.0;
                    }
                }
            }
            // Exact OG `AICallback_Swimming_Think` (`0x100bf2c0`): swim upward when deeply
            // submerged with >= 2.0s air remaining and stuck / no target / far non-ladder target.
            if bot.water_level >= 3 {
                let target_dist = trace_target.map_or(0.0, |tp| {
                    (tp[0] - bot.feet[0]).hypot(tp[1] - bot.feet[1]).hypot(tp[2] - bot.feet[2])
                });
                let direct_path = bot.active_nav_path.len() <= 1 && !bot.active_nav_path.is_empty();
                let wp_is_ladder = bot.active_nav_path.get(bot.nav_path_cursor).is_some_and(|&wp| {
                    ladder_nodes.iter().any(|&idx| {
                        let n = &self.bot_patrol_graph[idx];
                        (n.origin[0] - wp[0]).hypot(n.origin[1] - wp[1]) <= 24.0
                            && (n.origin[2] - wp[2]).abs() <= 48.0
                    })
                });
                let wp_free_water_surface = self
                    .bot_patrol_graph
                    .iter()
                    .min_by(|a, b| {
                        let da = (a.origin[0] - bot.feet[0]).powi(2)
                            + (a.origin[1] - bot.feet[1]).powi(2)
                            + (a.origin[2] - bot.feet[2]).powi(2);
                        let db = (b.origin[0] - bot.feet[0]).powi(2)
                            + (b.origin[1] - bot.feet[1]).powi(2)
                            + (b.origin[2] - bot.feet[2]).powi(2);
                        da.total_cmp(&db)
                    })
                    .is_none_or(|n| n.free_water_surface);
                if wp_free_water_surface
                    && crate::engine::bot_logic::swimming_should_ascend(
                        bot.water_level,
                        bot.air_timer,
                        bot.stuck_time >= 0.5,
                        trace_target.is_some(),
                        target_dist,
                        wp_is_ladder,
                        direct_path,
                    )
                {
                    bot_jump = true;
                }
            }
            // Exact OG `FindBotJumpPathToTarget` (`0x100e0500`) launch trigger + `StepBotNavigationPath`
            // `case Jump:` (`ideal_bot_step_wip.cpp:768-792`): redirect horizontal velocity along
            // `normalize_xy(next_wp - jp) * max_speed` when launching the jump edge.
            let mut jump_launch = false;
            if bot.on_ground
                && let Some(jp) = bot.ai.nav_jump_point
                && bot.nav_path_cursor + 1 < bot.active_nav_path.len()
                && bot.active_nav_path.get(bot.nav_path_cursor).is_some_and(|&wp| {
                    (wp[0] - jp[0]).hypot(wp[1] - jp[1]) < 8.0 && (wp[2] - jp[2]).abs() < 8.0
                })
                && (jp[0] - bot.feet[0]).hypot(jp[1] - bot.feet[1]) <= 40.0
                && ((jp[2] - 30.0) - bot.feet[2]).abs() <= 32.0
            {
                let next_wp = self.live_waypoint_position(bot.active_nav_path[bot.nav_path_cursor + 1]);
                let jdx = next_wp[0] - jp[0];
                let jdy = next_wp[1] - jp[1];
                let jlen = jdx.hypot(jdy);
                if jlen > 1e-4 {
                    let jdir = [jdx / jlen, jdy / jlen];
                    bot.velocity[0] = jdir[0] * self.movement.max_speed;
                    bot.velocity[1] = jdir[1] * self.movement.max_speed;
                    wish = jdir;
                }
                bot_jump = true;
                jump_launch = true;
            }
            // Exact OG `StepBotNavigationPath` `case Fly:` (`ideal_bot_step_wip.cpp:192-265`):
            // when approaching a `CHANGE_BY_POINT_AND_FLY` ledge-drop edge over open air,
            // blend horizontal takeoff speed toward `((d_xy - 32).max(32) / sqrt(2*fall/g)).min(max_speed)`.
            if bot.on_ground
                && !on_ladder_now
                && bot.water_level == 0
                && let Some(fp) = bot.ai.nav_fly_point
                && bot.nav_path_cursor + 1 < bot.active_nav_path.len()
                && bot.active_nav_path.get(bot.nav_path_cursor).is_some_and(|&wp| {
                    (wp[0] - fp[0]).hypot(wp[1] - fp[1]) < 8.0 && (wp[2] - fp[2]).abs() < 8.0
                })
            {
                let fdx = fp[0] - bot.feet[0];
                let fdy = fp[1] - bot.feet[1];
                let flen = fdx.hypot(fdy);
                let dir_xy = if flen > 1e-4 { [fdx / flen, fdy / flen] } else { [0.0, 0.0] };
                let probe_start = [
                    fp[0] + dir_xy[0] * 40.0,
                    fp[1] + dir_xy[1] * 40.0,
                    fp[2] + 10.0,
                ];
                let probe_end = [probe_start[0], probe_start[1], probe_start[2] - 86.0];
                let open_drop = self
                    .trace_world_box(
                        probe_start,
                        probe_end,
                        [-15.5, -15.5, 0.5],
                        [15.5, 15.5, 63.5],
                    )
                    .is_ok_and(|h| !h.start_solid && !h.all_solid && h.fraction >= 1.0);
                if open_drop {
                    let next_wp =
                        self.live_waypoint_position(bot.active_nav_path[bot.nav_path_cursor + 1]);
                    let fall = fp[2] - next_wp[2];
                    if fall > 1.0 {
                        let d_xy = (next_wp[0] - fp[0]).hypot(next_wp[1] - fp[1]);
                        let dist = (d_xy - 32.0).max(32.0);
                        let time = ((fall + fall) / self.gravity.max(1.0)).sqrt();
                        let target_speed = (dist / time).min(self.movement.max_speed);
                        let cur_speed = (bot.velocity[0] * bot.velocity[0]
                            + bot.velocity[1] * bot.velocity[1]
                            + bot.velocity[2] * bot.velocity[2])
                            .sqrt();
                        let stepped_speed = if cur_speed > target_speed {
                            (cur_speed - 120.0).max(target_speed)
                        } else {
                            (cur_speed + 120.0).min(target_speed)
                        };
                        let vdir = if cur_speed > 1e-4 {
                            [
                                bot.velocity[0] / cur_speed,
                                bot.velocity[1] / cur_speed,
                                bot.velocity[2] / cur_speed,
                            ]
                        } else if d_xy > 1e-4 {
                            [(next_wp[0] - fp[0]) / d_xy, (next_wp[1] - fp[1]) / d_xy, 0.0]
                        } else {
                            [0.0; 3]
                        };
                        for i in 0..3 {
                            bot.velocity[i] = 0.5 * (bot.velocity[i] + vdir[i] * stepped_speed);
                        }
                    }
                }
            }
            if bot.on_ground
                && !on_ladder_now
                && bot.water_level == 0
                && bot.stuck_time >= 0.85
                && wish != [0.0, 0.0]
                && !self.waypoint_on_lift(bot.feet)
                && !self.bot_strafe_clear(bot.feet, [-wish[1], wish[0]])
                && !self.bot_strafe_clear(bot.feet, [wish[1], -wish[0]])
            {
                let wlen = wish[0].hypot(wish[1]).max(1e-4);
                let probe_top = [
                    bot.feet[0] + (wish[0] / wlen) * 48.0,
                    bot.feet[1] + (wish[1] / wlen) * 48.0,
                    bot.feet[2] + 40.0,
                ];
                let probe_bot = [probe_top[0], probe_top[1], probe_top[2] - 112.0];
                let jump_over_drop = self
                    .trace_world_box(
                        probe_top,
                        probe_bot,
                        [-15.5, -15.5, 0.0],
                        [15.5, 15.5, 63.5],
                    )
                    .is_ok_and(|hit| !hit.start_solid && !hit.all_solid && hit.fraction >= 1.0);
                if !jump_over_drop {
                    bot_jump = true;
                }
            }
            // Exact OG `AICallback_OriginControl_Check` (`0x100ba8f0`), `S_Landing` (`0x100c5b50`),
            // `Landing_Check` (`0x100bafe0`), and `Landing_GetTargetsFild` (`0x100bb0f0`).
            let has_main_obj = trace_target.is_some()
                || bot.active_pickup_target.is_some()
                || bot.patrol_target.is_some();
            if bot.on_ground || bot.water_level > 0 {
                bot.ai.landing_active = false;
                bot.ai.landing_target = None;
                bot.ai.landing_timeout = 0.0;
            } else if bot.ai.landing_active {
                bot.ai.landing_timeout -= dt;
                if bot.ai.landing_timeout <= 0.0 {
                    bot.ai.landing_active = false;
                    bot.ai.landing_target = None;
                } else if let Some(lt) = bot.ai.landing_target {
                    let ldx = lt[0] - bot.feet[0];
                    let ldy = lt[1] - bot.feet[1];
                    let ld = ldx.hypot(ldy);
                    if ld > 8.0 {
                        wish = [ldx / ld, ldy / ld];
                    }
                }
            } else if crate::engine::bot_logic::origin_control_should_land(
                !bot.on_ground && bot.water_level == 0,
                bot.velocity[2],
                self.gravity,
                has_main_obj,
                bot.stuck_time >= 0.5 || trace_wp.is_none(),
            ) {
                if let Some(lt) = crate::engine::bot_logic::select_landing_waypoint(
                    &self.bot_patrol_graph,
                    bot.feet,
                    bot.velocity,
                    self.gravity,
                ) {
                    bot.ai.landing_active = true;
                    bot.ai.landing_target = Some(lt);
                    bot.ai.landing_timeout = 20.0;
                }
            }
            // Exact OG `Path(obj->world).wait` (`ai_weapon_helpers.cpp:539`, `ideal_bot_step_wip.cpp:287-315`):
            // suppress `OriginControl_Think` anti-stuck kicks while waiting on a lift, and abort after 3.0s
            // if the lift stays stopped.
            let lift_moving_before = self.lift_ground_vel(bot.feet)[2].abs() >= 1.0;
            let waiting_on_lift = wish == [0.0, 0.0]
                && bot.on_ground
                && self.waypoint_on_lift(bot.feet)
                && trace_wp.is_some_and(|p| self.waypoint_on_lift(p))
                && bot.nav_path_cursor + 1 < bot.active_nav_path.len();
            // Exact OG `AICallback_OriginControl_Think` (`0x100baa90`) 0.3s anti-stuck watchdog.
            bot.ai.origin_ctrl_timer += dt;
            if bot.ai.origin_ctrl_timer >= 0.3 {
                bot.ai.origin_ctrl_timer -= 0.3;
                let cur_i = [
                    bot.feet[0] as i32,
                    bot.feet[1] as i32,
                    bot.feet[2] as i32,
                ];
                if bot.health <= 1 || (!bot.on_ground && !on_ladder_now) || !has_main_obj || waiting_on_lift {
                    bot.ai.origin_ctrl_stuck_ticks = 0;
                    bot.ai.origin_ctrl_stationary_ticks = 0;
                } else {
                    if bot.stuck_time >= 0.5 {
                        bot.ai.origin_ctrl_stuck_ticks += 1;
                    } else {
                        bot.ai.origin_ctrl_stuck_ticks = 0;
                    }
                    let ddx = bot.feet[0] - bot.ai.origin_ctrl_last_pos[0] as f32;
                    let ddy = bot.feet[1] - bot.ai.origin_ctrl_last_pos[1] as f32;
                    let ddz = bot.feet[2] - bot.ai.origin_ctrl_last_pos[2] as f32;
                    if ddx.abs() <= 3.0 && ddy.abs() <= 3.0 && ddz.abs() <= 3.0
                        && ddx * ddx + ddy * ddy + ddz * ddz <= 9.0
                    {
                        bot.ai.origin_ctrl_stationary_ticks += 1;
                    } else {
                        bot.ai.origin_ctrl_stationary_ticks = 0;
                    }
                    bot.ai.origin_ctrl_last_pos = cur_i;
                    let mut kick_rng = self.last_time.get().to_bits()
                        ^ (index as u32).wrapping_mul(0x9e37_79b9)
                        ^ bot.ai.origin_ctrl_stationary_ticks;
                    let r_jump = lcg_unit_f32(&mut kick_rng);
                    let r_x = lcg_unit_f32(&mut kick_rng);
                    let r_y = lcg_unit_f32(&mut kick_rng);
                    if bot.on_ground
                        && let Some(([kvx, kvy], should_jump)) =
                            crate::engine::bot_logic::origin_control_anti_stuck_kick(
                                bot.ai.origin_ctrl_stationary_ticks,
                                bot.ai.origin_ctrl_stuck_ticks,
                                bot.partial_ground,
                                self.movement.max_speed,
                                r_jump,
                                r_x,
                                r_y,
                            )
                    {
                        bot.velocity[0] = kvx;
                        bot.velocity[1] = kvy;
                        if should_jump {
                            bot_jump = true;
                        }
                    }
                }
            }
            // Exact OG `AICallback_SlimPolish_Check` (`0x100c0710`):
            // 1. Per-tick `BOT_JUMP` when on ground/in water on a `trigger_hurt` refpoint (`nCont_flags & 2`).
            // 2. Per-tick detour inspection over `cursor + 1 .. cursor + 5` as the bot advances along the path.
            if !self.hurts.is_empty() {
                if (bot.on_ground || bot.water_level > 0)
                    && crate::engine::bot_logic::slim_polish_hurt_escape(
                        &self.bot_patrol_graph,
                        bot.feet,
                        false,
                    )
                {
                    bot_jump = true;
                }
                if bot.active_nav_path.len() >= 3 && bot.stuck_time == 0.0 {
                    crate::engine::bot_logic::slim_polish_trigger_hurt_detour(
                        &self.bot_patrol_graph,
                        &mut bot.active_nav_path,
                        bot.nav_path_cursor,
                    );
                }
            }
            // Exact OG `AICallback_SlimPolish_Think` (`0x100c0a20`) 0.5s hurt-escape check.
            bot.ai.slim_polish_timer += dt;
            if bot.ai.slim_polish_timer >= 0.5 {
                bot.ai.slim_polish_timer -= 0.5;
                let in_hurt = self.check_hurt(bot.feet).is_some_and(|(d, _)| d > 0);
                if has_main_obj
                    && crate::engine::bot_logic::slim_polish_hurt_escape(
                        &self.bot_patrol_graph,
                        bot.feet,
                        in_hurt,
                    )
                    && in_hurt
                {
                    bot.active_nav_path.clear();
                    bot.nav_path_cursor = 0;
                    bot.nav_path_target = None;
                    bot.ai.nav_jump_point = None;
                    bot.ai.nav_fly_point = None;
                    bot_jump = true;
                }
            }
            let active_wp_is_ladder = trace_wp.is_some_and(|p| self.player_on_ladder(p));
            let prev_wp_is_ladder = bot
                .nav_path_cursor
                .checked_sub(1)
                .and_then(|pi| bot.active_nav_path.get(pi))
                .is_some_and(|&p| self.player_on_ladder(p));
            let entering_ladder = (bot.on_ground || bot.water_level > 0)
                && !on_ladder_now
                && active_wp_is_ladder
                && !prev_wp_is_ladder;
            let slow_walk = ((bot.on_ground
                && bot.water_level == 0
                && (bot.partial_ground || trace_wp.is_some_and(|p| self.is_waypoint_edge_slow(p))))
                || entering_ladder)
                && (!on_ladder_now || entering_ladder)
                && wish != [0.0, 0.0];
            let mut bot_wish_speed = slow_walk.then(|| {
                crate::engine::bot_logic::og_slow_mode_wish_speed(
                    bot.yaw,
                    wish,
                    self.movement.player_speed,
                )
            });
            // Exact OG `CIdealWorld::UpdateBotAimAndMovementVectors` (`mfStayIfAheadHole`,
            // `ideal_bot_steering.cpp:144-252`) running at 10 Hz `StepBotNavigationPath` cadence.
            if in_spawn_boot {
                wish = [0.0, 0.0];
                bot_jump = false;
                bot_wish_speed = None;
                bot_pitch = 0.0;
            } else {
                bot.ai.stay_ahead_hole_timer -= dt;
                if bot.ai.stay_ahead_hole_timer <= 1e-4 {
                    bot.ai.stay_ahead_hole_timer = (bot.ai.stay_ahead_hole_timer + 0.1).clamp(0.0, 0.1);
                    if wish != [0.0, 0.0]
                        && let Some(wp) = active_wp
                    {
                        self.apply_og_stay_if_ahead_hole(bot, wp, on_ladder_now);
                    }
                }
            }
            // Under `--legacy-og-bugs`, emulate OG `CSVPIdealBotObject::OnThink` (`bot_object.cpp:135-156`)
            // latching `BotCmd` at 10 Hz (`0.10s`) and `ClientInputConsumeButtonFraction` (`0.5f` on
            // newly pressed movement buttons, `client_commands.cpp:323`). Re-latch immediately when
            // the active target or stop state changes, matching `ThinkIdealWorldFrame`
            // (`ideal_think.cpp:89-94`) running `RunIdealWorldSentences()` before
            // `UpdateBotMovementAndAimControls()` in the same think frame.
            if !in_spawn_boot && crate::engine::bot_logic::legacy_og_bugs_enabled() {
                bot.ai.cmd_think_timer -= dt;
                let target_changed = match (bot.ai.latched_target, trace_target) {
                    (None, None) => false,
                    (Some(a), Some(b)) => {
                        let dx = a[0] - b[0];
                        let dy = a[1] - b[1];
                        let dz = a[2] - b[2];
                        dx * dx + dy * dy + dz * dz > 16.0 * 16.0
                    }
                    _ => true,
                };
                let stop_state_changed = (wish == [0.0, 0.0]) != (bot.ai.latched_wish == [0.0, 0.0]);
                if !bot.ai.cmd_latched
                    || target_changed
                    || stop_state_changed
                    || jump_launch
                    || bot.ai.cmd_think_timer <= 1e-4
                {
                    let move_bits = if wish == [0.0, 0.0] {
                        0u8
                    } else {
                        let wlen = wish[0].hypot(wish[1]).max(1e-4);
                        let wx = wish[0] / wlen;
                        let wy = wish[1] / wlen;
                        let (sy, cy) = bot.yaw.to_radians().sin_cos();
                        let fwd_dot = wx * cy + wy * sy;
                        let right_dot = wx * sy - wy * cy;
                        let mut bits = 0u8;
                        if fwd_dot > 0.35 {
                            bits |= 1;
                        } else if fwd_dot < -0.35 {
                            bits |= 2;
                        }
                        if right_dot > 0.35 {
                            bits |= 4;
                        } else if right_dot < -0.35 {
                            bits |= 8;
                        }
                        bits
                    };
                    let effective_wish_speed = if move_bits != 0
                        && (move_bits & bot.ai.prev_move_bits) == 0
                    {
                        let half_run = crate::engine::bot_logic::og_slow_mode_wish_speed(
                            bot.yaw,
                            wish,
                            self.movement.player_speed,
                        );
                        Some(if slow_walk { half_run * 0.5 } else { half_run })
                    } else {
                        bot_wish_speed
                    };
                    let first_latch = !bot.ai.cmd_latched;
                    bot.ai.prev_move_bits = move_bits;
                    bot.ai.latched_target = trace_target;
                    bot.ai.latched_wish = wish;
                    bot.ai.latched_wish_speed = effective_wish_speed;
                    bot.ai.latched_jump = bot_jump;
                    bot.ai.latched_pitch = bot_pitch;
                    bot.ai.cmd_latched = true;
                    bot.ai.cmd_think_timer = if first_latch
                        || target_changed
                        || stop_state_changed
                        || jump_launch
                        || bot.ai.cmd_think_timer <= -0.1
                    {
                        0.1
                    } else {
                        bot.ai.cmd_think_timer + 0.1
                    };
                    bot_wish_speed = effective_wish_speed;
                } else {
                    wish = bot.ai.latched_wish;
                    bot_wish_speed = bot.ai.latched_wish_speed;
                    bot_jump = bot.ai.latched_jump;
                    bot_pitch = bot.ai.latched_pitch;
                }
            }
            self.step_player_with_actors_full(
                &mut bot.feet,
                &mut bot.velocity,
                &mut bot.on_ground,
                wish,
                bot_jump,
                false,
                bot_pitch,
                dt,
                &solid_actors,
                &mut bot.knockback_time,
                &mut bot.landing_time,
                bot_wish_speed,
                false,
                None,
                None,
                !bot_jump,
            );
            if !was_on_ground && bot.on_ground {
                let (ground_normal, ground_flags, ground_mat) = self.ground_surface_info(bot.feet);
                // ComputePlayerCrashLandDamage (0x10121b00) -> ServerProcessRecentPlayerEvents (0x1004d5e0):
                // AI bots (CEntity::nEntity_type == 0x29) take 0.5x fall damage, bypassing armor.
                if let Some(fall_speed) = compute_fall_impact_speed(
                    previous[2],
                    bot.feet[2],
                    pre_step_vel,
                    self.gravity,
                    bot.crouching,
                    pre_step_water,
                    ground_normal,
                    ground_flags,
                ) {
                    if let Some(mat) = ground_mat {
                        surface_sounds.push((mat.jump_sound(), bot.feet));
                    }
                    let fall_dmg = calculate_fall_damage_from_speed(fall_speed, rules.tactical_mode);
                    if fall_dmg > 1.0 {
                        let bot_dmg = fall_dmg * 0.5;
                        let take = if rules.tactical_mode {
                            if !bot.is_robotic() {
                                let max_dmg = rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                                bot.hit_location_damage[2] =
                                    (f32::from(bot.hit_location_damage[2]) + bot_dmg).min(max_dmg) as i16;
                            }
                            bot_dmg * 0.5
                        } else {
                            bot_dmg
                        };
                        let apply_dmg = take.round() as i32;
                        if apply_dmg > 0 {
                            let prev_hp = bot.health;
                            bot.add_body_damage(apply_dmg as f32, None);
                            bot.apply_raw_health_damage(apply_dmg);
                            bot.queue_damage_voice(prev_hp);
                            if bot.health == 0 {
                                bot.respawn_timer = BOT_RESPAWN_DELAY;
                                bot.deaths = bot.deaths.saturating_add(1);
                                bot.frags = bot.frags.saturating_sub(1);
                                death_splatters.push((bot.feet, bot.is_robotic()));
                                bot_env_deaths.push(index);
                            }
                        }
                    }
                }
            }
            if bot.health > 0 {
                surface_sounds.extend(self.step_bot_triggers(bot, dt, rules.tactical_mode));
            }
            let new_wl = self.player_water_level(bot.feet);
            let old_wl = bot.water_level;
            if (old_wl == 0 && new_wl > 0) || (old_wl < 3 && new_wl == 3) {
                surface_sounds.push(("player/water_in.wav", bot.feet));
            } else if (old_wl > 0 && new_wl == 0) || (old_wl == 3 && new_wl < 3) {
                surface_sounds.push(("player/water_out.wav", bot.feet));
            }
            bot.water_level = new_wl;
            if self.player_eyes_in_water(bot.feet) {
                bot.underwater_sound_timer -= dt;
                if bot.underwater_sound_timer <= 0.0 {
                    surface_sounds.push(("player/player_underwater.wav", bot.feet));
                    bot.underwater_sound_timer = 12.0;
                }
                bot.air_timer -= dt;
                if bot.air_timer <= 0.0 {
                    bot.drown_tick_timer -= dt;
                    if bot.drown_tick_timer <= 0.0 {
                        bot.drown_tick_timer = 1.0;
                        bot.add_body_damage(2.0, None);
                        bot.apply_raw_health_damage(2);
                        if bot.health == 0 {
                            bot.pending_voice = Some(BotVoice::Drown);
                            bot.respawn_timer = BOT_RESPAWN_DELAY;
                            bot.deaths = bot.deaths.saturating_add(1);
                            death_splatters.push((bot.feet, bot.is_robotic()));
                            bot_env_deaths.push(index);
                        } else {
                            bot.pending_voice = Some(BotVoice::Gurp);
                        }
                    }
                }
            } else {
                bot.air_timer = 20.0;
                bot.drown_tick_timer = 0.0;
                bot.underwater_sound_timer = 0.0;
            }
            bot.step_sound_cooldown = (bot.step_sound_cooldown - dt).max(0.0);
            if self.player_on_ladder(bot.feet) {
                if bot.step_sound_cooldown <= 0.0 && (wish != [0.0, 0.0] || bot.velocity[2].abs() > 40.0) {
                    surface_sounds.push(("Player/StepLadder.wav", bot.feet));
                    bot.step_sound_cooldown = 0.35;
                }
            } else if bot.on_ground {
                let vel_speed = (bot.velocity[0] * bot.velocity[0] + bot.velocity[1] * bot.velocity[1] + bot.velocity[2] * bot.velocity[2]).sqrt();
                let moved_speed = ((bot.feet[0] - previous[0]).powi(2)
                    + (bot.feet[1] - previous[1]).powi(2)
                    + (bot.feet[2] - previous[2]).powi(2))
                    .sqrt()
                    / dt.max(1e-4);
                let step_speed = vel_speed.min(moved_speed);
                if step_speed < 5.0 {
                    bot.bob_cycle = 0.0;
                } else {
                    let prev_half = (bot.bob_cycle * 2.0).floor() as u32 & 1;
                    bot.bob_cycle = (bot.bob_cycle + step_speed * dt * 0.0055).fract();
                    let new_half = (bot.bob_cycle * 2.0).floor() as u32 & 1;
                    if prev_half != new_half && step_speed >= 120.0 && bot.step_sound_cooldown <= 0.0 {
                        if new_wl >= 1 {
                            surface_sounds.push(("player/stepwade.wav", bot.feet));
                            bot.step_sound_cooldown = if new_wl >= 2 {
                                0.6
                            } else if step_speed < 210.0 {
                                0.4
                            } else {
                                0.3
                            };
                        } else {
                            let mat = if bot.is_robotic() { Some(SurfaceMaterial::Metal) } else { self.ground_surface_material(bot.feet) };
                            if let Some(mat) = mat {
                                let sounds = mat.footstep_sounds();
                                surface_sounds.push((sounds[(new_half as usize) & 1], bot.feet));
                                bot.step_sound_cooldown = if step_speed < 210.0 { 0.5 } else { 0.3 };
                            }
                        }
                    }
                }
            } else {
                bot.bob_cycle = 0.0;
            }
            let fired_this_tick = shots.len() > prev_shots_len;
            let jumped_this_tick = (bot_jump && was_on_ground)
                || (was_on_ground && !bot.on_ground && bot.velocity[2] > 140.0);
            bot.anim.step(
                PlayerAnimInput {
                    velocity: bot.velocity,
                    yaw_deg: bot.yaw,
                    aim_pitch_deg: bot.aim_pitch,
                    active_weapon: bot.active_weapon,
                    aiming: bot.aiming,
                    fired: fired_this_tick,
                    switching: bot.switch_animation_remaining > 0.0,
                    switch_progress: (bot.switch_animation_remaining > 0.0)
                        .then_some(((0.35 - bot.switch_animation_remaining) / 0.35).clamp(0.0, 1.0)),
                    on_ground: bot.on_ground,
                    jumped: jumped_this_tick,
                    crouching: bot.crouching,
                    water_level: bot.water_level,
                },
                dt,
            );
            snapshot[index].0 = bot.feet;
            snapshot[index].1 = bot.health > 0;
            let moved_vec = [bot.feet[0] - previous[0], bot.feet[1] - previous[1]];
            let moved = moved_vec[0].hypot(moved_vec[1]);
            let moved_z = (bot.feet[2] - previous[2]).abs();
            let moved_toward_wp = trace_wp.map_or(moved, |wp| {
                let to_wp = [wp[0] - previous[0], wp[1] - previous[1]];
                let d = to_wp[0].hypot(to_wp[1]);
                if d > 1e-4 {
                    (moved_vec[0] * to_wp[0] + moved_vec[1] * to_wp[1]) / d
                } else {
                    moved
                }
            });
            // Exact OG `AICallback_OriginControl_event_entry` (`0x100bada0`):
            // apply horizontal separation velocity nudge when airborne and touching
            // another alive bot (or standing on top of one while unstuck is active).
            for (other_idx, (ofeet, oalive, _)) in snapshot.iter().enumerate() {
                if other_idx == index || !*oalive {
                    continue;
                }
                if (ofeet[0] - bot.feet[0]).abs() < PLAYER_RADIUS * 2.0
                    && (ofeet[1] - bot.feet[1]).abs() < PLAYER_RADIUS * 2.0
                    && ofeet[2] < bot.feet[2] + PLAYER_HEIGHT
                    && ofeet[2] + PLAYER_HEIGHT > bot.feet[2]
                {
                    let standing_on_other = bot.feet[2] >= ofeet[2] + PLAYER_HEIGHT * 0.75;
                    if let Some(new_vel) = crate::engine::bot_logic::origin_control_separation_velocity(
                        bot.feet,
                        *ofeet,
                        bot.velocity,
                        bot.on_ground,
                        standing_on_other,
                        bot.stuck_time >= 0.5,
                    ) {
                        bot.velocity = new_vel;
                        break;
                    }
                }
            }
            let is_overhead = |p: [f32; 3]| {
                (p[0] - bot.feet[0]).hypot(p[1] - bot.feet[1]) <= 24.0
                    && (p[2] - bot.feet[2]).abs() > 20.0
                    && !self.waypoint_on_lift(p)
            };
            let overhead_pickup_stall = bot.active_pickup_target.is_some_and(is_overhead)
                || trace_wp.is_some_and(is_overhead);
            // Measure progress toward `trace_wp` while unstuck-strafing (`stuck_time >= 0.75`)
            // so sliding sideways along a wall cannot oscillate `stuck_time` around `0.74 <-> 0.76`.
            // Treat vertical motion (riding an elevator/lift/jump pad) as progress so bots
            // never abort a ride halfway down or up.
            let progress = if bot.stuck_time >= 0.75 || (trace_wp.is_some() && trace_branch != "Deviation") {
                moved_toward_wp
            } else {
                moved
            };
            // Treat vertical motion only on a lift (`on_ground`), ladder (`on_ladder`), or
            // jumppad (`|vz| > 320`) as progress; jumping repeatedly in place against a wall
            // or railing (`!on_ground`, `|vz| <= 300`) must accumulate `stuck_time` instead of
            // resetting it to 0.00 forever.
            let on_ladder_after = self.player_on_ladder(bot.feet);
            let ladder_z_progress = trace_wp.map_or(moved_z, |wp| {
                (wp[2] - previous[2]).abs() - (wp[2] - bot.feet[2]).abs()
            });
            let vertical_ride = (((bot.on_ground && self.waypoint_on_lift(bot.feet))
                || bot.velocity[2].abs() > 320.0)
                && moved_z >= dt * 20.0)
                || (on_ladder_after && ladder_z_progress >= dt * 20.0);
            // Match OG `StepBotNavigationPath` (`ideal_bot_step_wip.cpp:301`):
            // abort mover wait after 3.0s when a bot stands motionless on a stopped lift.
            let lift_moving = lift_moving_before || self.lift_ground_vel(bot.feet)[2].abs() >= 1.0;
            let waiting_on_stopped_lift =
                waiting_on_lift && bot.on_ground && !lift_moving && moved_z < dt * 20.0;
            let lift_wait_timed_out = if waiting_on_stopped_lift {
                bot.ai.lift_wait_time += dt;
                if bot.ai.lift_wait_time >= 3.0 {
                    bot.ai.lift_wait_time = 0.0;
                    true
                } else {
                    false
                }
            } else {
                bot.ai.lift_wait_time = 0.0;
                false
            };
            if lift_wait_timed_out
                || ((wish != [0.0, 0.0] || overhead_pickup_stall)
                    && progress < dt * 20.0
                    && !vertical_ride)
            {
                bot.stuck_time = if lift_wait_timed_out { 1.0 } else { bot.stuck_time + dt };
                if bot.stuck_time >= 1.0 {
                    // Record OG `C_ItemState` nav-stuck fail_count + bad_positions
                    // (`AICallback_TakeItem_Check` `0x100b7520`) before resetting `stuck_time`.
                    if let Some(prev_pickup) = bot.active_pickup_target.take() {
                        let st = bot.item_states.entry(item_state_key(prev_pickup)).or_default();
                        st.fail_count = st.fail_count.saturating_add(1);
                        st.record_bad_position(bot.feet);
                        // Exact OG `AICallback_FindItem_event_entry` (`0x100b86b0`, event `0x1b/0x03`):
                        // trigger an immediate re-think on nav-stuck.
                        bot.find_item_think_timer = 0.0;
                    }
                    if !self.bot_spawns.is_empty() {
                        bot.patrol_index = (bot.patrol_index + 1) % self.bot_spawns.len();
                    }
                    if let Some(prev_patrol) = bot.patrol_target.take() {
                        bot.patrol_previous = Some(prev_patrol);
                        // Match OG `FindItem_CheckChild` (`0x100b85c0`) `0.2s` re-think cadence
                        // when `OB_Walk` aborts on stuck so bots never freeze idle for `4.0s`.
                        bot.find_item_think_timer = bot.find_item_think_timer.min(0.2);
                    } else {
                        bot.patrol_previous = None;
                    }
                    if let Some(pt_idx) = bot.dom_active_point {
                        bot.dom_stuck_count = bot.dom_stuck_count.saturating_add(1);
                        if bot.ai.nav_jump_point.is_some() || bot.dom_stuck_count >= 2 {
                            bot.dom_last_failed_point = Some((pt_idx, bot.feet));
                            if !bot.dom_recent_points.contains(&Some(pt_idx)) {
                                let slot = bot.dom_recent_cursor % 3;
                                bot.dom_recent_points[slot] = Some(pt_idx);
                                bot.dom_recent_cursor = (slot + 1) % 3;
                            }
                            bot.dom_active_point = None;
                            bot.dom_stuck_count = 0;
                        }
                    }
                    bot.active_nav_path.clear();
                    bot.nav_path_cursor = 0;
                    bot.nav_path_target = None;
                    bot.patrol_turn = bot.patrol_turn.wrapping_add(1);
                    bot.strafe_side = !bot.strafe_side;
                    bot.stuck_time = 0.0;
                }
            } else {
                // Decay slower than accumulation so symmetric back-and-forth oscillation
                // (+d toward wp, -d away) cannot keep `stuck_time` pinned at 0.00 forever.
                bot.stuck_time = (bot.stuck_time - dt * 0.5).max(0.0);
            }
    }
}
