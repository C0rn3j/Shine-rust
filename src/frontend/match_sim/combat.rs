//! Shared combat damage, deaths, human/bot telefrags, bot result application, and pickups.

use crate::engine::sim::{
    ActorId, GameplayEvent, PickupEventKind, PlayerId, ScoreChangeReason,
};
use crate::frontend::map_view::{
    apply_armor_absorption, apply_body_group_damage, is_robotic_player_model, BotStepResult,
    MapWorld, PickupKind, PowerupKind, WeaponRulesOverrides, PLAYER_HEIGHT,
    PLAYER_RADIUS,
};

use super::state::{team_frag_delta, DeathCamera, MatchState, PlayerState};
use super::weapons::{request_weapon_switch, weapon_ammo_slot};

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

/// Applies raw damage with armor + tactical location/bleed handling. Returns final HP loss.
pub(super) fn apply_player_damage_raw(
    player: &mut PlayerState,
    raw_damage: i32,
    rules: &WeaponRulesOverrides,
    hit_pos: Option<[f32; 3]>,
    _hit_dir: Option<[f32; 3]>,
) -> i32 {
    if raw_damage <= 0 || player.god || player.health <= 0 {
        return 0;
    }
    let view_height = player.eye_height();
    let (loc, mult) = if rules.tactical_mode {
        let hit_z = hit_pos
            .map(|p| p[2])
            .unwrap_or(player.feet_pos[2] + view_height * 0.75);
        crate::frontend::map_view::tactical_hit_location_and_multiplier(
            hit_z,
            player.feet_pos[2],
            view_height,
        )
    } else {
        (0, 1.0)
    };
    let absorbed = apply_armor_absorption(raw_damage, &mut player.armor, rules.tactical_mode, loc);
    let take = (raw_damage - absorbed).max(0);
    let final_dmg = if rules.tactical_mode && take > 0 {
        ((take as f32) * mult).round().max(1.0) as i32
    } else {
        take
    };
    player.health -= final_dmg;
    if take > 0 {
        apply_body_group_damage(
            &mut player.body_group_damage,
            &mut player.body_group_levels,
            take as f32,
            None,
        );
    }
    if rules.tactical_mode && take > 0 && loc < 4 {
        let max_bleed = rules.tct_max_organ_piersing.clamp(0.0, i8::MAX as f32);
        let max_dmg = rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
        player.tactical_bleed[loc] =
            (f32::from(player.tactical_bleed[loc]) + take as f32).min(max_bleed) as i8;
        player.tactical_organ_damage[loc] =
            (f32::from(player.tactical_organ_damage[loc]) + take as f32).min(max_dmg) as i16;
    }
    final_dmg
}

/// Transitions a player into the dead state and emits [`GameplayEvent::PlayerDied`].
#[allow(clippy::too_many_arguments)]
pub fn begin_player_death(
    map: &mut MapWorld,
    player_id: PlayerId,
    player: &mut PlayerState,
    yaw: f32,
    drowned: bool,
    mod_key: &'static str,
    fallback_msg: &'static [u8],
    attacker_name: Option<Vec<u8>>,
    events: &mut Vec<GameplayEvent>,
) {
    let is_robot = is_robotic_player_model(&player.player_model);
    player.deaths = player.deaths.saturating_add(1);
    map.drop_weapon_at(
        player.feet_pos,
        player.active_weapon,
        player.ammo[player.active_weapon],
    );
    player.death_gibbed = player.health <= -50;
    if player.death_gibbed {
        map.entity_slots.gib_event();
    }
    player.death_raw_health = player.health;
    player.health = 0;
    player.velocity = [0.0; 3];
    player.weapon_fire_animation = None;
    player.death_cam = Some(DeathCamera { elapsed: 0.0, yaw });
    events.push(GameplayEvent::PlayerDied {
        player_id,
        pos: player.feet_pos,
        yaw_deg: yaw,
        gibbed: player.death_gibbed,
        drowned,
        is_robot,
        deaths: player.deaths,
        mod_key,
        fallback_msg,
        attacker_name,
    });
}

