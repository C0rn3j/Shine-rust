//! Unit tests for weapon switching, fire events, damage traces, and match rules.

use std::path::Path;
use super::*;

#[cfg(test)]
#[test]
fn weapon_cycle_skips_empty_weapons_matching_og_weapnext_weapprev() {
    // Both shipped DM profiles override the DLL's 20-cell default.
    let rules = crate::frontend::map_view::WeaponRulesOverrides {
        sonic_shot_size: 100, ..Default::default()
    };
    let owned = [true, true, true, false, false, false, true, false, true];
    let mut ammo = [999, 0, 5, 0, 0, 0, 50, 0, 0];
    // From Pistol (0) forward: skip empty MG (1) -> Shotgun (2)
    assert_eq!(cycle_owned_weapon_with_ammo(&owned, &ammo, 0, true, &rules), Some(2));
    // From HyperBlaster (6) forward: skip Sonic (8) since cells 50 < 100 -> wrap to Pistol (0)
    assert_eq!(cycle_owned_weapon_with_ammo(&owned, &ammo, 6, true, &rules), Some(0));
    // From Pistol (0) backward: skip Sonic (8) -> HyperBlaster (6)
    assert_eq!(cycle_owned_weapon_with_ammo(&owned, &ammo, 0, false, &rules), Some(6));
    // With 100 cells, Sonic (8) becomes eligible
    ammo[6] = 100;
    assert_eq!(cycle_owned_weapon_with_ammo(&owned, &ammo, 6, true, &rules), Some(8));
    assert_eq!(cycle_owned_weapon_with_ammo(&owned, &ammo, 0, false, &rules), Some(8));
}

#[cfg(test)]
#[test]
fn machinegun_and_elektra_release_wait_for_startup_completion() {
    let ft = 0.033;
    // MachineGun stays in startup until 2 * ft (frame 22 OnMachineGunReadyEvent)
    let mut fire = Some((1, 0.5 * ft));
    let mut release = None;
    advance_machinegun_release(&mut fire, &mut release, 1, false, 10, 0.01, ft);
    assert_eq!((fire, release), (Some((1, 0.5 * ft)), None));
    fire = Some((1, 2.0 * ft));
    advance_machinegun_release(&mut fire, &mut release, 1, false, 10, 0.01, ft);
    assert_eq!((fire, release), (None, Some(0.0)));

    // Elektra stays in startup until 10 * ft (frame 30 OnElektraStartLoopAnim)
    let mut fire = Some((7, 5.0 * ft));
    let mut release = None;
    advance_elektra_release(&mut fire, &mut release, 7, false, 10, 0.01, ft);
    assert_eq!((fire, release), (Some((7, 5.0 * ft)), None));
    fire = Some((7, 10.0 * ft));
    advance_elektra_release(&mut fire, &mut release, 7, false, 10, 0.01, ft);
    assert_eq!((fire, release), (None, Some(0.0)));
}

