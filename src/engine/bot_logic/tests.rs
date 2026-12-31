#[test]
fn ctf_carrier_defender_dom_other_attacker_and_r_landing_match_og() {
    // AICallback_CTF_R_BaseDefender (0x10096c60) combat branches
    assert!(
        (super::ctf_base_defender_enemy_score_delta(1, 500.0, 200.0, true, false, false, false)
            - (500.0 * 0.35 + 200.0 - 100.0))
            .abs()
            < 1e-4
    );
    assert!(
        (super::ctf_base_defender_enemy_score_delta(1, 1200.0, 200.0, false, true, true, true)
            - (150.0 + 1000.0))
            .abs()
            < 1e-4
    );
    assert!(
        (super::ctf_base_defender_enemy_score_delta(2, 900.0, 200.0, false, false, false, true)
            - (900.0 * 0.35 + 100.0))
            .abs()
            < 1e-4
    );
    assert!(
        (super::ctf_base_defender_enemy_score_delta(2, 1500.0, 200.0, false, false, false, true)
            - (-100.0))
            .abs()
            < 1e-4
    );
    assert!(
        (super::ctf_base_defender_enemy_score_delta(3, 500.0, 200.0, false, false, false, true)
            - (500.0 * 0.35 + 500.0 * 0.2))
            .abs()
            < 1e-4
    );
    assert!(
        (super::ctf_base_defender_enemy_score_delta(4, 1200.0, 1200.0, false, false, false, true)
            - 300.0)
            .abs()
            < 1e-4
    );
    assert!(
        (super::ctf_base_defender_enemy_score_delta(4, 1200.0, 3000.0, false, false, false, true)
            - 700.0)
            .abs()
            < 1e-4
    );

    // AICallback_CTF_R_CarrierDefender (0x10097280)
    assert_eq!(super::ctf_carrier_defender_enemy_score_delta(1, true, true, true), 1000.0);
    assert_eq!(super::ctf_carrier_defender_enemy_score_delta(3, true, false, true), 1000.0);
    assert_eq!(super::ctf_carrier_defender_enemy_score_delta(2, true, false, false), 100.0);
    assert_eq!(super::ctf_carrier_defender_enemy_score_delta(1, false, false, false), -300.0);

    // AICallback_DOM_R_OtherAttacker (0x1009c080)
    assert_eq!(super::dom_other_attacker_score_delta(1, 1, true), 500.0);
    assert_eq!(super::dom_other_attacker_score_delta(1, 1, false), -150.0);
    assert_eq!(super::dom_other_attacker_score_delta(1, 2, false), 200.0);
    assert_eq!(super::dom_other_attacker_score_delta(1, 3, false), 300.0);
    assert_eq!(super::dom_other_attacker_score_delta(1, 4, false), -300.0);
    assert_eq!(super::dom_other_attacker_score_delta(2, 0, false), -300.0);
    assert_eq!(super::dom_other_attacker_score_delta(6, 0, false), -500.0);
    assert_eq!(super::dom_other_attacker_score_delta(3, 0, false), 0.0);

    // AICallback_R_Landing (0x100c3370)
    assert_eq!(super::r_landing_score_delta(1, 1), -100.0);
    assert_eq!(super::r_landing_score_delta(1, 2), -13000.0);
    assert_eq!(super::r_landing_score_delta(1, 4), -13000.0);
    assert_eq!(super::r_landing_score_delta(1, 5), 0.0);
    assert_eq!(super::r_landing_score_delta(2, 0), -16000.0);
    assert_eq!(super::r_landing_score_delta(6, 0), -16000.0);
    assert_eq!(super::r_landing_score_delta(7, 0), 0.0);

    // AICallback_ASS_R_Carrier (0x1009ef50) & ASS_R_CarrierDefender (0x1009f6d0)
    assert_eq!(super::ass_carrier_score_delta(1, 1, 2), -50.0);
    assert_eq!(super::ass_carrier_score_delta(1, 3, 2), -700.0);
    assert_eq!(super::ass_carrier_score_delta(2, 0, 3), 400.0);
    assert_eq!(super::ass_carrier_score_delta(6, 0, 2), 800.0);
    assert_eq!(super::ass_carrier_score_delta(4, 0, 2), 0.0);
    assert_eq!(super::ass_carrier_defender_enemy_score_delta(3, true, true, true), 1200.0);

    // AICallback_ASS_R_FlagReturn (0x1009f860)
    assert_eq!(
        super::ass_flag_return_score_delta(1, 3, false, false, false, false, true, true, false, false),
        5600.0
    );
    assert_eq!(
        super::ass_flag_return_score_delta(2, 0, true, true, true, false, false, false, false, false),
        -5600.0
    );
    assert_eq!(
        super::ass_flag_return_score_delta(6, 0, true, false, false, false, false, true, true, false),
        15400.0
    );
    assert_eq!(
        super::ass_flag_return_score_delta(6, 0, true, false, true, false, false, true, false, false),
        -5400.0
    );
}

#[test]
fn mining_mover_frames_keep_floor_links_separate() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let path = std::path::Path::new(&dir).join("BotMaps/mining_rmp.map");
    let graph = super::patrol_graph(&std::fs::read(path).unwrap()).unwrap();
    let mover = graph.iter().find(|p| p.source_id == 510).unwrap();
    assert_eq!(mover.ground_class.as_deref(), Some(b"func_door".as_slice()));
    assert_eq!(mover.ground_num, Some(9));
    assert_eq!(mover.ground_target_name.as_deref(), Some(b"l4".as_slice()));
    assert_eq!(mover.cargo_origin, Some([300.8, 3128.1, 126.0]));
    assert_eq!(mover.moving_ground_frames.len(), 4);
    assert_eq!(mover.moving_ground_frames[0].target_ids, [293, 369, 372]);
    assert_eq!(mover.moving_ground_frames[2].values[5], 176.0);
    assert_eq!(mover.moving_ground_frames[2].target_ids, [366, 367, 371]);
    let approach = graph.iter().find(|p| p.source_id == 47).unwrap();
    assert_eq!(approach.moving_ground_links, [super::MovingGroundLink {
        target_id: 512,
        frame_index: 2,
    }]);

    let synthetic = br#"
{
"classname" "refpoint"
"num" "779"
"origin" "313.5 411.8 29.9"
"groundclass" "func_door"
"groundtargetname" "lift1"
"cargo_origin" "25.5 19.8 33.9"
"nofneis" "0"
"referenceneis" ""
}
"#;
    let sg = super::patrol_graph(synthetic).unwrap();
    assert_eq!(sg[0].cargo_origin, Some([25.5, 19.8, 33.9]));
}
use super::*;

#[test]
fn preserves_records_and_bytes() {
    let entities = parse(b"// comment\n{ \"classname\" \"AI_Ideal_Rule\" \"name\" \"a//b\" \"NAME\" \"\xff\" }").unwrap();
    assert_eq!(entities[0].get(b"CLASSNAME"), Some(&b"AI_Ideal_Rule"[..]));
    assert_eq!(entities[0].get(b"name"), Some(&b"\xff"[..]));
    assert_eq!(entities[0].fields.len(), 3);
}

#[test]
fn base_org_ctrl_and_fighting_evas_and_dom_points_defender_match_og() {
    // `AICallback_R_BaseOrgCtrl` (`0x100c2e60`, `ai_item_scoring.cpp:586-596`)
    assert!((base_org_ctrl_item_score_delta(100.0, false, false, false, true, true) - 97.0).abs() < 1e-3);
    assert!((base_org_ctrl_item_score_delta(100.0, true, false, false, true, true) - (-303.0)).abs() < 1e-3);
    let water_free = base_org_ctrl_item_score_delta(300.0, false, true, false, true, false);
    assert!((water_free - (91.0 - 100.0 - 300.0 - 50.0 - 2000.0)).abs() < 1e-3);
    let water_submerged = base_org_ctrl_item_score_delta(300.0, false, true, false, false, false);
    assert!((water_submerged - (water_free - 400.0)).abs() < 1e-3);

    // `AICallback_R_FightingEvas` (`0x100c3430`): early return when `enemy_dist > item_dist * 0.7`.
    assert!((fighting_evas_item_score_delta(0, 20.0, false, true, 500.0, 200.0, 1.0) - (-40.0)).abs() < 1e-3);
    assert!((fighting_evas_item_score_delta(0, 20.0, true, true, 500.0, 200.0, 1.0) - (-200.0)).abs() < 1e-3);
    assert!((fighting_evas_item_score_delta(2, 20.0, false, true, 500.0, 350.0, 1.0) - 0.0).abs() < 1e-3);
    assert!((fighting_evas_item_score_delta(2, 20.0, false, true, 500.0, 450.0, 1.0) - (-100.0)).abs() < 1e-3);
    assert!((fighting_evas_item_score_delta(0x11, 100.0, false, false, 500.0, 350.0, 1.0) - 50.0).abs() < 1e-3);
    assert!((fighting_evas_item_score_delta(0x11, 100.0, false, false, 500.0, 450.0, 1.0) - (-100.0)).abs() < 1e-3);

    // `AICallback_DOM_R_PointsDefender` (`0x1009b8d0`)
    assert_eq!(dom_points_defender_item_score_delta(250.0), 200.0);
    assert!((dom_points_defender_item_score_delta(600.0) - (-2800.0)).abs() < 1e-3);
    assert!((dom_points_defender_item_score_delta(1500.0) - (-8400.0)).abs() < 1e-3);

    // `AICallback_R_Fighting_Control` (`0x100c3170:81`): +400 checks `enemy_visible`.
    // targeting_me (+150), (100-50)*4 (+200), dz=-120 (+150), dist=200 (+200), visible (+400) = 1100
    assert!((fighting_control_enemy_score_delta(true, 100.0, 50.0, -120.0, 200.0, true) - 1100.0).abs() < 1e-3);
    // not targeting, (40-80)*4 (-160), dz=120 (-150), dist=1500 (+0), not visible (+0) = -310
    assert!((fighting_control_enemy_score_delta(false, 40.0, 80.0, 120.0, 1500.0, false) - (-310.0)).abs() < 1e-3);
}

#[test]
fn slim_polish_detours_around_trigger_hurt_via_common_neighbor() {
    let mk = |origin, neighbors: Vec<usize>, has_trigger_hurt| PatrolPoint {
        origin,
        neighbors,
        radius: 0.0,
        has_trigger_hurt,
        has_breakaway: false,
        has_teleport: false,
        has_jumppad: false,
        has_door_trigger: false,
        has_water: false,
        poi_type: 0,
        ladder_dir: None,
        ..Default::default()
    };
    let graph = vec![
        mk([0.0, 0.0, 0.0], vec![1, 3], false),     // 0: prev
        mk([100.0, 0.0, 0.0], vec![0, 2], true),    // 1: trigger_hurt
        mk([200.0, 0.0, 0.0], vec![1, 3], false),   // 2: after
        mk([100.0, 100.0, 0.0], vec![0, 2], false), // 3: safe bridge
    ];
    let mut path = vec![graph[0].origin, graph[1].origin, graph[2].origin];
    assert!(slim_polish_trigger_hurt_detour(&graph, &mut path, 0));
    assert_eq!(path, vec![graph[0].origin, graph[3].origin, graph[2].origin]);
    // Second call finds no hurt waypoint remaining.
    assert!(!slim_polish_trigger_hurt_detour(&graph, &mut path, 0));
}

