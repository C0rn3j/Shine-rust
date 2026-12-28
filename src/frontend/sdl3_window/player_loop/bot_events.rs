use std::time::Instant;

use super::super::session::*;
use super::super::*;
use super::begin_player_death;

#[allow(clippy::too_many_arguments)]
pub(super) fn process_bot_attacks_and_pickups(
    map: &mut crate::frontend::map_view::LoadedMap,
    sess: &mut ActiveGameSession,
    bot_attacks: crate::frontend::map_view::BotStepResult,
    dt: f32,
    death_msg: &mut Option<Vec<u8>>,
    cam_yaw: f32,
    cam_pitch: f32,
    game_options: &GameOptionsSettings,
    hud_feed: &mut Vec<(Vec<u8>, f32)>,
    scr_centertime: f32,
    sfx: &mut SfxPlayer,
    start_time: Instant,
    sub_menu: &SubMenuData,
) -> Vec<(&'static str, [f32; 3])> {
    let surface_sounds = bot_attacks.surface_sounds;
            sess.projectiles.extend(bot_attacks.projectiles);
            for ((source, weapon_idx), shot_yaw) in bot_attacks.shots.into_iter().zip(bot_attacks.shot_yaws) {
                play_weapon_fire_sound(sfx, weapon_idx, Some(source));
                if game_options.shell_ejection && matches!(weapon_idx, 0 | 1 | 2 | 4) {
                    let (sy, cy) = shot_yaw.to_radians().sin_cos();
                    let fwd = [cy, sy, 0.0];
                    let right = [sy, -cy, 0.0];
                    let casing_origin = [source[0], source[1], source[2] - 6.0];
                    map.spawn_shell_casing(casing_origin, fwd, right, [0.0, 0.0, 1.0], weapon_idx == 2);
                }
            }
            for source in bot_attacks.spawns {
                sfx.play_at("misc/spawn.wav", source, 1.0);
                map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::PlayerSpawn, source, None, start_time.elapsed().as_secs_f32());
            }
            for target in bot_attacks.bot_env_deaths {
                let vname = map.bots[target].roster.option(b"n").unwrap_or(&map.bots[target].roster.logic);
                let mod_txt = sub_menu.localization.get_or("MOD1", b"died");
                let msg = concat_bytes(&[vname, b" ", mod_txt]);
                hud_feed.push((msg, scr_centertime));
                if hud_feed.len() > 4 { hud_feed.remove(0); }
            }
            for (attacker, target, weapon_idx) in bot_attacks.bot_kills {
                let kname = map.bots[attacker].roster.option(b"n").unwrap_or(&map.bots[attacker].roster.logic);
                let vname = map.bots[target].roster.option(b"n").unwrap_or(&map.bots[target].roster.logic);
                let mod_key = match weapon_idx {
                    1 => "MOD3",
                    2 => "MOD4",
                    3 => "MOD6",
                    4 => "MOD5",
                    5 => "MOD8",
                    6 => "MOD9",
                    7 => "MOD11",
                    8 => "MOD10",
                    _ => "MOD2",
                };
                let mod_txt = sub_menu.localization.get_or(mod_key, b"killed");
                let msg = concat_bytes(&[vname, b" ", mod_txt, b" ", kname]);
                hud_feed.push((msg, scr_centertime));
                if hud_feed.len() > 4 { hud_feed.remove(0); }
            }
            for (hit_idx, (attacker, bot_damage)) in bot_attacks.player_damage.into_iter().enumerate() {
                if sess.god || sess.health <= 0 { break; }
                let exact_hit = bot_attacks.player_damage_hits.get(hit_idx).copied();
                let is_robot = crate::frontend::map_view::is_robotic_player_model(&sess.player_model);
                let dir_from_bot = [
                    sess.feet_pos[0] - map.bots[attacker].feet[0],
                    sess.feet_pos[1] - map.bots[attacker].feet[1],
                    sess.feet_pos[2] - map.bots[attacker].feet[2],
                ];
                let dlen = (dir_from_bot[0] * dir_from_bot[0] + dir_from_bot[1] * dir_from_bot[1]).sqrt().max(1e-4);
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
                if game_options.show_blood {
                    map.trigger_screen_blood_ex(
                        start_time.elapsed().as_secs_f32(),
                        dmg_amt,
                        [(-rgt_dot / fwd_dot).clamp(-1.0, 1.0), 0.0],
                    );
                }
                let scaled_bot_dmg = if sess.boomer_timer > 0.0 { bot_damage * 2 } else { bot_damage };
                let view_height = crate::frontend::map_view::PLAYER_EYE_HEIGHT;
                let (loc, mult) = if sess.weapon_rules.tactical_mode {
                    let hit_z = exact_hit.map(|p| p[2]).unwrap_or_else(|| {
                        (map.bots[attacker].feet[2] + view_height * 0.75)
                            .clamp(sess.feet_pos[2] + 4.0, sess.feet_pos[2] + view_height + 6.0)
                    });
                    crate::frontend::map_view::tactical_hit_location_and_multiplier(hit_z, sess.feet_pos[2], view_height)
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
                if final_dmg > 0 {
                    let (pk, rk) = crate::frontend::map_view::compute_directional_damage_kick(
                        sess.health,
                        final_dmg,
                        Some(map.bots[attacker].feet),
                        sess.feet_pos,
                        cam_yaw,
                        cam_pitch,
                    );
                    sess.damage_view_kick = (pk, rk, 0.5);
                    sess.damage_indicator = Some((pk, rk, 0.75));
                }
                sess.health -= final_dmg;
                if final_dmg > 0 {
                    let hit_pos = exact_hit.unwrap_or([sess.feet_pos[0], sess.feet_pos[1], sess.feet_pos[2] + 32.0]);
                    let body_group = crate::frontend::map_view::hit_group_for_bot_hit(
                        hit_pos,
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
                    let dir_from_bot = [
                        sess.feet_pos[0] - map.bots[attacker].feet[0],
                        sess.feet_pos[1] - map.bots[attacker].feet[1],
                        sess.feet_pos[2] - map.bots[attacker].feet[2],
                    ];
                    if game_options.show_blood {
                        map.splatter_blood_nearby(hit_pos, dir_from_bot, is_robot);
                    }
                }
                if sess.weapon_rules.tactical_mode && take > 0 && loc < 4 {
                    let max_bleed = sess.weapon_rules.tct_max_organ_piersing.clamp(0.0, i8::MAX as f32);
                    let max_dmg = sess.weapon_rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                    sess.tactical_bleed[loc] = (f32::from(sess.tactical_bleed[loc]) + take as f32).min(max_bleed) as i8;
                    sess.tactical_organ_damage[loc] = (f32::from(sess.tactical_organ_damage[loc]) + take as f32).min(max_dmg) as i16;
                }
                if sess.health <= 0 {
                    let kpos = map.bots[attacker].feet;
                    let killer_yaw = (kpos[1] - sess.feet_pos[1]).atan2(kpos[0] - sess.feet_pos[0]).to_degrees() - 90.0;
                    begin_player_death(map, sess, sfx, game_options, killer_yaw, false);
                    let kname = map.bots[attacker].roster.option(b"n").unwrap_or(&map.bots[attacker].roster.logic);
                    let mod_key = match map.bots[attacker].active_weapon {
                        1 => "MOD3",
                        2 => "MOD4",
                        3 => "MOD6",
                        4 => "MOD5",
                        5 => "MOD8",
                        6 => "MOD9",
                        7 => "MOD11",
                        8 => "MOD10",
                        _ => "MOD2",
                    };
                    let mod_txt = sub_menu.localization.get_or(mod_key, b"killed");
                    *death_msg = Some(concat_bytes(&[mod_txt, b" ", kname]));
                    map.bots[attacker].frags = map.bots[attacker].frags.saturating_add(1);
                    break;
                } else {
                    play_player_pain_sound(sfx, sess);
                }
            }
            if !sess.god && sess.weapon_rules.tactical_mode && sess.health > 0 {
                let bleed_dmg = crate::frontend::map_view::tactical_bleed_dps(&sess.tactical_bleed, &sess.weapon_rules) * dt;
                if bleed_dmg > 0.0 {
                    sess.tactical_bleed_drop_timer = (sess.tactical_bleed_drop_timer + bleed_dmg).min(sess.weapon_rules.tct_drop_of_blood);
                    if sess.on_ground && sess.tactical_bleed_drop_timer >= sess.weapon_rules.tct_drop_of_blood {
                        if game_options.show_blood {
                            let is_robot = crate::frontend::map_view::is_robotic_player_model(&sess.player_model);
                            let kind = if is_robot {
                                crate::frontend::map_view::SurfaceMarkKind::Oil
                            } else {
                                crate::frontend::map_view::SurfaceMarkKind::Blood
                            };
                            map.project_surface_mark(
                                [sess.feet_pos[0], sess.feet_pos[1], sess.feet_pos[2] + 4.0],
                                [0.0, 0.0, 1.0],
                                10.0,
                                kind,
                                [1.0; 4],
                            );
                        }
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
                            begin_player_death(map, sess, sfx, game_options, cam_yaw, false);
                            *death_msg = Some(sub_menu.localization.get_or("MOD1", b"Bled out.").to_vec());
                        }
                    }
                }
            }
            if let Some(dmg) = sess.apply_hurt_trigger(map, sess.match_elapsed + dt) {
                if game_options.show_blood {
                    map.trigger_screen_blood(start_time.elapsed().as_secs_f32());
                }
                if sess.weapon_rules.tactical_mode {
                    let cap = sess.weapon_rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                    sess.tactical_organ_damage[2] =
                        (f32::from(sess.tactical_organ_damage[2]) + dmg as f32).min(cap) as i16;
                }
                crate::frontend::map_view::apply_body_group_damage(
                    &mut sess.body_group_damage, &mut sess.body_group_levels, dmg as f32, None);
                if sess.health <= 0 {
                    sess.frags = sess.frags.saturating_sub(1);
                    sess.hurt_cooldown = 0.5;
                    begin_player_death(map, sess, sfx, game_options, cam_yaw, false);
                    *death_msg = Some(sub_menu.localization.get_or("MOD1", b"Died in hazard.").to_vec());
                } else {
                    play_player_pain_sound(sfx, sess);
                }
            }
            if let Some((dmg, drowned)) = sess.apply_liquid_damage(map, sess.match_elapsed + dt) {
                crate::frontend::map_view::apply_body_group_damage(
                    &mut sess.body_group_damage, &mut sess.body_group_levels, dmg as f32, None);
                if !drowned && game_options.show_blood {
                    map.trigger_screen_blood(start_time.elapsed().as_secs_f32());
                }
                if !drowned && sess.weapon_rules.tactical_mode && dmg > 0 {
                    let cap = sess.weapon_rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                    sess.tactical_organ_damage[2] =
                        (f32::from(sess.tactical_organ_damage[2]) + dmg as f32).min(cap) as i16;
                }
                if sess.health <= 0 {
                    sess.frags = sess.frags.saturating_sub(1);
                    begin_player_death(map, sess, sfx, game_options, cam_yaw, drowned);
                    let fallback: &[u8] = if drowned { b"Drowned." } else { b"Died in hazard." };
                    *death_msg = Some(sub_menu.localization.get_or("MOD1", fallback).to_vec());
                } else if drowned {
                    let gurp = if (dmg / 2) % 2 == 0 { "gurp2.wav" } else { "gurp1.wav" };
                    sfx.play_player_model_sound(&sess.player_model, gurp, 1.0);
                } else {
                    play_player_pain_sound(sfx, sess);
                }
            }

            if let Some(gain) = map.take_due_thunder(start_time.elapsed().as_secs_f32()) {
                sfx.play_variant_with_gain(
                    &["ambient/dsthund1.wav", "ambient/dsthund2.wav", "ambient/dsthund3.wav"],
                    gain,
                );
            }
            let collected = map.step_pickups_with_ammo(sess.feet_pos, sess.health, sess.armor, &sess.ammo, dt);
            if map.take_powerup_respawned() {
                sfx.play_variant(&["items/poweruprespawn.wav", "items/poweruprespawn1.wav"]);
            }
            for item in collected {
                match item {
                    crate::frontend::map_view::PickupKind::Health { amount, overheal } => {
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
                        let wav = if amount >= 100 {
                            "items/mega_pickup.wav"
                        } else if amount >= 25 {
                            "items/midh_pickup.wav"
                        } else {
                            "items/mh_pickup.wav"
                        };
                        sfx.play(wav);
                    }
                    crate::frontend::map_view::PickupKind::Armor { amount, max_armor } => {
                        sess.armor = (sess.armor + amount).min(max_armor);
                        sfx.play("items/ar_pickup.wav");
                    }
                    crate::frontend::map_view::PickupKind::Weapon { weapon_idx, ammo_amount } => {
                        if weapon_idx < 9 {
                            sess.owned_weapons[weapon_idx] = true;
                            let slot = weapon_ammo_slot(weapon_idx);
                            let cap = crate::frontend::map_view::PickupKind::max_ammo_for_weapon(weapon_idx);
                            let grant = if weapon_idx == 8 {
                                sess.weapon_rules.sonic_shot_size
                            } else {
                                ammo_amount
                            };
                            sess.ammo[slot] = (sess.ammo[slot] + grant).min(cap);
                            if game_options.auto_switch_weapon {
                                let ft = map.view_weapon_frame_time(sess.active_weapon);
                                if request_weapon_switch(sess, weapon_idx, ft) {
                                    sess.weapon_bar_highlight_timer = 1.5;
                                }
                            }
                            sfx.play("weapon/w_pickup.wav");
                        }
                    }
                    crate::frontend::map_view::PickupKind::Ammo { weapon_idx, amount } => {
                        if weapon_idx < 9 {
                            let slot = weapon_ammo_slot(weapon_idx);
                            let cap = crate::frontend::map_view::PickupKind::max_ammo_for_weapon(weapon_idx);
                            sess.ammo[slot] = (sess.ammo[slot] + amount).min(cap);
                            sfx.play("items/am_pickup.wav");
                        }
                    }
                    crate::frontend::map_view::PickupKind::Powerup(kind) => {
                        match kind {
                            crate::frontend::map_view::PowerupKind::Fatality => sess.fatality_timer = 20.0,
                            crate::frontend::map_view::PowerupKind::Protector => {
                                sess.protector_timer = 20.0;
                                sess.protector_regen_timer = 0.0;
                            }
                            crate::frontend::map_view::PowerupKind::Boomer => sess.boomer_timer = 20.0,
                            crate::frontend::map_view::PowerupKind::Pack => {
                                sess.medipacks += 1;
                                sfx.play("items/am_pickup.wav");
                            }
                        }
                    }
                    crate::frontend::map_view::PickupKind::Medipack => {
                        sess.medipacks += 1;
                        sfx.play("items/am_pickup.wav");
                    }
                }
                sess.last_pickup_hud = Some((item.simple_icon_name(), 0.0));
            }


    surface_sounds
}
