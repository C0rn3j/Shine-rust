use super::super::session::*;
use super::super::*;
use super::begin_player_death;

#[allow(clippy::too_many_arguments)]
pub(super) fn step_projectiles_and_explosions(
    map: &mut crate::frontend::map_view::LoadedMap,
    sess: &mut ActiveGameSession,
    dt: f32,
    alive_before_player_fire: &mut [bool],
    death_msg: &mut Option<Vec<u8>>,
    cam_yaw: f32,
    game_options: &GameOptionsSettings,
    hud_feed: &mut Vec<(Vec<u8>, f32)>,
    scr_centertime: f32,
    sfx: &mut SfxPlayer,
    now_sec: f32,
    sub_menu: &SubMenuData,
) {
            let mut next_projectiles = Vec::with_capacity(sess.projectiles.len());
            let mut explosions: Vec<(usize, [f32; 3], [f32; 3], Option<usize>)> = Vec::new();
            // Rocket (0x1005f5f0) and HyperBlaster (0x1005e680) apply direct damage to a struck
            // SOLID_BSP target AFTER detonation splash if it survived.
            let mut direct_bsp_hits: Vec<(usize, bool, usize, i32)> = Vec::new();
            let mut drained_projectiles = std::mem::take(&mut sess.projectiles);
            let launch_time = map.entity_slots.time;
            map.entity_slots.time += dt;
            let impact_time = map.entity_slots.time;
            for shot in &mut drained_projectiles {
                if shot.clock.slot.is_none() {
                    shot.clock.slot = map.entity_slots.allocate(launch_time);
                }
            }
            drained_projectiles.sort_by_key(|shot| shot.clock.slot);
            let mut sonic_sources = std::collections::BTreeMap::new();
            let mut shots = drained_projectiles.into_iter();
            let mut remainder = None;
            while let Some(mut proj) = remainder.take().or_else(|| shots.next()) {
                let Some(slot) = proj.clock.slot else { continue };
                let dt = proj.dispatch_time(dt);
                let mut keep = |shot: crate::frontend::map_view::Projectile| {
                    if shot.clock.has_remainder() {
                        remainder = Some(shot);
                    } else {
                        next_projectiles.push(shot);
                    }
                };
                proj.in_water = (map.point_contents(proj.pos) & 0x38) != 0;
                if matches!(proj.weapon_idx, 3 | 5) && now_sec >= proj.next_trail_time {
                    if proj.in_water {
                        map.spawn_bubble_puff(proj.pos, now_sec);
                    } else if game_options.smoke_trails {
                        let (radius, life) = if proj.weapon_idx == 3 { (50.0, 1.5) } else { (64.0, 2.0) };
                        map.spawn_smoke_puff(proj.pos, radius, now_sec, life);
                    }
                    proj.next_trail_time = now_sec + 0.05;
                }
                use crate::frontend::map_view::projectile::{begin_step, Contact, ProjectileStep};
                let old_pos = proj.pos;
                let flight = match begin_step(map, &mut proj, dt) {
                    ProjectileStep::Fuse => {
                        if proj.weapon_idx == 8 { sonic_sources.insert(explosions.len(), slot); }
                        map.trigger_surface_flare_at_point(proj.pos, 30.0, now_sec);
                        map.project_surface_mark(proj.pos, [0.0, 0.0, 1.0], 30.0, crate::frontend::map_view::SurfaceMarkKind::Burn, [1.0; 4]);
                        map.spawn_explosion_sprays(proj.pos, [0.0, 0.0, 1.0], proj.weapon_idx, now_sec);
                        map.spawn_explosion_debris(proj.pos, [0.0, 0.0, 1.0], proj.weapon_idx);
                        explosions.push((proj.weapon_idx, proj.pos, proj.color, proj.owner_bot));
                        continue;
                    }
                    ProjectileStep::Teleport => {
                        sfx.play_at("misc/tele_in.wav", old_pos, 0.8);
                        sfx.play_at("misc/tele_out.wav", proj.pos, 0.8);
                        map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::TeleOut, old_pos, None, now_sec);
                        map.spawn_world_effect(crate::frontend::map_view::WorldEffectKind::TeleOut, proj.pos, None, now_sec);
                        keep(proj);
                        continue;
                    }
                    ProjectileStep::Settled => {
                        keep(proj);
                        continue;
                    }
                    ProjectileStep::Flight(segment) => segment,
                };
                let crate::frontend::map_view::projectile::FlightSegment {
                    next_pos, delta, distance, proj_dir, wall_hit, bot_distance, ..
                } = flight;
                if proj.weapon_idx == 8 {
                    // Touch only creates the volume. No bullet hit, blood spray or blaster decal.
                    let limit = if wall_hit.is_some() { bot_distance / distance.max(1e-6) } else { 1.0 };
                    let player = (sess.health > 0 && proj.owner_bot.is_some()).then_some(sess.feet_pos);
                    let actor = map.sonic_actor_hit(proj.pos, next_pos, limit, proj.owner_bot, player);
                    let dir = delta.map(|v| v / distance.max(1e-6));
                    let range = actor.map_or(bot_distance, |p|
                        (0..3).map(|i| (p[i] - proj.pos[i]).powi(2)).sum::<f32>().sqrt());
                    let bsp_damage = sess.weapon_rules.damages[6];
                    let button = map.damage_button_ray(proj.pos, dir, range, bsp_damage);
                    let breakable = map.damage_breakable_ray(proj.pos, dir, range, bsp_damage);
                    if let Some((hit, true)) = breakable {
                        play_breakable_sound(sfx, map, hit);
                    }
                    if let Some(hit) = breakable.map(|b| b.0).or(button).or(actor) {
                        sonic_sources.insert(explosions.len(), slot);
                        explosions.push((8, hit, proj.color, proj.owner_bot));
                    } else {
                        match flight.finish(map, &mut proj) {
                            Contact::Sky => {}
                            Contact::Move => keep(proj),
                            _ => {
                                sonic_sources.insert(explosions.len(), slot);
                                explosions.push((8, proj.pos, proj.color, proj.owner_bot));
                            }
                        }
                    }
                    continue;
                }
                let direct_damage = if matches!(proj.weapon_idx, 3 | 5) { 1 }
                    else { sess.weapon_rules.damages[proj.weapon_idx] };
                // 1005f5f0 / 1005e680: the extra direct hit is SOLID_BSP only.
                // Damage living actors once, in the radius pass below.
                let player = (sess.health > 0 && proj.owner_bot.is_some()).then_some((sess.feet_pos, sess.velocity));
                let actor = flight.actor_contact(map, &mut proj, player);
                if let Some((None, hit)) = actor {
                    explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_bot));
                    continue;
                }
                let bot_hit = actor.and_then(|(bot, hit)| bot.map(|i| (hit, map.bots[i].is_robotic())));
                let (breakable_hit, button_hit) = if bot_hit.is_none() {
                    flight.brushes(map, &proj)
                } else {
                    (None, None)
                };
                if let Some((hit, robotic)) = bot_hit {
                    sess.impacts.push(crate::frontend::map_view::ImpactEffect {
                        smoke_variant: None,
                        sprite: Default::default(),
                        pos: hit,
                        beam_start: None,
                        color: if robotic { [0.08, 0.07, 0.05] } else { [0.55, 0.015, 0.01] },
                        ttl: 1.0,
                        size: 1.5,
                        blood: !robotic,
                        oil: robotic,
                        weapon_idx: Some(proj.weapon_idx),
                    });
                    explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_bot));
                } else if let Some((idx, _, hit)) = breakable_hit {
                    let normal = [-proj_dir[0], -proj_dir[1], -proj_dir[2]];
                    if proj.weapon_idx == 6 {
                        map.project_surface_mark(hit, normal, 16.0, crate::frontend::map_view::SurfaceMarkKind::HyperBlaster, [1.0; 4]);
                        map.spawn_hb_exp_wave(hit, normal, now_sec);
                    } else if proj.weapon_idx == 3 {
                        map.project_surface_mark(hit, normal, 30.0, crate::frontend::map_view::SurfaceMarkKind::Burn, [1.0; 4]);
                    } else if proj.weapon_idx == 5 {
                        map.project_surface_mark(hit, normal, 50.0, crate::frontend::map_view::SurfaceMarkKind::Burn, [1.0; 4]);
                    }
                    if matches!(proj.weapon_idx, 3 | 5 | 6) {
                        map.spawn_explosion_sprays(hit, normal, proj.weapon_idx, now_sec);
                        map.spawn_explosion_debris(hit, normal, proj.weapon_idx);
                    }
                    let exp_idx = explosions.len();
                    if matches!(proj.weapon_idx, 5 | 6) {
                        direct_bsp_hits.push((exp_idx, true, idx, sess.weapon_rules.damages[proj.weapon_idx]));
                    } else {
                        let _ = map.damage_breakable_ray(proj.pos, proj_dir, bot_distance, direct_damage);
                    }
                    explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_bot));
                } else if let Some((idx, _, hit)) = button_hit {
                    let normal = [-proj_dir[0], -proj_dir[1], -proj_dir[2]];
                    if proj.weapon_idx == 6 {
                        map.project_surface_mark(hit, normal, 16.0, crate::frontend::map_view::SurfaceMarkKind::HyperBlaster, [1.0; 4]);
                        map.spawn_hb_exp_wave(hit, normal, now_sec);
                    } else if proj.weapon_idx == 3 {
                        map.project_surface_mark(hit, normal, 30.0, crate::frontend::map_view::SurfaceMarkKind::Burn, [1.0; 4]);
                    } else if proj.weapon_idx == 5 {
                        map.project_surface_mark(hit, normal, 50.0, crate::frontend::map_view::SurfaceMarkKind::Burn, [1.0; 4]);
                    }
                    if matches!(proj.weapon_idx, 3 | 5 | 6) {
                        map.spawn_explosion_sprays(hit, normal, proj.weapon_idx, now_sec);
                        map.spawn_explosion_debris(hit, normal, proj.weapon_idx);
                    }
                    let exp_idx = explosions.len();
                    if matches!(proj.weapon_idx, 5 | 6) {
                        direct_bsp_hits.push((exp_idx, false, idx, sess.weapon_rules.damages[proj.weapon_idx]));
                    } else {
                        let _ = map.damage_button_ray(proj.pos, proj_dir, bot_distance, direct_damage);
                    }
                    explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_bot));
                } else {
                    match flight.finish(map, &mut proj) {
                        Contact::Sky => continue,
                        Contact::Wall => {
                            let hit = proj.pos;
                            let normal = map.surface_normal_at_hit(old_pos, next_pos, [-proj_dir[0], -proj_dir[1], -proj_dir[2]]);
                            map.trigger_surface_flare_at_point(hit, 30.0, now_sec);
                            map.project_surface_mark(hit, normal, 16.0, crate::frontend::map_view::SurfaceMarkKind::HyperBlaster, [1.0; 4]);
                            map.spawn_hb_exp_wave(hit, normal, now_sec);
                            explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_bot));
                        }
                        Contact::Solid => {
                            let (mark_kind, mark_rad) = match proj.weapon_idx {
                                3 => (crate::frontend::map_view::SurfaceMarkKind::Burn, 30.0),
                                5 => (crate::frontend::map_view::SurfaceMarkKind::Burn, 50.0),
                                6 => (crate::frontend::map_view::SurfaceMarkKind::HyperBlaster, 16.0),
                                _ => (crate::frontend::map_view::SurfaceMarkKind::Bullet, 8.0),
                            };
                            let normal = map.surface_normal_at_hit(old_pos, next_pos, [-proj_dir[0], -proj_dir[1], -proj_dir[2]]);
                            map.project_surface_mark(proj.pos, normal, mark_rad, mark_kind, [1.0; 4]);
                            if proj.weapon_idx == 6 {
                                map.spawn_hb_exp_wave(proj.pos, normal, now_sec);
                            }
                            map.spawn_explosion_sprays(proj.pos, normal, proj.weapon_idx, now_sec);
                            map.spawn_explosion_debris(proj.pos, normal, proj.weapon_idx);
                            explosions.push((proj.weapon_idx, proj.pos, proj.color, proj.owner_bot));
                        }
                        Contact::Expired => {
                            map.spawn_explosion_sprays(proj.pos, [0.0, 0.0, 1.0], proj.weapon_idx, now_sec);
                            explosions.push((proj.weapon_idx, proj.pos, proj.color, proj.owner_bot));
                        }
                        contact => {
                            if matches!(contact, Contact::Bounce) {
                                sfx.play_variant_at(&["weapon/gl/Hgrenb1a.wav", "weapon/gl/Hgrenb2a.wav"], proj.pos, 1.0);
                            }
                            keep(proj);
                        }
                    }
                }
            }
            sess.projectiles = next_projectiles;
            for pos in map.take_brass_sounds() {
                sfx.play_at("weapon/brass.wav", pos, 0.7);
            }
            for pos in map.take_gib_sounds() {
                sfx.play_at("misc/gib_sound.wav", pos, 1.0);
            }

            for (exp_idx, (widx, exp_pos, color, owner_bot)) in explosions.into_iter().enumerate() {
                if widx == 8 {
                    if let Some(cloud) = crate::frontend::map_view::SonicCloud::spawn(
                        &mut map.entity_slots, sonic_sources[&exp_idx], impact_time,
                        exp_pos, owner_bot, &sess.weapon_rules) {
                        map.spawn_sonic_cloud(exp_pos, sess.weapon_rules.sonic_life_time);
                        sess.sonic_clouds.push(cloud);
                    }
                    continue;
                } else if matches!(widx, 3 | 5 | 6) {
                    let owner_boomer = match owner_bot {
                        Some(b) => map.bots.get(b).is_some_and(|bot| bot.boomer_timer > 0.0),
                        None => sess.boomer_timer > 0.0,
                    };
                    let (splash_r, base_splash_dmg) = match widx {
                        3 => (sess.weapon_rules.grenade_radius, sess.weapon_rules.damages[widx]),
                        5 => (sess.weapon_rules.missile_radius, sess.weapon_rules.damages[widx]),
                        // `DetonateProjectileType28` (0x1005e770): 20u splash damage (MOD 9).
                        6 => (20.0, sess.weapon_rules.damages[widx]),
                        _ => unreachable!(),
                    };
                    // ApplyEntityDamageAndKnockback (0x101131e0, 0x10156898 = 4.0): Boomer 4x outgoing.
                    let splash_dmg = if owner_boomer { base_splash_dmg * 4 } else { base_splash_dmg };
                    let splash_kills = map.damage_bots_splash_with_rules(exp_pos, splash_r, splash_dmg, owner_bot, &sess.weapon_rules);
                    map.damage_player_corpses_splash(exp_pos, splash_r, splash_dmg);
                    for broken_pos in map.damage_breakables_splash(exp_pos, splash_r, splash_dmg) {
                        play_breakable_sound(sfx, map, broken_pos);
                    }
                    map.damage_buttons_splash(exp_pos, splash_r, splash_dmg);
                    for &(_, is_brk, target_idx, base_direct_dmg) in direct_bsp_hits.iter().filter(|e| e.0 == exp_idx) {
                        let direct_dmg = if owner_boomer { base_direct_dmg * 4 } else { base_direct_dmg };
                        if is_brk {
                            if let Some(broken_pos) = map.damage_breakable_direct_if_alive(target_idx, exp_pos, direct_dmg) {
                                play_breakable_sound(sfx, map, broken_pos);
                            }
                        } else {
                            map.damage_button_direct_if_alive(target_idx, direct_dmg);
                        }
                    }
                    for (attacker, target) in splash_kills {
                        let kname = map.bots[attacker].roster.option(b"n").unwrap_or(&map.bots[attacker].roster.logic);
                        let msg = if attacker == target {
                            let mod_txt = sub_menu.localization.get_or("MOD19", b"killed self");
                            concat_bytes(&[kname, b" ", mod_txt])
                        } else {
                            let vname = map.bots[target].roster.option(b"n").unwrap_or(&map.bots[target].roster.logic);
                            let mod_key = match widx {
                                3 => "MOD6",
                                5 => "MOD8",
                                6 => "MOD9",
                                _ => "MOD2",
                            };
                            let mod_txt = sub_menu.localization.get_or(mod_key, b"killed");
                            concat_bytes(&[vname, b" ", mod_txt, b" ", kname])
                        };
                        hud_feed.push((msg, scr_centertime));
                        if hud_feed.len() > 4 { hud_feed.remove(0); }
                    }
                }
                sess.impacts.push(crate::frontend::map_view::ImpactEffect {
                    smoke_variant: None,
                    sprite: Default::default(),
                    pos: exp_pos,
                    beam_start: None,
                    color,
                    ttl: 0.45,
                    size: if widx == 6 { 5.5 } else { 12.0 },
                    blood: false,
                    oil: false,
                    weapon_idx: Some(widx),
                });
                match widx {
                    3 => sfx.play_variant_at(&["weapon/gl/expl.wav", "weapon/gl/expl_1.wav"], exp_pos, 1.0),
                    5 => sfx.play_variant_at(&["weapon/rl/rl_expl_1.wav", "weapon/rl/rl_expl_2.wav"], exp_pos, 1.0),
                    6 => sfx.play_variant_at(&["weapon/hyperblaster/expl.wav", "weapon/hyperblaster/expl_2.wav"], exp_pos, 1.0),
                    _ => {}
                }

                // Splash knockback & damage for explosives matching ApplyRadiusDamageToEntities (0x10113e50).
                if sess.health > 0 && matches!(widx, 3 | 5 | 6) {
                    let is_self = owner_bot.is_none();
                    let owner_boomer = match owner_bot {
                        Some(b) => map.bots.get(b).is_some_and(|bot| bot.boomer_timer > 0.0),
                        None => sess.boomer_timer > 0.0,
                    };
                    let (splash_r, base_splash_dmg) = match widx {
                        3 => (sess.weapon_rules.grenade_radius, sess.weapon_rules.damages[widx]),
                        5 => (sess.weapon_rules.missile_radius, sess.weapon_rules.damages[widx]),
                        6 => (20.0, sess.weapon_rules.damages[widx]),
                        _ => unreachable!(),
                    };
                    let splash_dmg_in = if owner_boomer { base_splash_dmg * 4 } else { base_splash_dmg };
                    if let Some((raw_splash, vel_delta, duration)) = map.player_splash_damage_and_knockback(
                        exp_pos,
                        splash_r,
                        splash_dmg_in,
                        sess.feet_pos,
                        is_self,
                        sess.boomer_timer > 0.0,
                        &sess.weapon_rules,
                    ) {
                        if sess.knockback_time == 0. { sess.knockback_time = duration; }
                        sess.velocity[0] += vel_delta[0];
                        sess.velocity[1] += vel_delta[1];
                        sess.velocity[2] += vel_delta[2];
                        if vel_delta[2] > 50.0 {
                            sess.on_ground = false;
                        }
                        let raw_splash = if sess.god { 0 } else { raw_splash };
                        let absorbed = crate::frontend::map_view::apply_armor_absorption(
                            raw_splash,
                            &mut sess.armor,
                            sess.weapon_rules.tactical_mode,
                            0,
                        );
                        let splash_dmg = (raw_splash - absorbed).max(0);
                        if splash_dmg > 0 {
                            if sess.weapon_rules.tactical_mode {
                                // `ApplyEntityDamageAndKnockback` (0x101131e0) height-based hitgroup selection
                                let (loc, _) = crate::frontend::map_view::tactical_hit_location_and_multiplier(
                                    exp_pos[2],
                                    sess.feet_pos[2],
                                    crate::frontend::map_view::PLAYER_EYE_HEIGHT,
                                );
                                let max_dmg = sess.weapon_rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                                sess.tactical_organ_damage[loc] =
                                    (f32::from(sess.tactical_organ_damage[loc]) + splash_dmg as f32).min(max_dmg) as i16;
                            }
                            sess.health -= splash_dmg;
                            crate::frontend::map_view::apply_body_group_damage(
                                &mut sess.body_group_damage,
                                &mut sess.body_group_levels,
                                splash_dmg as f32,
                                None,
                            );
                            if sess.health <= 0 {
                                if is_self {
                                    sess.frags = sess.frags.saturating_sub(1);
                                    *death_msg = Some(sub_menu.localization.get_or("MOD19", b"Killed by own explosion.").to_vec());
                                } else {
                                    let mod_key = match widx {
                                        3 => "MOD6",
                                        5 => "MOD8",
                                        6 => "MOD9",
                                        _ => "MOD2",
                                    };
                                    *death_msg = Some(sub_menu.localization.get_or(mod_key, b"Killed by an explosion.").to_vec());
                                }
                                begin_player_death(map, sess, sfx, game_options, cam_yaw, false);
                            } else {
                                play_player_pain_sound(sfx, sess);
                            }
                        }
                    }
                }
            }

            // The visual cloud starts on impact; the volume's think clock starts there too.
            let mut active = std::mem::take(&mut sess.sonic_clouds);
            active.sort_by_key(|cloud| cloud.slot);
            active.retain_mut(|cloud| {
                use crate::frontend::map_view::{SonicStage, WorldEffectKind};
                let Some((event, _, dt)) = cloud.step(impact_time, dt, sess.weapon_rules.sonic_life_time) else { return true };
                match event {
                    SonicStage::Damage => cloud.trace(map),
                    SonicStage::Burst => {
                        map.spawn_world_effect(WorldEffectKind::ShockWave, cloud.origin, None, now_sec);
                        sfx.play_at("weapon/supersonic/expl.wav", cloud.origin, 1.0);
                    }
                    SonicStage::Wait => return true,
                    SonicStage::Wind => {}
                    SonicStage::Remove => return false,
                }
                cloud.grenades(map, event, dt, &sess.weapon_rules, &mut sess.projectiles);
                for broken_pos in cloud.objects(map, event, &sess.weapon_rules) {
                    play_breakable_sound(sfx, map, broken_pos);
                }
                cloud.bots(map, event, dt, &sess.weapon_rules, alive_before_player_fire);
                if sess.health > 0 && !sess.noclip {
                    let (raw, quake, duration) = cloud.affect(map, event, 0, sess.feet_pos, &mut sess.velocity,
                        &mut sess.on_ground, (!sess.god).then_some(&mut sess.armor), dt, &sess.weapon_rules);
                    if sess.knockback_time == 0. && sess.landing_time == 0. {
                        sess.knockback_time = duration;
                    }
                    if quake > 0.0 {
                        // Approximate conversion from player-state flQuakeKick to native view recoil.
                        sess.recoil_kick = sess.recoil_kick.max((quake / 400.0).min(8.0));
                    }
                    let take = if sess.god { 0 } else { raw };
                    if take > 0 {
                        sess.health -= take;
                        crate::frontend::map_view::apply_body_group_damage(
                            &mut sess.body_group_damage, &mut sess.body_group_levels, take as f32, None);
                        if sess.weapon_rules.tactical_mode {
                            let cap = sess.weapon_rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                            sess.tactical_organ_damage[0] = (sess.tactical_organ_damage[0] as f32 + take as f32).min(cap) as i16;
                        }
                        if sess.health <= 0 {
                            if let Some(owner) = cloud.owner {
                                if let Some(bot) = map.bots.get_mut(owner) {
                                    bot.frags = bot.frags.saturating_add(1);
                                }
                            } else {
                                sess.frags = sess.frags.saturating_sub(1);
                                *death_msg = Some(sub_menu.localization.get_or("MOD19", b"Killed by own explosion.").to_vec());
                            }
                            begin_player_death(map, sess, sfx, game_options, cam_yaw, false);
                        }
                    }
                }
                true
            });
            sess.sonic_clouds = active;
            map.entity_slots.finish_frame(impact_time, sess.projectiles.iter().filter_map(|p| p.clock.slot)
                .chain(sess.sonic_clouds.iter().map(|c| c.slot))
                .chain(map.pickups.iter().filter_map(|p| p.entity_slot)));

}