/// Applies respawn telefrags against both bots AND other living human players.
pub(super) fn apply_player_respawn_telefrags(
    map: &mut MapWorld,
    match_state: &mut MatchState,
    respawner_id: PlayerId,
    feet: [f32; 3],
    team_game: bool,
    events: &mut Vec<GameplayEvent>,
) -> Vec<Vec<u8>> {
    let (respawner_name, respawner_team) = {
        let p = match_state.players.get(respawner_id).unwrap();
        (p.name.as_bytes().to_vec(), p.team)
    };
    let mut victims = Vec::new();
    let mut frag_delta = 0i32;

    // 1. Bots
    let bot_telefrags = map.telefrag_bots_at(feet);
    for idx in bot_telefrags {
        let bname = map.bots[idx]
            .roster
            .option(b"n")
            .unwrap_or(&map.bots[idx].roster.logic)
            .to_vec();
        victims.push(bname);
        frag_delta += 1;
    }

    // 2. Other living human players
    let other_ids: Vec<PlayerId> = match_state
        .players
        .iter()
        .filter(|(id, p)| {
            *id != respawner_id
                && p.health > 0
                && (p.feet_pos[0] - feet[0]).abs() < PLAYER_RADIUS * 2.0
                && (p.feet_pos[1] - feet[1]).abs() < PLAYER_RADIUS * 2.0
                && p.feet_pos[2] < feet[2] + PLAYER_HEIGHT
                && p.feet_pos[2] + PLAYER_HEIGHT > feet[2]
        })
        .map(|(id, _)| id)
        .collect();
    for vid in other_ids {
        let victim = match_state.players.get_mut(vid).unwrap();
        let vname = victim.name.as_bytes().to_vec();
        let vteam = victim.team;
        let vyaw = victim.aim_yaw_deg;
        victim.health = -100; // Always gib on telefrag
        begin_player_death(
            map,
            vid,
            victim,
            vyaw,
            false,
            "MOD16",
            b"was telefragged",
            Some(respawner_name.clone()),
            events,
        );
        victims.push(vname);
        frag_delta += team_frag_delta(team_game, respawner_team, vteam);
    }

    if !victims.is_empty() {
        let respawner = match_state.players.get_mut(respawner_id).unwrap();
        respawner.frags = respawner.frags.saturating_add(frag_delta);
        events.push(GameplayEvent::ScoreChanged {
            actor: ActorId::Player(respawner_id),
            delta: frag_delta,
            new_frags: respawner.frags,
            reason: ScoreChangeReason::Telefrag { count: victims.len() },
        });
    }
    victims
}