#[test]
fn origin_control_separation_velocity_matches_og() {
    // Airborne: scale 60, damp 0.75.
    let v = origin_control_separation_velocity(
        [0.0, 0.0, 0.0],
        [10.0, 0.0, 0.0],
        [40.0, 0.0, 20.0],
        false,
        false,
        false,
    )
    .unwrap();
    assert!((v[0] - 75.0).abs() < 1e-3);
    assert!((v[1] - 0.0).abs() < 1e-3);
    assert!((v[2] - 15.0).abs() < 1e-3);

    // On ground and not standing on other: no change.
    assert!(origin_control_separation_velocity(
        [0.0, 0.0, 0.0],
        [10.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        true,
        false,
        true,
    )
    .is_none());

    // Standing on other with unstuck active: scale 160, damp 0.75.
    let v2 = origin_control_separation_velocity(
        [0.0, 0.0, 0.0],
        [0.0, 10.0, 0.0],
        [0.0, 0.0, 0.0],
        true,
        true,
        true,
    )
    .unwrap();
    assert!((v2[1] - 120.0).abs() < 1e-3);
}

#[test]
fn dom_owner_defender_enemy_score_delta_matches_og() {
    assert_eq!(dom_owner_defender_enemy_score_delta(true, true, 0), 1000.0);
    assert_eq!(dom_owner_defender_enemy_score_delta(true, true, 3), 1300.0);
    assert_eq!(dom_owner_defender_enemy_score_delta(false, false, 0), -300.0);
    assert_eq!(dom_owner_defender_enemy_score_delta(true, false, 4), -400.0);
    assert_eq!(DOM_OWNER_DEFENDER_ITEM_PENALTY, -800.0);
    assert_eq!(DOM_OWNER_DEFENDER_WALK_PENALTY, -900.0);
}

#[test]
fn rejects_incomplete_records() {
    for input in [&b"{"[..], &b"{ \"key\" }"[..], &b"{ \"key\" \"value"[..], &b"garbage"[..]] {
        assert!(parse(input).is_err());
    }
}

#[test]
fn clearing_mover_frames_preserves_shared_static_edges() {
    let data = br#"
        { "classname" "refpoint" "num" "1" "origin" "0 0 0"
          "nofneis" "1" "referenceneis" "2"
          "nmgmframes" "1" "mgmframe0" "0 0 0 0 0 0 0 2 2 3" }
        { "classname" "refpoint" "num" "2" "origin" "1 0 0" "nofneis" "0" }
        { "classname" "refpoint" "num" "3" "origin" "2 0 0" "nofneis" "0" }
    "#;
    assert_eq!(super::patrol_graph(data).unwrap()[0].neighbors, [1, 2]);
    let cleared = super::patrol_graph_with_frames(data, false).unwrap();
    assert_eq!(cleared[0].neighbors, [1]);
    assert!(cleared[0].moving_ground_frames.is_empty());
}

#[test]
fn patrol_graph_resolves_ids_and_rejects_broken_links() {
    let data = b"{ \"classname\" \"refpoint\" \"num\" \"9\" \"origin\" \"1 2 3\" \"nofneis\" \"1\" \"referenceneis\" \"2 999\" }\
                 { \"classname\" \"REFPOINT\" \"num\" \"2\" \"origin\" \"4 5 6\" \"nofneis\" \"1\" \"referenceneis\" \"9\" }";
    let graph = patrol_graph(data).unwrap();
    assert_eq!(graph[0].neighbors, [1]);
    assert_eq!(graph[1].neighbors, [0]);
    assert!(patrol_graph(b"{ \"classname\" \"refpoint\" \"num\" \"1\" \"origin\" \"0 0 0\" \"nofneis\" \"1\" \"referenceneis\" \"8\" }").is_none());
    assert!(patrol_graph(b"{ \"classname\" \"refpoint\" \"num\" \"1\" \"origin\" \"0 0 0\" \"nofneis\" \"1\" }").is_none());
    let links = format!("{} 999", "1 ".repeat(30));
    let input = format!("{{ \"classname\" \"refpoint\" \"num\" \"1\" \"origin\" \"0 0 0\" \"nofneis\" \"31\" \"referenceneis\" \"{links}\" }}");
    assert_eq!(patrol_graph(input.as_bytes()).unwrap()[0].neighbors.len(), 30);
}

#[test]
fn reads_enter_patrol_graph_when_assets_are_available() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let bytes = std::fs::read(std::path::Path::new(&dir).join("BotMaps/enter_rmp.map")).unwrap();
    let graph = patrol_graph(&bytes).unwrap();
    assert_eq!(graph.len(), 551);
    assert_eq!(graph[0].neighbors, [1, 13, 14]);
    let af_bytes = std::fs::read(std::path::Path::new(&dir).join("BotMaps/af_rmp.map")).unwrap();
    let af_graph = patrol_graph(&af_bytes).unwrap();
    assert!(af_graph.iter().any(|p| p.has_trigger_hurt), "af_rmp.map should tag trigger_hurt refpoints");
    assert!(af_graph.iter().any(|p| p.radius > 0.0), "af_rmp.map should parse refpoint radius");
    let af_clusters = refpoint_clusters(&af_bytes).unwrap();
    assert!(!af_clusters.is_empty(), "af_rmp.map should parse refpointcluster entries");
}

#[test]
fn reads_shipped_patrol_graphs_when_assets_are_available() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let mut count = 0;
    for entry in std::fs::read_dir(std::path::Path::new(&dir).join("BotMaps")).unwrap() {
        let path = entry.unwrap().path();
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("map")) { continue; }
        let bytes = std::fs::read(&path).unwrap();
        assert!(patrol_graph(&bytes).is_some(), "invalid graph: {}", path.display());
        count += 1;
    }
    assert!(count > 0);
}

#[test]
fn roster_fields_preserve_unknown_options() {
    let bot = BotRosterEntry::parse(b"Mario t=1 s=9 m=lr300 n=Instructor c=1").unwrap();
    assert_eq!(bot.logic, b"Mario");
    assert_eq!(bot.option(b"M"), Some(&b"lr300"[..]));
    assert_eq!(bot.option(b"n"), Some(&b"Instructor"[..]));
    assert!(BotRosterEntry::parse(b"Mario broken").is_none());
    let bot = BotRosterEntry::parse(b"Mario m=rock_ray n=Rock Ray c=2").unwrap();
    assert_eq!(bot.option(b"n"), Some(&b"Rock Ray"[..]));
    assert_eq!(bot.option(b"c"), Some(&b"2"[..]));
}

#[test]
fn instruction_slots_are_registered_by_type_and_subtype() {
    let records = parse(b"{ \"classname\" \"AI_Ideal_Instruction\" \"eventtypes\" \"6 8\" \
        \"event0subtypes\" \"0 1\" \"event1subtypes\" \"3\" }").unwrap();
    assert_eq!(instruction_subscriptions(&records[0]).unwrap(), vec![
        InstructionSubscription { event_type: 6, subtypes: vec![0, 1] },
        InstructionSubscription { event_type: 8, subtypes: vec![3] },
    ]);
    let bad = parse(b"{ \"classname\" \"AI_Ideal_Instruction\" \"eventtypes\" \"1 2 3 4 5 6 7\" }").unwrap();
    assert!(instruction_subscriptions(&bad[0]).is_none());
}

#[test]
fn event_router_delivers_only_exact_registered_pairs() {
    let records = parse(b"{ \"classname\" \"AI_Ideal_Instruction\" \"eventtypes\" \"6 8\" \
        \"event0subtypes\" \"0 1\" \"event1subtypes\" \"3\" } \
        { \"classname\" \"AI_Ideal_Instruction\" \"eventtypes\" \"6\" \"event0subtypes\" \"0\" } \
        { \"classname\" \"worldspawn\" }").unwrap();
    let router = InstructionEventRouter::from_entities(&records).unwrap();
    let mut hits = Vec::new();
    router.dispatch(6, 0, |i| hits.push(i));
    assert_eq!(hits, [0, 1]);
    hits.clear();
    router.dispatch(8, 0, |i| hits.push(i));
    assert!(hits.is_empty());
    router.dispatch(8, 3, |i| hits.push(i));
    assert_eq!(hits, [0]);
}

#[test]
fn ai_attack_button_latches_press_and_release() {
    let mut state = 0x80;
    update_command_button(&mut state, true);
    assert_eq!(state, 0x83);
    assert_eq!(consume_attack_command(&mut state), 1);
    assert_eq!(state, 0x81);
    update_command_button(&mut state, true);
    assert_eq!(consume_attack_command(&mut state), 1);
    update_command_button(&mut state, false);
    assert_eq!(state, 0x84);
    assert_eq!(consume_attack_command(&mut state), 0);
    update_command_button(&mut state, true);
    assert_eq!(state, 0x87);
    assert_eq!(consume_attack_command(&mut state), 1);
    assert_eq!(state, 0x85);
}

#[test]
fn shipped_respawn_subscription_can_be_dispatched_when_available() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let bytes = std::fs::read(std::path::Path::new(&dir).join("Scripts/mario.map")).unwrap();
    let entities = parse(&bytes).unwrap();
    let router = InstructionEventRouter::from_entities(&entities).unwrap();
    let mut hits = Vec::new();
    router.dispatch(6, 0, |i| hits.push(i));
    assert!(hits.iter().any(|&i| entities[i].get(b"name") == Some(&b"I_Respawn"[..])));
}

#[test]
fn parses_shipped_logic_when_assets_are_available() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    for name in ["mario.map", "baster.map", "Gregor.map", "Lr300.map", "ron.map"] {
        let data = std::fs::read(std::path::Path::new(&dir).join("Scripts").join(name)).unwrap();
        let entities = parse(&data).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert!(entities.iter().any(|e| e.get(b"classname") == Some(&b"AI_Ideal_Instruction"[..])), "{name}");
        for entity in entities.iter().filter(|e| e.get(b"classname") == Some(&b"AI_Ideal_Instruction"[..])) {
            assert!(instruction_subscriptions(entity).is_some(), "{name}: {entity:?}");
        }
    }
    let load = |name: &str| {
        let data = std::fs::read(std::path::Path::new(&dir).join("Scripts").join(name)).unwrap();
        BotIdealProfile::from_entities(&parse(&data).unwrap())
    };
    assert_eq!(load("Gregor.map").enemy_critical_dist, 800.0);
    assert_eq!(load("Lr300.map").enemy_critical_dist, 256.0);
    assert_eq!(load("Lr300.map").base_skill_override, Some(9));
    assert_eq!(load("Lr300.map").enemy_predict_min_pause, 0.7);
    assert_eq!(load("mario.map").enemy_critical_dist, 1024.0);
    assert_eq!(load("mario.map").jump_forward_weight, 330.0);
    assert_eq!(load("mario.map").trace_jump_weights, [220.0, 70.0, 180.0, 80.0]);
    assert_eq!(load("mario.map").stop_jump_weight, 40.0);
    assert_eq!(load("mario.map").breakaway_factor, 2.0);
    assert_eq!(load("baster.map").jump_backward_weight, 350.0);
    assert_eq!(load("ron.map").enemy_critical_dist, 400.0);
    assert_eq!(load("baster.map").fighting_pros.forward_dot_factor, 200.0);
    assert_eq!(load("baster.map").fighting_pros.strafe_factor, 250.0);
}

#[test]
fn fighting_pros_prefers_flanking_high_ground_and_avoids_hurt() {
    let mk = |origin, neighbors: Vec<usize>, has_trigger_hurt| PatrolPoint {
        origin,
        neighbors,
        radius: 32.0,
        has_trigger_hurt,
        has_breakaway: false,
        has_teleport: false,
        has_jumppad: false,
        has_door_trigger: false,
        has_water: false,
        poi_type: 0,
        ladder_dir: None,
        ..Default::default()
    };
    // Node 0 = bot start; 1 = in front of enemy (+X); 2 = behind enemy (-X); 3 = hurt behind enemy
    let enemy = [200.0, 0.0, 0.0];
    let enemy_fwd = [-1.0, 0.0, 0.0]; // Enemy faces toward bot (-X)
    let graph = vec![
        mk([0.0, 0.0, 0.0], vec![1, 2, 3], false),
        mk([100.0, 0.0, 0.0], vec![0], false), // In front of enemy (dot = +1)
        mk([300.0, 0.0, 64.0], vec![0], false), // Behind enemy + high ground (dot = -1)
        mk([300.0, 20.0, 64.0], vec![0], true), // Same spot but trigger_hurt (-450)
    ];
    let chosen = select_fighting_pros_waypoint(
        &graph,
        [0.0, 0.0, 0.0],
        false,
        enemy,
        enemy_fwd,
        &FightingProsParams::default(),
    );
    assert_eq!(chosen, Some([300.0, 0.0, 64.0]));
}

