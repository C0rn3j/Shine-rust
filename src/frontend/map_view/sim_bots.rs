//! Bot AI weapon cooldowns, aim spread, triggers, and per-tick stepping.

mod combat;
mod helpers;
mod movement;
mod nav_helpers;
mod objectives;
mod patrol;

pub(super) use helpers::*;

use super::types::*;
use super::*;

pub(super) struct BotTickCtx<'a> {
    pub(super) humans: &'a [HumanBotTarget],
    pub(super) team_game: bool,
    pub(super) impossible: bool,
    pub(super) dt: f32,
    pub(super) ctf: Option<&'a crate::engine::ctf::CtfMatch>,
    pub(super) rules: &'a WeaponRulesOverrides,
    pub(super) active_projectiles: &'a [Projectile],
    #[allow(dead_code)]
    pub(super) now: f32,
    pub(super) ladder_nodes: Vec<usize>,
    pub(super) threats: std::cell::OnceCell<Vec<super::deviation::Threat>>,
    pub(super) snapshot_vel: Vec<([f32; 3], bool)>,
    pub(super) snapshot_yaw: Vec<f32>,
    pub(super) snapshot_combat: Vec<(i32, Option<BotTarget>, i32)>,
    pub(super) snapshot_weapons: Vec<(usize, [bool; 9], [i32; 9])>,
    pub(super) ctf_actors: Vec<crate::engine::ctf::Actor>,
    pub(super) ee_outputs: Vec<crate::engine::ee_logic::EeBotOutput>,
}

#[derive(Default)]
pub(super) struct BotTickOut {
    pub(super) bot_damage: Vec<(usize, usize, i32)>,
    pub(super) breakable_damage: Vec<(usize, [f32; 3], [f32; 3], f32)>,
    pub(super) button_damage: Vec<(usize, f32)>,
    pub(super) human_damage: Vec<(usize, crate::engine::sim::PlayerId, i32, [f32; 3])>,
    pub(super) shots: Vec<([f32; 3], usize)>,
    pub(super) shot_yaws: Vec<f32>,
    pub(super) tick_fire_events: Vec<(usize, [f32; 3], [f32; 3])>,
    pub(super) spawns: Vec<[f32; 3]>,
    pub(super) projectiles: Vec<Projectile>,
    pub(super) surface_sounds: Vec<(&'static str, [f32; 3])>,
    pub(super) dropped_weapons: Vec<([f32; 3], usize, i32)>,
    pub(super) death_splatters: Vec<([f32; 3], bool)>,
    pub(super) pending_corpses: Vec<([f32; 3], [f32; 3], bool, f32, u8, i32, bool, usize, [u8; 8], usize)>,
    pub(super) bot_kills: Vec<(usize, usize, usize)>,
    pub(super) bot_env_deaths: Vec<usize>,
    pub(super) bot_chat: Vec<(String, String)>,
}

pub(super) struct BotCombatOutcome {
    pub(super) dom_escort_owner: Option<usize>,
    pub(super) dom_escort_owner_id: Option<usize>,
    pub(super) dom_is_points_defender: bool,
    pub(super) dom_is_other_attacker: bool,
    pub(super) dom_is_attack_enemy_points: bool,
    pub(super) dom_defend_points: [Option<usize>; 2],
    pub(super) bot_landing_active: bool,
    pub(super) bot_ctf_role_info: Option<(crate::engine::ctf::Team, crate::engine::ctf::CtfRole, [f32; 3])>,
    pub(super) player_targeting_me: bool,
    pub(super) visible_enemies: Vec<(BotTarget, [f32; 3], f32)>,
    pub(super) selected: Option<(BotTarget, [f32; 3], f32)>,
    pub(super) wish: [f32; 2],
    pub(super) trace_wp: Option<[f32; 3]>,
}

pub(super) struct BotObjectiveState {
    pub(super) combat_yaw: Option<f32>,
    pub(super) cached_bot_rp: Option<usize>,
    pub(super) rp_cache: std::collections::HashMap<[u32; 3], usize>,
    pub(super) nav_handled: bool,
    pub(super) ran_find_item_think: bool,
    pub(super) dom_think_fired: bool,
    pub(super) trace_on: bool,
    pub(super) trace_top_items: String,
    pub(super) trace_role: &'static str,
    pub(super) trace_branch: &'static str,
    pub(super) trace_target: Option<[f32; 3]>,
}

impl MapWorld {
    pub(crate) fn step_bots_with_player_aim(
        &mut self,
        player_feet: [f32; 3],
        player_health: f32,
        team_game: bool,
        impossible: bool,
        dt: f32,
        ctf: Option<&crate::engine::ctf::CtfMatch>,
        rules: &WeaponRulesOverrides,
        active_projectiles: &[Projectile],
        player_aim: Option<(usize, Option<usize>)>,
        player_notarget: bool,
        now: f32,
    ) -> BotStepResult {
        let single_id = crate::engine::sim::PlayerId::from_raw(0, 1);
        let human = HumanBotTarget {
            id: single_id,
            feet: player_feet,
            health: player_health,
            team: Some(crate::engine::ctf::Team::Blue),
            active_weapon: player_aim.map_or(0, |(w, _)| w),
            aimed_bot: player_aim.and_then(|(_, b)| b),
            notarget: player_notarget,
        };
        let mut res = self.step_bots_multi(
            std::slice::from_ref(&human),
            team_game,
            impossible,
            dt,
            ctf,
            rules,
            active_projectiles,
            now,
        );
        for &(attacker, _pid, dmg, hit_pos) in &res.human_damage {
            res.player_damage.push((attacker, dmg));
            res.player_damage_hits.push(hit_pos);
        }
        res
    }