#[cfg(test)]
fn test_player_session() -> ActiveGameSession {
    ActiveGameSession {
        mission_title: String::new(),
        task_type: String::new(),
        score_limit: None,
        time_limit_secs: None,
        mission_index: None,
        briefing_text: None,
        match_result: None,
        match_end_reason: None,
        announcement_remaining: 0.0,
        ctf: None,
        team_score_audio: crate::engine::ctf::TeamScoreAudio::default(),
        deathmatch_score_audio: crate::engine::ctf::DeathmatchScoreAudio::default(),
        bot_skill: 5,
        feet_pos: [0.0; 3],
        velocity: [0.0; 3],
        on_ground: true,
        knockback_time: 0.,
        landing_time: 0.,
        noclip: false,
        god: false,
        notarget: false,
        fly: false,
        health: 100,
        deaths: 0,
        frags: 0,
        armor: 0,
        active_weapon: 2,
        owned_weapons: [true, true, true, true, false, false, true, true, false],
        ammo: [999, 50, 10, 6, 0, 0, 50, 50, 0],
        fire_cooldown: 0.5,
        recoil_kick: 0.0,
        weapon_fire_animation: Some((2, 0.1)),
        elektra_release_elapsed: None,
        machinegun_release_elapsed: None,
        hyperblaster_release_elapsed: None,
        hyperblaster_events: None,
        machinegun_events: None,
        elektra_events: None,
        muzzle_flash_timer: 0.0,
        last_hud_shot: None,
        projectiles: Vec::new(),
        impacts: Vec::new(),
        hurt_cooldown: 0.0,
        teleport_cooldown: 0.0,
        jumppad_cooldown: 0.0,
        player_model: Vec::new(),
        water_level: 0,
        underwater_sound_timer: 0.0,
        air_deadline: 20.0,
        liquid_pain_until: 0.0,
        drown_damage: 2,
        step_sound_cooldown: 0.0,
        pain_sound_cooldown: 0.0,
        brass_sound_timer: None,
        weapon_rules: crate::frontend::map_view::WeaponRulesOverrides::default(),
        sonic_clouds: Vec::new(),
        weapon_switch: None,
        pending_weapon_switch: None,
        weapon_hand: 0,
        v_gun_offset: [0.0; 3],
        tactical_bleed: [0; 4],
        tactical_bleed_accum: 0.0,
        tactical_bleed_drop_timer: 0.0,
        tactical_organ_damage: [0; 4],
        body_group_damage: [0.0; 8],
        body_group_levels: [0; 8],
        view_weapon_spring: ViewWeaponSpring::default(),
        medipacks: 0,
        boomer_timer: 0.0,
        protector_timer: 0.0,
        protector_regen_timer: 0.0,
        fatality_timer: 0.0,
        target_player_hint: None,
        damage_view_kick: (0.0, 0.0, 0.0),
        damage_indicator: None,
        weapon_bar_highlight_timer: 0.0,
        pickup_hud: Default::default(),
        zoom: ViewZoom::default(),
        match_elapsed: 0.0,
        third_person: false,
        bob_cycle: 0.0,
        bob_xy_speed: 0.0,
        previous_view: Default::default(),
        view_origin_spring: ViewOriginSpring::default(),
        view_origin_spring_offset: [0.0; 3],
        death_cam: None,
        respawn_input_locked: false,
        death_gibbed: false,
        death_raw_health: 0,
        spread_rng: 0x9e37_79b9,
    }
}

#[cfg(test)]
#[test]
fn mother_machine_pool_damage() {
    let data = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data"));
    if !data.join("Maps/tmm_dom.slv").is_file() { return; }
    let map = crate::frontend::map_view::load_slv_map("tmm_dom", &data.join("Maps"), Some(&data), |_| Some(1)).unwrap();
    let feet = [-600.0, 560.0, -600.0];
    assert_eq!(map.player_water_level([-600.0, 560.0, -556.0]), 2);
    assert_eq!(map.liquid_hazard_at(feet, 3), 0);
    // Recorded OG server clocks, 50 ms steps. The armored player survives
    // long enough for a trigger hit and drowning to coincide on tick 421.
    for (armor, mut now, death, expected) in [
        (0, 3.049998_f32, 388, (0, 0)),
        (100, 27.049873_f32, 501, (-2, 52)),
    ] {
        let mut s = test_player_session();
        s.reset_death_loadout();
        s.armor = armor;
        s.air_deadline = now + 20.0;
        s.feet_pos = feet;
        s.water_level = map.player_water_level(feet);
        for tick in 1..=death {
            now += 0.05;
            s.apply_hurt_trigger(&map, now);
            s.apply_liquid_damage(&map, now);
            if tick == 1 {
                assert_eq!((s.health, s.armor), if armor == 0 { (95, 0) } else { (98, 98) });
                assert_eq!(map.touch_hurt(feet, now, &mut 0, false), None);
            }
            if tick == 421 { assert_eq!((s.health, s.armor), (48, 58)); }
            assert_eq!(s.health <= 0, tick == death, "armor {armor}, tick {tick}");
        }
        assert_eq!((s.health, s.armor), expected);
    }
}