#[test]
fn find_item_fp_factor_matches_og_find_item_think() {
    // On open maps like `af`, `nVisible_waypoint_count` saturates at 256 -> urge ~= 2.293.
    let fp_near = find_item_fp_factor(256, 276.0, 293.0, Some(6.0));
    assert!((fp_near - 3.03).abs() < 0.05, "expected ~3.03 (KC37.log 3.1), got {fp_near}");
    // Same-level unreachable item falls back to `urge * 0.7`.
    let fp_unreach = find_item_fp_factor(256, 276.0, 293.0, None);
    assert!((fp_unreach - 1.52).abs() < 0.05, "expected ~1.52, got {fp_unreach}");
    // High-ground bonus caps at +2.56; low-ground unreachable bonus caps at +3.072.
    let fp_high = find_item_fp_factor(256, 0.0, 1000.0, Some(6.0));
    assert!((fp_high - (fp_near + 2.56)).abs() < 1e-4);
    let fp_low = find_item_fp_factor(256, 1000.0, 0.0, None);
    assert!((fp_low - (fp_unreach + 3.072)).abs() < 1e-4);
}

#[test]
fn ctf_take_item_score_delta_matches_og_rules() {
    let base = CtfItemScoreParams {
        role: CtfItemRole::Carrier,
        item_id: 18, // weapon_shotgun
        is_own_flag: false,
        is_enemy_flag: false,
        is_dropped_flag: false,
        own_flag_carried: false,
        own_flag_home: true,
        bot_carries_enemy_flag: false,
        has_usable_weapon: false,
        bot_armor: 0,
        carrier_stuck_count: 0,
        dist_to_bot: 200.0,
        dist_to_own_flag: 300.0,
        base_defender_active: false,
        base_defender_is_main: false,
        same_cluster_as_own_flag: false,
        adj_cluster_as_own_flag: false,
    };
    // `CTF_R_Carrier`: unarmed weapon boost when own flag is home (`status == 0`).
    assert_eq!(ctf_take_item_score_delta(&base), 4000.0);
    // No +4000 once armed, carried, or dropped (`!own_flag_home`).
    assert_eq!(ctf_take_item_score_delta(&CtfItemScoreParams { has_usable_weapon: true, ..base }), 0.0);
    assert_eq!(ctf_take_item_score_delta(&CtfItemScoreParams { own_flag_carried: true, own_flag_home: false, ..base }), 0.0);
    assert_eq!(ctf_take_item_score_delta(&CtfItemScoreParams { own_flag_home: false, ..base }), 0.0);
    // `CTF_R_Carrier`: `carrier_stuck_count * 400` (`0x100967d0:115`).
    assert_eq!(ctf_take_item_score_delta(&CtfItemScoreParams { carrier_stuck_count: 3, has_usable_weapon: true, ..base }), 1200.0);
    // `CTF_R_Main`: own flag at base is penalized -2000; dropped own flag + FlagReturn gets +14000 + proximity.
    assert_eq!(
        ctf_take_item_score_delta(&CtfItemScoreParams {
            is_own_flag: true,
            item_id: 34,
            ..base
        }),
        -2000.0
    );
    assert_eq!(
        ctf_take_item_score_delta(&CtfItemScoreParams {
            role: CtfItemRole::FlagReturn,
            is_own_flag: true,
            is_dropped_flag: true,
            dist_to_bot: 250.0,
            item_id: 34,
            ..base
        }),
        300.0 + 450.0 + 1450.0 + 14000.0
    );
    // `CTF_R_FlagReturn`: non-own-dropped items get -700.0 (`0x10097460:55-68`).
    assert_eq!(
        ctf_take_item_score_delta(&CtfItemScoreParams {
            role: CtfItemRole::FlagReturn,
            ..base
        }),
        -700.0
    );
    // `CTF_R_Main`: carrying enemy flag suppresses distracting pickups outside stand standoff,
    // and armor additionally gets `-(armor + 10) * 200` (`0x10095f20:269`).
    assert_eq!(
        ctf_take_item_score_delta(&CtfItemScoreParams {
            bot_carries_enemy_flag: true,
            own_flag_carried: false,
            ..base
        }),
        -32000.0
    );
    assert_eq!(
        ctf_take_item_score_delta(&CtfItemScoreParams {
            bot_carries_enemy_flag: true,
            own_flag_carried: false,
            item_id: 29,
            bot_armor: 50,
            ..base
        }),
        -32000.0 - 12000.0
    );
    // `CTF_R_Carrier`: both flags carried near own stand boosts health x1.5 and armor x2.0.
    let both_carried = ctf_take_item_score_delta(&CtfItemScoreParams {
        role: CtfItemRole::Carrier,
        item_id: 2, // health
        bot_carries_enemy_flag: true,
        own_flag_carried: true,
        dist_to_own_flag: 500.0,
        ..base
    });
    assert_eq!(both_carried, -(500.0 - 400.0) * 2.0 + (900.0 - 500.0) * 10.0 * 1.5);
    // `CTF_R_BaseDefender`: +400 inside 400u, -(min(d,1200)-400)*12 outside.
    assert_eq!(
        ctf_take_item_score_delta(&CtfItemScoreParams {
            role: CtfItemRole::BaseDefender,
            base_defender_active: true,
            dist_to_own_flag: 300.0,
            same_cluster_as_own_flag: true,
            ..base
        }),
        600.0
    );
    assert_eq!(
        ctf_take_item_score_delta(&CtfItemScoreParams {
            role: CtfItemRole::BaseDefender,
            base_defender_active: true,
            dist_to_own_flag: 800.0,
            adj_cluster_as_own_flag: true,
            ..base
        }),
        -(800.0 - 400.0) * 12.0 + 150.0
    );
    // `base_defender_is_main = true` adds -1200.0 (`0x10096c60` lines 90-92).
    assert_eq!(
        ctf_take_item_score_delta(&CtfItemScoreParams {
            role: CtfItemRole::BaseDefender,
            base_defender_active: true,
            base_defender_is_main: true,
            dist_to_own_flag: 1200.0,
            ..base
        }),
        -10800.0
    );
    assert_eq!(
        ctf_take_item_score_delta(&CtfItemScoreParams {
            role: CtfItemRole::BaseDefender,
            base_defender_active: true,
            base_defender_is_main: true,
            dist_to_own_flag: 300.0,
            ..base
        }),
        -800.0
    );
}

#[test]
fn og_has_bot_reached_nav_point_matches_100d6fd0() {
    let wp = [100.0, 200.0, 30.0]; // floor_z = 0.0
    // Stationary within 32.0u XY and |dz| < 20.0 grounded -> true; at 35.0u -> false.
    assert!(og_has_bot_reached_nav_point([130.0, 200.0, 0.0], [0.0; 3], wp, true, false, false));
    assert!(!og_has_bot_reached_nav_point([135.0, 200.0, 0.0], [0.0; 3], wp, true, false, false));
    // FL_PARTIALGROUND narrows XY radius from 32.0u to 20.0u.
    assert!(!og_has_bot_reached_nav_point([125.0, 200.0, 0.0], [0.0; 3], wp, true, false, true));
    assert!(og_has_bot_reached_nav_point([119.0, 200.0, 0.0], [0.0; 3], wp, true, false, true));
    // Velocity back-projection: 45u past wp moving away at 320 u/s (45 - 320*0.067 = 23.56 <= 31.68).
    assert!(og_has_bot_reached_nav_point([145.0, 200.0, 0.0], [320.0, 0.0, 0.0], wp, true, false, false));
    assert!(!og_has_bot_reached_nav_point([145.0, 200.0, 0.0], [0.0, 320.0, 0.0], wp, true, false, false));
    // Grounded vertical rejection: dz = -25.0 or +20.0 -> false; dz = +18.0 -> true.
    assert!(!og_has_bot_reached_nav_point([100.0, 200.0, 25.0], [0.0; 3], wp, true, false, false));
    assert!(!og_has_bot_reached_nav_point([100.0, 200.0, -20.0], [0.0; 3], wp, true, false, false));
    assert!(og_has_bot_reached_nav_point([100.0, 200.0, -18.0], [0.0; 3], wp, true, false, false));
    // Airborne vertical window: dz = -48.0 -> true; dz = -87.2 (mid-fall) -> false.
    assert!(og_has_bot_reached_nav_point([100.0, 200.0, 48.0], [0.0; 3], wp, false, false, false));
    assert!(!og_has_bot_reached_nav_point([100.0, 200.0, 87.2], [0.0; 3], wp, false, false, false));
    // Water clamp: negative dz clamped to 0.0 while in water.
    assert!(og_has_bot_reached_nav_point([100.0, 200.0, 40.0], [0.0; 3], wp, true, true, false));
}

#[test]
fn og_partial_ground_and_default_name_helpers_match_disassembly() {
    // Airborne never sets FL_PARTIALGROUND.
    assert!(!og_update_partial_ground_flag([0.0; 3], false, 16.0, |_, _, _, _| Some((false, 1.0, -43.0, 1.0))));
    // Solid center clears FL_PARTIALGROUND without probing corners.
    let mut calls = 0usize;
    assert!(!og_update_partial_ground_flag([0.0; 3], true, 16.0, |_, _, _, _| {
        calls += 1;
        Some((false, 0.05, 0.0, 1.0))
    }));
    assert_eq!(calls, 1);
    // Missing center + dropoff corner sets FL_PARTIALGROUND.
    assert!(og_update_partial_ground_flag([0.0; 3], true, 16.0, |start, _, _, _| {
        if start[0] == 0.0 && start[1] == 0.0 {
            Some((false, 1.0, -19.0, 1.0))
        } else if start[0] > 0.0 && start[1] > 0.0 {
            Some((false, 1.0, -43.0, 0.0))
        } else {
            Some((false, 0.05, 0.0, 1.0))
        }
    }));
    // Missing center + flat corners stays false.
    assert!(!og_update_partial_ground_flag([0.0; 3], true, 16.0, |start, _, _, _| {
        if start[0] == 0.0 && start[1] == 0.0 {
            Some((false, 1.0, -19.0, 1.0))
        } else {
            Some((false, 0.1, -3.4, 1.0))
        }
    }));
    // Steep slope check: 0.0 - (-42.5) = 42.5 > 18.0 + 24.0 * 1.0 = 42.0 -> true.
    assert!(og_update_partial_ground_flag([0.0; 3], true, 16.0, |start, _, _, _| {
        if start[0] == 0.0 && start[1] == 0.0 {
            Some((false, 1.0, -19.0, 1.0))
        } else {
            Some((false, 0.9, -42.5, 1.0))
        }
    }));
    // Default bot name selector avoids active names and stops after 4 retries.
    let mut seq = [0u32, 8000, 16000, 24000, 32000].into_iter();
    let chosen = og_choose_random_unused_bot_name(&["Gregor"], || seq.next().unwrap_or(0));
    assert_ne!(chosen, "Gregor");
    assert!(OG_BOT_DEFAULT_NAMES.contains(&chosen));
    assert_eq!(og_choose_random_unused_bot_name(OG_BOT_DEFAULT_NAMES, || 0), "Gregor");
}