/// Applies a single pickup to a player and emits [`GameplayEvent::PickupCollected`].
pub(super) fn apply_pickup_to_player(
    map: &MapWorld,
    player_id: PlayerId,
    player: &mut PlayerState,
    item: PickupKind,
    rules: &WeaponRulesOverrides,
    auto_switch_weapon: bool,
    events: &mut Vec<GameplayEvent>,
) {
    let icon_name = item.simple_icon_name();
    match item {
        PickupKind::Health { amount, overheal } => {
            if rules.tactical_mode && !rules.tct_healthitem_in_tactical {
                return;
            }
            let cap = if overheal { 200 } else { 100 };
            player.health = (player.health + amount).min(cap);
            if rules.tactical_mode {
                player.tactical_bleed = [0; 4];
                player.tactical_bleed_accum = 0.0;
                player.tactical_bleed_drop_timer = 0.0;
                player.tactical_organ_damage = [0; 4];
            }
            events.push(GameplayEvent::PickupCollected {
                player_id,
                kind: PickupEventKind::Health { amount },
                icon_name,
            });
        }
        PickupKind::Armor { amount, max_armor } => {
            player.armor = (player.armor + amount).min(max_armor);
            events.push(GameplayEvent::PickupCollected {
                player_id,
                kind: PickupEventKind::Armor,
                icon_name,
            });
        }
        PickupKind::Weapon { weapon_idx, ammo_amount } => {
            if weapon_idx < 9 {
                player.owned_weapons[weapon_idx] = true;
                let slot = weapon_ammo_slot(weapon_idx);
                let cap = PickupKind::max_ammo_for_weapon(weapon_idx);
                let grant = if weapon_idx == 8 { rules.sonic_shot_size } else { ammo_amount };
                player.ammo[slot] = (player.ammo[slot] + grant).min(cap);
                if auto_switch_weapon {
                    let ft = map.view_weapon_frame_time(player.active_weapon);
                    if request_weapon_switch(player, weapon_idx, ft) {
                        events.push(GameplayEvent::WeaponSwitchStarted {
                            player_id,
                            target: weapon_idx,
                        });
                    }
                }
                events.push(GameplayEvent::PickupCollected {
                    player_id,
                    kind: PickupEventKind::Weapon { weapon_idx },
                    icon_name,
                });
            }
        }
        PickupKind::Ammo { weapon_idx, amount } => {
            if weapon_idx < 9 {
                let slot = weapon_ammo_slot(weapon_idx);
                let cap = PickupKind::max_ammo_for_weapon(weapon_idx);
                player.ammo[slot] = (player.ammo[slot] + amount).min(cap);
                events.push(GameplayEvent::PickupCollected {
                    player_id,
                    kind: PickupEventKind::Ammo,
                    icon_name,
                });
            }
        }
        PickupKind::Powerup(kind) => match kind {
            PowerupKind::Fatality => {
                player.fatality_timer = 20.0;
                events.push(GameplayEvent::PickupCollected {
                    player_id,
                    kind: PickupEventKind::Powerup,
                    icon_name,
                });
            }
            PowerupKind::Protector => {
                player.protector_timer = 20.0;
                player.protector_regen_timer = 0.0;
                events.push(GameplayEvent::PickupCollected {
                    player_id,
                    kind: PickupEventKind::Powerup,
                    icon_name,
                });
            }
            PowerupKind::Boomer => {
                player.boomer_timer = 20.0;
                events.push(GameplayEvent::PickupCollected {
                    player_id,
                    kind: PickupEventKind::Powerup,
                    icon_name,
                });
            }
            PowerupKind::Pack => {
                player.medipacks += 1;
                events.push(GameplayEvent::PickupCollected {
                    player_id,
                    kind: PickupEventKind::Medipack,
                    icon_name,
                });
            }
        },
        PickupKind::Medipack => {
            player.medipacks += 1;
            events.push(GameplayEvent::PickupCollected {
                player_id,
                kind: PickupEventKind::Medipack,
                icon_name,
            });
        }
    }
}

