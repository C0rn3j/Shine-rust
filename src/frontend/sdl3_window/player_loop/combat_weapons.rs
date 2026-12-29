use crate::engine::sim::{CommandButtons, GameplayEvent, PlayerCommand, WeaponAnimCueKind};
use crate::frontend::map_view::{
    camera_axes, hitscan_max_distance, hitscan_tactical_spread, lcg_unit_f32, LoadedMap,
    Projectile, PLAYER_EYE_HEIGHT, WEAPONS,
};

use super::super::session::*;
use super::{trigger_empty_weapon_switch, GameplayStepConfig};

#[allow(clippy::too_many_arguments)]
pub(super) fn step_combat_and_player_fire(
    map: &mut LoadedMap,
    sess: &mut ActiveGameSession,
    cmd: &PlayerCommand,
    dt: f32,
    cfg: GameplayStepConfig,
    events: &mut Vec<GameplayEvent>,
) -> Vec<bool> {
    let cam_yaw = cmd.aim_yaw_deg;
    let cam_pitch = cmd.aim_pitch_deg;
    let yaw_rad = cam_yaw.to_radians();

    // Weapon cooldowns, firing, projectiles, and impact events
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

    if sess.weapon_switch.is_some()
        && sess.advance_weapon_switch(dt, map.view_weapon_frame_time(sess.active_weapon))
    {
        events.push(GameplayEvent::WeaponSwitched { weapon_idx: sess.active_weapon });
    }
    if let Some(target) = sess.pending_weapon_switch {
        let ft = map.view_weapon_frame_time(sess.active_weapon);
        if !is_weapon_busy(sess, ft) {
            sess.pending_weapon_switch = None;
            if request_weapon_switch(sess, target, ft) {
                events.push(GameplayEvent::WeaponSwitchStarted { target });
            }
        }
    }

    let attack = cmd.is_active(CommandButtons::ATTACK) && sess.health > 0 && !sess.respawn_input_locked;
    advance_elektra_release(
        &mut sess.weapon_fire_animation,
        &mut sess.elektra_release_elapsed,
        sess.active_weapon,
        attack,
        sess.ammo[7],
        dt,
        map.view_weapon_frame_time(7),
    );
    advance_machinegun_release(
        &mut sess.weapon_fire_animation,
        &mut sess.machinegun_release_elapsed,
        sess.active_weapon,
        attack,
        sess.ammo[1],
        dt,
        map.view_weapon_frame_time(1),
    );
    if advance_hyperblaster_release(
        &mut sess.weapon_fire_animation,
        &mut sess.hyperblaster_release_elapsed,
        sess.active_weapon,
        attack,
        sess.ammo[6],
        dt,
        map.view_weapon_frame_time(6),
    ) {
        events.push(GameplayEvent::WeaponAnimCue {
            weapon_idx: 6,
            cue: WeaponAnimCueKind::HyperblasterStop,
        });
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
        if *weapon == 2
            && sess.active_weapon == 2
            && sess.ammo[2] > 0
            && shotgun_reload_event_crossed(previous, *elapsed, ft)
        {
            events.push(GameplayEvent::WeaponAnimCue {
                weapon_idx: 2,
                cue: WeaponAnimCueKind::ShotgunReload,
            });
        }
        if *weapon == 3
            && sess.active_weapon == 3
            && sess.ammo[3] > 0
            && grenade_reload_event_crossed(previous, *elapsed, ft)
        {
            events.push(GameplayEvent::WeaponAnimCue {
                weapon_idx: 3,
                cue: WeaponAnimCueKind::GrenadeReload,
            });
        }
        if *weapon == 8 && sess.active_weapon == 8 {
            let (_, fly_event_t, _) = crate::frontend::map_view::sonic_cycle_times(ft);
            if previous < fly_event_t && *elapsed >= fly_event_t {
                events.push(GameplayEvent::WeaponAnimCue {
                    weapon_idx: 8,
                    cue: WeaponAnimCueKind::SonicFly,
                });
            }
        }
        if *weapon == sess.active_weapon {
            let fire_event_t = single_shot_time(*weapon, ft);
            if let Some(ev_t) = fire_event_t && previous < ev_t && *elapsed >= ev_t {
                single_shot_events = 1;
            }
        }
    }

    let eye_pos = [
        sess.feet_pos[0],
        sess.feet_pos[1],
        sess.feet_pos[2] + PLAYER_EYE_HEIGHT,
    ];
    // OG ThinkWeapon* sets WEAPON_STATE_READY + flags 0x802 immediately on Draw,
    // so Draw animations are interruptible on the first tick; only Holster blocks firing.
    let start_attack = sess.can_start_attack(attack, map.view_weapon_frame_time(sess.active_weapon));
    if start_attack && sess.active_weapon == 6 && sess.ammo[6] >= WEAPONS[6].ammo_per_shot {
        sess.weapon_switch = None;
        sess.weapon_fire_animation = Some((6, 0.0));
        sess.hyperblaster_events = Some(HyperblasterEvents::default());
        sess.hyperblaster_release_elapsed = None;
        events.push(GameplayEvent::WeaponAnimCue {
            weapon_idx: 6,
            cue: WeaponAnimCueKind::HyperblasterStart,
        });
    }
    if start_attack && sess.active_weapon == 1 {
        if sess.ammo[1] >= WEAPONS[1].ammo_per_shot {
            sess.weapon_switch = None;
            sess.weapon_fire_animation = Some((1, 0.0));
            sess.machinegun_events = Some(MachinegunEvents::default());
            sess.machinegun_release_elapsed = None;
        } else {
            trigger_empty_weapon_switch(sess, 1, map.view_weapon_frame_time(1), events);
        }
    }
    if start_attack && sess.active_weapon == 7 {
        if sess.ammo[7] >= WEAPONS[7].ammo_per_shot {
            let ft = map.view_weapon_frame_time(7);
            sess.weapon_switch = None;
            sess.weapon_fire_animation = Some((7, 0.0));
            sess.elektra_events = Some(ElektraEvents::new(ft));
            sess.elektra_release_elapsed = None;
        } else {
            trigger_empty_weapon_switch(sess, 7, map.view_weapon_frame_time(7), events);
        }
    }
    if start_attack && !matches!(sess.active_weapon, 1 | 6 | 7) {
        let widx = sess.active_weapon.min(WEAPONS.len() - 1);
        let wdef = WEAPONS[widx];
        let slot = weapon_ammo_slot(widx);
        let cost = weapon_ammo_cost(widx, &sess.weapon_rules);
        let ft = map.view_weapon_frame_time(widx);
        if cost == 0 || sess.ammo[slot] >= cost {
            sess.weapon_switch = None;
            sess.weapon_fire_animation = Some((widx, 0.0));
            sess.fire_cooldown = match widx {
                2 => {
                    if sess.ammo[slot] > cost {
                        crate::frontend::map_view::shotgun_cycle_times(ft).1
                    } else {
                        crate::frontend::map_view::shotgun_cycle_times(ft).0
                    }
                }
                3 => crate::frontend::map_view::grenade_cycle_times(ft).1,
                4 => crate::frontend::map_view::rifle_cycle_times_with_delay(
                    ft,
                    sess.weapon_rules.rifle_delay,
                )
                .2,
                5 => 20.0 * ft, // frame 40 ready-again event
                8 => crate::frontend::map_view::sonic_cycle_times(ft).2, // 79 * ft
                _ => wdef.fire_interval,
            };
            if widx == 8 {
                events.push(GameplayEvent::WeaponAnimCue {
                    weapon_idx: 8,
                    cue: WeaponAnimCueKind::SonicPreshot,
                });
            }
        } else {
            trigger_empty_weapon_switch(sess, widx, ft, events);
        }
    }

    let hyperblaster_shots = if sess.active_weapon == 6 {
        match (sess.weapon_fire_animation, &mut sess.hyperblaster_events) {
            (Some((6, elapsed)), Some(ev)) => ev.advance(elapsed, map.view_weapon_frame_time(6)),
            _ => 0,
        }
    } else {
        0
    };
    let machinegun_shots = if sess.active_weapon == 1 {
        match (sess.weapon_fire_animation, &mut sess.machinegun_events) {
            (Some((1, elapsed)), Some(ev)) => ev.advance(elapsed, map.view_weapon_frame_time(1)),
            _ => 0,
        }
    } else {
        0
    };
    let elektra_shots = if sess.active_weapon == 7 {
        match (sess.weapon_fire_animation, &mut sess.elektra_events) {
            (Some((7, elapsed)), Some(ev)) => ev.advance(elapsed, map.view_weapon_frame_time(7)),
            _ => 0,
        }
    } else {
        0
    };
    let shot_attempts = match sess.active_weapon {
        1 => machinegun_shots,
        6 => hyperblaster_shots,
        7 => elektra_shots,
        _ => single_shot_events,
    };

    for _ in 0..shot_attempts {
        let widx = sess.active_weapon.min(WEAPONS.len() - 1);
        let wdef = WEAPONS[widx];
        let slot = weapon_ammo_slot(widx);
        let cost = weapon_ammo_cost(widx, &sess.weapon_rules);
        let base_dmg = sess.weapon_rules.damages[widx];
        let dmg = if sess.boomer_timer > 0.0 { base_dmg * 4 } else { base_dmg };
        if cost == 0 || sess.ammo[slot] >= cost {
            if cost > 0 {
                sess.ammo[slot] -= cost;
            }
            if widx == 7 {
                sess.elektra_release_elapsed = None;
            }
            if widx == 1 {
                sess.machinegun_release_elapsed = None;
            }
            if widx == 6 {
                sess.hyperblaster_release_elapsed = None;
            }

            let (dir, right, up) = camera_axes(cam_yaw, cam_pitch);
            let hand_sign = handed_right_sign(sess.weapon_hand);
            events.push(GameplayEvent::WeaponFired {
                weapon_idx: widx,
                origin: eye_pos,
                dir,
                right,
                up,
                hand_sign,
                is_projectile: wdef.is_projectile,
            });

            if wdef.is_projectile {
                sess.projectiles.push(Projectile::fire_player(
                    widx,
                    eye_pos,
                    (dir, right, up),
                    hand_sign,
                    sess.weapon_rules.sonic_speed,
                    cfg.sim_time_sec,
                ));
            } else if widx == 2 {
                // Shotgun: `w_shotgun_nlead` pellets with `w_shotgun_hspread` / `w_shotgun_vspread`.
                let right = right.map(|v| v * hand_sign);
                let nlead = sess.weapon_rules.shotgun_pellets.max(1);
                let h_amp = sess.weapon_rules.shotgun_hspread as f32 / 8192.0;
                let v_amp = sess.weapon_rules.shotgun_vspread as f32 / 8192.0;
                let pellet_kick = sess.weapon_rules.kicks[2];
                let max_dist = hitscan_max_distance(widx, &sess.weapon_rules);
                for _ in 0..nlead {
                    let rx = (lcg_unit_f32(&mut sess.spread_rng) - 0.5) * 2.0 * h_amp;
                    let ry = (lcg_unit_f32(&mut sess.spread_rng) - 0.5) * 2.0 * v_amp;
                    let raw_pdir = [
                        dir[0] + right[0] * rx + up[0] * ry,
                        dir[1] + right[1] * rx + up[1] * ry,
                        dir[2] + right[2] * rx + up[2] * ry,
                    ];
                    let plen = (raw_pdir[0] * raw_pdir[0]
                        + raw_pdir[1] * raw_pdir[1]
                        + raw_pdir[2] * raw_pdir[2])
                        .sqrt()
                        .max(1e-6);
                    let pdir = [raw_pdir[0] / plen, raw_pdir[1] / plen, raw_pdir[2] / plen];
                    if let Some(res) = map.apply_hitscan_ray_weapon(
                        eye_pos,
                        pdir,
                        max_dist,
                        dmg.max(1),
                        pellet_kick,
                        widx,
                        &sess.weapon_rules,
                    ) {
                        let break_sound = if res.broke_now {
                            map.take_last_break_sound()
                        } else {
                            None
                        };
                        let hit_normal = if !res.blood && !res.oil && !res.hit_actor {
                            map.surface_normal_at_hit(eye_pos, res.pos, [-pdir[0], -pdir[1], -pdir[2]])
                        } else {
                            [-pdir[0], -pdir[1], -pdir[2]]
                        };
                        events.push(GameplayEvent::HitscanHit {
                            weapon_idx: widx,
                            eye: eye_pos,
                            dir: pdir,
                            hit_pos: res.pos,
                            hit_normal,
                            color: wdef.color,
                            blood: res.blood,
                            oil: res.oil,
                            hit_actor: res.hit_actor,
                            broke_now: res.broke_now,
                            hit_unbroken_breakable: res.hit_unbroken_breakable,
                            break_sound,
                            beam_start: None,
                        });
                    }
                }
            } else {
                let right = right.map(|v| v * hand_sign);
                let dir = {
                    let (base_hs, base_vs) = if sess.weapon_rules.og_inaccuracy && widx == 0 {
                        (sess.weapon_rules.pistol_hspread, sess.weapon_rules.pistol_vspread)
                    } else if sess.weapon_rules.og_inaccuracy && widx == 1 {
                        (
                            sess.weapon_rules.machinegun_hspread,
                            sess.weapon_rules.machinegun_vspread,
                        )
                    } else if widx == 7 {
                        (100, 100)
                    } else {
                        (0, 0)
                    };
                    let (hs, vs) = hitscan_tactical_spread(
                        widx,
                        base_hs,
                        base_vs,
                        sess.velocity,
                        sess.weapon_rules.max_speed,
                        &sess.weapon_rules,
                    );
                    if hs != 0 || vs != 0 {
                        let rx =
                            (lcg_unit_f32(&mut sess.spread_rng) - 0.5) * 2.0 * (hs as f32 / 8192.0);
                        let ry =
                            (lcg_unit_f32(&mut sess.spread_rng) - 0.5) * 2.0 * (vs as f32 / 8192.0);
                        let raw = [
                            dir[0] + right[0] * rx + up[0] * ry,
                            dir[1] + right[1] * rx + up[1] * ry,
                            dir[2] + right[2] * rx + up[2] * ry,
                        ];
                        let len = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2])
                            .sqrt()
                            .max(1e-6);
                        [raw[0] / len, raw[1] / len, raw[2] / len]
                    } else {
                        dir
                    }
                };
                let max_dist = hitscan_max_distance(widx, &sess.weapon_rules);
                if let Some(res) = map.apply_hitscan_ray_weapon(
                    eye_pos,
                    dir,
                    max_dist,
                    dmg,
                    sess.weapon_rules.kicks[widx],
                    widx,
                    &sess.weapon_rules,
                ) {
                    let break_sound = if res.broke_now {
                        map.take_last_break_sound()
                    } else {
                        None
                    };
                    let hit_normal = if !res.blood && !res.oil && !res.hit_actor || widx == 7 {
                        map.surface_normal_at_hit(eye_pos, res.pos, [-dir[0], -dir[1], -dir[2]])
                    } else {
                        [-dir[0], -dir[1], -dir[2]]
                    };
                    let beam_start = if matches!(widx, 1 | 7) {
                        let basis_right = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
                        let fire_elapsed = sess.weapon_fire_animation.and_then(|(weapon, elapsed)| {
                            (weapon == widx).then(|| {
                                if weapon == 6 {
                                    sess.hyperblaster_events.as_ref().map_or(elapsed, |ev| {
                                        ev.pose_elapsed(elapsed, map.view_weapon_frame_time(6))
                                    })
                                } else {
                                    elapsed
                                }
                            })
                        });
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
                                right: basis_right,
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
                    events.push(GameplayEvent::HitscanHit {
                        weapon_idx: widx,
                        eye: eye_pos,
                        dir,
                        hit_pos: res.pos,
                        hit_normal,
                        color: wdef.color,
                        blood: res.blood,
                        oil: res.oil,
                        hit_actor: res.hit_actor,
                        broke_now: res.broke_now,
                        hit_unbroken_breakable: res.hit_unbroken_breakable,
                        break_sound,
                        beam_start,
                    });
                } else if widx == 7 {
                    let basis_right = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
                    let fire_elapsed = sess
                        .weapon_fire_animation
                        .and_then(|(weapon, elapsed)| (weapon == 7).then_some(elapsed));
                    let barrel = map.view_weapon_barrel_world_pos(
                        7,
                        crate::frontend::map_view::CameraBasis {
                            eye: eye_pos,
                            fwd: dir,
                            right: basis_right,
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
                    events.push(GameplayEvent::PulserSkyBeam { barrel, sky_end });
                }
            }
        } else if cost > 0 && sess.ammo[slot] < cost {
            if widx == 6 {
                sess.weapon_fire_animation = None;
                sess.hyperblaster_events = None;
                sess.hyperblaster_release_elapsed = Some(0.0);
                events.push(GameplayEvent::WeaponAnimCue {
                    weapon_idx: 6,
                    cue: WeaponAnimCueKind::HyperblasterStop,
                });
                if let Some(next_w) = best_available_weapon_on_empty(
                    &sess.owned_weapons,
                    &sess.ammo,
                    widx,
                    &sess.weapon_rules,
                ) {
                    if request_weapon_switch(sess, next_w, map.view_weapon_frame_time(6)) {
                        events.push(GameplayEvent::WeaponSwitchStarted { target: next_w });
                    }
                }
            } else {
                trigger_empty_weapon_switch(sess, widx, map.view_weapon_frame_time(widx), events);
            }
            break;
        }
    }
    if !matches!(sess.weapon_switch, Some(WeaponSwitchState::Holster { .. }))
        && attack
        && sess.active_weapon == 6
        && sess.weapon_fire_animation.is_none()
        && sess.ammo[6] < WEAPONS[6].ammo_per_shot
        && sess.fire_cooldown <= 0.0
        && hyperblaster_shots == 0
    {
        trigger_empty_weapon_switch(sess, 6, map.view_weapon_frame_time(6), events);
    }

    alive_before_player_fire
}