    pub(crate) fn step_bots_multi(
        &mut self,
        humans: &[HumanBotTarget],
        team_game: bool,
        impossible: bool,
        dt: f32,
        ctf: Option<&crate::engine::ctf::CtfMatch>,
        rules: &WeaponRulesOverrides,
        active_projectiles: &[Projectile],
        now: f32,
    ) -> BotStepResult {
        if !dt.is_finite() || dt <= 0.0 { return BotStepResult::default(); }
        self.hurt_clock = now;
        let mut bots = std::mem::take(&mut self.bots);
        let ladder_nodes: Vec<usize> = self
            .bot_patrol_graph
            .iter()
            .enumerate()
            .filter_map(|(i, n)| (n.poi_type == 7).then_some(i))
            .collect();
        let threats = std::cell::OnceCell::new();
        let team_of = |bot: &BotActor| bot.roster.option(b"t").map(|v| v.to_vec());
        let mut snapshot: Vec<_> = bots.iter().map(|b| (b.feet, b.health > 0, team_of(b))).collect();
        let snapshot_vel: Vec<_> = bots.iter().map(|b| (b.velocity, b.on_ground)).collect();
        let snapshot_yaw: Vec<_> = bots.iter().map(|b| b.yaw).collect();
        let snapshot_combat: Vec<_> = bots.iter().map(|b| (b.health, b.combat_target, b.frags)).collect();
        let snapshot_weapons: Vec<_> = bots.iter().map(|b| (b.active_weapon, b.owned_weapons, b.ammo)).collect();
        let mut ctf_actors: Vec<crate::engine::ctf::Actor> = bots
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let team = match b.roster.option(b"t") {
                    Some(b"1") => crate::engine::ctf::Team::Blue,
                    Some(b"2") => crate::engine::ctf::Team::Red,
                    _ => return None,
                };
                Some(crate::engine::ctf::Actor {
                    id: i + 1,
                    team,
                    position: b.feet,
                    alive: b.health > 0,
                    deaths: b.deaths,
                })
            })
            .collect();
        // Include living connected humans (skip far-off synthetic test positions > 4000u).
        if team_game && ctf.is_some() {
            for (hi, h) in humans.iter().enumerate() {
                if h.feet.iter().all(|v| v.is_finite() && v.abs() < 4000.0) {
                    ctf_actors.push(crate::engine::ctf::Actor {
                        id: if hi == 0 { 0 } else { bots.len() + 1 + hi },
                        team: h.team.unwrap_or(crate::engine::ctf::Team::Blue),
                        position: h.feet,
                        alive: h.health > 0.0,
                        deaths: 0,
                    });
                }
            }
        }
        // OG `AICallback_DOM_Commander_Think` (`0x100983e0`) stateful team role machine.
        if team_game && !self.dom_points.is_empty() {
            for team_num in [1u8, 2u8] {
                let team_bytes = if team_num == 1 { b"1" } else { b"2" };
                let mut dom_actors = Vec::new();
                for (hi, h) in humans.iter().enumerate() {
                    let hteam = match h.team {
                        Some(crate::engine::ctf::Team::Red) => 2u8,
                        _ => 1u8,
                    };
                    if hteam == team_num && !h.notarget && h.feet.iter().all(|v| v.is_finite() && v.abs() < 4000.0) {
                        dom_actors.push(crate::engine::bot_logic::DomActorSnapshot {
                            id: if hi == 0 { 0 } else { bots.len() + 1 + hi },
                            team: team_num,
                            alive: h.health > 0.0,
                            health: h.health,
                            armor: 0,
                            has_usable_weapon: true,
                        });
                    }
                }
                for (i, b) in bots.iter().enumerate() {
                    if snapshot[i].2.as_deref() == Some(&team_bytes[..]) {
                        let usable = bot_usable_weapons_mask(b, rules.sonic_shot_size) != 0;
                        dom_actors.push(crate::engine::bot_logic::DomActorSnapshot {
                            id: i + 1,
                            team: team_num,
                            alive: b.health > 0,
                            health: b.health as f32,
                            armor: b.armor,
                            has_usable_weapon: usable,
                        });
                    }
                }
                let owned_pts: Vec<usize> = self
                    .dom_points
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.owner_team == team_num)
                    .map(|(i, _)| i)
                    .collect();
                let unowned_pts = self.dom_points.len().saturating_sub(owned_pts.len());
                self.dom_commander.update_team(team_num, &dom_actors, &owned_pts, unowned_pts);
            }
        }
        let ee_outputs = self.step_ee_bots(&mut bots, now);
        for bot in bots.iter_mut() {
            bot.pain_voice_cooldown = (bot.pain_voice_cooldown - dt).max(0.0);
            bot.client_pain_sound_cooldown = (bot.client_pain_sound_cooldown - dt).max(0.0);
        }
        // Apply `AICallback_EE_WOMAN_DrinkingDeer_Think` server debounce reset (never clears
        // client `painTime`) across all bots before dispatching `ApplyBotImpulseDamageAtPosition`
        // pain voices so same-tick impulses respect the cleared server debounce.
        for (i, ee_out) in ee_outputs.iter().enumerate() {
            if ee_out.clear_pain_debounce && i < bots.len() {
                bots[i].pain_voice_cooldown = 0.0;
            }
        }
        for ee_out in &ee_outputs {
            for &target_idx in &ee_out.impulse_pain_targets {
                if let Some(target_bot) = bots.get_mut(target_idx) {
                    let fast = ee_outputs
                        .get(target_idx)
                        .is_some_and(|o| o.fast_pain_sound);
                    target_bot.queue_ee_impulse_pain_voice(fast);
                }
            }
        }
        let ctx = BotTickCtx {
            humans,
            team_game,
            impossible,
            dt,
            ctf,
            rules,
            active_projectiles,
            now,
            ladder_nodes,
            threats,
            snapshot_vel,
            snapshot_yaw,
            snapshot_combat,
            snapshot_weapons,
            ctf_actors,
            ee_outputs,
        };
        let mut out = BotTickOut::default();
        for (index, bot) in bots.iter_mut().enumerate() {
            if bot.drop_weapon_pending {
                bot.drop_weapon_pending = false;
                out.dropped_weapons.push((bot.feet, bot.active_weapon, bot.ammo[bot.active_weapon]));
            }
            if bot.health <= 0 {
                self.step_dead_bot(index, bot, &ctx, &mut snapshot, &mut out);
                continue;
            }
            bot.boomer_timer = (bot.boomer_timer - dt).max(0.0);
            bot.partial_ground = crate::engine::bot_logic::og_update_partial_ground_flag(
                bot.feet,
                bot.on_ground,
                PLAYER_RADIUS,
                |start, end, mins, maxs| {
                    self.trace_world_box(start, end, mins, maxs)
                        .ok()
                        .map(|hit| {
                            (
                                hit.start_solid,
                                hit.fraction,
                                start[2] + (end[2] - start[2]) * hit.fraction,
                                hit.normal[2],
                            )
                        })
                },
            );
            bot.fatality_timer = (bot.fatality_timer - dt).max(0.0);
            if bot.protector_timer > 0.0 {
                bot.protector_timer = (bot.protector_timer - dt).max(0.0);
                bot.protector_regen_timer += dt;
                if bot.protector_regen_timer >= 1.0 {
                    bot.protector_regen_timer -= 1.0;
                    bot.health = (bot.health + 5).min(200);
                    bot.armor = (bot.armor + 5).min(200);
                }
            }
            // Exact OG `AICallback_GetItems_Check` (`0x100b6ab0:33-42`).
            if bot.medipacks > 0
                && bot.health >= 1
                && bot.health < 75
                && (bot.health < 50
                    || (rules.tactical_mode && bot.hit_location_bleed.iter().any(|&b| b > 0)))
            {
                bot.medipacks -= 1;
                apply_medipack_tactical_healing(
                    &mut bot.health,
                    100,
                    &mut bot.hit_location_damage,
                    &mut bot.hit_location_bleed,
                    rules,
                );
            }
            if rules.tactical_mode {
                let bleed_dmg = tactical_bleed_dps(&bot.hit_location_bleed, rules) * dt;
                if bleed_dmg > 0.0 {
                    bot.bleed_drop_timer = (bot.bleed_drop_timer + bleed_dmg).min(rules.tct_drop_of_blood);
                    if bot.on_ground && bot.bleed_drop_timer >= rules.tct_drop_of_blood {
                        self.pending_bleed_marks.push((
                            [bot.feet[0], bot.feet[1], bot.feet[2] + 4.0],
                            bot.is_robotic(),
                        ));
                        bot.bleed_drop_timer = 0.0;
                    }
                    bot.bleed_accum += bleed_dmg;
                    let whole = bot.bleed_accum.floor() as i32;
                    if whole > 0 {
                        bot.bleed_accum -= whole as f32;
                        bot.apply_combat_damage(whole);
                        if bot.health == 0 {
                            bot.respawn_timer = BOT_RESPAWN_DELAY;
                            bot.deaths = bot.deaths.saturating_add(1);
                            out.death_splatters.push((bot.feet, bot.is_robotic()));
                            out.bot_env_deaths.push(index);
                            continue;
                        }
                    }
                }
            }
            bot.fire_cooldown = (bot.fire_cooldown - dt).max(0.0);
            bot.fire_pause_remaining = (bot.fire_pause_remaining - dt).max(0.0);
            let prev_shots_len = out.shots.len();
            bot.fire_animation_remaining = (bot.fire_animation_remaining - dt).max(0.0);
            bot.switch_animation_remaining = (bot.switch_animation_remaining - dt).max(0.0);
            bot.pain_animation_remaining = (bot.pain_animation_remaining - dt).max(0.0);
            if self.apply_ee_bot_output(index, bot, &ctx, &mut snapshot, &mut out) {
                continue;
            }
            let start = [bot.feet[0], bot.feet[1], bot.feet[2] + PLAYER_EYE_HEIGHT];
            if let Some((weapon_idx, wav, remaining)) = bot.reload_sound_timer.as_mut() {
                *remaining -= dt;
                if *remaining <= 0.0 {
                    let (weapon_idx, wav) = (*weapon_idx, *wav);
                    bot.reload_sound_timer = None;
                    if bot.active_weapon == weapon_idx && bot.ammo[weapon_idx] > 0 {
                        out.surface_sounds.push((wav, start));
                    }
                }
            }
            // OG `StopHyperblasterFireAnimationAndSound` (`0x1011d690`): emit `stop.wav`
            // when the bot stops firing the hyperblaster, switches away, or runs dry.
            if let Some(remaining) = bot.hyperblaster_stop_timer.as_mut() {
                *remaining -= dt;
                if *remaining <= 0.0 || bot.active_weapon != 6 || bot.ammo[6] <= 0 {
                    bot.hyperblaster_stop_timer = None;
                    out.surface_sounds.push(("weapon/hyperblaster/stop.wav", start));
                }
            }
            let in_spawn_boot = if crate::engine::bot_logic::legacy_og_bugs_enabled() {
                if !bot.ai.spawn_boot_initialized {
                    bot.ai.spawn_boot_initialized = true;
                    bot.ai.spawn_boot_timer = 0.35;
                }
                if bot.ai.spawn_boot_timer > 1e-4 {
                    bot.ai.spawn_boot_timer = (bot.ai.spawn_boot_timer - dt).max(0.0);
                    true
                } else {
                    false
                }
            } else {
                false
            };
            let ee_suppress_combat = ctx
                .ee_outputs
                .get(index)
                .is_some_and(|o| o.suppress_combat);
            let mut combat = if ee_suppress_combat || in_spawn_boot {
                BotCombatOutcome {
                    dom_escort_owner: None,
                    dom_escort_owner_id: None,
                    dom_is_points_defender: false,
                    dom_is_other_attacker: false,
                    dom_is_attack_enemy_points: false,
                    dom_defend_points: [None, None],
                    bot_landing_active: false,
                    bot_ctf_role_info: None,
                    player_targeting_me: false,
                    visible_enemies: Vec::new(),
                    selected: None,
                    wish: [0.0, 0.0],
                    trace_wp: None,
                }
            } else {
                self.step_bot_combat(index, bot, start, &ctx, &snapshot, &mut out)
            };
            let (trace_on, trace_top_items, trace_role, trace_branch, trace_target) = if in_spawn_boot {
                (ai_trace_enabled(), String::new(), "none", "OB_Respawn", None)
            } else if combat.wish == [0.0, 0.0] {
                let mut obj = self.step_bot_item_and_ctf_objectives(
                    index, bot, start, &ctx, &snapshot, &mut combat, &mut out,
                );
                self.step_bot_dom_and_patrol(
                    index, bot, start, &ctx, &snapshot, &mut combat, &mut obj, &mut out,
                );
                (obj.trace_on, obj.trace_top_items, obj.trace_role, obj.trace_branch, obj.trace_target)
            } else {
                (
                    ai_trace_enabled(),
                    String::new(),
                    "none",
                    if combat.selected.is_some() { "OB_Fighting" } else { "none" },
                    None,
                )
            };
            self.step_bot_physics_and_watchdogs(
                index,
                bot,
                prev_shots_len,
                &ctx,
                &mut snapshot,
                &combat,
                in_spawn_boot,
                trace_on,
                &trace_top_items,
                trace_role,
                trace_branch,
                trace_target,
                &mut out,
            );
        }
        let BotTickOut {
            bot_damage,
            breakable_damage,
            button_damage,
            human_damage,
            shots,
            shot_yaws,
            tick_fire_events,
            spawns,
            projectiles,
            surface_sounds,
            mut dropped_weapons,
            mut death_splatters,
            pending_corpses,
            mut bot_kills,
            bot_env_deaths,
            mut bot_chat,
        } = out;
        for (attacker, target, damage) in bot_damage {
            let mut died = false;
            {
                let bot = &mut bots[target];
                if bot.health > 0 && damage > 0 {
                    bot.apply_combat_damage(damage);
                    if bot.health == 0 {
                        bot.respawn_timer = BOT_RESPAWN_DELAY;
                        bot.deaths = bot.deaths.saturating_add(1);
                        if bot.drop_weapon_pending {
                            bot.drop_weapon_pending = false;
                            dropped_weapons.push((bot.feet, bot.active_weapon, bot.ammo[bot.active_weapon]));
                        }
                        death_splatters.push((bot.feet, bot.is_robotic()));
                        died = true;
                    }
                }
            }
            if died {
                bots[attacker].frags = bots[attacker].frags.saturating_add(1);
                bot_kills.push((attacker, target, bots[attacker].active_weapon));
                // `AICallback_Say_event_entry` (`0x100c42a0`) / `C_BotSay_Init` (`0x100c4530`).
                let now_say = self.last_time.get();
                let mut say_rng = now_say.to_bits() ^ (attacker as u32).wrapping_mul(0x9e37_79b9) ^ (target as u32);
                let ru = lcg_unit_f32(&mut say_rng);
                let a = &mut bots[attacker];
                if let Some(line) = a.ai.say_bank.try_pick_kill_line(
                    now_say,
                    &mut a.ai.say_last_time,
                    &mut a.ai.say_burst_count,
                    ru,
                ) {
                    let name = String::from_utf8_lossy(a.roster.option(b"n").unwrap_or(&a.roster.logic)).into_owned();
                    bot_chat.push((name, line));
                }
            }
        }
        // Dispatch weapon-fire event `0x16` mirroring `AICallback_S_CheckAttack` (`0x100c56c0`)
        // and `AICallback_OTHER_Deviation_EventEntry` (`0x100add90`).
        let now_fire = self.last_time.get();
        for (attacker, fire_origin, fire_fwd) in tick_fire_events {
            let attacker_team = snapshot[attacker].2.as_deref();
            for (victim_idx, victim) in bots.iter_mut().enumerate() {
                if victim_idx == attacker || victim.health <= 0 {
                    continue;
                }
                if team_game && attacker_team.is_some() && victim.roster.option(b"t") == attacker_team {
                    continue;
                }
                let delta = [
                    victim.feet[0] - fire_origin[0],
                    victim.feet[1] - fire_origin[1],
                    victim.feet[2] - fire_origin[2],
                ];
                let dist = len3(delta);
                if dist <= 1024.0 {
                    victim.deviation.notify_threat_event();
                    let aim_dot = if dist > 1e-4 {
                        (fire_fwd[0] * delta[0] + fire_fwd[1] * delta[1] + fire_fwd[2] * delta[2]) / dist
                    } else {
                        1.0
                    };
                    if crate::engine::bot_logic::og_check_attack_aim_hit(dist, aim_dot) {
                        victim.deviation.record_attacked_by(attacker, now_fire);
                    }
                }
            }
        }
        // Clear dead/respawning attackers from all bots' `C_EnemyState` slot-8 records (`0x100c4990`).
        let dead_attackers: Vec<usize> = (0..bots.len())
            .filter(|&i| !snapshot[i].1 || bots[i].health <= 0)
            .collect();
        for dead_idx in dead_attackers {
            bots[dead_idx].deviation.clear_all_attackers();
            for victim in &mut bots {
                victim.deviation.clear_attacker(dead_idx);
            }
        }
        self.bots = bots;
        for (idx, pos, dir, dmg) in breakable_damage {
            if idx < self.breakables.len() && !self.breakables[idx].broken {
                self.apply_breakable_damage(idx, pos, dir, dmg);
            }
        }
        for (idx, dmg) in button_damage {
            if idx < self.effect_triggers.len() {
                self.apply_button_damage(idx, dmg);
            }
        }
        for (feet, velocity, on_ground, yaw, death_variant, raw_health, is_robot, bot_index, body_group_levels, weapon) in pending_corpses {
            self.push_bodyque_corpse(
                feet,
                velocity,
                on_ground,
                yaw,
                self.rotator_time,
                BOT_RESPAWN_DELAY,
                death_variant,
                raw_health,
                is_robot,
                Some(bot_index),
                body_group_levels,
                Some(weapon),
            );
        }
        for (feet, robotic) in death_splatters {
            self.pending_blood_splatters.push(([feet[0], feet[1], feet[2] + PLAYER_HEIGHT * 0.5], [0.0, 0.0, -1.0], robotic));
        }
        for (feet, weapon_idx, ammo) in dropped_weapons {
            self.drop_weapon_at(feet, weapon_idx, ammo);
        }
        BotStepResult {
            player_damage: Vec::new(),
            player_damage_hits: Vec::new(),
            human_damage,
            shots,
            shot_yaws,
            spawns,
            projectiles,
            surface_sounds,
            bot_kills,
            bot_env_deaths,
            bot_chat,
        }
    }

}
