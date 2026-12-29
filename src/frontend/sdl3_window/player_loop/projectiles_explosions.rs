use crate::engine::sim::{ActorId, GameplayEvent, PlayerCommand, PlayerId, ProjectileImpactKind};
use crate::frontend::map_view::{LoadedMap, Projectile, SonicCloud, SonicStage, PLAYER_EYE_HEIGHT};

use super::super::session::*;
use super::{begin_player_death, GameplayStepConfig};

#[allow(clippy::too_many_arguments)]
pub(super) fn step_projectiles_and_explosions(
    map: &mut LoadedMap,
    match_state: &mut MatchState,
    player_id: PlayerId,
    cmd: &PlayerCommand,
    dt: f32,
    cfg: GameplayStepConfig,
    alive_before_player_fire: &mut [bool],
    events: &mut Vec<GameplayEvent>,
) {
    let cam_yaw = cmd.aim_yaw_deg;
    let now_sec = cfg.sim_time_sec;
    let rules = match_state.weapon_rules.clone();

    let mut next_projectiles = Vec::with_capacity(match_state.projectiles.len());
    let mut explosions: Vec<(usize, [f32; 3], [f32; 3], Option<ActorId>, Option<usize>)> =
        Vec::new();
    let mut direct_bsp_hits: Vec<(usize, bool, usize, i32)> = Vec::new();
    let mut drained_projectiles = std::mem::take(&mut match_state.projectiles);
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
    let (player_health, player_feet, player_vel) = {
        let p = match_state.players.get(player_id).unwrap();
        (p.health, p.feet_pos, p.velocity)
    };
    while let Some(mut proj) = remainder.take().or_else(|| shots.next()) {
        let Some(slot) = proj.clock.slot else { continue };
        let dt = proj.dispatch_time(dt);
        let mut keep = |shot: Projectile| {
            if shot.clock.has_remainder() {
                remainder = Some(shot);
            } else {
                next_projectiles.push(shot);
            }
        };
        proj.in_water = (map.point_contents(proj.pos) & 0x38) != 0;
        if matches!(proj.weapon_idx, 3 | 5) && now_sec >= proj.next_trail_time {
            events.push(GameplayEvent::ProjectileTrail {
                weapon_idx: proj.weapon_idx,
                pos: proj.pos,
                in_water: proj.in_water,
            });
            proj.next_trail_time = now_sec + 0.05;
        }
        use crate::frontend::map_view::projectile::{
            begin_step, Contact, FlightSegment, ProjectileStep,
        };
        let old_pos = proj.pos;
        let flight = match begin_step(map, &mut proj, dt) {
            ProjectileStep::Fuse => {
                if proj.weapon_idx == 8 {
                    sonic_sources.insert(explosions.len(), slot);
                }
                events.push(GameplayEvent::ProjectileImpactVisual {
                    weapon_idx: proj.weapon_idx,
                    pos: proj.pos,
                    normal: [0.0, 0.0, 1.0],
                    kind: ProjectileImpactKind::Fuse,
                });
                explosions.push((
                    proj.weapon_idx,
                    proj.pos,
                    proj.color,
                    proj.owner_actor,
                    proj.owner_bot,
                ));
                match_state.entity_ids.free(proj.id);
                continue;
            }
            ProjectileStep::Teleport => {
                events.push(GameplayEvent::ProjectileTeleported { from: old_pos, to: proj.pos });
                keep(proj);
                continue;
            }
            ProjectileStep::Settled => {
                keep(proj);
                continue;
            }
            ProjectileStep::Flight(segment) => segment,
        };
        let FlightSegment { next_pos, delta, distance, proj_dir, wall_hit, bot_distance, .. } =
            flight;
        if proj.weapon_idx == 8 {
            let limit = if wall_hit.is_some() { bot_distance / distance.max(1e-6) } else { 1.0 };
            let player = (player_health > 0 && proj.owner_bot.is_some()).then_some(player_feet);
            let actor = map.sonic_actor_hit(proj.pos, next_pos, limit, proj.owner_bot, player);
            let dir = delta.map(|v| v / distance.max(1e-6));
            let range = actor.map_or(bot_distance, |p| {
                (0..3).map(|i| (p[i] - proj.pos[i]).powi(2)).sum::<f32>().sqrt()
            });
            let bsp_damage = rules.damages[6];
            let button = map.damage_button_ray(proj.pos, dir, range, bsp_damage);
            let breakable = map.damage_breakable_ray(proj.pos, dir, range, bsp_damage);
            if let Some((hit, true)) = breakable {
                events.push(GameplayEvent::BreakableDestroyed {
                    pos: hit,
                    custom_sound: map.take_last_break_sound(),
                });
            }
            if let Some(hit) = breakable.map(|b| b.0).or(button).or(actor) {
                sonic_sources.insert(explosions.len(), slot);
                explosions.push((8, hit, proj.color, proj.owner_actor, proj.owner_bot));
                match_state.entity_ids.free(proj.id);
            } else {
                match flight.finish(map, &mut proj) {
                    Contact::Sky => {
                        match_state.entity_ids.free(proj.id);
                    }
                    Contact::Move => keep(proj),
                    _ => {
                        sonic_sources.insert(explosions.len(), slot);
                        explosions.push((8, proj.pos, proj.color, proj.owner_actor, proj.owner_bot));
                        match_state.entity_ids.free(proj.id);
                    }
                }
            }
            continue;
        }
        let direct_damage = if matches!(proj.weapon_idx, 3 | 5) {
            1
        } else {
            rules.damages[proj.weapon_idx]
        };
        let player =
            (player_health > 0 && proj.owner_bot.is_some()).then_some((player_feet, player_vel));
        let actor = flight.actor_contact(map, &mut proj, player);
        if let Some((None, hit)) = actor {
            explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_actor, proj.owner_bot));
            match_state.entity_ids.free(proj.id);
            continue;
        }
        let bot_hit = actor.and_then(|(bot, hit)| bot.map(|i| (hit, map.bots[i].is_robotic())));
        let (breakable_hit, button_hit) = if bot_hit.is_none() {
            flight.brushes(map, &proj)
        } else {
            (None, None)
        };
        if let Some((hit, robotic)) = bot_hit {
            events.push(GameplayEvent::ProjectileImpactVisual {
                weapon_idx: proj.weapon_idx,
                pos: hit,
                normal: [-proj_dir[0], -proj_dir[1], -proj_dir[2]],
                kind: if robotic {
                    ProjectileImpactKind::BotOil
                } else {
                    ProjectileImpactKind::BotBlood
                },
            });
            explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_actor, proj.owner_bot));
            match_state.entity_ids.free(proj.id);
        } else if let Some((idx, _, hit)) = breakable_hit {
            let normal = [-proj_dir[0], -proj_dir[1], -proj_dir[2]];
            events.push(GameplayEvent::ProjectileImpactVisual {
                weapon_idx: proj.weapon_idx,
                pos: hit,
                normal,
                kind: ProjectileImpactKind::BrushOrSolid,
            });
            let exp_idx = explosions.len();
            if matches!(proj.weapon_idx, 5 | 6) {
                direct_bsp_hits.push((exp_idx, true, idx, rules.damages[proj.weapon_idx]));
            } else {
                let _ = map.damage_breakable_ray(proj.pos, proj_dir, bot_distance, direct_damage);
            }
            explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_actor, proj.owner_bot));
            match_state.entity_ids.free(proj.id);
        } else if let Some((idx, _, hit)) = button_hit {
            let normal = [-proj_dir[0], -proj_dir[1], -proj_dir[2]];
            events.push(GameplayEvent::ProjectileImpactVisual {
                weapon_idx: proj.weapon_idx,
                pos: hit,
                normal,
                kind: ProjectileImpactKind::BrushOrSolid,
            });
            let exp_idx = explosions.len();
            if matches!(proj.weapon_idx, 5 | 6) {
                direct_bsp_hits.push((exp_idx, false, idx, rules.damages[proj.weapon_idx]));
            } else {
                let _ = map.damage_button_ray(proj.pos, proj_dir, bot_distance, direct_damage);
            }
            explosions.push((proj.weapon_idx, hit, proj.color, proj.owner_actor, proj.owner_bot));
            match_state.entity_ids.free(proj.id);
        } else {
            match flight.finish(map, &mut proj) {
                Contact::Sky => {
                    match_state.entity_ids.free(proj.id);
                    continue;
                }
                Contact::Wall => {
                    let hit = proj.pos;
                    let normal = map.surface_normal_at_hit(
                        old_pos,
                        next_pos,
                        [-proj_dir[0], -proj_dir[1], -proj_dir[2]],
                    );
                    events.push(GameplayEvent::ProjectileImpactVisual {
                        weapon_idx: proj.weapon_idx,
                        pos: hit,
                        normal,
                        kind: ProjectileImpactKind::WallHyperblaster,
                    });
                    explosions.push((
                        proj.weapon_idx,
                        hit,
                        proj.color,
                        proj.owner_actor,
                        proj.owner_bot,
                    ));
                    match_state.entity_ids.free(proj.id);
                }
                Contact::Solid => {
                    let normal = map.surface_normal_at_hit(
                        old_pos,
                        next_pos,
                        [-proj_dir[0], -proj_dir[1], -proj_dir[2]],
                    );
                    events.push(GameplayEvent::ProjectileImpactVisual {
                        weapon_idx: proj.weapon_idx,
                        pos: proj.pos,
                        normal,
                        kind: ProjectileImpactKind::BrushOrSolid,
                    });
                    explosions.push((
                        proj.weapon_idx,
                        proj.pos,
                        proj.color,
                        proj.owner_actor,
                        proj.owner_bot,
                    ));
                    match_state.entity_ids.free(proj.id);
                }
                Contact::Expired => {
                    events.push(GameplayEvent::ProjectileImpactVisual {
                        weapon_idx: proj.weapon_idx,
                        pos: proj.pos,
                        normal: [0.0, 0.0, 1.0],
                        kind: ProjectileImpactKind::Expired,
                    });
                    explosions.push((
                        proj.weapon_idx,
                        proj.pos,
                        proj.color,
                        proj.owner_actor,
                        proj.owner_bot,
                    ));
                    match_state.entity_ids.free(proj.id);
                }
                contact => {
                    if matches!(contact, Contact::Bounce) {
                        events.push(GameplayEvent::ProjectileBounced { pos: proj.pos });
                    }
                    keep(proj);
                }
            }
        }
    }
    match_state.projectiles = next_projectiles;
    for pos in map.take_brass_sounds() {
        events.push(GameplayEvent::BrassBounceSound { pos });
    }
    for pos in map.take_gib_sounds() {
        events.push(GameplayEvent::GibBounceSound { pos });
    }

    for (exp_idx, (widx, exp_pos, color, owner_actor, owner_bot)) in
        explosions.into_iter().enumerate()
    {
        if widx == 8 {
            if let Some(mut cloud) = SonicCloud::spawn(
                &mut map.entity_slots,
                sonic_sources[&exp_idx],
                impact_time,
                exp_pos,
                owner_bot,
                &rules,
            ) {
                cloud.id = match_state.entity_ids.allocate();
                cloud.owner_actor = owner_actor;
                events.push(GameplayEvent::SonicCloudSpawned {
                    pos: exp_pos,
                    lifetime: rules.sonic_life_time,
                });
                match_state.sonic_clouds.push(cloud);
            }
            continue;
        } else if matches!(widx, 3 | 5 | 6) {
            let owner_boomer = match owner_actor {
                Some(ActorId::Player(pid)) => {
                    match_state.players.get(pid).is_some_and(|op| op.boomer_timer > 0.0)
                }
                Some(ActorId::Bot(eid)) => map
                    .bots
                    .iter()
                    .find(|bot| bot.entity_id == eid)
                    .is_some_and(|bot| bot.boomer_timer > 0.0),
                None => match owner_bot {
                    Some(b) => map.bots.get(b).is_some_and(|bot| bot.boomer_timer > 0.0),
                    None => match_state
                        .players
                        .get(player_id)
                        .is_some_and(|p| p.boomer_timer > 0.0),
                },
            };
            let (splash_r, base_splash_dmg) = match widx {
                3 => (rules.grenade_radius, rules.damages[widx]),
                5 => (rules.missile_radius, rules.damages[widx]),
                6 => (20.0, rules.damages[widx]),
                _ => unreachable!(),
            };
            let splash_dmg = if owner_boomer { base_splash_dmg * 4 } else { base_splash_dmg };
            let splash_kills =
                map.damage_bots_splash_with_rules(exp_pos, splash_r, splash_dmg, owner_bot, &rules);
            map.damage_player_corpses_splash(exp_pos, splash_r, splash_dmg);
            for broken_pos in map.damage_breakables_splash(exp_pos, splash_r, splash_dmg) {
                events.push(GameplayEvent::BreakableDestroyed {
                    pos: broken_pos,
                    custom_sound: map.take_last_break_sound(),
                });
            }
            map.damage_buttons_splash(exp_pos, splash_r, splash_dmg);
            for &(_, is_brk, target_idx, base_direct_dmg) in
                direct_bsp_hits.iter().filter(|e| e.0 == exp_idx)
            {
                let direct_dmg = if owner_boomer { base_direct_dmg * 4 } else { base_direct_dmg };
                if is_brk {
                    if let Some(broken_pos) =
                        map.damage_breakable_direct_if_alive(target_idx, exp_pos, direct_dmg)
                    {
                        events.push(GameplayEvent::BreakableDestroyed {
                            pos: broken_pos,
                            custom_sound: map.take_last_break_sound(),
                        });
                    }
                } else {
                    map.damage_button_direct_if_alive(target_idx, direct_dmg);
                }
            }
            for (attacker, target) in splash_kills {
                let attacker_name = map.bots[attacker]
                    .roster
                    .option(b"n")
                    .unwrap_or(&map.bots[attacker].roster.logic)
                    .to_vec();
                let self_kill = attacker == target;
                let victim_name = if self_kill {
                    attacker_name.clone()
                } else {
                    map.bots[target]
                        .roster
                        .option(b"n")
                        .unwrap_or(&map.bots[target].roster.logic)
                        .to_vec()
                };
                events.push(GameplayEvent::BotKilled {
                    attacker_name,
                    victim_name,
                    weapon_idx: widx,
                    self_kill,
                });
            }
        }
        events.push(GameplayEvent::Explosion {
            weapon_idx: widx,
            pos: exp_pos,
            color,
            owner: owner_actor,
            owner_bot,
        });

        let owner_boomer = match owner_actor {
            Some(ActorId::Player(pid)) => {
                match_state.players.get(pid).is_some_and(|op| op.boomer_timer > 0.0)
            }
            Some(ActorId::Bot(eid)) => map
                .bots
                .iter()
                .find(|bot| bot.entity_id == eid)
                .is_some_and(|bot| bot.boomer_timer > 0.0),
            None => match owner_bot {
                Some(b) => map.bots.get(b).is_some_and(|bot| bot.boomer_timer > 0.0),
                None => match_state
                    .players
                    .get(player_id)
                    .is_some_and(|p| p.boomer_timer > 0.0),
            },
        };
        let p = match_state.players.get_mut(player_id).unwrap();
        if p.health > 0 && matches!(widx, 3 | 5 | 6) {
            let is_self = owner_actor == Some(ActorId::Player(player_id))
                || (owner_actor.is_none() && owner_bot.is_none());
            let (splash_r, base_splash_dmg) = match widx {
                3 => (rules.grenade_radius, rules.damages[widx]),
                5 => (rules.missile_radius, rules.damages[widx]),
                6 => (20.0, rules.damages[widx]),
                _ => unreachable!(),
            };
            let splash_dmg_in = if owner_boomer { base_splash_dmg * 4 } else { base_splash_dmg };
            if let Some((raw_splash, vel_delta, duration)) = map.player_splash_damage_and_knockback(
                exp_pos,
                splash_r,
                splash_dmg_in,
                p.feet_pos,
                is_self,
                p.boomer_timer > 0.0,
                &rules,
            ) {
                if p.knockback_time == 0. {
                    p.knockback_time = duration;
                }
                p.velocity[0] += vel_delta[0];
                p.velocity[1] += vel_delta[1];
                p.velocity[2] += vel_delta[2];
                if vel_delta[2] > 50.0 {
                    p.on_ground = false;
                }
                let raw_splash = if p.god { 0 } else { raw_splash };
                let absorbed = crate::frontend::map_view::apply_armor_absorption(
                    raw_splash,
                    &mut p.armor,
                    rules.tactical_mode,
                    0,
                );
                let splash_dmg = (raw_splash - absorbed).max(0);
                if splash_dmg > 0 {
                    if rules.tactical_mode {
                        let (loc, _) = crate::frontend::map_view::tactical_hit_location_and_multiplier(
                            exp_pos[2],
                            p.feet_pos[2],
                            PLAYER_EYE_HEIGHT,
                        );
                        let max_dmg = rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                        p.tactical_organ_damage[loc] =
                            (f32::from(p.tactical_organ_damage[loc]) + splash_dmg as f32)
                                .min(max_dmg) as i16;
                    }
                    p.health -= splash_dmg;
                    crate::frontend::map_view::apply_body_group_damage(
                        &mut p.body_group_damage,
                        &mut p.body_group_levels,
                        splash_dmg as f32,
                        None,
                    );
                    if p.health <= 0 {
                        let (mod_key, fallback): (&'static str, &'static [u8]) = if is_self {
                            p.frags = p.frags.saturating_sub(1);
                            ("MOD19", b"Killed by own explosion.")
                        } else {
                            let mk = match widx {
                                3 => "MOD6",
                                5 => "MOD8",
                                6 => "MOD9",
                                _ => "MOD2",
                            };
                            (mk, b"Killed by an explosion.")
                        };
                        begin_player_death(
                            map,
                            player_id,
                            p,
                            cam_yaw,
                            false,
                            mod_key,
                            fallback,
                            None,
                            events,
                        );
                    } else {
                        let is_robot =
                            crate::frontend::map_view::is_robotic_player_model(&p.player_model);
                        events.push(GameplayEvent::PlayerDamaged {
                            player_id,
                            damage: splash_dmg,
                            remaining_health: p.health,
                            hit_pos: None,
                            hit_dir: None,
                            directional_kick: None,
                            screen_blood: None,
                            drowned: false,
                            is_robot,
                        });
                    }
                }
            }
        }
    }

    let mut active = std::mem::take(&mut match_state.sonic_clouds);
    active.sort_by_key(|cloud| cloud.slot);
    let mut freed_clouds = Vec::new();
    let entity_ids = &mut match_state.entity_ids;
    let p = match_state.players.get_mut(player_id).unwrap();
    active.retain_mut(|cloud| {
        let Some((event, _, dt)) = cloud.step(impact_time, dt, rules.sonic_life_time) else {
            return true;
        };
        match event {
            SonicStage::Damage => cloud.trace(map),
            SonicStage::Burst => {
                events.push(GameplayEvent::SonicBurst { pos: cloud.origin });
            }
            SonicStage::Wait => return true,
            SonicStage::Wind => {}
            SonicStage::Remove => {
                freed_clouds.push(cloud.id);
                return false;
            }
        }
        cloud.grenades(map, event, dt, &rules, &mut match_state.projectiles);
        for broken_pos in cloud.objects(map, event, &rules) {
            events.push(GameplayEvent::BreakableDestroyed {
                pos: broken_pos,
                custom_sound: map.take_last_break_sound(),
            });
        }
        cloud.bots(map, event, dt, &rules, alive_before_player_fire);
        if p.health > 0 && !p.noclip {
            let (raw, quake, duration) = cloud.affect(
                map,
                event,
                0,
                p.feet_pos,
                &mut p.velocity,
                &mut p.on_ground,
                (!p.god).then_some(&mut p.armor),
                dt,
                &rules,
            );
            if p.knockback_time == 0. && p.landing_time == 0. {
                p.knockback_time = duration;
            }
            if quake > 0.0 {
                events.push(GameplayEvent::SonicQuake { player_id, quake });
            }
            let take = if p.god { 0 } else { raw };
            if take > 0 {
                p.health -= take;
                crate::frontend::map_view::apply_body_group_damage(
                    &mut p.body_group_damage,
                    &mut p.body_group_levels,
                    take as f32,
                    None,
                );
                if rules.tactical_mode {
                    let cap = rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
                    p.tactical_organ_damage[0] =
                        (p.tactical_organ_damage[0] as f32 + take as f32).min(cap) as i16;
                }
                if p.health <= 0 {
                    let (mod_key, fallback): (&'static str, &'static [u8]) =
                        if let Some(owner) = cloud.owner {
                            if let Some(bot) = map.bots.get_mut(owner) {
                                bot.frags = bot.frags.saturating_add(1);
                            }
                            ("MOD10", b"")
                        } else {
                            p.frags = p.frags.saturating_sub(1);
                            ("MOD19", b"Killed by own explosion.")
                        };
                    begin_player_death(
                        map,
                        player_id,
                        p,
                        cam_yaw,
                        false,
                        mod_key,
                        fallback,
                        None,
                        events,
                    );
                }
            }
        }
        true
    });
    for id in freed_clouds {
        entity_ids.free(id);
    }
    match_state.sonic_clouds = active;
    map.entity_slots.finish_frame(
        impact_time,
        match_state
            .projectiles
            .iter()
            .filter_map(|p| p.clock.slot)
            .chain(match_state.sonic_clouds.iter().map(|c| c.slot))
            .chain(map.pickups.iter().filter_map(|p| p.entity_slot)),
    );
}