#[cfg(test)]
#[test]
#[ignore = "run python3 effectlab/liquid_damage.py --tmm"]
fn original_tmm_damage_trace() {
    let data = std::path::PathBuf::from(std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let map = crate::frontend::map_view::load_slv_map("tmm_dom", &data.join("Maps"), Some(&data), |_| Some(1)).unwrap();
    let trace = std::fs::read_to_string("target/effectlab/tmm-damage/damage.txt").unwrap();
    let mut rows = trace.lines();
    for (trial, armor) in [(58, 0), (59, 100)] {
        let mut s = test_player_session();
        s.reset_death_loadout();
        s.armor = armor;
        let mut now = 0.0;
        for tick in 0.. {
            let r: Vec<f32> = rows.next().expect("missing death").split_whitespace()
                .map(|v| v.parse().unwrap()).collect();
            assert_eq!((r[0], r[1]), (trial as f32, tick as f32));
            if tick == 0 { now = r[2]; } else { now += 0.05; }
            assert_eq!(now, r[2]);
            s.feet_pos = [r[3], r[4], r[5]];
            s.water_level = map.player_water_level(s.feet_pos);
            assert_eq!(s.water_level as f32, r[6]);
            assert_eq!(r[7], if tick == 0 { 0.0 } else { 32.0 });
            s.apply_hurt_trigger(&map, now);
            s.apply_liquid_damage(&map, now);
            assert_eq!((s.health as f32, s.armor as f32), (r[8], r[12]), "trial {trial} tick {tick}");
            if s.health <= 0 {
                println!("tmm_dom armor {armor}: death tick {tick}, HP {}, armor {}", s.health, s.armor);
                break;
            }
        }
    }
    assert!(rows.next().is_none());
}

#[cfg(test)]
#[test]
#[ignore = "run python3 effectlab/liquid_damage.py"]
fn original_liquid_damage_trace() {
    let data = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap();
    let dir = Path::new("target/effectlab/liquid-damage");
    let map = crate::frontend::map_view::load_slv_map("EffectLab", dir, Some(Path::new(&data)), |_| Some(1)).unwrap();
    let cases = std::fs::read_to_string(dir.join("cases.txt")).unwrap();
    let trace = std::fs::read_to_string(dir.join("damage.txt")).unwrap();
    assert_eq!(cases.lines().count(), 29);
    let mut rows = trace.lines();
    let mut failures = Vec::new();
    for (trial, case) in cases.lines().chain(cases.lines()).enumerate() {
        let fields: Vec<_> = case.split_whitespace().collect();
        let name = fields[0];
        let mask: u32 = fields[1].parse().unwrap();
        let level = match fields[2] { "112" => 3, "42" => 2, "12" => 1, _ => panic!("{case}") };
        let x: f32 = fields[3].parse().unwrap();
        let mut sess = test_player_session();
        sess.reset_death_loadout();
        let initial_armor = if trial < 29 { 0 } else { 100 };
        sess.armor = initial_armor;
        let mut hits = Vec::new();
        let mut tick = 0;
        let mut now = 0.0;
        let mut mismatch = None;
        loop {
            let r: Vec<f32> = rows.next().expect("missing death").split_whitespace()
                .map(|s| s.parse().unwrap()).collect();
            assert_eq!(r.len(), 13);
            assert!(r.iter().all(|v| v.is_finite()));
            assert_eq!((r[0], r[1]), (trial as f32, tick as f32));
            if tick == 0 {
                now = r[2];
                assert_eq!((r[6], r[8]), (0.0, 100.0));
            } else {
                now += 0.05;
                assert_eq!((r[3], r[4]), (x, 160.0), "{case}");
                assert_eq!((r[6], r[7]), (level as f32, mask as f32), "{case}");
            }
            assert_eq!(now, r[2], "{case} server clock {tick}");
            sess.feet_pos = [r[3], r[4], r[5]];
            sess.water_level = map.player_water_level(sess.feet_pos);
            assert_eq!(sess.water_level as f32, r[6], "{case} immersion {tick}");
            assert_eq!((map.point_contents([r[3], r[4], r[5]+1.0]) & 56) as f32, r[7], "{case}");
            if let Some((damage, _)) = sess.apply_liquid_damage(&map, now) {
                hits.push((tick, damage));
            }
            if (sess.health as f32, sess.armor as f32) != (r[8], r[12]) && mismatch.is_none() {
                mismatch = Some(format!("{case} initial armor {initial_armor} tick {tick}: HP/armor native {}/{}, OG {}/{}",
                    sess.health, sess.armor, r[8], r[12]));
            }
            if r[8] <= 0.0 { break; }
            tick += 1;
        }
        if let Some(error) = mismatch { failures.push(error); }
        println!("{name} depth {level} armor {initial_armor}: {hits:?} death tick {tick} ({:.2}s)", tick as f32 * 0.05);
    }
    assert!(rows.next().is_none());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[cfg(test)]
#[test]
fn is_team_game_and_task_type_aliases_match_og() {
    for dm in ["Deathmatch", "deathmatch", "DM", "dm"] {
        assert!(is_dm_task_type(dm), "{dm}");
        assert!(!is_tdm_task_type(dm), "{dm}");
        assert!(!is_team_game(dm), "{dm}");
    }
    for tdm in ["Team", "team", "TeamDeathmatch", "TeamDM", "TDM", "tdm"] {
        assert!(is_tdm_task_type(tdm), "{tdm}");
        assert!(is_team_game(tdm), "{tdm}");
        assert!(!is_dm_task_type(tdm), "{tdm}");
    }
    for mode in ["CTF", "ctf", "Domination", "domination", "Assault", "assault"] {
        assert!(is_team_game(mode), "{mode}");
        assert!(!is_dm_task_type(mode), "{mode}");
        assert!(!is_tdm_task_type(mode), "{mode}");
    }
    for non_team in ["ProtectRules", "FragsFromPlace", "FragToFlag", "BotSniper", "ProtectFriend", ""] {
        assert!(!is_team_game(non_team), "{non_team}");
        assert!(!is_dm_task_type(non_team), "{non_team}");
        assert!(!is_tdm_task_type(non_team), "{non_team}");
    }
}

#[cfg(test)]
#[test]
#[ignore = "run python3 effectlab/weapon_switch.py --fire"]
fn original_weapon_fire_trace() {
    let data = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap();
    let data = Path::new(&data);
    let map = crate::frontend::map_view::load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    let trace = std::fs::read_to_string("target/effectlab/weapon-fire/fire.txt").unwrap();
    let rows: Vec<_> = trace.lines().map(|line| {
        let fields: Vec<_> = line.split_whitespace().map(|s| s.parse::<f32>().unwrap()).collect();
        assert_eq!(fields.len(), 10);
        assert!(fields.iter().all(|v| v.is_finite()));
        fields
    }).collect();
    assert_eq!(rows.len(), 8250);
    let views = std::fs::read_to_string("target/effectlab/weapon-fire/switch.txt").unwrap();
    let views: Vec<_> = views.lines().map(|line| {
        let fields: Vec<_> = line.split_whitespace().map(|s| s.parse::<f32>().unwrap()).collect();
        assert_eq!(fields.len(), 12);
        fields
    }).collect();
    assert_eq!(views.len(), rows.len());
    let mut failures = Vec::new();
    for trial in 1..=54 {
        let source = (trial - 1) % 9;
        let target = trial % 9;
        let case = (trial - 1) / 9;
        let group = &rows[trial*150..(trial+1)*150];
        let label = format!("{} -> {} {}", source, target,
            ["tap", "short hold", "draw", "idle", "last holster", "hold"][case]);
        let mut sess = test_player_session();
        sess.reset_death_loadout();
        sess.active_weapon = source;
        sess.owned_weapons.fill(true);
        sess.ammo.fill(100);
        let old_ft = map.view_weapon_frame_time(source);
        let ft = map.view_weapon_frame_time(target);
        assert!(request_weapon_switch(&mut sess, target, old_ft));
        let mut accepted = None;
        let mut shot = None;
        let mut mg = MachinegunEvents::default();
        let mut hb = HyperblasterEvents::default();
        let mut el = ElektraEvents::new(ft);
        let mut og_start = None;
        let mut og_shot = None;
        let mut handoff = None;
        let mut held_ticks = 0;
        for i in 1..149 {
            let r = &group[i];
            assert_eq!(r[0], (trial*150+i) as f32);
            assert!(r[8] > 0.0, "{label}: player died");
            // Client prediction is one command ahead of local DM server
            // processing. Check both action slots against that same input.
            let server = &group[i+1];
            let view = &views[trial*150+i];
            let held = server[3] == 1.0;
            held_ticks += usize::from(held);
            let dt = r[1] - group[i-1][1];
            assert!((0.045..0.055).contains(&dt));
            if i > 1 && sess.advance_weapon_switch(dt, map.view_weapon_frame_time(sess.active_weapon)) {
                handoff = Some(i);
            }
            assert_eq!(sess.active_weapon as f32, r[2], "{label} tick {i}");
            if accepted.is_none() && sess.can_start_attack(held, ft) {
                assert_eq!(sess.active_weapon, target);
                accepted = Some(i);
                sess.weapon_switch = None;
                sess.weapon_fire_animation = Some((target, 0.0));
            }
            if accepted.is_some() && accepted != Some(i) && shot.is_none() {
                advance_elektra_release(&mut sess.weapon_fire_animation, &mut sess.elektra_release_elapsed,
                    target, held, sess.ammo[7], dt, ft);
                advance_machinegun_release(&mut sess.weapon_fire_animation, &mut sess.machinegun_release_elapsed,
                    target, held, sess.ammo[1], dt, ft);
                advance_hyperblaster_release(&mut sess.weapon_fire_animation, &mut sess.hyperblaster_release_elapsed,
                    target, held, sess.ammo[6], dt, ft);
                if let Some((_, elapsed)) = &mut sess.weapon_fire_animation {
                    *elapsed += dt;
                    let fired = match target {
                        1 => mg.advance(*elapsed, ft) > 0,
                        6 => hb.advance(*elapsed, ft) > 0,
                        7 => el.advance(*elapsed, ft) > 0,
                        _ => *elapsed >= single_shot_time(target, ft).unwrap(),
                    };
                    if fired { shot = Some(i); }
                }
            }
            let fire_range = [(50,60),(20,23),(20,35),(20,30),(20,25),(20,75),(23,33),(20,30),(20,60)][target];
            if (server[5] as usize, server[6] as usize) == fire_range && server[2] == target as f32 {
                og_start.get_or_insert(i);
            }
            if og_start.is_none() || og_start == Some(i) {
                let predicted = view[2] == target as f32 && (view[3] as usize, view[4] as usize) == fire_range;
                assert_eq!(predicted, og_start == Some(i), "{label} prediction at {i}");
            }
            // Pistol has unlimited ammo; its server callback kicks pitch by -2.
            if server[7] < 900.0 || (target == 0 && server[9] == -2.0) {
                og_shot.get_or_insert(i);
            }
        }
        assert!(held_ticks > 0 && handoff.is_some());
        assert_eq!(og_start.is_none(), matches!(case, 0 | 4), "{label}");
        if case == 4 { assert_eq!(group[handoff.unwrap()][3], 1.0, "{label}"); }
        if matches!(case, 1 | 5) { assert_eq!(og_start, handoff, "{label}"); }
        if matches!(case, 2 | 3) {
            let before = &group[og_start.unwrap()];
            assert_eq!((before[5] - before[6]).abs() > 1.0, case == 2, "{label}");
        }
        assert_eq!(og_shot.is_some(), !matches!(case, 0 | 4) &&
            !(case == 1 && matches!(target, 6 | 7)), "{label}");
        if accepted != og_start || shot != og_shot {
            failures.push(format!("{label}: native {accepted:?}/{shot:?}, OG {og_start:?}/{og_shot:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    println!("54 weapon switches: 18 blocked presses, 36 accepted attacks, 34 first shots, 2 canceled spin-ups");
}

#[cfg(test)]
#[test]
#[ignore = "run python3 effectlab/weapon_switch.py"]
fn original_weapon_switch_trace_handoffs() {
    let data = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap();
    let data = Path::new(&data);
    let map = crate::frontend::map_view::load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    let mut sess = test_player_session();
    sess.reset_death_loadout();
    sess.owned_weapons.fill(true);
    let trace = std::fs::read_to_string("target/effectlab/weapon-switch/switch.txt").unwrap();
    let mut previous = 0.0;
    let mut changes = 0;
    assert_eq!(trace.lines().count(), 820);
    for (n, line) in trace.lines().enumerate() {
        let r: Vec<f32> = line.split_whitespace().map(|x| x.parse().unwrap()).collect();
        let ft = map.view_weapon_frame_time(sess.active_weapon);
        let changed = if n > 80 && n <= 721 && n % 80 == 1 {
            assert!(request_weapon_switch(&mut sess, (n / 80) % 9, ft));
            false
        } else {
            sess.advance_weapon_switch(if n == 0 { 0.0 } else { r[1] - previous }, ft)
        };
        previous = r[1];
        changes += usize::from(changed);
        assert_eq!(sess.active_weapon as f32, r[2], "weapon at {n}");
        let expected = if (r[4] - r[3]).abs() <= 1.0 { None }
            else { Some(n < 81 || sess.active_weapon == (n / 80) % 9) };
        let phase = sess.weapon_switch.map(|s| matches!(s, WeaponSwitchState::Draw { .. }));
        assert_eq!(phase, expected, "phase at {n}");
    }
    assert_eq!(changes, 9);
}

#[cfg(test)]
#[test]
fn request_weapon_switch_respects_busy_state_dedupes_holster_and_interrupts_draw() {
    let mut sess = test_player_session();
    let ft = 0.033;
    // Shotgun mid-fire/reload (fire_cooldown > 0): switch is queued, does not cancel shot
    assert!(request_weapon_switch(&mut sess, 1, ft));
    assert_eq!(sess.pending_weapon_switch, Some(1));
    assert_eq!(sess.weapon_switch, None);
    assert_eq!(sess.weapon_fire_animation, Some((2, 0.1)));
    // Once cooldown finishes, switch starts holster immediately
    sess.fire_cooldown = 0.0;
    assert!(request_weapon_switch(&mut sess, 3, ft));
    assert_eq!(sess.weapon_switch, Some(WeaponSwitchState::Holster { target: 3, elapsed: 0.0 }));
    // Mid-holster: requesting same target is a no-op (preserves elapsed)
    sess.weapon_switch = Some(WeaponSwitchState::Holster { target: 3, elapsed: 0.2 });
    assert!(!request_weapon_switch(&mut sess, 3, ft));
    assert_eq!(sess.weapon_switch, Some(WeaponSwitchState::Holster { target: 3, elapsed: 0.2 }));
    // Mid-holster: requesting a new target updates target without resetting elapsed
    assert!(request_weapon_switch(&mut sess, 0, ft));
    assert_eq!(sess.weapon_switch, Some(WeaponSwitchState::Holster { target: 0, elapsed: 0.2 }));
    // Draw animation is immediately interruptible by a switch request
    sess.weapon_switch = Some(WeaponSwitchState::Draw { elapsed: 0.1 });
    assert!(request_weapon_switch(&mut sess, 6, ft));
    assert_eq!(sess.weapon_switch, Some(WeaponSwitchState::Holster { target: 6, elapsed: 0.0 }));
    // HyperBlaster spin-down is WEAPON_STATE_READY -> immediately interruptible
    sess.active_weapon = 6;
    sess.weapon_switch = None;
    sess.hyperblaster_release_elapsed = Some(0.2);
    assert!(!is_weapon_busy(&sess, ft));
    assert!(request_weapon_switch(&mut sess, 1, ft));
    assert_eq!(sess.weapon_switch, Some(WeaponSwitchState::Holster { target: 1, elapsed: 0.0 }));
    // MachineGun stop is WEAPON_STATE_BUSY -> queued until stop finishes
    sess.active_weapon = 1;
    sess.weapon_switch = None;
    sess.machinegun_release_elapsed = Some(0.05);
    assert!(is_weapon_busy(&sess, ft));
    assert!(request_weapon_switch(&mut sess, 0, ft));
    assert_eq!(sess.pending_weapon_switch, Some(0));
    assert_eq!(sess.weapon_switch, None);
    sess.reset_death_loadout();
    assert_eq!(sess.active_weapon, 0);
    assert_eq!(sess.weapon_switch, Some(WeaponSwitchState::Draw { elapsed: 0.0 }));
    assert!(!is_weapon_busy(&sess, ft));
    assert_eq!(sess.pending_weapon_switch, None);
}