/// Applies bot projectiles, kills, shots, spawns, and bot-to-human damage routed by `PlayerId`.
pub(super) fn apply_bot_results_to_match(
    map: &mut MapWorld,
    match_state: &mut MatchState,
    bot_attacks: BotStepResult,
    events: &mut Vec<GameplayEvent>,
) {
    let rules = match_state.weapon_rules.clone();
    for mut proj in bot_attacks.projectiles {
        proj.id = match_state.entity_ids.allocate();
        proj.owner_actor = proj
            .owner_bot
            .and_then(|b| map.bots.get(b))
            .map(|bot| ActorId::Bot(bot.entity_id));
        match_state.projectiles.push(proj);
    }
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
    for (attacker, target_pid, raw_bot_damage, exact_hit) in bot_attacks.human_damage {
        let Some(p) = match_state.players.get_mut(target_pid) else {
            continue;
        };
        if p.god || p.health <= 0 {
            continue;
        }
        let bot_damage = ((raw_bot_damage as f32) * rules.bot_damage_factor).round().max(0.0) as i32;
        if bot_damage <= 0 {
            continue;
        }
        let is_robot = is_robotic_player_model(&p.player_model);
        let dir_from_bot = [
            p.feet_pos[0] - map.bots[attacker].feet[0],
            p.feet_pos[1] - map.bots[attacker].feet[1],
            p.feet_pos[2] - map.bots[attacker].feet[2],
        ];
        let dlen = (dir_from_bot[0] * dir_from_bot[0] + dir_from_bot[1] * dir_from_bot[1])
            .sqrt()
            .max(1e-4);
        let yaw_rad = p.aim_yaw_deg.to_radians();
        let fwd_x = -yaw_rad.sin();
        let fwd_y = yaw_rad.cos();
        let rgt_x = yaw_rad.cos();
        let rgt_y = yaw_rad.sin();
        let nx = -dir_from_bot[0] / dlen;
        let ny = -dir_from_bot[1] / dlen;
        let fwd_dot = (nx * fwd_x + ny * fwd_y).max(0.1);
        let rgt_dot = nx * rgt_x + ny * rgt_y;
        let hp_scale = if p.health < 40 { 1.0 } else { 40.0 / p.health as f32 };
        let dmg_amt = (bot_damage as f32 * hp_scale).clamp(5.0, 10.0);
        let screen_blood = Some((dmg_amt, [(-rgt_dot / fwd_dot).clamp(-1.0, 1.0), 0.0]));

        let scaled_bot_dmg = if p.boomer_timer > 0.0 { bot_damage * 2 } else { bot_damage };
        let view_height = p.eye_height();
        let (loc, mult) = if rules.tactical_mode {
            crate::frontend::map_view::tactical_hit_location_and_multiplier(
                exact_hit[2],
                p.feet_pos[2],
                view_height,
            )
        } else {
            (0, 1.0)
        };
        let absorbed = apply_armor_absorption(scaled_bot_dmg, &mut p.armor, rules.tactical_mode, loc);
        let take = (scaled_bot_dmg - absorbed).max(0);
        let final_dmg = if rules.tactical_mode && take > 0 {
            ((take as f32) * mult).round().max(1.0) as i32
        } else {
            take
        };
        let directional_kick = if final_dmg > 0 {
            Some(crate::frontend::map_view::compute_directional_damage_kick(
                p.health,
                final_dmg,
                Some(map.bots[attacker].feet),
                p.feet_pos,
                p.aim_yaw_deg,
                p.aim_pitch_deg,
            ))
        } else {
            None
        };
        p.health -= final_dmg;
        if final_dmg > 0 && take > 0 {
            let body_group = crate::frontend::map_view::hit_group_for_bot_hit(
                exact_hit,
                p.feet_pos,
                p.aim_yaw_deg + 90.0,
                view_height,
            );
            apply_body_group_damage(
                &mut p.body_group_damage,
                &mut p.body_group_levels,
                take as f32,
                Some(body_group),
            );
        }
        if rules.tactical_mode && take > 0 && loc < 4 {
            let max_bleed = rules.tct_max_organ_piersing.clamp(0.0, i8::MAX as f32);
            let max_dmg = rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
            p.tactical_bleed[loc] =
                (f32::from(p.tactical_bleed[loc]) + take as f32).min(max_bleed) as i8;
            p.tactical_organ_damage[loc] =
                (f32::from(p.tactical_organ_damage[loc]) + take as f32).min(max_dmg) as i16;
        }
        if p.health <= 0 {
            let kpos = map.bots[attacker].feet;
            let killer_yaw =
                (kpos[1] - p.feet_pos[1]).atan2(kpos[0] - p.feet_pos[0]).to_degrees() - 90.0;
            let kname = map.bots[attacker]
                .roster
                .option(b"n")
                .unwrap_or(&map.bots[attacker].roster.logic)
                .to_vec();
            let mod_key = mod_key_for_bot_weapon(map.bots[attacker].active_weapon);
            begin_player_death(
                map,
                target_pid,
                p,
                killer_yaw,
                false,
                mod_key,
                b"killed",
                Some(kname),
                events,
            );
            map.bots[attacker].frags = map.bots[attacker].frags.saturating_add(1);
        } else {
            events.push(GameplayEvent::PlayerDamaged {
                player_id: target_pid,
                damage: final_dmg,
                remaining_health: p.health,
                hit_pos: (final_dmg > 0).then_some(exact_hit),
                hit_dir: (final_dmg > 0).then_some(dir_from_bot),
                directional_kick,
                screen_blood,
                drowned: false,
                is_robot,
            });
        }
    }
    for (sound, pos) in bot_attacks.surface_sounds {
        events.push(GameplayEvent::BotSurfaceSound { sound, pos });
    }
}

