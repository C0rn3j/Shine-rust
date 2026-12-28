use std::time::Instant;

use crate::frontend::map_view::camera_axes;
use super::super::session::*;
use super::super::*;
use super::trigger_empty_weapon_switch;

#[allow(clippy::too_many_arguments)]
pub(super) fn step_combat_and_player_fire(
    map: &mut crate::frontend::map_view::LoadedMap,
    sess: &mut ActiveGameSession,
    dt: f32,
    cam_yaw: f32,
    cam_pitch: f32,
    game_options: &GameOptionsSettings,
    mouse_left_held: bool,
    sfx: &mut SfxPlayer,
    start_time: Instant,
) -> (Vec<bool>, f32) {
    let yaw_rad = cam_yaw.to_radians();
            // Weapon cooldowns, firing, projectiles, and impact sparks
            let alive_before_player_fire: Vec<bool> = map.bots.iter().map(|bot| bot.health > 0).collect();
            sess.fire_cooldown = (sess.fire_cooldown - dt).max(0.0);
            sess.boomer_timer = (sess.boomer_timer - dt).max(0.0);
            sess.fatality_timer = (sess.fatality_timer - dt).max(0.0);
            if sess.protector_timer > 0.0 {
                sess.protector_timer = (sess.protector_timer - dt).max(0.0);
                sess.protector_regen_timer += dt;
                if sess.protector_regen_timer >= 1.0 && sess.health > 1 {
                    sess.protector_regen_timer -= 1.0;
                    sess.health = (sess.health + 5).min(200);
                    sess.armor = (sess.armor + 5).min(200);
                }
            }
            sess.recoil_kick = (sess.recoil_kick - dt * 6.0).max(0.0);
            if sess.weapon_bar_highlight_timer > 0.0 {
                sess.weapon_bar_highlight_timer = (sess.weapon_bar_highlight_timer - dt).max(0.0);
            }
            if let Some((_, _, ref mut rem)) = sess.damage_indicator {
                *rem = (*rem - dt).max(0.0);
                if *rem <= 0.0 {
                    sess.damage_indicator = None;
                }
            }
            if sess.damage_view_kick.2 > 0.0 {
                sess.damage_view_kick.2 = (sess.damage_view_kick.2 - dt).max(0.0);
            }
            sess.view_weapon_spring.step(
                cam_yaw,
                cam_pitch,
                sess.velocity[2],
                dt,
                sess.weapon_rules.tactical_mode,
                sess.tactical_organ_damage[2],
                sess.tactical_organ_damage[1],
                start_time.elapsed().as_secs_f32(),
            );
            if sess.weapon_switch.is_some()
                && sess.advance_weapon_switch(dt, map.view_weapon_frame_time(sess.active_weapon))
            {
                sfx.play("weapon/change.wav");
            }
            if let Some(target) = sess.pending_weapon_switch {
                let ft = map.view_weapon_frame_time(sess.active_weapon);
                if !is_weapon_busy(sess, ft) {
                    sess.pending_weapon_switch = None;
                    request_weapon_switch(sess, target, ft);
                }
            }
            let attack = mouse_left_held && sess.health > 0 && !sess.respawn_input_locked;
            advance_elektra_release(&mut sess.weapon_fire_animation, &mut sess.elektra_release_elapsed,
                sess.active_weapon, attack, sess.ammo[7], dt, map.view_weapon_frame_time(7));
            advance_machinegun_release(&mut sess.weapon_fire_animation, &mut sess.machinegun_release_elapsed,
                sess.active_weapon, attack, sess.ammo[1], dt, map.view_weapon_frame_time(1));
            if advance_hyperblaster_release(&mut sess.weapon_fire_animation, &mut sess.hyperblaster_release_elapsed,
                sess.active_weapon, attack, sess.ammo[6], dt, map.view_weapon_frame_time(6)) {
                sfx.play("weapon/hyperblaster/stop.wav");
            }
            if !sess.weapon_fire_animation.is_some_and(|(weapon, _)| weapon == 6) {
                sess.hyperblaster_events = None;
            }
            if !sess.weapon_fire_animation.is_some_and(|(weapon, _)| weapon == 1) {
                sess.machinegun_events = None;
            }
            if !sess.weapon_fire_animation.is_some_and(|(weapon, _)| weapon == 7) {
                sess.elektra_events = None;
            }
            let mut single_shot_events = 0usize;
            if let Some((weapon, elapsed)) = &mut sess.weapon_fire_animation {
                let previous = *elapsed;
                *elapsed += dt;
                let ft = map.view_weapon_frame_time(*weapon);
                if *weapon == 2 && sess.active_weapon == 2 && sess.ammo[2] > 0
                    && shotgun_reload_event_crossed(previous, *elapsed, ft)
                {
                    sfx.play("weapon/shotgun/shotgun_reload.wav");
                }
                if *weapon == 3 && sess.active_weapon == 3 && sess.ammo[3] > 0
                    && grenade_reload_event_crossed(previous, *elapsed, ft)
                {
                    sfx.play("weapon/gl/reload.wav");
                }
                if *weapon == 8 && sess.active_weapon == 8 {
                    let (_, fly_event_t, _) = crate::frontend::map_view::sonic_cycle_times(ft);
                    if previous < fly_event_t && *elapsed >= fly_event_t {
                        sfx.play("weapon/supersonic/fly.wav");
                    }
                }
                if *weapon == sess.active_weapon {
                    let fire_event_t = single_shot_time(*weapon, ft);
                    if let Some(ev_t) = fire_event_t
                        && previous < ev_t
                        && *elapsed >= ev_t
                    {
                        single_shot_events = 1;
                    }
                }
            }
            sess.muzzle_flash_timer = (sess.muzzle_flash_timer - dt).max(0.0);
            if let Some((_, age)) = &mut sess.last_hud_shot {
                *age += dt;
            }

            let eye_pos = [
                sess.feet_pos[0],
                sess.feet_pos[1],
                sess.feet_pos[2] + crate::frontend::map_view::PLAYER_EYE_HEIGHT,
            ];
            // OG ThinkWeapon* sets WEAPON_STATE_READY + flags 0x802 immediately on Draw,
            // so Draw animations are interruptible on the first tick; only Holster blocks firing.
            let start_attack = sess.can_start_attack(attack, map.view_weapon_frame_time(sess.active_weapon));
            if start_attack && sess.active_weapon == 6
                && sess.ammo[6] >= crate::frontend::map_view::WEAPONS[6].ammo_per_shot
            {
                sess.weapon_switch = None;
                sess.weapon_fire_animation = Some((6, 0.0));
                sess.hyperblaster_events = Some(HyperblasterEvents::default());
                sess.hyperblaster_release_elapsed = None;
                sfx.play("weapon/hyperblaster/start_1.wav");
            }
            if start_attack && sess.active_weapon == 1 {
                if sess.ammo[1] >= crate::frontend::map_view::WEAPONS[1].ammo_per_shot {
                    sess.weapon_switch = None;
                    sess.weapon_fire_animation = Some((1, 0.0));
                    sess.machinegun_events = Some(MachinegunEvents::default());
                    sess.machinegun_release_elapsed = None;
                } else {
                    trigger_empty_weapon_switch(sess, sfx, 1, map.view_weapon_frame_time(1));
                }
            }
            if start_attack && sess.active_weapon == 7 {
                if sess.ammo[7] >= crate::frontend::map_view::WEAPONS[7].ammo_per_shot {
                    let ft = map.view_weapon_frame_time(7);
                    sess.weapon_switch = None;
                    sess.weapon_fire_animation = Some((7, 0.0));
                    sess.elektra_events = Some(ElektraEvents::new(ft));
                    sess.elektra_release_elapsed = None;
                } else {
                    trigger_empty_weapon_switch(sess, sfx, 7, map.view_weapon_frame_time(7));
                }
            }
            if start_attack && !matches!(sess.active_weapon, 1 | 6 | 7) {
                let widx = sess.active_weapon.min(crate::frontend::map_view::WEAPONS.len() - 1);
                let wdef = crate::frontend::map_view::WEAPONS[widx];
                let slot = weapon_ammo_slot(widx);
                let cost = weapon_ammo_cost(widx, &sess.weapon_rules);
                let ft = map.view_weapon_frame_time(widx);
                if cost == 0 || sess.ammo[slot] >= cost {
                    sess.weapon_switch = None;
                    sess.weapon_fire_animation = Some((widx, 0.0));
                    sess.fire_cooldown = match widx {
                        2 => if sess.ammo[slot] > cost {
                            crate::frontend::map_view::shotgun_cycle_times(ft).1
                        } else {
                            crate::frontend::map_view::shotgun_cycle_times(ft).0
                        },
                        3 => crate::frontend::map_view::grenade_cycle_times(ft).1,
                        4 => crate::frontend::map_view::rifle_cycle_times_with_delay(ft, sess.weapon_rules.rifle_delay).2,
                        5 => 20.0 * ft, // frame 40 ready-again event
                        8 => crate::frontend::map_view::sonic_cycle_times(ft).2, // 79 * ft (20->21 @ 1x, 21..60 @ 2x)
                        _ => wdef.fire_interval,
                    };
                    if widx == 8 {
                        let now_sec = start_time.elapsed().as_secs_f32();
                        map.trigger_sonic_preshot(now_sec);
                        sfx.play("weapon/supersonic/shot.wav");
                    }
                } else {
                    trigger_empty_weapon_switch(sess, sfx, widx, ft);
                }
            }
            let hyperblaster_shots = if sess.active_weapon == 6 {
                match (sess.weapon_fire_animation, &mut sess.hyperblaster_events) {
                    (Some((6, elapsed)), Some(events)) => events.advance(elapsed, map.view_weapon_frame_time(6)),
                    _ => 0,
                }
            } else { 0 };
            let machinegun_shots = if sess.active_weapon == 1 {
                match (sess.weapon_fire_animation, &mut sess.machinegun_events) {
                    (Some((1, elapsed)), Some(events)) => events.advance(elapsed, map.view_weapon_frame_time(1)),
                    _ => 0,
                }
            } else { 0 };
            let elektra_shots = if sess.active_weapon == 7 {
                match (sess.weapon_fire_animation, &mut sess.elektra_events) {
                    (Some((7, elapsed)), Some(events)) => events.advance(elapsed, map.view_weapon_frame_time(7)),
                    _ => 0,
                }
            } else { 0 };
            let shot_attempts = match sess.active_weapon {
                1 => machinegun_shots,
                6 => hyperblaster_shots,
                7 => elektra_shots,
                _ => single_shot_events,
            };
            for _ in 0..shot_attempts {
                let widx = sess.active_weapon.min(crate::frontend::map_view::WEAPONS.len() - 1);
                let wdef = crate::frontend::map_view::WEAPONS[widx];
                let slot = weapon_ammo_slot(widx);
                let cost = weapon_ammo_cost(widx, &sess.weapon_rules);
                let base_dmg = sess.weapon_rules.damages[widx];
                let dmg = if sess.boomer_timer > 0.0 { base_dmg * 4 } else { base_dmg };
                if cost == 0 || sess.ammo[slot] >= cost {
                    if cost > 0 {
                        sess.ammo[slot] -= cost;
                    }
                    if widx == 7 { sess.elektra_release_elapsed = None; }
                    if widx == 1 { sess.machinegun_release_elapsed = None; }
                    if widx == 6 { sess.hyperblaster_release_elapsed = None; }
                    sess.recoil_kick = 1.0;
                    sess.muzzle_flash_timer = 0.06;
                    sess.last_hud_shot = Some((widx, 0.0));

                    if widx != 8 {
                        play_weapon_fire_sound(sfx, widx, None);
                    }
                    if game_options.shell_ejection && matches!(widx, 0 | 1 | 2 | 4) {
                        sess.brass_sound_timer = Some(0.32);
                    }

                    let (dir, right, up) = camera_axes(cam_yaw, cam_pitch);
                    let hand_sign = handed_right_sign(sess.weapon_hand);
                    if wdef.is_projectile {
                        sess.projectiles.push(crate::frontend::map_view::Projectile::fire_player(
                            widx, eye_pos, (dir, right, up), hand_sign,
                            sess.weapon_rules.sonic_speed, start_time.elapsed().as_secs_f32(),
                        ));
                    } else if widx == 2 {
                        // Shotgun: `w_shotgun_nlead` pellets with `w_shotgun_hspread` / `w_shotgun_vspread`.
                        let right = right.map(|v| v * hand_sign);
                        if game_options.shell_ejection {
                            map.spawn_shell_casing(eye_pos, dir, right, up, true);
                        }
                        let nlead = sess.weapon_rules.shotgun_pellets.max(1);
                        let h_amp = sess.weapon_rules.shotgun_hspread as f32 / 8192.0;
                        let v_amp = sess.weapon_rules.shotgun_vspread as f32 / 8192.0;
                        let pellet_kick = sess.weapon_rules.kicks[2];
                        let mut seed = (start_time.elapsed().as_nanos() as u32) ^ 0x9e37_79b9;
                        let max_dist = crate::frontend::map_view::hitscan_max_distance(widx, &sess.weapon_rules);
                        for _ in 0..nlead {
                            let rx = (crate::frontend::map_view::lcg_unit_f32(&mut seed) - 0.5) * 2.0 * h_amp;
                            let ry = (crate::frontend::map_view::lcg_unit_f32(&mut seed) - 0.5) * 2.0 * v_amp;
                            let raw_pdir = [
                                dir[0] + right[0] * rx + up[0] * ry,
                                dir[1] + right[1] * rx + up[1] * ry,
                                dir[2] + right[2] * rx + up[2] * ry,
                            ];
                            let plen = (raw_pdir[0] * raw_pdir[0] + raw_pdir[1] * raw_pdir[1] + raw_pdir[2] * raw_pdir[2]).sqrt().max(1e-6);
                            let pdir = [raw_pdir[0] / plen, raw_pdir[1] / plen, raw_pdir[2] / plen];
                            if let Some(res) = map.apply_hitscan_ray_weapon(eye_pos, pdir, max_dist, dmg.max(1), pellet_kick, widx, &sess.weapon_rules) {
                                let hit = res.pos;
                                let mut smoke = None;
                                let (blood, oil, hit_actor, broke_now, hit_unbroken_breakable) =
                                    (res.blood, res.oil, res.hit_actor, res.broke_now, res.hit_unbroken_breakable);
                                if broke_now {
                                    play_breakable_sound(sfx, map, hit);
                                }
                                if !blood && !oil && !hit_actor {
                                    let now_sec = start_time.elapsed().as_secs_f32();
                                    if !hit_unbroken_breakable {
                                        map.trigger_surface_flare_at_point(hit, 8.0, now_sec);
                                    }
                                    let hit_n = map.surface_normal_at_hit(eye_pos, hit, [-pdir[0], -pdir[1], -pdir[2]]);
                                    smoke = Some(map.bullet_impact(pdir, hit, hit_n, now_sec, game_options.bullet_marks, !broke_now));
                                    map.spawn_bullet_water_bubbles(eye_pos, hit, now_sec);
                                    if matches!(widx, 0 | 1 | 2 | 4) && !broke_now {
                                        sfx.play_variant_at(&["weapon/ricochet1.wav", "weapon/ricochet2.wav"], hit, 0.35);
                                    }
                                } else if (blood || oil) && !broke_now && game_options.show_blood {
                                    map.splatter_blood_nearby(hit, pdir, oil);
                                }
                                sess.impacts.push(crate::frontend::map_view::ImpactEffect {
                                    smoke_variant: smoke.map(|s| s.1),
                                    sprite: Default::default(),
                                    pos: smoke.map_or(hit, |s| s.0),
                                    beam_start: None,
                                    color: wdef.color,
                                    ttl: if blood || oil || smoke.is_some() { 1.0 } else { 0.35 },
                                    size: if blood || oil { 1.5 } else { 3.0 },
                                    blood,
                                    oil,
                                    weapon_idx: Some(widx),
                                });
                            }
                        }
                    } else {
                        let right = right.map(|v| v * hand_sign);
                        if game_options.shell_ejection && matches!(widx, 0 | 1 | 4) {
                            map.spawn_shell_casing(eye_pos, dir, right, up, false);
                        }
                        let dir = {
                            let (base_hs, base_vs) = if sess.weapon_rules.og_inaccuracy && widx == 0 {
                                (sess.weapon_rules.pistol_hspread, sess.weapon_rules.pistol_vspread)
                            } else if sess.weapon_rules.og_inaccuracy && widx == 1 {
                                (sess.weapon_rules.machinegun_hspread, sess.weapon_rules.machinegun_vspread)
                            } else if widx == 7 {
                                (100, 100)
                            } else {
                                (0, 0)
                            };
                            let (hs, vs) = crate::frontend::map_view::hitscan_tactical_spread(
                                widx,
                                base_hs,
                                base_vs,
                                sess.velocity,
                                sess.weapon_rules.max_speed,
                                &sess.weapon_rules,
                            );
                            if hs != 0 || vs != 0 {
                                let mut seed = (start_time.elapsed().as_nanos() as u32) ^ 0x9e37_79b9;
                                let rx = (crate::frontend::map_view::lcg_unit_f32(&mut seed) - 0.5) * 2.0 * (hs as f32 / 8192.0);
                                let ry = (crate::frontend::map_view::lcg_unit_f32(&mut seed) - 0.5) * 2.0 * (vs as f32 / 8192.0);
                                let raw = [
                                    dir[0] + right[0] * rx + up[0] * ry,
                                    dir[1] + right[1] * rx + up[1] * ry,
                                    dir[2] + right[2] * rx + up[2] * ry,
                                ];
                                let len = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2]).sqrt().max(1e-6);
                                [raw[0] / len, raw[1] / len, raw[2] / len]
                            } else {
                                dir
                            }
                        };
                        let max_dist = crate::frontend::map_view::hitscan_max_distance(widx, &sess.weapon_rules);
                        if let Some(res) = map.apply_hitscan_ray_weapon(eye_pos, dir, max_dist, dmg, sess.weapon_rules.kicks[widx], widx, &sess.weapon_rules) {
                            let hit = res.pos;
                            let mut smoke = None;
                            let (blood, oil, hit_actor, broke_now, hit_unbroken_breakable) =
                                (res.blood, res.oil, res.hit_actor, res.broke_now, res.hit_unbroken_breakable);
                            if broke_now {
                                play_breakable_sound(sfx, map, hit);
                            }
                        if !blood && !oil && !hit_actor {
                            let now_sec = start_time.elapsed().as_secs_f32();
                            if !hit_unbroken_breakable {
                                map.trigger_surface_flare_at_point(hit, 8.0, now_sec);
                            }
                            let hit_n = map.surface_normal_at_hit(eye_pos, hit, [-dir[0], -dir[1], -dir[2]]);
                            if matches!(widx, 0 | 1 | 2 | 4) {
                                smoke = Some(map.bullet_impact(dir, hit, hit_n, now_sec, game_options.bullet_marks, !broke_now));
                            } else if widx != 7 {
                                map.project_surface_mark(hit, hit_n, 8.0, crate::frontend::map_view::SurfaceMarkKind::Bullet, [1.0; 4]);
                            }
                            if widx != 7 {
                                map.spawn_bullet_water_bubbles(eye_pos, hit, now_sec);
                            }
                            if matches!(widx, 0 | 1 | 2 | 4) && !broke_now {
                                sfx.play_variant_at(&["weapon/ricochet1.wav", "weapon/ricochet2.wav"], hit, 0.35);
                            }
                        } else if (blood || oil) && !broke_now && game_options.show_blood {
                            map.splatter_blood_nearby(hit, dir, oil);
                        }
                        let beam_start = if matches!(widx, 1 | 7) {
                            let right = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
                            let fire_elapsed = sess.weapon_fire_animation
                                .and_then(|(weapon, elapsed)| (weapon == widx).then(|| {
                                    if weapon == 6 {
                                        sess.hyperblaster_events.as_ref()
                                            .map_or(elapsed, |events| events.pose_elapsed(elapsed, map.view_weapon_frame_time(6)))
                                    } else {
                                        elapsed
                                    }
                                }));
                            let release_elapsed = match widx {
                                1 => sess.machinegun_release_elapsed,
                                6 => sess.hyperblaster_release_elapsed,
                                7 => sess.elektra_release_elapsed,
                                _ => None,
                            };
                            Some(map.view_weapon_barrel_world_pos(
                                widx,
                                crate::frontend::map_view::CameraBasis {
                                    eye: eye_pos,
                                    fwd: dir,
                                    right,
                                    up,
                                    fov: 90.0,
                                    aspect: 4.0 / 3.0,
                                },
                                crate::frontend::map_view::ViewWeaponPose {
                                    fire_elapsed,
                                    release_elapsed,
                                    shotgun_reload: sess.ammo[2] > 0,
                                },
                            ))
                        } else {
                            None
                        };
                        if widx == 7 && let Some(start) = beam_start {
                            let hit_n = map.surface_normal_at_hit(eye_pos, hit, [-dir[0], -dir[1], -dir[2]]);
                            map.spawn_pulser_ribbon_and_mark(start, hit, hit_n, start_time.elapsed().as_secs_f32());
                        }
                        sess.impacts.push(crate::frontend::map_view::ImpactEffect {
                            smoke_variant: smoke.map(|s| s.1),
                            sprite: Default::default(),
                            pos: smoke.map_or(hit, |s| s.0),
                            beam_start: if widx == 7 { None } else { beam_start },
                            color: wdef.color,
                            ttl: if blood || oil || smoke.is_some() { 1.0 } else { 0.35 },
                            size: if blood || oil { 1.5 } else { 3.5 },
                            blood,
                            oil,
                            weapon_idx: Some(widx),
                        });
                        } else if widx == 7 {
                            let right = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
                            let fire_elapsed = sess.weapon_fire_animation
                                .and_then(|(weapon, elapsed)| (weapon == 7).then_some(elapsed));
                            let barrel = map.view_weapon_barrel_world_pos(
                                7,
                                crate::frontend::map_view::CameraBasis {
                                    eye: eye_pos,
                                    fwd: dir,
                                    right,
                                    up,
                                    fov: 90.0,
                                    aspect: 4.0 / 3.0,
                                },
                                crate::frontend::map_view::ViewWeaponPose {
                                    fire_elapsed,
                                    release_elapsed: sess.elektra_release_elapsed,
                                    shotgun_reload: sess.ammo[2] > 0,
                                },
                            );
                            let sky_end = [
                                eye_pos[0] + dir[0] * 4096.0,
                                eye_pos[1] + dir[1] * 4096.0,
                                eye_pos[2] + dir[2] * 4096.0,
                            ];
                            map.spawn_world_effect(
                                crate::frontend::map_view::WorldEffectKind::PulserRibbon,
                                barrel,
                                Some(sky_end),
                                start_time.elapsed().as_secs_f32(),
                            );
                        }
                    }
                } else if cost > 0 && sess.ammo[slot] < cost {
                    if widx == 6 {
                        sess.weapon_fire_animation = None;
                        sess.hyperblaster_events = None;
                        sess.hyperblaster_release_elapsed = Some(0.0);
                        sfx.play("weapon/hyperblaster/stop.wav");
                        if let Some(next_w) = best_available_weapon_on_empty(
                            &sess.owned_weapons, &sess.ammo, widx, &sess.weapon_rules,
                        ) {
                            request_weapon_switch(sess, next_w, map.view_weapon_frame_time(6));
                        }
                    } else {
                        trigger_empty_weapon_switch(sess, sfx, widx, map.view_weapon_frame_time(widx));
                    }
                    break;
                }
            }
            if !matches!(sess.weapon_switch, Some(WeaponSwitchState::Holster { .. }))
                && attack && sess.active_weapon == 6 && sess.weapon_fire_animation.is_none()
                && sess.ammo[6] < crate::frontend::map_view::WEAPONS[6].ammo_per_shot && sess.fire_cooldown <= 0.0
                && hyperblaster_shots == 0 {
                trigger_empty_weapon_switch(sess, sfx, 6, map.view_weapon_frame_time(6));
            }

            let now_sec = start_time.elapsed().as_secs_f32();

    (alive_before_player_fire, now_sec)
}
