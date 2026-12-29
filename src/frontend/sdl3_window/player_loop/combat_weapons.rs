use crate::engine::sim::{ActorId, CommandButtons, GameplayEvent, PlayerCommand, PlayerId, WeaponAnimCueKind};
use crate::frontend::map_view::{
    camera_axes, hitscan_max_distance, hitscan_tactical_spread, lcg_unit_f32, LoadedMap,
    Projectile, PLAYER_EYE_HEIGHT, WEAPONS,
};

use super::super::session::*;
use super::{trigger_empty_weapon_switch, GameplayStepConfig};

#[allow(clippy::too_many_arguments)]
pub(super) fn step_combat_and_player_fire(
    map: &mut LoadedMap,
    match_state: &mut MatchState,
    player_id: PlayerId,
    cmd: &PlayerCommand,
    dt: f32,
    cfg: GameplayStepConfig,
    events: &mut Vec<GameplayEvent>,
) -> Vec<bool> {
    let cam_yaw = cmd.aim_yaw_deg;
    let cam_pitch = cmd.aim_pitch_deg;
    let yaw_rad = cam_yaw.to_radians();

    let alive_before_player_fire: Vec<bool> = map.bots.iter().map(|bot| bot.health > 0).collect();
    let rules = match_state.weapon_rules.clone();
    let mut new_projectiles: Vec<Projectile> = Vec::new();
    let rng = &mut match_state.gameplay_rng;
    let entity_ids = &mut match_state.entity_ids;
    let p = match_state.players.get_mut(player_id).unwrap();

    p.fire_cooldown = (p.fire_cooldown - dt).max(0.0);
    p.boomer_timer = (p.boomer_timer - dt).max(0.0);
    p.fatality_timer = (p.fatality_timer - dt).max(0.0);
    if p.protector_timer > 0.0 {
        p.protector_timer = (p.protector_timer - dt).max(0.0);
        p.protector_regen_timer += dt;
        if p.protector_regen_timer >= 1.0 && p.health > 1 {
            p.protector_regen_timer -= 1.0;
            p.health = (p.health + 5).min(200);
            p.armor = (p.armor + 5).min(200);
        }
    }

    if p.weapon_switch.is_some()
        && p.advance_weapon_switch(dt, map.view_weapon_frame_time(p.active_weapon))
    {
        events.push(GameplayEvent::WeaponSwitched {
            player_id,
            weapon_idx: p.active_weapon,
        });
    }
    if let Some(target) = p.pending_weapon_switch {
        let ft = map.view_weapon_frame_time(p.active_weapon);
        if !is_weapon_busy(p, ft) {
            p.pending_weapon_switch = None;
            if request_weapon_switch(p, target, ft) {
                events.push(GameplayEvent::WeaponSwitchStarted { player_id, target });
            }
        }
    }

    let attack = cmd.is_active(CommandButtons::ATTACK) && p.health > 0 && !p.respawn_input_locked;
    advance_elektra_release(
        &mut p.weapon_fire_animation,
        &mut p.elektra_release_elapsed,
        p.active_weapon,
        attack,
        p.ammo[7],
        dt,
        map.view_weapon_frame_time(7),
    );
    advance_machinegun_release(
        &mut p.weapon_fire_animation,
        &mut p.machinegun_release_elapsed,
        p.active_weapon,
        attack,
        p.ammo[1],
        dt,
        map.view_weapon_frame_time(1),
    );
    if advance_hyperblaster_release(
        &mut p.weapon_fire_animation,
        &mut p.hyperblaster_release_elapsed,
        p.active_weapon,
        attack,
        p.ammo[6],
        dt,
        map.view_weapon_frame_time(6),
    ) {
        events.push(GameplayEvent::WeaponAnimCue {
            player_id,
            weapon_idx: 6,
            cue: WeaponAnimCueKind::HyperblasterStop,
        });
    }
    if !p.weapon_fire_animation.is_some_and(|(weapon, _)| weapon == 6) {
        p.hyperblaster_events = None;
    }
    if !p.weapon_fire_animation.is_some_and(|(weapon, _)| weapon == 1) {
        p.machinegun_events = None;
    }
    if !p.weapon_fire_animation.is_some_and(|(weapon, _)| weapon == 7) {
        p.elektra_events = None;
    }

    let mut single_shot_events = 0usize;
    if let Some((weapon, elapsed)) = &mut p.weapon_fire_animation {
        let previous = *elapsed;
        *elapsed += dt;
        let ft = map.view_weapon_frame_time(*weapon);
        if *weapon == 2
            && p.active_weapon == 2
            && p.ammo[2] > 0
            && shotgun_reload_event_crossed(previous, *elapsed, ft)
        {
            events.push(GameplayEvent::WeaponAnimCue {
                player_id,
                weapon_idx: 2,
                cue: WeaponAnimCueKind::ShotgunReload,
            });
        }
        if *weapon == 3
            && p.active_weapon == 3
            && p.ammo[3] > 0
            && grenade_reload_event_crossed(previous, *elapsed, ft)
        {
            events.push(GameplayEvent::WeaponAnimCue {
                player_id,
                weapon_idx: 3,
                cue: WeaponAnimCueKind::GrenadeReload,
            });
        }
        if *weapon == 8 && p.active_weapon == 8 {
            let (_, fly_event_t, _) = crate::frontend::map_view::sonic_cycle_times(ft);
            if previous < fly_event_t && *elapsed >= fly_event_t {
                events.push(GameplayEvent::WeaponAnimCue {
                    player_id,
                    weapon_idx: 8,
                    cue: WeaponAnimCueKind::SonicFly,
                });
            }
        }
        if *weapon == p.active_weapon {
            let fire_event_t = single_shot_time(*weapon, ft);
            if let Some(ev_t) = fire_event_t && previous < ev_t && *elapsed >= ev_t {
                single_shot_events = 1;
            }
        }
    }

    let eye_pos = [
        p.feet_pos[0],
        p.feet_pos[1],
        p.feet_pos[2] + PLAYER_EYE_HEIGHT,
    ];
    let start_attack = p.can_start_attack(attack, map.view_weapon_frame_time(p.active_weapon));
    if start_attack && p.active_weapon == 6 && p.ammo[6] >= WEAPONS[6].ammo_per_shot {
        p.weapon_switch = None;
        p.weapon_fire_animation = Some((6, 0.0));
        p.hyperblaster_events = Some(HyperblasterEvents::default());
        p.hyperblaster_release_elapsed = None;
        events.push(GameplayEvent::WeaponAnimCue {
            player_id,
            weapon_idx: 6,
            cue: WeaponAnimCueKind::HyperblasterStart,
        });
    }
    if start_attack && p.active_weapon == 1 {
        if p.ammo[1] >= WEAPONS[1].ammo_per_shot {
            p.weapon_switch = None;
            p.weapon_fire_animation = Some((1, 0.0));
            p.machinegun_events = Some(MachinegunEvents::default());
            p.machinegun_release_elapsed = None;
        } else {
            trigger_empty_weapon_switch(
                player_id,
                p,
                &rules,
                1,
                map.view_weapon_frame_time(1),
                events,
            );
        }
    }
    if start_attack && p.active_weapon == 7 {
        if p.ammo[7] >= WEAPONS[7].ammo_per_shot {
            let ft = map.view_weapon_frame_time(7);
            p.weapon_switch = None;
            p.weapon_fire_animation = Some((7, 0.0));
            p.elektra_events = Some(ElektraEvents::new(ft));
            p.elektra_release_elapsed = None;
        } else {
            trigger_empty_weapon_switch(
                player_id,
                p,
                &rules,
                7,
                map.view_weapon_frame_time(7),
                events,
            );
        }
    }
    if start_attack && !matches!(p.active_weapon, 1 | 6 | 7) {
        let widx = p.active_weapon.min(WEAPONS.len() - 1);
        let wdef = WEAPONS[widx];
        let slot = weapon_ammo_slot(widx);
        let cost = weapon_ammo_cost(widx, &rules);
        let ft = map.view_weapon_frame_time(widx);
        if cost == 0 || p.ammo[slot] >= cost {
            p.weapon_switch = None;
            p.weapon_fire_animation = Some((widx, 0.0));
            p.fire_cooldown = match widx {
                2 => {
                    if p.ammo[slot] > cost {
                        crate::frontend::map_view::shotgun_cycle_times(ft).1
                    } else {
                        crate::frontend::map_view::shotgun_cycle_times(ft).0
                    }
                }
                3 => crate::frontend::map_view::grenade_cycle_times(ft).1,
                4 => crate::frontend::map_view::rifle_cycle_times_with_delay(ft, rules.rifle_delay).2,
                5 => 20.0 * ft,
                8 => crate::frontend::map_view::sonic_cycle_times(ft).2,
                _ => wdef.fire_interval,
            };
            if widx == 8 {
                events.push(GameplayEvent::WeaponAnimCue {
                    player_id,
                    weapon_idx: 8,
                    cue: WeaponAnimCueKind::SonicPreshot,
                });
            }
        } else {
            trigger_empty_weapon_switch(player_id, p, &rules, widx, ft, events);
        }
    }

    let hyperblaster_shots = if p.active_weapon == 6 {
        match (p.weapon_fire_animation, &mut p.hyperblaster_events) {
            (Some((6, elapsed)), Some(ev)) => ev.advance(elapsed, map.view_weapon_frame_time(6)),
            _ => 0,
        }
    } else {
        0
    };
    let machinegun_shots = if p.active_weapon == 1 {
        match (p.weapon_fire_animation, &mut p.machinegun_events) {
            (Some((1, elapsed)), Some(ev)) => ev.advance(elapsed, map.view_weapon_frame_time(1)),
            _ => 0,
        }
    } else {
        0
    };
    let elektra_shots = if p.active_weapon == 7 {
        match (p.weapon_fire_animation, &mut p.elektra_events) {
            (Some((7, elapsed)), Some(ev)) => ev.advance(elapsed, map.view_weapon_frame_time(7)),
            _ => 0,
        }
    } else {
        0
    };
    let shot_attempts = match p.active_weapon {
        1 => machinegun_shots,
        6 => hyperblaster_shots,
        7 => elektra_shots,
        _ => single_shot_events,
    };

    for _ in 0..shot_attempts {
        let widx = p.active_weapon.min(WEAPONS.len() - 1);
        let wdef = WEAPONS[widx];
        let slot = weapon_ammo_slot(widx);
        let cost = weapon_ammo_cost(widx, &rules);
        let base_dmg = rules.damages[widx];
        let dmg = if p.boomer_timer > 0.0 { base_dmg * 4 } else { base_dmg };
        if cost == 0 || p.ammo[slot] >= cost {
            if cost > 0 {
                p.ammo[slot] -= cost;
            }
            if widx == 7 {
                p.elektra_release_elapsed = None;
            }
            if widx == 1 {
                p.machinegun_release_elapsed = None;
            }
            if widx == 6 {
                p.hyperblaster_release_elapsed = None;
            }

            let (dir, right, up) = camera_axes(cam_yaw, cam_pitch);
            let hand_sign = handed_right_sign(p.weapon_hand);
            events.push(GameplayEvent::WeaponFired {
                player_id,
                weapon_idx: widx,
                origin: eye_pos,
                dir,
                right,
                up,
                hand_sign,
                is_projectile: wdef.is_projectile,
            });

            if wdef.is_projectile {
                let mut proj = Projectile::fire_player(
                    widx,
                    eye_pos,
                    (dir, right, up),
                    hand_sign,
                    rules.sonic_speed,
                    cfg.sim_time_sec,
                );
                proj.id = entity_ids.allocate();
                proj.owner_actor = Some(ActorId::Player(player_id));
                new_projectiles.push(proj);
            } else if widx == 2 {
                let right = right.map(|v| v * hand_sign);
                let nlead = rules.shotgun_pellets.max(1);
                let h_amp = rules.shotgun_hspread as f32 / 8192.0;
                let v_amp = rules.shotgun_vspread as f32 / 8192.0;
                let pellet_kick = rules.kicks[2];
                let max_dist = hitscan_max_distance(widx, &rules);
                for _ in 0..nlead {
                    let rx = (lcg_unit_f32(rng.state_mut()) - 0.5) * 2.0 * h_amp;
                    let ry = (lcg_unit_f32(rng.state_mut()) - 0.5) * 2.0 * v_amp;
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
                        &rules,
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
                            shooter: player_id,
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
                    let (base_hs, base_vs) = if rules.og_inaccuracy && widx == 0 {
                        (rules.pistol_hspread, rules.pistol_vspread)
                    } else if rules.og_inaccuracy && widx == 1 {
                        (rules.machinegun_hspread, rules.machinegun_vspread)
                    } else if widx == 7 {
                        (100, 100)
                    } else {
                        (0, 0)
                    };
                    let (hs, vs) = hitscan_tactical_spread(
                        widx,
                        base_hs,
                        base_vs,
                        p.velocity,
                        rules.max_speed,
                        &rules,
                    );
                    if hs != 0 || vs != 0 {
                        let rx = (lcg_unit_f32(rng.state_mut()) - 0.5) * 2.0 * (hs as f32 / 8192.0);
                        let ry = (lcg_unit_f32(rng.state_mut()) - 0.5) * 2.0 * (vs as f32 / 8192.0);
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
                let max_dist = hitscan_max_distance(widx, &rules);
                if let Some(res) = map.apply_hitscan_ray_weapon(
                    eye_pos,
                    dir,
                    max_dist,
                    dmg,
                    rules.kicks[widx],
                    widx,
                    &rules,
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
                        let fire_elapsed = p.weapon_fire_animation.and_then(|(weapon, elapsed)| {
                            (weapon == widx).then(|| {
                                if weapon == 6 {
                                    p.hyperblaster_events.as_ref().map_or(elapsed, |ev| {
                                        ev.pose_elapsed(elapsed, map.view_weapon_frame_time(6))
                                    })
                                } else {
                                    elapsed
                                }
                            })
                        });
                        let release_elapsed = match widx {
                            1 => p.machinegun_release_elapsed,
                            6 => p.hyperblaster_release_elapsed,
                            7 => p.elektra_release_elapsed,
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
                                shotgun_reload: p.ammo[2] > 0,
                            },
                        ))
                    } else {
                        None
                    };
                    events.push(GameplayEvent::HitscanHit {
                        shooter: player_id,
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
                    let fire_elapsed = p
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
                            release_elapsed: p.elektra_release_elapsed,
                            shotgun_reload: p.ammo[2] > 0,
                        },
                    );
                    let sky_end = [
                        eye_pos[0] + dir[0] * 4096.0,
                        eye_pos[1] + dir[1] * 4096.0,
                        eye_pos[2] + dir[2] * 4096.0,
                    ];
                    events.push(GameplayEvent::PulserSkyBeam {
                        shooter: player_id,
                        barrel,
                        sky_end,
                    });
                }
            }
        } else if cost > 0 && p.ammo[slot] < cost {
            if widx == 6 {
                p.weapon_fire_animation = None;
                p.hyperblaster_events = None;
                p.hyperblaster_release_elapsed = Some(0.0);
                events.push(GameplayEvent::WeaponAnimCue {
                    player_id,
                    weapon_idx: 6,
                    cue: WeaponAnimCueKind::HyperblasterStop,
                });
                if let Some(next_w) =
                    best_available_weapon_on_empty(&p.owned_weapons, &p.ammo, widx, &rules)
                {
                    if request_weapon_switch(p, next_w, map.view_weapon_frame_time(6)) {
                        events.push(GameplayEvent::WeaponSwitchStarted {
                            player_id,
                            target: next_w,
                        });
                    }
                }
            } else {
                trigger_empty_weapon_switch(
                    player_id,
                    p,
                    &rules,
                    widx,
                    map.view_weapon_frame_time(widx),
                    events,
                );
            }
            break;
        }
    }
    if !matches!(p.weapon_switch, Some(WeaponSwitchState::Holster { .. }))
        && attack
        && p.active_weapon == 6
        && p.weapon_fire_animation.is_none()
        && p.ammo[6] < WEAPONS[6].ammo_per_shot
        && p.fire_cooldown <= 0.0
        && hyperblaster_shots == 0
    {
        trigger_empty_weapon_switch(
            player_id,
            p,
            &rules,
            6,
            map.view_weapon_frame_time(6),
            events,
        );
    }

    match_state.projectiles.extend(new_projectiles);
    alive_before_player_fire
}
