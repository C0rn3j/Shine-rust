use crate::engine::sim::{GameplayEvent, PickupEventKind, PlayerCommand};
use crate::frontend::map_view::{BotStepResult, LoadedMap, PickupKind, PowerupKind, PLAYER_EYE_HEIGHT};

use super::super::session::*;
use super::{begin_player_death, GameplayStepConfig};

fn mod_key_for_bot_weapon(weapon_idx: usize) -> &'static str {
    match weapon_idx {
        1 => "MOD3",
        2 => "MOD4",
        3 => "MOD6",
        4 => "MOD5",
        5 => "MOD8",
        6 => "MOD9",
        7 => "MOD11",
        8 => "MOD10",
        _ => "MOD2",
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn process_bot_attacks_and_pickups(
    map: &mut LoadedMap,
    sess: &mut ActiveGameSession,
    bot_attacks: BotStepResult,
    cmd: &PlayerCommand,
    dt: f32,
    cfg: GameplayStepConfig,
    events: &mut Vec<GameplayEvent>,
) {
    let cam_yaw = cmd.aim_yaw_deg;
    let cam_pitch = cmd.aim_pitch_deg;

    let surface_sounds = bot_attacks.surface_sounds;
    sess.projectiles.extend(bot_attacks.projectiles);
    for ((origin, weapon_idx), yaw_deg) in bot_attacks.shots.into_iter().zip(bot_attacks.shot_yaws) {
        events.push(GameplayEvent::BotFired { origin, weapon_idx, yaw_deg });
    }
    for pos in bot_attacks.spawns {
        events.push(GameplayEvent::BotSpawned { pos });
    }
    for target in bot_attacks.bot_env_deaths {
        let victim_name = map.bots[target]
            .roster
            .option(b"n")
            .unwrap_or(&map.bots[target].roster.logic)
            .to_vec();
        events.push(GameplayEvent::BotEnvDeath { victim_name });
    }
    for (attacker, target, weapon_idx) in bot_attacks.bot_kills {
        let attacker_name = map.bots[attacker]
            .roster
            .option(b"n")
            .unwrap_or(&map.bots[attacker].roster.logic)
            .to_vec();
        let victim_name = map.bots[target]
            .roster
            .option(b"n")
            .unwrap_or(&map.bots[target].roster.logic)
            .to_vec();
        events.push(GameplayEvent::BotKilled {
            attacker_name,
            victim_name,
            weapon_idx,
            self_kill: false,
        });
    }
    for (hit_idx, (attacker, bot_damage)) in bot_attacks.player_damage.into_iter().enumerate() {
        if sess.god || sess.health <= 0 {
            break;
        }
        let exact_hit = bot_attacks.player_damage_hits.get(hit_idx).copied();
        let is_robot = crate::frontend::map_view::is_robotic_player_model(&sess.player_model);
        let dir_from_bot = [
            sess.feet_pos[0] - map.bots[attacker].feet[0],
            sess.feet_pos[1] - map.bots[attacker].feet[1],
            sess.feet_pos[2] - map.bots[attacker].feet[2],
        ];
        let dlen = (dir_from_bot[0] * dir_from_bot[0] + dir_from_bot[1] * dir_from_bot[1])
            .sqrt()
            .max(1e-4);
        let yaw_rad = cam_yaw.to_radians();
        let fwd_x = -yaw_rad.sin();
        let fwd_y = yaw_rad.cos();
        let rgt_x = yaw_rad.cos();
        let rgt_y = yaw_rad.sin();
        let nx = -dir_from_bot[0] / dlen;
        let ny = -dir_from_bot[1] / dlen;
        let fwd_dot = (nx * fwd_x + ny * fwd_y).max(0.1);
        let rgt_dot = nx * rgt_x + ny * rgt_y;
        let hp_scale = if sess.health < 40 { 1.0 } else { 40.0 / sess.health as f32 };
        let dmg_amt = (bot_damage as f32 * hp_scale).clamp(5.0, 10.0);
        let screen_blood = Some((dmg_amt, [(-rgt_dot / fwd_dot).clamp(-1.0, 1.0), 0.0]));

        let scaled_bot_dmg = if sess.boomer_timer > 0.0 { bot_damage * 2 } else { bot_damage };
        let view_height = PLAYER_EYE_HEIGHT;
        let (loc, mult) = if sess.weapon_rules.tactical_mode {
            let hit_z = exact_hit.map(|p| p[2]).unwrap_or_else(|| {
                (map.bots[attacker].feet[2] + view_height * 0.75)
                    .clamp(sess.feet_pos[2] + 4.0, sess.feet_pos[2] + view_height + 6.0)
            });
            crate::frontend::map_view::tactical_hit_location_and_multiplier(
                hit_z,
                sess.feet_pos[2],
                view_height,
            )
        } else {
            (0, 1.0)
        };
        let absorbed = crate::frontend::map_view::apply_armor_absorption(
            scaled_bot_dmg,
            &mut sess.armor,
            sess.weapon_rules.tactical_mode,
            loc,
        );
        let take = (scaled_bot_dmg - absorbed).max(0);
        let final_dmg = if sess.weapon_rules.tactical_mode && take > 0 {
            ((take as f32) * mult).round().max(1.0) as i32
        } else {
            take
        };
        let directional_kick = if final_dmg > 0 {
            Some(crate::frontend::map_view::compute_directional_damage_kick(
                sess.health,
                final_dmg,
                Some(map.bots[attacker].feet),
                sess.feet_pos,
                cam_yaw,
                cam_pitch,
            ))
        } else {
            None
        };
        sess.health -= final_dmg;
        let mut hit_pos = None;
        if final_dmg > 0 {
            let hp = exact_hit.unwrap_or([sess.feet_pos[0], sess.feet_pos[1], sess.feet_pos[2] + 32.0]);
            hit_pos = Some(hp);
            let body_group = crate::frontend::map_view::hit_group_for_bot_hit(
                hp,
                sess.feet_pos,
                cam_yaw + 90.0,
                view_height,
            );
            if take > 0 {
                crate::frontend::map_view::apply_body_group_damage(
                    &mut sess.body_group_damage,
                    &mut sess.body_group_levels,
                    take as f32,
                    Some(body_group),
                );
            }
        }
        if sess.weapon_rules.tactical_mode && take > 0 && loc < 4 {
            let max_bleed = sess.weapon_rules.tct_max_organ_piersing.clamp(0.0, i8::MAX as f32);
            let max_dmg = sess.weapon_rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
            sess.tactical_bleed[loc] =
                (f32::from(sess.tactical_bleed[loc]) + take as f32).min(max_bleed) as i8;
            sess.tactical_organ_damage[loc] =
                (f32::from(sess.tactical_organ_damage[loc]) + take as f32).min(max_dmg) as i16;
        }
        if sess.health <= 0 {
            let kpos = map.bots[attacker].feet;
            let killer_yaw =
                (kpos[1] - sess.feet_pos[1]).atan2(kpos[0] - sess.feet_pos[0]).to_degrees() - 90.0;
            let kname = map.bots[attacker]
                .roster
                .option(b"n")
                .unwrap_or(&map.bots[attacker].roster.logic)
                .to_vec();
            let mod_key = mod_key_for_bot_weapon(map.bots[attacker].active_weapon);
            begin_player_death(
                map,
                sess,
                killer_yaw,
                false,
                mod_key,
                b"killed",
                Some(kname),
                events,
            );
            map.bots[attacker].frags = map.bots[attacker].frags.saturating_add(1);
            break;
        } else {
            events.push(GameplayEvent::PlayerDamaged {
                damage: final_dmg,
                remaining_health: sess.health,
                hit_pos,
                hit_dir: (final_dmg > 0).then_some(dir_from_bot),
                directional_kick,
                screen_blood,
                drowned: false,
                is_robot,
            });
        }
    }
    if !sess.god && sess.weapon_rules.tactical_mode && sess.health > 0 {
        let bleed_dmg =
            crate::frontend::map_view::tactical_bleed_dps(&sess.tactical_bleed, &sess.weapon_rules)
                * dt;
        if bleed_dmg > 0.0 {
            sess.tactical_bleed_drop_timer =
                (sess.tactical_bleed_drop_timer + bleed_dmg).min(sess.weapon_rules.tct_drop_of_blood);
            if sess.on_ground && sess.tactical_bleed_drop_timer >= sess.weapon_rules.tct_drop_of_blood
            {
                let is_robot = crate::frontend::map_view::is_robotic_player_model(&sess.player_model);
                events.push(GameplayEvent::TacticalBleedDrop {
                    pos: [sess.feet_pos[0], sess.feet_pos[1], sess.feet_pos[2] + 4.0],
                    is_robot,
                });
                sess.tactical_bleed_drop_timer = 0.0;
            }
            sess.tactical_bleed_accum += bleed_dmg;
            let whole = sess.tactical_bleed_accum.floor() as i32;
            if whole > 0 {
                sess.tactical_bleed_accum -= whole as f32;
                crate::frontend::map_view::apply_body_group_damage(
                    &mut sess.body_group_damage,
                    &mut sess.body_group_levels,
                    whole as f32,
                    None,
                );
                sess.health -= whole;
                if sess.health <= 0 {
                    sess.frags = sess.frags.saturating_sub(1);
                    begin_player_death(
                        map,
                        sess,
                        cam_yaw,
                        false,
                        "MOD1",
                        b"Bled out.",
                        None,
                        events,
                    );
                }
            }
        }
    }
    if let Some(dmg) = sess.apply_hurt_trigger(map, sess.match_elapsed + dt) {
        if sess.weapon_rules.tactical_mode {
            let cap = sess.weapon_rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
            sess.tactical_organ_damage[2] =
                (f32::from(sess.tactical_organ_damage[2]) + dmg as f32).min(cap) as i16;
        }
        crate::frontend::map_view::apply_body_group_damage(
            &mut sess.body_group_damage,
            &mut sess.body_group_levels,
            dmg as f32,
            None,
        );
        if sess.health <= 0 {
            sess.frags = sess.frags.saturating_sub(1);
            sess.hurt_cooldown = 0.5;
            begin_player_death(
                map,
                sess,
                cam_yaw,
                false,
                "MOD1",
                b"Died in hazard.",
                None,
                events,
            );
        } else {
            let is_robot = crate::frontend::map_view::is_robotic_player_model(&sess.player_model);
            events.push(GameplayEvent::PlayerDamaged {
                damage: dmg,
                remaining_health: sess.health,
                hit_pos: None,
                hit_dir: None,
                directional_kick: None,
                screen_blood: None,
                drowned: false,
                is_robot,
            });
        }
    }
    if let Some((dmg, drowned)) = sess.apply_liquid_damage(map, sess.match_elapsed + dt) {
        crate::frontend::map_view::apply_body_group_damage(
            &mut sess.body_group_damage,
            &mut sess.body_group_levels,
            dmg as f32,
            None,
        );
        if !drowned && sess.weapon_rules.tactical_mode && dmg > 0 {
            let cap = sess.weapon_rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
            sess.tactical_organ_damage[2] =
                (f32::from(sess.tactical_organ_damage[2]) + dmg as f32).min(cap) as i16;
        }
        if sess.health <= 0 {
            sess.frags = sess.frags.saturating_sub(1);
            let fallback: &'static [u8] = if drowned { b"Drowned." } else { b"Died in hazard." };
            begin_player_death(map, sess, cam_yaw, drowned, "MOD1", fallback, None, events);
        } else {
            let is_robot = crate::frontend::map_view::is_robotic_player_model(&sess.player_model);
            events.push(GameplayEvent::PlayerDamaged {
                damage: dmg,
                remaining_health: sess.health,
                hit_pos: None,
                hit_dir: None,
                directional_kick: None,
                screen_blood: None,
                drowned,
                is_robot,
            });
        }
    }

    if let Some(gain) = map.take_due_thunder(cfg.sim_time_sec) {
        events.push(GameplayEvent::ThunderSound { gain });
    }
    let collected = map.step_pickups_with_ammo(sess.feet_pos, sess.health, sess.armor, &sess.ammo, dt);
    if map.take_powerup_respawned() {
        events.push(GameplayEvent::PowerupRespawned);
    }
    for item in collected {
        let icon_name = item.simple_icon_name();
        match item {
            PickupKind::Health { amount, overheal } => {
                if sess.weapon_rules.tactical_mode && !sess.weapon_rules.tct_healthitem_in_tactical {
                    continue;
                }
                let cap = if overheal { 200 } else { 100 };
                sess.health = (sess.health + amount).min(cap);
                if sess.weapon_rules.tactical_mode {
                    sess.tactical_bleed = [0; 4];
                    sess.tactical_bleed_accum = 0.0;
                    sess.tactical_bleed_drop_timer = 0.0;
                    sess.tactical_organ_damage = [0; 4];
                }
                events.push(GameplayEvent::PickupCollected {
                    kind: PickupEventKind::Health { amount },
                    icon_name,
                });
            }
            PickupKind::Armor { amount, max_armor } => {
                sess.armor = (sess.armor + amount).min(max_armor);
                events.push(GameplayEvent::PickupCollected {
                    kind: PickupEventKind::Armor,
                    icon_name,
                });
            }
            PickupKind::Weapon { weapon_idx, ammo_amount } => {
                if weapon_idx < 9 {
                    sess.owned_weapons[weapon_idx] = true;
                    let slot = weapon_ammo_slot(weapon_idx);
                    let cap = PickupKind::max_ammo_for_weapon(weapon_idx);
                    let grant = if weapon_idx == 8 {
                        sess.weapon_rules.sonic_shot_size
                    } else {
                        ammo_amount
                    };
                    sess.ammo[slot] = (sess.ammo[slot] + grant).min(cap);
                    if cfg.auto_switch_weapon {
                        let ft = map.view_weapon_frame_time(sess.active_weapon);
                        if request_weapon_switch(sess, weapon_idx, ft) {
                            events.push(GameplayEvent::WeaponSwitchStarted { target: weapon_idx });
                        }
                    }
                    events.push(GameplayEvent::PickupCollected {
                        kind: PickupEventKind::Weapon { weapon_idx },
                        icon_name,
                    });
                }
            }
            PickupKind::Ammo { weapon_idx, amount } => {
                if weapon_idx < 9 {
                    let slot = weapon_ammo_slot(weapon_idx);
                    let cap = PickupKind::max_ammo_for_weapon(weapon_idx);
                    sess.ammo[slot] = (sess.ammo[slot] + amount).min(cap);
                    events.push(GameplayEvent::PickupCollected {
                        kind: PickupEventKind::Ammo,
                        icon_name,
                    });
                }
            }
            PickupKind::Powerup(kind) => match kind {
                PowerupKind::Fatality => {
                    sess.fatality_timer = 20.0;
                    events.push(GameplayEvent::PickupCollected {
                        kind: PickupEventKind::Powerup,
                        icon_name,
                    });
                }
                PowerupKind::Protector => {
                    sess.protector_timer = 20.0;
                    sess.protector_regen_timer = 0.0;
                    events.push(GameplayEvent::PickupCollected {
                        kind: PickupEventKind::Powerup,
                        icon_name,
                    });
                }
                PowerupKind::Boomer => {
                    sess.boomer_timer = 20.0;
                    events.push(GameplayEvent::PickupCollected {
                        kind: PickupEventKind::Powerup,
                        icon_name,
                    });
                }
                PowerupKind::Pack => {
                    sess.medipacks += 1;
                    events.push(GameplayEvent::PickupCollected {
                        kind: PickupEventKind::Medipack,
                        icon_name,
                    });
                }
            },
            PickupKind::Medipack => {
                sess.medipacks += 1;
                events.push(GameplayEvent::PickupCollected {
                    kind: PickupEventKind::Medipack,
                    icon_name,
                });
            }
        }
    }

    for (sound, pos) in surface_sounds {
        events.push(GameplayEvent::BotSurfaceSound { sound, pos });
    }
}