/// Applies tactical bleeding, hurt triggers, and liquid/drowning hazards to one player.
pub(super) fn step_player_hazards(
    map: &mut MapWorld,
    player_id: PlayerId,
    p: &mut PlayerState,
    rules: &WeaponRulesOverrides,
    now: f32,
    dt: f32,
    events: &mut Vec<GameplayEvent>,
) {
    let cam_yaw = p.aim_yaw_deg;
    if !p.god && rules.tactical_mode && p.health > 0 {
        let bleed_dmg = crate::frontend::map_view::tactical_bleed_dps(&p.tactical_bleed, rules) * dt;
        if bleed_dmg > 0.0 {
            p.tactical_bleed_drop_timer =
                (p.tactical_bleed_drop_timer + bleed_dmg).min(rules.tct_drop_of_blood);
            if p.on_ground && p.tactical_bleed_drop_timer >= rules.tct_drop_of_blood {
                let is_robot = is_robotic_player_model(&p.player_model);
                events.push(GameplayEvent::TacticalBleedDrop {
                    player_id,
                    pos: [p.feet_pos[0], p.feet_pos[1], p.feet_pos[2] + 4.0],
                    is_robot,
                });
                p.tactical_bleed_drop_timer = 0.0;
            }
            p.tactical_bleed_accum += bleed_dmg;
            let whole = p.tactical_bleed_accum.floor() as i32;
            if whole > 0 {
                p.tactical_bleed_accum -= whole as f32;
                apply_body_group_damage(
                    &mut p.body_group_damage,
                    &mut p.body_group_levels,
                    whole as f32,
                    None,
                );
                p.health -= whole;
                if p.health <= 0 {
                    p.frags = p.frags.saturating_sub(1);
                    begin_player_death(
                        map, player_id, p, cam_yaw, false, "MOD1", b"Bled out.", None, events,
                    );
                }
            }
        }
    }
    if let Some(dmg) = p.apply_hurt_trigger(map, now, rules.tactical_mode) {
        if rules.tactical_mode {
            let cap = rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
            p.tactical_organ_damage[2] =
                (f32::from(p.tactical_organ_damage[2]) + dmg as f32).min(cap) as i16;
        }
        apply_body_group_damage(
            &mut p.body_group_damage,
            &mut p.body_group_levels,
            dmg as f32,
            None,
        );
        if p.health <= 0 {
            p.frags = p.frags.saturating_sub(1);
            p.hurt_cooldown = 0.5;
            begin_player_death(
                map, player_id, p, cam_yaw, false, "MOD1", b"Died in hazard.", None, events,
            );
        } else {
            let is_robot = is_robotic_player_model(&p.player_model);
            events.push(GameplayEvent::PlayerDamaged {
                player_id,
                damage: dmg,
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
    if let Some((dmg, drowned)) = p.apply_liquid_damage(map, now, rules.tactical_mode) {
        apply_body_group_damage(
            &mut p.body_group_damage,
            &mut p.body_group_levels,
            dmg as f32,
            None,
        );
        if !drowned && rules.tactical_mode && dmg > 0 {
            let cap = rules.tct_max_organ_damage.clamp(0.0, i16::MAX as f32);
            p.tactical_organ_damage[2] =
                (f32::from(p.tactical_organ_damage[2]) + dmg as f32).min(cap) as i16;
        }
        if p.health <= 0 {
            p.frags = p.frags.saturating_sub(1);
            let fallback: &'static [u8] = if drowned { b"Drowned." } else { b"Died in hazard." };
            begin_player_death(map, player_id, p, cam_yaw, drowned, "MOD1", fallback, None, events);
        } else {
            let is_robot = is_robotic_player_model(&p.player_model);
            events.push(GameplayEvent::PlayerDamaged {
                player_id,
                damage: dmg,
                remaining_health: p.health,
                hit_pos: None,
                hit_dir: None,
                directional_kick: None,
                screen_blood: None,
                drowned,
                is_robot,
            });
        }
    }
}