#[test]
fn per_bot_item_goal_scores_match_og_baster_and_lr300_logs() {
    let mut s = BotItemEvalInput {
        health: 100.0,
        armor: 0,
        has_medipack: false,
        owned_weapons: [true, false, false, false, false, false, false, false, false],
        ammo: [0; 9],
        has_usable_weapon: false,
        item_staleness: 1.5,
        enemy_unseen_time: 0.0,
        hurt_damage: 0.0,
        sonic_shot_size: 100,
    };
    // Full health: `CheckEntityNeedsItemOrAmmo` returns false -> None (-100.0 penalty).
    assert_eq!(evaluate_bot_item_goal_baster(2, &s), None);
    assert_eq!(evaluate_bot_item_goal_lr300(2, &s), None);
    // Baster (`enter` DM frame 5, staleness=1.5 -> mult=0.9375):
    // GL = (2120 + 650) * 0.9375 = 2596.875; megahealth = 150 * 2.5 * 0.9375 = 351.5625
    // ammo_shells = 50 * 0.5 * 0.5 * 0.9375 = 11.71875 (OG log: 41.3 / 3.5 = 11.8)
    assert!((evaluate_bot_item_goal_baster(0x14, &s).unwrap() - 2596.875).abs() < 1e-3);
    assert!((evaluate_bot_item_goal_baster(4, &s).unwrap() - 351.5625).abs() < 1e-3);
    assert!((evaluate_bot_item_goal_baster(6, &s).unwrap() - 11.71875).abs() < 1e-3);
    // LR300 (`enter` DM frame 73, staleness=8.3 -> mult=1.1075):
    // ammo_slugs = 40 * 4 * 1.1075 = 177.2; megahealth = 170 * 5 * 1.1075 = 941.375
    // ammo_grenades = 190 * 0.4 * 1.1075 = 84.17 (OG log: 274.3 / 3.3 = 83.1)
    s.item_staleness = 8.3;
    assert!((evaluate_bot_item_goal_lr300(10, &s).unwrap() - 177.2).abs() < 1e-3);
    assert!((evaluate_bot_item_goal_lr300(4, &s).unwrap() - 941.375).abs() < 1e-3);
    assert!((evaluate_bot_item_goal_lr300(8, &s).unwrap() - 84.17).abs() < 1e-3);
    // Mario (`0x1007ec00`, staleness=0 -> mult=0.5): RL = (2800 + 200 + 480) * 0.5 = 1740.0
    s.item_staleness = 0.0;
    assert!((evaluate_bot_item_goal_mario(0x16, &s).unwrap() - 1740.0).abs() < 1e-3);
    // Ron (`0x1008ab50`, staleness=0 -> mult=0.9): MG = (1580 + 210 + 200) * 0.9 = 1791.0; powerup = 2250.0
    assert!((evaluate_bot_item_goal_ron(0x11, &s).unwrap() - 1791.0).abs() < 1e-3);
    assert!((evaluate_bot_item_goal_ron(0x1f, &s).unwrap() - 2250.0).abs() < 1e-3);
    // Gregor (`0x10090640`, staleness=0 -> mult=0.9): Sonic = (2600 + 780) * 0.9 = 3042.0
    assert!((evaluate_bot_item_goal_gregor(0x0f, &s).unwrap() - 3042.0).abs() < 1e-3);
    // Per-bot `R_*_BaseOrgCtrl` (`0x1007a100`/`0x10080620`/`0x1008c500`) skips underwater penalty.
    assert_eq!(
        base_org_ctrl_item_score_delta_for_persona(BotItemPersona::Baster, 200.0, false, true, false, false, false),
        100.0 - 200.0 * 0.03
    );
    assert!(
        base_org_ctrl_item_score_delta_for_persona(BotItemPersona::Generic, 200.0, false, true, false, false, false)
            < -1000.0
    );
    // `Lr300_FindItem_Think` (`0x10081800`) uses linear `(52 - hops) * urge * 0.03` inside BFS
    // and `clamp(dz * 0.005, 0, 5.0) + urge * 1.3` outside BFS.
    let lr_in = find_item_fp_factor_for_persona(BotItemPersona::Lr300, 48, 0.0, 0.0, Some(10.0));
    assert!((lr_in - (-0.6 + 42.0 * 0.03)).abs() < 1e-5);
    let lr_out = find_item_fp_factor_for_persona(BotItemPersona::Lr300, 48, 1200.0, 0.0, None);
    assert!((lr_out - (-0.6 + 5.0 + 1.3)).abs() < 1e-5);
    // `Mario_FindItem_Think` (`0x1007b350:371`) uses `(85 - hops) * urge * 0.02` inside BFS
    // and clamps outside-BFS drop delta at `1000 * 0.006 = 6.0`.
    let ma_in = find_item_fp_factor_for_persona(BotItemPersona::Mario, 48, 0.0, 0.0, Some(10.0));
    assert!((ma_in - (-0.6 + 75.0 * 0.02)).abs() < 1e-5);
    let ma_out = find_item_fp_factor_for_persona(BotItemPersona::Mario, 48, 1200.0, 0.0, None);
    assert!((ma_out - (-0.6 + 6.0 + 0.7)).abs() < 1e-5);
    // `Lr300` `case 0x19` (`0x10085450:271`): `+1400.0` applies when rifle is owned but empty.
    let mut s_lr_empty = s;
    s_lr_empty.owned_weapons[4] = true;
    s_lr_empty.ammo[4] = 0;
    s_lr_empty.item_staleness = 4.0; // mult = 1.0
    let lr_rifle = evaluate_bot_item_goal_lr300(0x19, &s_lr_empty).unwrap();
    assert!((lr_rifle - (2400.0 + 1400.0 + 1000.0)).abs() < 1e-3);
    // `R_Baster_Fighting_Control` (`0x1007a380`) & `R_Mario_Fighting_Control` (`0x10080850`).
    let baster_fc = fighting_control_enemy_score_delta_for_persona(
        BotItemPersona::Baster, true, 100.0, 100.0, 2, 5, 0.0, 200.0, false,
    );
    assert!((baster_fc - (150.0 + 40000.0 * 0.0055555557 + 30.0)).abs() < 1e-3);
    let mario_fc = fighting_control_enemy_score_delta_for_persona(
        BotItemPersona::Mario, true, 100.0, 100.0, 2, 5, 0.0, 400.0, false,
    );
    assert!((mario_fc - (250.0 + 160000.0 * 0.00234375 + 60.0)).abs() < 1e-3);
    // `Mario_FindItem_Think` (`0x1007b350`) enemy proximity score term + `dz * 0.7`.
    // `bot_pos = [-288, 0, 0]` puts bot 800u from enemy at `[512, 0, 0]`, while item is 512u away (`scale = 0.1`).
    let prox = find_item_enemy_proximity_score(
        BotItemPersona::Mario, 100.0, 50, true, true, false,
        [-288.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        &[([512.0, 0.0, 0.0], true, true)],
    );
    // power = 50 + 0 + 50 = 100; weight = 3; scale = 0.1; sum = 3 * 512 * 0.1 = 153.6; * 100 * 0.01 = 153.6
    assert!((prox - 153.6).abs() < 1e-3);
    let prox_dz = find_item_enemy_proximity_score(
        BotItemPersona::Mario, 100.0, 50, true, true, false,
        [0.0, 0.0, 200.0],
        [0.0, 0.0, 0.0],
        &[([300.0, 0.0, 0.0], false, false)],
    );
    // power=100>0 & epos.z<bot.z => bz = -200*0.7 = -140 => bot_dist = hypot(300,140)=331.06 > item_d=300 => scale=0.1
    assert!((prox_dz - ((1024.0 - 300.0) * 0.1)).abs() < 1e-3);
    // `R_Baster_FightingPros` (`0x1007a900`) & `R_Mario_FightingPros` (`0x10080dc0`).
    let baster_fp = fighting_pros_item_score_delta_for_persona(
        BotItemPersona::Baster, 200.0, 100.0, 0, 100.0, false, 400.0, 500.0, 0.5, 1.0,
    );
    assert!((baster_fp - (-1000.0 + 100.0 + 2.0 * (200.0 - 2.0) * 0.5)).abs() < 1e-3);
    let mario_fp = fighting_pros_item_score_delta_for_persona(
        BotItemPersona::Mario, 200.0, 100.0, 20, 50.0, false, 400.0, 500.0, 0.5, 1.0,
    );
    assert!((mario_fp - (-1000.0 - 400.0 - 600.0 + 50.0)).abs() < 1e-3);
    // `R_Baster_FightingDuel` (`0x1007abe0`) & `R_Mario_FightingDuel` (`0x100810c0`).
    let baster_duel = fighting_duel_item_score_delta_for_persona(
        BotItemPersona::Baster, false, 500.0, 600.0, 0.0, 1.0,
    );
    assert!((baster_duel - (-500.0 + 200.0 + 2.0 * (500.0 - 1.0) * 0.4)).abs() < 1e-3);
    let mario_duel = fighting_duel_item_score_delta_for_persona(
        BotItemPersona::Mario, false, 500.0, 600.0, 0.0, 1.0,
    );
    assert!((mario_duel - (-500.0 + 200.0)).abs() < 1e-3);
    // `R_*_Fighting` (`0x10079850`..`0x10091900`) item scoring branch (`iVar5 == 6`).
    let zero_ammo = [0i32; 9];
    let no_weapons = [false; 9];
    let baster_fi = fighting_item_score_delta_for_persona(
        BotItemPersona::Baster, 0x16, 75.0, 0, &no_weapons, false, &zero_ammo,
    );
    assert!((baster_fi - (-40.0 + 850.0)).abs() < 1e-3);
    let mario_fi = fighting_item_score_delta_for_persona(
        BotItemPersona::Mario, 0x16, 75.0, 0, &no_weapons, false, &zero_ammo,
    );
    assert!((mario_fi - (-40.0 + 200.0 + 350.0 + 1250.0)).abs() < 1e-3);
    let ron_fi = fighting_item_score_delta_for_persona(
        BotItemPersona::Ron, 0x16, 75.0, 0, &no_weapons, false, &zero_ammo,
    );
    assert!((ron_fi - (-40.0 + 1500.0)).abs() < 1e-3);
    let gregor_fi = fighting_item_score_delta_for_persona(
        BotItemPersona::Gregor, 0x16, 75.0, 0, &no_weapons, false, &zero_ammo,
    );
    assert!((gregor_fi - (-40.0 + 250.0)).abs() < 1e-3);
    // `R_*_TakeItem` (`0x10079460`..`0x10091550` / `0x100c23e0`) category-6 competing items.
    assert!(
        (take_item_score_delta_for_persona(
            BotItemPersona::Baster, 500.0, 100.0, false, 100.0, 300.0, true, 0.0, 0.0, 0.0, true, true, 0
        ) - (-230.0))
            .abs()
            < 1e-3
    );
    assert!(
        (take_item_score_delta_for_persona(
            BotItemPersona::Ron, 500.0, 100.0, false, 100.0, 300.0, true, 0.0, 0.0, 0.0, true, true, 0
        ) - (-200.0))
            .abs()
            < 1e-3
    );
    assert!(
        (take_item_score_delta_for_persona(
            BotItemPersona::Gregor, 500.0, 100.0, false, 100.0, 300.0, true, 0.0, 0.0, 0.0, true, true, 0
        ) - (-250.0))
            .abs()
            < 1e-3
    );
    // `cur_d >= 1000.0` zeroes `eff_cur_goal` for Baster/Ron/Gregor (`0x10079460:36`).
    assert!(
        (take_item_score_delta_for_persona(
            BotItemPersona::Baster, 1200.0, 100.0, false, 100.0, 300.0, true, 0.0, 0.0, 0.0, true, true, 0
        ) - (-130.0))
            .abs()
            < 1e-3
    );
    // Generic uses Baster 500/Ron 500,8 direct bonus & `(64 - rem_hops) * hop_scale` when `has_valid_nav`.
    assert!(
        (take_item_score_delta_for_persona(
            BotItemPersona::Generic, 1200.0, 100.0, false, 100.0, 300.0, true, 0.0, 0.0, 0.0, true, false, 54
        ) - (-2100.0))
            .abs()
            < 1e-3
    );
    assert!(
        (take_item_score_delta_for_persona(
            BotItemPersona::Mario, 500.0, 100.0, false, 100.0, 800.0, true, 0.0, 0.0, 0.0, true, true, 0
        ) - (-130.0))
            .abs()
            < 1e-3
    );
    assert!(
        (take_item_score_delta_for_persona(
            BotItemPersona::Lr300, 500.0, 100.0, false, 100.0, 800.0, false, 50.0, 0.5, 0.0, true, true, 0
        ) - (-2000.0))
            .abs()
            < 1e-3
    );
    assert!(
        (take_item_score_delta_for_persona(
            BotItemPersona::Lr300, 500.0, 100.0, false, 100.0, 800.0, true, 50.0, 0.5, 2.0, true, true, 0
        ) - (-700.0))
            .abs()
            < 1e-3
    );
    // `R_*_Fighting` (`0x10079850`..`0x10091900` / `0x100c26d0`) enemy-target branch (`iVar5 == 1`).
    let b_en = fighting_enemy_score_delta_for_persona(
        BotItemPersona::Baster, 10_000.0, 10_000.0, false, true, false, false, 1, 4,
    );
    assert!((b_en - (150.0 + 190_000.0 * 0.003 + 36.0)).abs() < 1e-3);
    // `Mario` (`0x1007fd30:175`) `frag_scale = 40.0`, `Lr300` (`0x100866c0:254`) `frag_scale = 12.0`.
    let m_en = fighting_enemy_score_delta_for_persona(
        BotItemPersona::Mario, 10_000.0, 10_000.0, true, true, false, false, 1, 4,
    );
    assert!((m_en - 120.0).abs() < 1e-3);
    let l_en = fighting_enemy_score_delta_for_persona(
        BotItemPersona::Lr300, 10_000.0, 10_000.0, false, true, false, false, 1, 4,
    );
    assert!((l_en - (550.0 + 190_000.0 * 0.006 + 36.0)).abs() < 1e-3);
    // `EvaluateEnemyThreatPower` (`0x100c11e0`) & relative delta (`0x100c2d22`).
    let mut ow = [false; 9];
    let mut am = [0i32; 9];
    let p_base = evaluate_enemy_threat_power([0.0, 0.0, 0.0], 0, &ow, &am);
    assert!((p_base - 100.0).abs() < 1e-3);
    ow[5] = true;
    am[5] = 12;
    let p_rl = evaluate_enemy_threat_power([0.0, 0.0, 0.0], 5, &ow, &am);
    assert!((p_rl - (100.0 + 96.0 + 120.0)).abs() < 1e-3);
    let mut ow_s = [false; 9];
    let mut am_s = [0i32; 9];
    ow_s[8] = true;
    assert!((evaluate_enemy_threat_power([0.0, 0.0, 0.0], 8, &ow_s, &am_s) - 100.0).abs() < 1e-3);
    am_s[6] = 1;
    assert!((evaluate_enemy_threat_power([0.0, 0.0, 0.0], 8, &ow_s, &am_s) - 300.0).abs() < 1e-3);
    let td = fighting_enemy_threat_power_delta(100.0, 200.0, 1.0);
    assert!((td - 60.0).abs() < 1e-3);
    // `UpdateBotMovementAndAimControls` (`0x100ce580`) turn clamp.
    assert!((og_nav_turn_rate_deg(0) - 10.0).abs() < 1e-3);
    assert!((og_nav_turn_rate_deg(9) - 68.5).abs() < 1e-3);
    assert!((og_nav_applied_turn_deg(0, false) - 8.0).abs() < 1e-3);
    assert!((og_nav_applied_turn_deg(0, true) - 12.0).abs() < 1e-3);
    // `SpeedButton` (`slow`) wish speed (`cl_forwardspeed=80`, `cl_sidespeed=100`, `/127.0`).
    assert!((og_slow_mode_wish_speed(0.0, [1.0, 0.0], 320.0) - 201.5748).abs() < 1e-2);
    assert!((og_slow_mode_wish_speed(0.0, [0.0, 1.0], 320.0) - 251.9685).abs() < 1e-2);
    assert!((og_slow_mode_wish_speed(0.0, [0.7071, 0.7071], 320.0) - 251.9685).abs() < 1e-2);
    // `UpdateBotMovementAndAimControls` (`0x100ce580:1118-1635`) 8-way steering & braking.
    let s2 = std::f32::consts::FRAC_1_SQRT_2;
    let w_straight = og_select_8way_move_wish(0.0, [1.0, 0.0], [320.0, 0.0, 0.0], false, false, 10.0);
    assert!((w_straight[0] - 1.0).abs() < 1e-4 && w_straight[1].abs() < 1e-4);
    let w_gentle = og_select_8way_move_wish(0.0, [30.0f32.to_radians().cos(), 30.0f32.to_radians().sin()], [320.0, 0.0, 0.0], false, false, 10.0);
    assert!((w_gentle[0] - s2).abs() < 1e-4 && (w_gentle[1] - s2).abs() < 1e-4);
    let w_sharp = og_select_8way_move_wish(0.0, [0.0, 1.0], [320.0, 0.0, 0.0], false, false, 10.0);
    assert!(w_sharp[0].abs() < 1e-4 && (w_sharp[1] - 1.0).abs() < 1e-4);
    // |local_ac| <= 0.25 uses 1.0 - (local_ac - c_du) and selects +135° (-axes[2]).
    let w_steep = og_select_8way_move_wish(0.0, [-0.24, 0.97], [320.0, 0.0, 0.0], false, false, 10.0);
    assert!((w_steep[0] - (-s2)).abs() < 1e-4 && (w_steep[1] - s2).abs() < 1e-4);
    // Exact OG tie-break for |local_ac| > 0.25 selects first eligible axis (0: -axes[0]).
    let w_hairpin = og_select_8way_move_wish(0.0, [-0.5, 0.866], [320.0, 0.0, 0.0], false, false, 10.0);
    assert!((w_hairpin[0] - (-s2)).abs() < 1e-4 && (w_hairpin[1] - (-s2)).abs() < 1e-4);
    // Airborne and low-speed bypass corner braking and pick nearest 8-way to desired.
    let w_air = og_select_8way_move_wish(0.0, [30.0f32.to_radians().cos(), 30.0f32.to_radians().sin()], [320.0, 0.0, 0.0], true, false, 10.0);
    assert!((w_air[0] - s2).abs() < 1e-4 && (w_air[1] - s2).abs() < 1e-4);
    let w_slow = og_select_8way_move_wish(0.0, [10.0f32.to_radians().cos(), 10.0f32.to_radians().sin()], [30.0, 0.0, 0.0], false, false, 10.0);
    assert!((w_slow[0] - 1.0).abs() < 1e-4 && w_slow[1].abs() < 1e-4);
    // `TraceAndSlideBotStep` (`0x100e1b20`) segment + 8-way step probe checks.
    let (ps_rest, de_rest) = og_trace_and_slide_step_segment(
        [100.0, 200.0, 50.0],
        [0.0, 0.0, 0.0],
        [1.0, 0.0],
        10.0,
        320.0,
        800.0,
        false,
    );
    assert!((ps_rest[0] - 148.0).abs() < 1e-3 && (ps_rest[1] - 200.0).abs() < 1e-3 && (ps_rest[2] - 68.0).abs() < 1e-3);
    assert!((de_rest[0] - 148.0).abs() < 1e-3 && (de_rest[1] - 200.0).abs() < 1e-3 && (de_rest[2] - (-8.0)).abs() < 1e-3);
    let (ps_pg, _) = og_trace_and_slide_step_segment(
        [100.0, 200.0, 50.0],
        [0.0, 0.0, 0.0],
        [1.0, 0.0],
        10.0,
        320.0,
        800.0,
        true,
    );
    assert!((ps_pg[0] - 356.0).abs() < 1e-3);
    let (ps_perp, _) = og_trace_and_slide_step_segment(
        [100.0, 200.0, 50.0],
        [0.0, 320.0, 0.0],
        [1.0, 0.0],
        10.0,
        320.0,
        800.0,
        false,
    );
    assert!(ps_perp[0] > 144.0 && ps_perp[1] > 210.0);
    // Aligned branch rejects unsupported forward direction and picks diagonal.
    let w_diag = og_select_8way_move_wish_with_step_probe(
        0.0,
        [1.0, 0.0],
        [320.0, 0.0, 0.0],
        false,
        false,
        10.0,
        |cand| cand[0] <= 0.9,
    );
    assert!((w_diag[0] - s2).abs() < 1e-4 && (w_diag[1].abs() - s2).abs() < 1e-4);
    // Opposite-direction fallback when all forward directions are unsupported.
    let w_opp = og_select_8way_move_wish_with_step_probe(
        0.0,
        [1.0, 0.0],
        [320.0, 0.0, 0.0],
        false,
        false,
        10.0,
        |cand| cand[0] < -0.1,
    );
    assert!(w_opp[0] < 0.0);
    // Drift-cancellation branch avoids unsupported [0, 1] and selects [-s2, s2].
    let w_drift = og_select_8way_move_wish_with_step_probe(
        0.0,
        [0.0, 1.0],
        [320.0, 0.0, 0.0],
        false,
        false,
        10.0,
        |cand| !(cand[0].abs() < 0.1 && cand[1] > 0.9),
    );
    assert!((w_drift[0] - (-s2)).abs() < 1e-4 && (w_drift[1] - s2).abs() < 1e-4);
    // All-unsupported fallback emits zero movement wish (matches OG `ideal_bot_aim_wip.cpp:749-769`).
    let w_all_bad = og_select_8way_move_wish_with_step_probe(
        0.0,
        [1.0, 0.0],
        [320.0, 0.0, 0.0],
        false,
        false,
        10.0,
        |_| false,
    );
    assert_eq!(w_all_bad, [0.0, 0.0]);
    // `R_*_BaseOrgCtrl` airborne suppression (`0x1007a100`/`0x10080620`/`0x1008c500`).
    assert!((base_org_ctrl_airborne_item_penalty(BotItemPersona::Baster, true) - (-20_000.0)).abs() < 1e-3);
    assert!((base_org_ctrl_airborne_item_penalty(BotItemPersona::Lr300, true) - (-20_000.0)).abs() < 1e-3);
    assert!((base_org_ctrl_airborne_item_penalty(BotItemPersona::Baster, false) - 0.0).abs() < 1e-3);
    assert!((base_org_ctrl_airborne_item_penalty(BotItemPersona::Generic, true) - 0.0).abs() < 1e-3);
    assert!((base_org_ctrl_airborne_action_penalty(BotItemPersona::Baster, 1, 2, true) - (-10_000.0)).abs() < 1e-3);
    assert!((base_org_ctrl_airborne_action_penalty(BotItemPersona::Baster, 1, 1, true) - 0.0).abs() < 1e-3);
    assert!((base_org_ctrl_airborne_action_penalty(BotItemPersona::Baster, 2, 0, true) - (-10_000.0)).abs() < 1e-3);
    assert!((base_org_ctrl_airborne_action_penalty(BotItemPersona::Baster, 2, 3, true) - 0.0).abs() < 1e-3);
    assert!((base_org_ctrl_airborne_action_penalty(BotItemPersona::Baster, 6, 0, true) - (-20_000.0)).abs() < 1e-3);
    assert!((base_org_ctrl_airborne_action_penalty(BotItemPersona::Lr300, 1, 2, true) - 0.0).abs() < 1e-3);
    // `R_*_TakeItem` case-1 combat-movement suppression (`0x10079460` / `0x10086230`):
    // Matches OG `Requiem` TDM `LR300` frame `00049.1` (`d = -342.0` at >1000u from railgun, 50.5 hops).
    let lr_far = take_item_combat_movement_penalty_for_persona(
        BotItemPersona::Lr300,
        1200.0,
        800.0,
        25,
        100.0,
        false,
        false,
        true,
        false,
        51,
    );
    // `(64 - 51) * 9 = 117`; unarmed weapon -> `-2 * 117 - 100 = -334`.
    assert!((lr_far - (-334.0)).abs() < 1e-3);
    // `Baster` unarmed within 1000u of weapon: `5x` base (`-base - 4*base`).
    let ba_mid = take_item_combat_movement_penalty_for_persona(
        BotItemPersona::Baster,
        500.0,
        600.0,
        25,
        100.0,
        false,
        false,
        true,
        false,
        10,
    );
    // `base = 500 * 600 * 0.015 + (64 - 10) * 10 = 4500 + 540 = 5040`; `-5 * 5040 = -25200`.
    assert!((ba_mid - (-25_200.0)).abs() < 1e-2);
    // `Generic` checks `has_any_owned_weapon` (`aStats[7] == 0`), NOT `has_usable_weapon`.
    let gen_owned = take_item_combat_movement_penalty_for_persona(
        BotItemPersona::Generic,
        1200.0,
        800.0,
        25,
        100.0,
        false,
        true,
        true,
        false,
        54,
    );
    assert!((gen_owned - (-100.0)).abs() < 1e-3);
    // `DOM_FREE_WALKER_Think` (`0x100995b0`): matches OG `tmm_dom` `LR300` frame `00005.0`:
    // distant neutral points score `1800.0`, point at `dist=543.1` outside BFS scores `2886.2`.
    assert!((dom_free_walker_point_score(0, 3, true, 1800.0, None, false, 0) - 1800.0).abs() < 1e-3);
    assert!((dom_free_walker_point_score(0, 3, true, 543.1, None, false, 0) - 2886.2).abs() < 1e-2);
    // `0x100995b0:204-206`: `(64 - hops) * 180` applies even when `is_recent == true`.
    assert!((dom_free_walker_point_score(0, 3, true, 1800.0, Some(4), true, 0) - (1800.0 + 60.0 * 180.0 - 1000.0)).abs() < 1e-3);
    assert!((dom_free_walker_point_score(0, 3, true, 200.0, Some(4), false, 0) - (1800.0 + 400.0 + 1200.0 + 5800.0 + 60.0 * 180.0)).abs() < 1e-2);
}

#[test]
fn swimming_origin_control_landing_polish_and_say_match_og() {
    // `AICallback_Swimming_Think` (`0x100bf2c0`).
    assert!(!swimming_should_ascend(2, 10.0, true, false, 500.0, false, true));
    assert!(!swimming_should_ascend(3, 1.5, true, false, 500.0, false, true));
    assert!(swimming_should_ascend(3, 5.0, true, true, 50.0, true, false));
    assert!(swimming_should_ascend(3, 5.0, false, true, 200.0, false, false));
    assert!(!swimming_should_ascend(3, 5.0, false, true, 200.0, true, false));

    // `AICallback_OriginControl_Check` (`0x100ba8f0`) & `Think` (`0x100baa90`).
    assert!(origin_control_should_land(true, -300.0, 800.0, true, true));
    assert!(!origin_control_should_land(true, -100.0, 800.0, true, true));
    assert!(origin_control_anti_stuck_kick(8, 4, false, 300.0, 0.9, 1.0, 0.0).is_none());
    let (kick, jmp) = origin_control_anti_stuck_kick(9, 0, false, 300.0, 0.9, 1.0, 0.0).unwrap();
    assert!((kick[0] - 300.0).abs() < 1e-3 && (kick[1] - (-300.0)).abs() < 1e-3 && jmp);
    let (_, jmp_pg) = origin_control_anti_stuck_kick(9, 0, true, 300.0, 0.9, 1.0, 0.0).unwrap();
    assert!(!jmp_pg);

    // `AICallback_Landing_GetTargetsFild` (`0x100bb0f0`).
    let mk = |origin, neighbors: Vec<usize>, hurt, water| PatrolPoint {
        origin,
        neighbors,
        has_trigger_hurt: hurt,
        has_water: water,
        env_point_count: 5,
        ..Default::default()
    };
    let graph = vec![
        mk([10.0, 0.0, -50.0], vec![], true, false),
        mk([10.0, 0.0, -50.0], vec![0], false, false),
    ];
    assert_eq!(select_landing_waypoint(&graph, [0.0, 0.0, 0.0], [100.0, 0.0, -200.0], 800.0), Some([10.0, 0.0, -50.0]));

    // `AICallback_Polish1A/1B/1C_Check` (`0x100bf560`..`0x100c0510`).
    let mut path = vec![[0.0, 0.0, 0.0], [50.0, 0.0, 0.0], [100.0, 0.0, 0.0], [150.0, 0.0, 0.0]];
    let removed = polish_nav_path_nodes(PolishProc::Polish1B, 4.0, &[], &mut path, 0, |_, _| true);
    assert_eq!(removed, 2);
    assert_eq!(path.len(), 2);

    // `AICallback_Say_event_entry` (`0x100c42a0`) 5s / 3-burst throttle.
    let bank = BotSayBank::parse_ini(b"KIC \"Nice shot!\"\r\nKIC \"Boom!\"\n");
    assert_eq!(bank.kic, vec!["Nice shot!", "Boom!"]);
    let mut last = -10.0;
    let mut burst = 0;
    assert!(bank.try_pick_kill_line(1.0, &mut last, &mut burst, 0.1).is_some());
    assert!(bank.try_pick_kill_line(2.0, &mut last, &mut burst, 0.6).is_some());
    assert!(bank.try_pick_kill_line(3.0, &mut last, &mut burst, 0.1).is_some());
    assert!(bank.try_pick_kill_line(4.0, &mut last, &mut burst, 0.1).is_none());
    assert!(bank.try_pick_kill_line(6.1, &mut last, &mut burst, 0.1).is_some());
}

#[test]
fn combat_weapons_profiles_and_waypoint_selectors_match_og() {
    // `ScoreWeaponRangeEffectiveness` (`0x100bf0a0`).
    assert!((score_weapon_range_effectiveness(4, 1500.0) - 1.0).abs() < 1e-5);
    assert!((score_weapon_range_effectiveness(5, 500.0) - 1.0).abs() < 1e-5);
    assert!((score_weapon_range_effectiveness(5, 1500.0) - 0.5).abs() < 1e-5);
    assert!((score_weapon_range_effectiveness(7, 3500.0) - 0.5).abs() < 1e-5);
    assert_eq!(score_weapon_range_effectiveness(2, 600.0), 0.0);

    // `EvaluateBotFightingWeaponScores` (`0x100b9760`) & `BotSelectCombatWeapons_*`.
    let mut owned = [true, true, false, false, true, false, false, true, false];
    let ammo = [999, 100, 0, 0, 10, 0, 0, 60, 0];
    let inp = CombatWeaponEvalInput {
        persona: BotItemPersona::Lr300,
        health: 100.0,
        distance: 1200.0,
        dz_bot_minus_enemy: 200.0,
        visible: true,
        active_weapon: 0,
        owned_weapons: owned,
        ammo,
        skill: 5,
        gravity: 800.0,
        sonic_shot_size: 20,
        pistol_hspread: 128,
        pistol_vspread: 128,
        shotgun_hspread: 512,
        shotgun_vspread: 512,
        max_lead_dist: 4000.0,
    };
    let res = evaluate_bot_combat_weapons_and_profiles(&inp);
    assert_eq!(res.selected_profile, CombatSubMode::Duel);
    assert_eq!(res.selected_weapon, 4); // Lr300 picks Rifle at 1200u high ground.

    // Generic Elektra fix: chooses real weapon ID 7 instead of OG typo 6.
    owned[4] = false;
    owned[1] = false;
    let gen_res = evaluate_bot_combat_weapons_and_profiles(&CombatWeaponEvalInput {
        persona: BotItemPersona::Generic,
        distance: 800.0,
        owned_weapons: owned,
        ..inp
    });
    assert_eq!(gen_res.selected_weapon, 7);

    // `Fighting_Control_Think` (`0x100bbfc0` + per-bot).
    assert!((fighting_control_think_enemy_score(BotItemPersona::Baster, 20.0, true, 100.0, false, 5)
        - (80.0 + 100.0 + (400.0 - 0.25) + (95.0 - 100.0))).abs() < 1e-2);

    // `FightingEvas/Pros/Duel_Check` (`0x100bc3d0`/`0x100bd240`/`0x100be3f0`).
    assert!(check_combat_submode_valid(CombatSubMode::Pros, 200.0, 400.0, false, 15.0));
    assert!(!check_combat_submode_valid(CombatSubMode::Duel, 200.0, 200.0, false, 3.0));
    assert!(!check_combat_submode_valid(CombatSubMode::Evas, 200.0, 50.0, true, 0.0));

    // Evas / Duel / Pros waypoint selectors.
    let mk = |origin, neighbors: Vec<usize>, poi_type| PatrolPoint {
        origin, neighbors, poi_type, env_point_count: 8, ..Default::default()
    };
    let graph = vec![
        mk([0.0, 0.0, 0.0], vec![1, 2], 0),
        mk([200.0, 0.0, 0.0], vec![0], 0),
        mk([-200.0, 0.0, 0.0], vec![0], 0),
    ];
    assert_eq!(
        select_fighting_evas_waypoint(BotItemPersona::Baster, &graph, [0.0; 3], false, [200.0, 0.0, 0.0], &[]),
        Some([-200.0, 0.0, 0.0])
    );
    assert!(select_fighting_duel_waypoint(BotItemPersona::Ron, &graph, [0.0; 3], false, [200.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 1).is_some());
    assert!(select_fighting_pros_waypoint_for_persona(
        BotItemPersona::Baster, &graph, [0.0; 3], false, [200.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 1, &FightingProsParams::default()
    ).is_some());
}

#[test]
fn enemy_state_predict_update_attack_and_item_event_match_og() {
    assert_eq!(enemy_state_update_cadence(0), (2.5, 96.0));
    assert_eq!(enemy_state_update_cadence(9), (0.2, 20.0));
    assert!(!try_record_enemy_event_position(0, 0.90));
    assert!(try_record_enemy_event_position(9, 0.50));
    assert!(check_attack_awareness(32.0, -1.0));
    assert!(check_attack_awareness(100.0, 0.1));
    assert!(!check_attack_awareness(100.0, -0.5));
    assert_eq!(nearest_items_fail_skip_prob(2, 5.0), 0.0);
    assert!((nearest_items_fail_skip_prob(3, 10.0) - 0.6).abs() < 1e-4);
    assert_eq!(nearest_items_fail_skip_prob(3, 25.0), 0.4);
    assert!(find_item_event_new_item_fp(48, 0.0, 0.0, Some(4.0), true)
        > find_item_event_new_item_fp(48, 0.0, 0.0, Some(4.0), false));
    let graph = vec![
        PatrolPoint { origin: [0.0, 0.0, 0.0], neighbors: vec![1, 2], ..Default::default() },
        PatrolPoint { origin: [100.0, 0.0, 0.0], neighbors: vec![3], ..Default::default() },
        PatrolPoint { origin: [-100.0, 0.0, 0.0], neighbors: vec![], ..Default::default() },
        PatrolPoint { origin: [200.0, 0.0, 0.0], neighbors: vec![], ..Default::default() },
    ];
    assert_eq!(predict_enemy_position(&graph, [0.0; 3], [200.0, 0.0, 0.0], 1.2, 5, 2.5), [200.0, 0.0, 0.0]);
}

#[test]
fn milestone4_rules_and_find_item_branches_match_og() {
    // `R_*_BaseGetItem` respawn penalty
    assert_eq!(base_get_item_respawn_penalty(0.0), 0.0);
    assert_eq!(base_get_item_respawn_penalty(3.0), -800.0);
    assert_eq!(base_get_item_respawn_penalty(6.0), -1500.0);

    // `R_*_BaseGetItem` combat deltas (Generic subtype 4 is 0; per-bot subtype 4 active)
    assert_eq!(base_get_item_combat_score_delta(BotItemPersona::Generic, 4, 30.0, 10, 0, 100.0, 80.0, 100.0, true), 0.0);
    assert!((base_get_item_combat_score_delta(BotItemPersona::Baster, 4, 30.0, 10, 0, 100.0, 80.0, 100.0, true) - 80.0).abs() < 1e-3);
    assert!((base_get_item_combat_score_delta(BotItemPersona::Mario, 4, 30.0, 10, 0x174, 100.0, 80.0, 100.0, true) - (-120.0)).abs() < 1e-3);
    assert!((base_get_item_combat_score_delta(BotItemPersona::Ron, 4, 30.0, 10, 0x172, 100.0, 80.0, 100.0, true) - (-90.0)).abs() < 1e-3);
    assert!((mario_base_get_item_dom_delta(0, 10, 20.0) - (-100.0)).abs() < 1e-3);

    // Dropped item & CTF flag modifiers
    let ow = [false; 9];
    let ammo = [0; 9];
    assert!((apply_dropped_item_goal_modifier(BotItemPersona::Gregor, 0x0e, true, false, &ow, &ammo, 100.0) - (-2800.0)).abs() < 1e-3);
    assert!((apply_dropped_item_goal_modifier(BotItemPersona::Mario, 0x16, true, true, &ow, &ammo, 100.0) - 550.0).abs() < 1e-3);
    assert_eq!(ctf_flag_item_goal_score(0x22, 1), 500.0);
    assert_eq!(ctf_flag_item_goal_score(0x22, 2), 0.0);

    // `R_*_TakeItem` walk & DOM deltas
    assert_eq!(take_item_walk_score_delta(BotItemPersona::Generic, 50.0), -250.0);
    assert_eq!(take_item_walk_score_delta(BotItemPersona::Baster, 50.0), -400.0);
    assert!((take_item_dom_score_delta(BotItemPersona::Mario, 100.0, 0, 0, 100.0) - (-205.0)).abs() < 1e-3);
    assert!((take_item_dom_score_delta(BotItemPersona::Lr300, 100.0, 0, 10, 20.0) - (-100.0)).abs() < 1e-3);

    // `R_*_Fighting` Generic item scoring, walk delta, hysteresis, third-party
    let mut g_ammo = [0; 9];
    g_ammo[7] = 25;
    assert!((fighting_item_score_delta_for_persona(BotItemPersona::Generic, 0x0b, 10.0, 7, &ow, false, &g_ammo) - 500.0).abs() < 1e-3);
    assert!((fighting_item_score_delta_for_persona(BotItemPersona::Generic, 0x16, 10.0, 1, &ow, false, &g_ammo) - 250.0).abs() < 1e-3);
    assert_eq!(fighting_walk_score_delta(BotItemPersona::Generic), -400.0);
    assert!((fighting_skill_hysteresis_delta(BotItemPersona::Baster, 0.1, 5) - (-1422.0)).abs() < 1e-3);
    assert_eq!(fighting_non_visible_candidate_penalty(false), -250.0);
    assert_eq!(lr300_fighting_third_party_delta(100.0, 200.0, false), 100.0);
    assert_eq!(lr300_fighting_third_party_delta(100.0, 200.0, true), -100.0);
    assert_eq!(lr300_fighting_third_party_delta(600.0, 100.0, true), 400.0);

    // `R_Mario_FightingEvas`, `fighting_submode_other_sentence_penalty`, `R_BaseOrgCtrl`, `FindItem_Think`
    assert_eq!(mario_fighting_evas_hp_armor_penalty(60.0, 20), -120.0);
    assert_eq!(fighting_submode_other_sentence_penalty(9), -1000.0);
    assert_eq!(fighting_submode_other_sentence_penalty(6), 0.0);
    assert_eq!(base_org_ctrl_breakaway_nav_flag_penalty(true, 0), -400.0);
    assert_eq!(mario_find_item_respawn_arrival_boost(2.0, 1.5), (1.5 * 0.1, 1.5 * 3.0));
    assert!((find_item_walk_sibling_score(0.25) - 300.0).abs() < 1e-3);
    assert!((find_item_walk_sibling_score(2.0) - 36.0).abs() < 1e-3);
}

#[test]
fn milestone5_ctf_dom_and_assault_callbacks_match_og() {
    // CTF
    assert!((ctf_main_enemy_score_delta(3, true, true, 100.0, true, false) - (350.0 + 200.0 - 3450.0 + 450.0)).abs() < 1e-3);
    assert_eq!(ctf_main_walk_score_delta(true, 1), -5000.0);
    assert_eq!(ctf_main_walk_score_delta(true, 6), 0.0);
    assert_eq!(ctf_carrier_enemy_score_delta(2, false, true, false), (0.0, true));
    assert_eq!(ctf_carrier_enemy_score_delta(1, true, false, false), (100.0, false));
    assert_eq!(ctf_carrier_walk_score_delta(3), 400.0);
    assert_eq!(ctf_flag_return_enemy_score_delta(true), 800.0);
    assert_eq!(ctf_base_defender_walk_score_delta(300.0), -2000.0);
    assert!((ctf_main_event_dropped_flag_boost(0).1 - 8.0 * 8.0 * 0.07).abs() < 1e-4);

    // DOM Commander state machine
    let mut cmd = DomCommanderState::default();
    let actors = [
        DomActorSnapshot { id: 1, team: 1, alive: true, health: 100.0, armor: 50, has_usable_weapon: true },
        DomActorSnapshot { id: 2, team: 1, alive: true, health: 100.0, armor: 50, has_usable_weapon: true },
        DomActorSnapshot { id: 3, team: 1, alive: true, health: 100.0, armor: 50, has_usable_weapon: true },
    ];
    cmd.update_team(1, &actors, &[0, 1], 1);
    assert_eq!(cmd.assignment(1, 1).role, DomRole::AttackEnemyPoints);
    assert_eq!(cmd.assignment(1, 2).role, DomRole::OwnerDefender);
    assert_eq!(cmd.assignment(1, 2).escort_owner, Some(1));
    assert_eq!(cmd.assignment(1, 3).role, DomRole::PointsDefender);
    assert_eq!(cmd.assignment(1, 3).defend_points, [Some(0), Some(1)]);
    // Dead actor is demoted.
    let dead_actors = [
        DomActorSnapshot { id: 1, alive: false, ..actors[0] },
        actors[1],
        actors[2],
    ];
    cmd.update_team(1, &dead_actors, &[0, 1], 1);
    assert_eq!(cmd.assignment(1, 1).role, DomRole::FreeWalker);
    // Visible-waypoint scoring (`pCVar14->nSearch_gen == g_nWaypoint_search_gen`).
    assert!(dom_attack_enemy_points_score(Some(5), 500.0, true, 0, false, false, true, 0)
        > dom_attack_enemy_points_score(Some(5), 500.0, false, 2, true, false, false, 0));
    // Non-visible scoring verified against OG `tmm_dom` `LR300*.log` frame `00007.0`.
    assert!((dom_attack_enemy_points_score(None, 907.45, true, 0, true, true, true, 0) - 3314.9).abs() < 1e-2);
    assert_eq!(dom_attack_enemy_points_score(None, 2000.0, true, 0, false, false, true, 0), 2500.0);
    assert_eq!(dom_attack_enemy_points_score(None, 200.0, false, 0, false, false, false, 0), 7200.0);
    assert_eq!(dom_attack_enemy_points_score(None, 2000.0, false, 0, false, false, false, 15), -12000.0);
    assert!(dom_owner_defender_point_in_range([0.0; 3], [300.0, 0.0, 0.0]));
    assert!(!dom_owner_defender_point_in_range([0.0; 3], [600.0, 0.0, 0.0]));

    // Assault
    assert_eq!(ass_main_walk_score_delta(true, 1), -5000.0);
    assert!((ass_base_defender_enemy_score_delta(4, 1500.0, 1000.0, false, false, false, false) - (-200.0)).abs() < 1e-3);
    assert!(ass_base_defender_should_return(1000.0, true, false));
    assert!(!ass_base_defender_should_return(1000.0, true, true));
    assert!(!ass_carrier_check_ready(10.0, 13.5));
    assert!(ass_carrier_check_ready(10.0, 14.0));
}

#[test]
fn legacy_og_bugs_flag_toggles_all_bot_logic_fixes() {
    assert!(!legacy_og_bugs_enabled());

    // 1. Generic EvaluateBotFightingWeaponScores Elektra typo (`7` -> `6`).
    let mut ow = [false; 9];
    ow[0] = true;
    ow[7] = true;
    let mut ammo = [0; 9];
    ammo[7] = 50;
    let inp = CombatWeaponEvalInput {
        persona: BotItemPersona::Generic,
        distance: 300.0,
        dz_bot_minus_enemy: 0.0,
        health: 100.0,
        skill: 5,
        active_weapon: 0,
        visible: true,
        owned_weapons: ow,
        ammo,
        sonic_shot_size: 20,
        gravity: 800.0,
        max_lead_dist: 2048.0,
        pistol_hspread: 0,
        pistol_vspread: 0,
        shotgun_hspread: 0,
        shotgun_vspread: 0,
    };
    assert_eq!(evaluate_bot_combat_weapons_and_profiles(&inp).selected_weapon, 7);
    {
        let _g = ScopedLegacyOgBugs::enter(true);
        assert_eq!(evaluate_bot_combat_weapons_and_profiles(&inp).selected_weapon, 6);
    }

    // 2. EvaluateEnemyThreatPower HB active bit (0x20) & Elektra ammo slot (ammo[5]).
    let mut ow_t = [false; 9];
    ow_t[5] = true;
    ow_t[6] = true;
    ow_t[7] = true;
    let mut ammo_t = [0; 9];
    ammo_t[5] = 10;
    ammo_t[6] = 0;
    ammo_t[7] = 25;
    let fixed_hb = evaluate_enemy_threat_power([0.0; 3], 6, &ow_t, &ammo_t);
    let fixed_el = evaluate_enemy_threat_power([0.0; 3], 7, &ow_t, &ammo_t);
    {
        let _g = ScopedLegacyOgBugs::enter(true);
        let leg_hb = evaluate_enemy_threat_power([0.0; 3], 6, &ow_t, &ammo_t);
        let leg_el = evaluate_enemy_threat_power([0.0; 3], 7, &ow_t, &ammo_t);
        assert!(leg_hb > fixed_hb - 60.0 + 90.0 - 1.0, "expected legacy HB bonus from RL bit: {leg_hb} vs {fixed_hb}");
        assert!((fixed_el - leg_el - 60.0).abs() < 1e-3, "expected legacy Elektra to read ammo[5]=10 vs ammo[7]=25: {fixed_el} vs {leg_el}");
    }

    // 3. CheckEntityNeedsItemOrAmmo fallthrough (0x0e -> 0x12).
    let mut ow_n = [false; 9];
    ow_n[2] = true;
    let mut ammo_n = [0; 9];
    ammo_n[2] = 50;
    let eval_in = BotItemEvalInput {
        health: 100.0,
        armor: 0,
        has_medipack: false,
        owned_weapons: ow_n,
        ammo: ammo_n,
        has_usable_weapon: true,
        item_staleness: 0.0,
        enemy_unseen_time: 0.0,
        hurt_damage: 0.0,
        sonic_shot_size: 20,
    };
    assert!(check_entity_needs_item_or_ammo(0x0e, &eval_in));
    {
        let _g = ScopedLegacyOgBugs::enter(true);
        assert!(!check_entity_needs_item_or_ammo(0x0e, &eval_in));
    }

    // 4. OTHER_Deviation_Think bitmask-vs-index bug.
    let mut prof = BotIdealProfile::default();
    prof.enemy_critical_weapon = 1 << 5; // bitmask for RL
    prof.enemy_weapon_danger = 10.0;
    prof.enemy_vis_danger = 2.0;
    let d_fixed = prof.deviation_danger(500.0, true, Some(5));
    {
        let _g = ScopedLegacyOgBugs::enter(true);
        let d_leg = prof.deviation_danger(500.0, true, Some(5));
        assert!(d_leg > d_fixed);
    }

    // 5. R_Lr300_TakeItem double-count.
    let lr_fixed = take_item_score_delta_for_persona(
        BotItemPersona::Lr300, 100.0, 50.0, false, 100.0, 100.0, true, 120.0, 1.5, 0.0, true, true, 0,
    );
    {
        let _g = ScopedLegacyOgBugs::enter(true);
        let lr_leg = take_item_score_delta_for_persona(
            BotItemPersona::Lr300, 100.0, 50.0, false, 100.0, 100.0, true, 120.0, 1.5, 0.0, true, true, 0,
        );
        assert!((lr_fixed - 0.0).abs() < 1e-3);
        assert!((lr_leg - 300.0).abs() < 1e-3);
    }
}

#[test]
fn compute_og_waypoint_node_cost_matches_1010efa0() {
    let base = PatrolPoint { poi_type: 6, radius: 96.0, ..Default::default() };
    assert!((compute_og_waypoint_node_cost(&base) - (96.0 / 384.0 + 0.5)).abs() < 1e-5);

    let tp = PatrolPoint { has_teleport: true, ..base.clone() };
    assert!((compute_og_waypoint_node_cost(&tp) - (96.0 / 384.0 + 0.5) * 0.1).abs() < 1e-5);

    let jp = PatrolPoint { has_jumppad: true, ..base.clone() };
    assert!((compute_og_waypoint_node_cost(&jp) - (96.0 / 384.0 + 0.5) * 0.2).abs() < 1e-5);

    let ladder = PatrolPoint { poi_type: 7, ..Default::default() };
    assert!((compute_og_waypoint_node_cost(&ladder) - 4.5).abs() < 1e-5);

    let p8 = PatrolPoint { poi_type: 8, ..Default::default() };
    assert!((compute_og_waypoint_node_cost(&p8) - 0.2).abs() < 1e-5);

    let hurt = PatrolPoint { poi_type: 0, has_trigger_hurt: true, ..Default::default() };
    assert!((compute_og_waypoint_node_cost(&hurt) - 3.5).abs() < 1e-5);

    let shallow_water = PatrolPoint {
        origin: [0.0, 0.0, 0.0],
        poi_type: 0,
        has_water: true,
        water_level: Some(2.0),
        ..Default::default()
    };
    assert!((compute_og_waypoint_node_cost(&shallow_water) - 4.0).abs() < 1e-5);

    let deep_water = PatrolPoint {
        origin: [0.0, 0.0, 0.0],
        poi_type: 0,
        has_water: true,
        water_level: Some(40.0),
        ..Default::default()
    };
    assert!((compute_og_waypoint_node_cost(&deep_water) - 6.0).abs() < 1e-5);
}

#[test]
fn visible_waypoints_cache_enforces_func_door_one_way_links() {
    let rmp = br#"
{
"classname" "refpoint"
"num" "1"
"origin" "0 0 0"
"nofneis" "0"
"referenceneis" ""
"nmgmlinks" "1"
"mgmlink0" "2 0"
}
{
"classname" "refpoint"
"num" "2"
"origin" "0 0 10"
"groundclass" "func_door"
"nofneis" "0"
"referenceneis" ""
"nmgmframes" "2"
"mgmframe0" "0 0 0 0 0 0 1 1 1"
"mgmframe1" "0 0 0 0 0 200 0 1 3"
}
{
"classname" "refpoint"
"num" "3"
"origin" "0 0 200"
"nofneis" "0"
"referenceneis" ""
"nmgmlinks" "1"
"mgmlink0" "2 1"
}
"#;
    let graph = patrol_graph(rmp).expect("parse mover graph");
    assert_eq!(graph[1].resolved_mgm_frame_targets, vec![0, 2]);
    assert_eq!(graph[1].resolved_mgm_frame_exits, vec![2]);

    let mut fwd = VisibleWaypointsCache::default();
    fwd.refresh(&graph, 0);
    assert_eq!(fwd.hops.get(&0), Some(&0));
    assert_eq!(fwd.hops.get(&1), Some(&1));
    assert_eq!(fwd.hops.get(&2), Some(&2));

    let mut rev = VisibleWaypointsCache::default();
    rev.refresh(&graph, 2);
    assert_eq!(rev.hops.get(&2), Some(&0));
    assert_eq!(rev.hops.get(&1), None, "top node must not enter func_door via state!=1 frame");
    assert_eq!(rev.hops.get(&0), None, "top node must not reach bottom node backward");
}

#[test]
fn og_check_attack_aim_hit_matches_100c55f0() {
    assert!(og_check_attack_aim_hit(0.0, -1.0));
    assert!(og_check_attack_aim_hit(63.9, -1.0));

    assert!(og_check_attack_aim_hit(100.0, 0.01));
    assert!(!og_check_attack_aim_hit(100.0, -0.01));

    // dist = 1000: (1_000_000 - 16_384) * 2e-7 = 0.1967232
    assert!(!og_check_attack_aim_hit(1000.0, 0.19));
    assert!(og_check_attack_aim_hit(1000.0, 0.20));

    // dist = 2500 (clamped to 2000): (4_000_000 - 16_384) * 2e-7 = 0.7967232
    assert!(!og_check_attack_aim_hit(2500.0, 0.79));
    assert!(og_check_attack_aim_hit(2500.0, 0.80));
}

#[test]
fn og_stay_if_ahead_hole_matches_ideal_bot_steering() {
    // 1. partial_ground clamps velocity to 90 u/s on flat ground.
    let v_pg = og_stay_if_ahead_hole_velocity(
        [0.0; 3],
        [100.0, 0.0, 0.0],
        [250.0, 0.0, 0.0],
        true,
        false,
        false,
        true,
        |start, end| {
            if (end[2] - start[2]).abs() > 10.0 {
                Some((false, 0.5, [end[0], end[1], 0.0], [0.0, 0.0, 1.0]))
            } else {
                Some((false, 1.0, end, [0.0; 3]))
            }
        },
    );
    assert!((v_pg[0] - 90.0).abs() < 1e-3 && v_pg[1].abs() < 1e-3);

    // 2. Flat ground (downward hit fraction < 1.0) leaves normal velocity unchanged.
    let v_flat = og_stay_if_ahead_hole_velocity(
        [0.0; 3],
        [200.0, 0.0, 0.0],
        [200.0, 0.0, 0.0],
        true,
        false,
        false,
        false,
        |start, end| {
            if (end[2] - start[2]).abs() > 10.0 {
                Some((false, 0.4, [end[0], end[1], 0.0], [0.0, 0.0, 1.0]))
            } else {
                Some((false, 1.0, end, [0.0; 3]))
            }
        },
    );
    assert_eq!(v_flat, [200.0, 0.0, 0.0]);

    // 3. Both left and right holes: speed=clamp(200,20,60)=60 -> scale 30/60 = 0.5.
    let v_both = og_stay_if_ahead_hole_velocity(
        [0.0; 3],
        [200.0, 0.0, 0.0],
        [200.0, 0.0, 0.0],
        true,
        false,
        false,
        false,
        |_start, end| Some((false, 1.0, end, [0.0; 3])),
    );
    assert!((v_both[0] - 100.0).abs() < 1e-3 && v_both[1].abs() < 1e-3);

    // 4. Right hole only (right = [0, -1, 0]): steers left (+Y) and clamps speed to 60.
    let v_right = og_stay_if_ahead_hole_velocity(
        [0.0; 3],
        [200.0, 0.0, 0.0],
        [200.0, 0.0, 0.0],
        true,
        false,
        false,
        false,
        |start, end| {
            if (end[2] - start[2]).abs() > 10.0 && start[1] > 10.0 {
                Some((false, 0.5, [end[0], end[1], 0.0], [0.0, 0.0, 1.0]))
            } else {
                Some((false, 1.0, end, [0.0; 3]))
            }
        },
    );
    assert!(v_right[1] > 10.0, "expected left (+Y) steer, got {v_right:?}");
    assert!((v_right[0].hypot(v_right[1]) - 60.0).abs() < 1e-2);

    // 5. Left hole only: steers right (-Y) and clamps speed to 60.
    let v_left = og_stay_if_ahead_hole_velocity(
        [0.0; 3],
        [200.0, 0.0, 0.0],
        [200.0, 0.0, 0.0],
        true,
        false,
        false,
        false,
        |start, end| {
            if (end[2] - start[2]).abs() > 10.0 && start[1] < -10.0 {
                Some((false, 0.5, [end[0], end[1], 0.0], [0.0, 0.0, 1.0]))
            } else {
                Some((false, 1.0, end, [0.0; 3]))
            }
        },
    );
    assert!(v_left[1] < -10.0, "expected right (-Y) steer, got {v_left:?}");
    assert!((v_left[0].hypot(v_left[1]) - 60.0).abs() < 1e-2);
}

#[test]
fn og_select_8way_move_wish_with_step_probe_returns_zero_when_all_unsupported() {
    // Low-speed / aligned branch: when every candidate step is rejected, OG emits [0, 0].
    let wish_aligned = og_select_8way_move_wish_with_step_probe(
        0.0,
        [1.0, 0.0],
        [0.0, 0.0, 0.0],
        false,
        false,
        10.0,
        |_| false,
    );
    assert_eq!(wish_aligned, [0.0, 0.0]);

    // Drift-cancellation branch (speed > 64 u/s, velocity deviated from desired_xy).
    let wish_drift = og_select_8way_move_wish_with_step_probe(
        0.0,
        [1.0, 0.0],
        [0.0, 200.0, 0.0],
        false,
        false,
        10.0,
        |_| false,
    );
    assert_eq!(wish_drift, [0.0, 0.0]);
}

#[test]
fn patrol_graph_parses_freewatersurface() {
    let rmp = br#"
{
"classname" "refpoint"
"num" "1"
"origin" "0 0 0"
"freewatersurface" "1"
"nofneis" "0"
"referenceneis" ""
}
{
"classname" "refpoint"
"num" "2"
"origin" "100 0 0"
"freewatersurface" "0"
"nofneis" "0"
"referenceneis" ""
}
{
"classname" "refpoint"
"num" "3"
"origin" "200 0 0"
"nofneis" "0"
"referenceneis" ""
}
"#;
    let graph = patrol_graph(rmp).expect("expected valid synthetic RMP graph");
    assert_eq!(graph.len(), 3);
    assert!(graph[0].free_water_surface);
    assert!(!graph[1].free_water_surface);
    assert!(!graph[2].free_water_surface);
}

#[test]
fn find_item_enemy_proximity_uses_known_pos_matching_og_cross_lr300() {
    // Exact Cross_dm LR300 frame 3 numbers (cross_dm_383a8b37ecdf869d/Cache/LR300*.log):
    // ammo_rockets (47) at (-80, 272, 256) gets In: -48.8 (+2.6 freshness - 51.36 danger)
    // from unseen Baster's zero-initialized C_EnemyState.points[0] = (0, 0, 0).
    let score = find_item_enemy_proximity_score_with_known_pos(
        BotItemPersona::Lr300,
        100.0,
        0,
        false,
        false,
        false,
        [-64.0, 272.0, 32.0],
        [-80.0, 272.0, 256.0],
        &[([-128.0, -640.0, 288.0], [0.0, 0.0, 0.0], false, false)],
    );
    assert!(
        (score - (-51.36)).abs() < 0.2,
        "expected Cross_dm LR300 danger ~= -51.36, got {score}"
    );

    // Moving known_pos far away eliminates danger even when live_pos is nearby (no wallhack).
    let far_score = find_item_enemy_proximity_score_with_known_pos(
        BotItemPersona::Lr300,
        100.0,
        0,
        false,
        false,
        false,
        [-64.0, 272.0, 32.0],
        [-80.0, 272.0, 256.0],
        &[([-80.0, 272.0, 256.0], [2000.0, 0.0, 0.0], false, false)],
    );
    assert_eq!(far_score, 0.0);
}
