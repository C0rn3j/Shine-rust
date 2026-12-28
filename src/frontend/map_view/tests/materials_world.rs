//! `map_view` test submodule: materials_world.

use std::collections::HashMap;
use std::path::Path;

use crate::renderer::formats::effector::EffectorScriptIndex;
use crate::renderer::formats::resource::*;
use crate::renderer::formats::slv::{CollisionData, SlvMetadata};
use crate::renderer::formats::slv_geometry::LitGeometry;

use super::super::*;
use super::super::gl::*;
use super::super::types::*;
use super::super::loader::*;


#[test]
fn rotator_trigger_toggles_once_per_entry_and_preserves_angle() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let bytes = std::fs::read(data.join("Maps/enter.SLV")).unwrap();
    let metadata = SlvMetadata::parse(&bytes).unwrap();
    let objects = br#"
      { "classname" "func_rotating" "model" "*1" "targetname" "Fan" "speed" "90" }
      { "classname" "trigger_multiple" "target" "fan" "origin" "10000 10000 10000" }
    "#;
    let parsed = parse_rotating_brushes(objects, &metadata.submodels);
    let triggers = parse_rotator_triggers(objects, &metadata.submodels, &parsed);
    assert_eq!(triggers.len(), 1);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    map.rotators = parsed.into_iter().map(|(_, r)| r).collect();
    map.rotator_triggers = triggers;
    let mut feet = [10000.0, 10000.0, 10000.0];
    map.set_rotator_time(10.0);
    map.step_rotators(&mut feet, 0.1);
    assert!(map.rotators[0].active);
    map.set_rotator_time(11.0);
    map.step_rotators(&mut feet, 0.1);
    assert_eq!(map.rotators[0].angle(11.0), 90.0);
    feet[0] += 200.0;
    map.step_rotators(&mut feet, 0.1);
    feet[0] -= 200.0;
    map.set_rotator_time(12.0);
    map.step_rotators(&mut feet, 0.1);
    assert!(!map.rotators[0].active);
    assert_eq!(map.rotators[0].angle(20.0), 180.0);
}

#[test]
fn rotator_pushes_or_damages_when_blocked() {
    use crate::renderer::formats::slv::{BrushSide, Leaf, Plane};
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let leaf = |cluster, first, count, contents| Leaf { cluster, area: 0,
        bounds_min: [-1000; 3], bounds_max: [1000; 3], first_leaf_face: 0,
        leaf_face_count: 0, source_28: first, source_2a: count, source_2c: contents };
    let planes: Vec<_> = [
        ([1., 0., 0.], 30.), ([-1., 0., 0.], 30.),
        ([0., 1., 0.], 3.), ([0., -1., 0.], 3.),
        ([0., 0., 1.], 40.), ([0., 0., -1.], 40.),
    ].into_iter().map(|(normal, distance)| Plane { normal, distance, source_type: 3, sign_bits: 0 }).collect();
    map.collision = CollisionData { planes, brush_sides: (0..6).map(|plane| BrushSide { plane, texture_info: -1, surface_flags: 0 }).collect(),
        brushes: vec![[0, 6, 1]], leaf_brushes: vec![0],
        leaves: vec![leaf(0, 0, 0, 0), leaf(0, 0, 1, 0)], nodes: vec![] };
    map.first_node = !0;
    map.rotators = vec![RotatingBrush { submodel: 1, targetname: None, origin: [0.; 3], axis: [0., 0., 1.], speed: 90.,
        starts_on: true, active: true, base_angle: 0., changed_at: 0., damage: 7,
        simulation_time: None,
        first_node: !1, bounds_min: [-31., -4., -41.], bounds_max: [31., 4., 41.],
        sounds: MoverSoundSet::default(), door_target_angle: None, door_wait: 0., door_phase: LiftPhase::Bottom,
        door_angle: 0., door_automatic: false, trigger_min: [0.; 3], trigger_max: [0.; 3],
        portal_areas: None, portal_open: false }];
    map.rotator_triggers.clear();
    map.set_rotator_time(0.1);
    let mut feet = [25., 10., -32.];
    let original = feet;
    assert_eq!(map.step_rotators(&mut feet, 0.1), 0);
    assert_ne!(feet, original);
    assert!(!map.box_solid(feet, PLAYER_RADIUS, PLAYER_HEIGHT));
    map.collision.leaves[0] = leaf(-1, 0, 0, 1);
    map.rotators[0].base_angle = 0.;
    map.rotators[0].changed_at = 0.;
    map.set_rotator_time(0.1);
    let mut blocked = original;
    assert_eq!(map.step_rotators(&mut blocked, 0.1), 7);
    assert_eq!(blocked, original);
    // Blocked rotator rolls back to pre-step angle (0.0) instead of clipping through the player.
    assert!((map.rotators[0].angle(0.1) - 0.0).abs() < 1e-4, "angle={}", map.rotators[0].angle(0.1));
    // OG HandleRotatingBrushBlocked (0x10071a20) fires every blocked server frame with no cooldown.
    map.set_rotator_time(0.12);
    assert_eq!(map.step_rotators(&mut blocked, 0.02), 7);
    assert!((map.rotators[0].angle(0.12) - 0.0).abs() < 1e-4, "angle={}", map.rotators[0].angle(0.12));
    map.set_rotator_time(0.151);
    assert_eq!(map.step_rotators(&mut blocked, 0.031), 7);
}

#[test]
fn player_corpse_ring_buffer_keeps_four_slots() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    for i in 0..5 {
        map.spawn_player_corpse([i as f32 * 10.0, 0.0, 0.0], i as f32 * 15.0, i as f32, 0.0);
    }
    assert_eq!(map.player_corpses.len(), 4);
    assert_eq!(map.player_corpses[0].feet[0], 40.0);
    assert_eq!(map.player_corpses[1].feet[0], 10.0);
    assert_eq!(map.player_corpses[2].feet[0], 20.0);
    assert_eq!(map.player_corpses[3].feet[0], 30.0);
    // Corpses despawn 10.0s after entering bodyque (g_cvar_bodyque_time default "10" -> 10.0f).
    let mut feet = map.spawn_pos;
    map.set_rotator_time(12.5);
    map.step_rotators(&mut feet, 0.1);
    assert_eq!(map.player_corpses.len(), 2);
    map.set_rotator_time(14.5);
    map.step_rotators(&mut feet, 0.1);
    assert!(map.player_corpses.is_empty());
}

#[test]
fn bot_corpse_transfers_to_bodyque_on_respawn_and_despawns_after_bodyque_time() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let entries = [crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Fatman n=Fatman c=2").unwrap()];
    map.spawn_bot_previews(data, &entries, false, |_| None);
    map.bots[0].health = 0;
    map.bots[0].gibbed = false;
    map.bots[0].death_variant = 4;
    map.bots[0].death_raw_health = -25;
    map.bots[0].respawn_timer = 0.05;
    map.player_corpses.clear();
    map.player_corpse_cursor = 0;
    map.set_rotator_time(5.0);

    // Not yet respawned: corpse remains on bot entity, not yet in bodyque.
    map.step_bots(map.spawn_pos, false, false, 0.02, None);
    assert!(map.player_corpses.is_empty());

    // Respawn triggers CopyPlayerToBodyQue: corpse enters bodyque with +10.0s despawn_time,
    // preserving death_variant (bDeath_type) and raw_health + 60.
    map.step_bots(map.spawn_pos, false, false, 0.1, None);
    assert_eq!(map.player_corpses.len(), 1);
    assert_eq!(map.player_corpses[0].bot_model_index, Some(0));
    assert_eq!(map.player_corpses[0].death_variant, 4);
    assert_eq!(map.player_corpses[0].health, 35);
    assert!((map.player_corpses[0].despawn_time - 15.0).abs() < 1e-4);

    let mut feet = map.spawn_pos;
    map.set_rotator_time(14.5);
    map.step_rotators(&mut feet, 0.1);
    assert_eq!(map.player_corpses.len(), 1);
    map.set_rotator_time(15.5);
    map.step_rotators(&mut feet, 0.1);
    assert!(map.player_corpses.is_empty());

    // A gibbed bot must not leave a bodyque corpse on respawn.
    map.bots[0].health = 0;
    map.bots[0].gibbed = true;
    map.bots[0].respawn_timer = 0.01;
    map.step_bots(map.spawn_pos, false, false, 0.1, None);
    assert!(map.player_corpses.is_empty());

    // Dead non-gibbed bots and mid-air bodyque corpses fall under gravity and settle on ground.
    let air_pos = [map.spawn_pos[0], map.spawn_pos[1], map.spawn_pos[2] + 48.0];
    map.bots[0].feet = air_pos;
    map.bots[0].velocity = [0.0; 3];
    map.bots[0].on_ground = false;
    map.bots[0].health = 0;
    map.bots[0].gibbed = false;
    map.bots[0].respawn_timer = 1.0;
    map.step_bots(map.spawn_pos, false, false, 0.1, None);
    assert!(map.bots[0].feet[2] < air_pos[2], "dead mid-air bot should fall under gravity");

    map.player_corpses.clear();
    map.player_corpse_cursor = 0;
    map.set_rotator_time(20.0);
    map.spawn_player_corpse_with_state(air_pos, [0.0; 3], false, 0.0, 20.0, 2.0, 1, 0, false, [2; 8], 3);
    let body = map.player_corpses.iter().find(|c| c.feet == air_pos).unwrap();
    assert_eq!((body.weapon, body.body_group_levels), (Some(3), [2; 8]));
    assert!(!map.player_corpses[0].on_ground);
    for step in 1..=60 {
        map.set_rotator_time(20.0 + step as f32 * 0.016);
        map.step_rotators(&mut feet, 0.016);
    }
    assert!(map.player_corpses[0].feet[2] < air_pos[2] - 20.0, "mid-air bodyque corpse should fall to the floor");
    assert!(map.player_corpses[0].on_ground, "bodyque corpse should land and clear velocity");
    assert_eq!(map.player_corpses[0].velocity, [0.0; 3]);
}

#[test]
fn enter_lava_preview_uses_script_color_and_texture_alpha() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let tokens = scripts.get("LavaRed01").expect("shipped lava script");
    assert_eq!(lava_wall_preview(tokens), Some((b"liquids/lava01".to_vec(), [1.0, 0.66, 0.05, 1.0])));
    assert_eq!(classify_material(b"LavaRed01", 0, Some(&scripts)),
        Some((b"liquids/lava01".to_vec(), SurfaceBlend::Alpha(1.0))));
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    assert!(map.surfaces.iter().any(|surface|
        surface.tint == [1.0, 168.0 / 255.0, 12.0 / 255.0, 1.0] && surface.blend == SurfaceBlend::Alpha(1.0)));
    let mut changed = tokens.to_vec();
    let blend = changed.iter_mut().find(|t| t.as_str() == "src_alpha one_minus_src_alpha").unwrap();
    *blend = "one one".into();
    assert!(lava_wall_preview(&changed).is_none());
}

#[test]
fn lava_preview_uv_animates_and_handles_invalid_inputs() {
    let uv = [0.25, 0.75];
    let position = [128.0, 256.0, 0.0];
    let first = lava_preview_uv(uv, position, 0.0);
    assert_ne!(first, lava_preview_uv(uv, position, 5.0));
    assert_ne!(first, lava_preview_uv(uv, [0.0; 3], 0.0));
    assert_eq!(first, lava_preview_uv(uv, position, 1000.0));
    assert_eq!(uv, lava_preview_uv(uv, position, f32::NAN));
    assert_eq!(uv, lava_preview_uv(uv, [f32::INFINITY, 0.0, 0.0], 0.0));
}

#[test]
fn purple_floor_preview_is_script_gated() {
    use crate::renderer::formats::effector::tokenize_effector_script;
    let script = b"ShineMap ( NoLightMap ) Params ( Cull = TwoSided NoSpots ) Layer '0' ( Map = test/purplegradient05 Procedure = HellFire05 )";
    let tokens = tokenize_effector_script(script).unwrap();
    assert!(purple_floor_script(&tokens));
    let mut changed = tokens.clone();
    changed.push("unknown".into());
    assert!(!purple_floor_script(&changed));
}

#[test]
fn enter_purple_floor_uses_the_recognized_procedural_script() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    assert!(purple_floor_script(scripts.get("Hell05_purple").unwrap()));
    let geometry = crate::renderer::formats::slv_geometry::Geometry::parse(
        &std::fs::read(data.join("Maps/enter.SLV")).unwrap()).unwrap();
    let floors = geometry.surfaces.iter().filter(|surface| {
        usize::try_from(surface.texture_info).ok().and_then(|i| geometry.texture_info.get(i))
            .is_some_and(|info| info.name.eq_ignore_ascii_case(b"Hell05_purple"))
            && surface.kind == 1
            && geometry.vertices[surface.vertex_range.clone()].iter().all(|v| v.position[2] == -16.0)
    }).count();
    assert_eq!(floors, 3);
    assert!(geometry.surfaces.iter().filter_map(|surface| {
        let info = usize::try_from(surface.texture_info).ok().and_then(|i| geometry.texture_info.get(i))?;
        if !info.name.eq_ignore_ascii_case(b"Hell05_purple") { return None; }
        Some(geometry.vertices[surface.vertex_range.clone()].iter()
            .map(|v| v.texture_uv[1]).fold(f32::NEG_INFINITY, f32::max))
    }).any(|max_v| max_v > 16.0));
    let texture = crate::renderer::formats::resource::load_named_texture_source(
        &data.join("Textures"), b"test/purplegradient05", 64 * 1024 * 1024, 4 * 1024 * 1024).unwrap();
    assert!(texture.indexed.is_some());
}

#[test]
fn enter_lobby_screens_resolve_spark_procedures() {
    use crate::renderer::formats::effector::tokenize_effector_script;
    let cases = [
        (
            b"Layer '0' ( Map = test/firegradient05 Procedure = HellFire05 )".as_slice(),
            b"test/firegradient05".as_slice(),
            "sparks::hellfire05",
        ),
        (
            b"Layer '0' ( Map = test/firegradient11 Procedure = HellFire11 )".as_slice(),
            b"test/firegradient11".as_slice(),
            "sparks::hellfire11",
        ),
        (
            b"Layer '0' ( Map = test/firegradient13 Procedure = HellFire13 )".as_slice(),
            b"test/firegradient13".as_slice(),
            "sparks::hellfire13",
        ),
        (
            b"Layer '0' ( Map = test/graygradient Procedure = MonitorNoise )".as_slice(),
            b"test/graygradient".as_slice(),
            "sparks::monitornoise",
        ),
    ];
    for (script, expected_tex, expected_proc) in cases {
        let tokens = tokenize_effector_script(script).unwrap();
        let (tex, proc_name) = super::super::loader_materials::generic_spark_proc_spec(&tokens)
            .unwrap_or_else(|| panic!("missing spark spec for {expected_proc}"));
        assert_eq!(tex.as_slice(), expected_tex);
        assert_eq!(proc_name, expected_proc);
    }

    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    for (eff, expected_proc) in [
        ("Hell11", "sparks::hellfire11"),
        ("Hell13", "sparks::hellfire13"),
        ("MonitorN01", "sparks::monitornoise"),
    ] {
        let tokens = scripts.get(eff).unwrap_or_else(|| panic!("missing effector {eff}"));
        let (_, proc_name) = super::super::loader_materials::generic_spark_proc_spec(tokens)
            .unwrap_or_else(|| panic!("{eff} did not resolve to spark procedure"));
        assert_eq!(proc_name, expected_proc);
    }
}

#[test]
fn enter_blue_ctf_panels_use_recognized_procedure() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let tokens = scripts.get("FireCtfBlueN01").unwrap();
    assert!(blue_ctf_script(tokens));
    assert!(classify_material(b"FireCtfBlueN01", 0, Some(&scripts)).is_some());
    let mut changed = tokens.to_vec();
    changed.push("unknown".into());
    assert!(!blue_ctf_script(&changed));
    let geometry = crate::renderer::formats::slv_geometry::Geometry::parse(
        &std::fs::read(data.join("Maps/enter.SLV")).unwrap()).unwrap();
    assert!(geometry.texture_info.iter().any(|info| info.name.eq_ignore_ascii_case(b"FireCtfBlueN01")));
    let texture = crate::renderer::formats::resource::load_named_texture_source(
        &data.join("Textures"), b"test/bluegradient1", 64 * 1024 * 1024, 4 * 1024 * 1024).unwrap();
    assert!(texture.indexed.is_some());
}

#[test]
fn enter_tesla_ceiling_script_and_assets() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let tokens = scripts.get("tesla0").unwrap();
    assert_eq!(
        tesla_script_spec(tokens),
        Some(TeslaScriptSpec {
            base_opaque: None,
            use_lightmap_env: true,
            electric: ["sfx/electric3", "sfx/electric1"],
            grid: None,
        })
    );
    let mut changed = tokens.to_vec();
    changed.push("unknown".into());
    assert!(tesla_script_spec(&changed).is_none());
    let geometry = crate::renderer::formats::slv_geometry::Geometry::parse(
        &std::fs::read(data.join("Maps/enter.SLV")).unwrap()).unwrap();
    assert!(geometry.surfaces.iter().any(|s| {
        let Some(info) = usize::try_from(s.texture_info).ok().and_then(|i| geometry.texture_info.get(i)) else { return false };
        info.name.eq_ignore_ascii_case(b"tesla0") && s.lightmap == 8 && geometry.vertices[s.vertex_range.clone()].iter()
            .any(|v| v.position[1] < -1000.0 && v.position[2] > 64.0)
    }));
    for name in [b"sfx/electric3".as_slice(), b"sfx/electric1".as_slice()] {
        assert!(crate::renderer::formats::resource::load_named_texture_source(
            &data.join("Textures"), name, 64 * 1024 * 1024, 4 * 1024 * 1024).is_ok());
    }
    assert_ne!(tesla_uv([0.2, 0.3], [0.0; 3], 0, 0.0), tesla_uv([0.2, 0.3], [0.0; 3], 0, 0.2));
    assert!(tesla_brightness(0, 0.1) > 0.0);
}

#[test]
fn shipped_tesla_family_scripts_and_assets() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    for name in ["teslan01", "tesla0", "tesla1", "tesla2", "tesla3", "tesla4", "tesla5", "tesla6", "tesla7"] {
        let tokens = scripts.get(name).unwrap_or_else(|| panic!("missing {name}"));
        let spec = tesla_script_spec(tokens).unwrap_or_else(|| panic!("failed to match {name}"));
        for tex in spec.base_opaque.into_iter().chain(spec.electric).chain(spec.grid) {
            assert!(
                crate::renderer::formats::resource::load_named_texture_source(
                    &data.join("Textures"), tex.as_bytes(), 64 * 1024 * 1024, 4 * 1024 * 1024
                ).is_ok(),
                "missing texture {tex} for {name}"
            );
        }
    }
    let geometry = crate::renderer::formats::slv_geometry::Geometry::parse(
        &std::fs::read(data.join("Maps/enter.SLV")).unwrap()).unwrap();
    assert!(geometry.surfaces.iter().any(|s| {
        let Some(info) = usize::try_from(s.texture_info).ok().and_then(|i| geometry.texture_info.get(i)) else { return false };
        info.name.eq_ignore_ascii_case(b"tesla4")
    }));
}

#[test]
fn enter_and_refinery_fog_volumes_and_rays() {
    let fog = BspFogVolume {
        min: [0.0; 3],
        max: [100.0; 3],
        color: [1.0, 1.0, 1.0],
        density: 300.0,
        texture_depth_scale: 1.0,
        axis: -1,
        fog_gen: None,
    };
    assert_eq!(fog.alpha([-10.0, -10.0, -50.0], [50.0, 50.0, -1.0], false, 0.0), 0.0);
    assert!((fog.alpha([50.0, 50.0, -100.0], [50.0, 50.0, 100.0], false, 0.0)
        - (100.0f32 / 300.0).sqrt()).abs() < 1e-5);
    assert!(fog.alpha([50.0, 50.0, -100.0], [50.0, 50.0, 100.0], true, 0.0) > 0.0);
    // A corner on a side wall still has fog when viewed from outside it.
    assert!(fog.alpha([-100.0, 50.0, -100.0], [0.0, 0.0, 100.0], false, 0.0) > 0.0);
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();

    let enter_bytes = std::fs::read(data.join("Maps/enter.SLV")).unwrap();
    let enter_col = CollisionData::parse(&enter_bytes).unwrap();
    let enter_fogs = parse_bsp_fog_volumes(&enter_bytes, &enter_col, Some(&scripts));
    assert_eq!(enter_fogs.len(), 2);
    let fog_n02 = enter_fogs[0].expect("FogN02 in enter.SLV");
    assert_eq!(fog_n02.axis, 1);
    assert_eq!(fog_n02.density, 2500.0);
    assert!(fog_n02.fog_gen.is_some());
    assert!(fog_n02.alpha([-256.0, -146.0, 51.0], [-256.0, -250.0, -256.0], true, 0.0) > 0.5);
    let fan = enter_fogs[1].expect("FogN52 in enter.SLV");
    assert_eq!(fan.min, [-368.0, -448.0, 416.0]);
    assert_eq!(fan.max, [-144.0, -224.0, 656.0]);
    assert_eq!(fan.axis, -1);
    assert_eq!(fan.density, 300.0);
    let geometry = crate::renderer::formats::slv_geometry::Geometry::parse(&enter_bytes).unwrap();
    assert!(geometry.surfaces.iter().any(|s| s.fog == 1 && s.kind == 1
        && geometry.vertices[s.vertex_range.clone()].iter().any(|v| v.position[2] == 656.0)));
    assert!(parse_bsp_fog_volumes(&enter_bytes, &enter_col, None).iter().all(Option::is_none));

    let ref_bytes = std::fs::read(data.join("Maps/Refinery.SLV")).unwrap();
    let ref_col = CollisionData::parse(&ref_bytes).unwrap();
    let ref_fogs = parse_bsp_fog_volumes(&ref_bytes, &ref_col, Some(&scripts));
    assert!(!ref_fogs.is_empty());
    let lava_fog = ref_fogs[0].expect("FogLavaGreen01 in Refinery.SLV");
    assert!(lava_fog.color[1] > lava_fog.color[0] && lava_fog.color[1] > lava_fog.color[2]);
}

#[test]
fn refinery_smoke_client_effects_parse_and_step() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let bytes = std::fs::read(data.join("Maps/Refinery.SLV")).unwrap();
    let meta = SlvMetadata::parse(&bytes).unwrap();
    let objects_text = String::from_utf8_lossy(&meta.objects);
    let entities = parse_entities(&objects_text);
    let sprays = parse_client_effect_sprays(&entities, Some(&scripts));
    let mut smokes: Vec<_> = sprays
        .into_iter()
        .filter(|s| s.config.mode == ParticleSprayMode::PolySegs)
        .collect();
    assert!(!smokes.is_empty(), "Refinery.SLV should have SmokeN1* PolySegs sprays");
    assert!(smokes[0].config.texture_name.is_some());
    smokes[0].step_with_time(0.05, 0.05, &mut crate::engine::runtime::MsvcrtRandom::seeded(1));
    assert!(!smokes[0].particles.is_empty());
}

#[test]
fn enter_initial_spawn_and_pipe_match_original_rng_trace() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    map.prepare_demo_sprays();
    map.spawn_player_burst([480.0, 970.0, 81.0]);
    let fire = (149, 0, 8, b"BurnYN03".as_slice(), [576.0, 900.0, 65.0], 0.0);
    // Independent swap-time counts from the staged DLLs, lcg:1, 50 ms
    // timedemo, only object 149. Check the stream, not just pool occupancy.
    let mut expected = crate::engine::runtime::MsvcrtRandom::seeded(1);
    let mut previous = 0;
    let trace = [
        2770, 2912, 3034, 3036, 3038, 3040, 3042, 3044, 3046, 3048, 3050, 3052,
        3094, 3236, 3298, 3340, 3442, 3464, 3466, 3468, 3470, 3471, 3472, 3493,
        3494, 3515, 3576, 3677, 3758, 3839, 3880, 3881, 3882, 3883, 3884, 3905,
        3906, 3907, 3928, 4009, 4030, 4151, 4232, 4253, 4294, 4295, 4296, 4297,
        4298, 4319, 4320, 4381, 4462, 4483, 4524, 4585, 4646, 4687, 4708, 4709,
        4710, 4711, 4732, 4753, 4754, 4835, 4856, 4957, 5018, 5059, 5080, 5101,
        5122, 5123, 5124, 5145, 5166, 5187, 5248, 5269, 5370, 5411, 5452, 5453,
        5494, 5535, 5536, 5537, 5538, 5599, 5600, 5681, 5762, 5783, 5784, 5825,
        5846, 5907, 5928, 5929, 5970,
    ];
    for (frame, draws) in trace.into_iter().enumerate() {
        map.update_demo_sprays(std::iter::once(fire));
        let mut sprays = map.particle_sprays.borrow_mut();
        sprays.retain(|s| !s.finished());
        for spray in sprays.iter_mut() {
            spray.step_with_time(0.05, frame as f32 * 0.05, &mut map.spray_rng.borrow_mut());
        }
        for _ in previous..draws { expected.next_value(); }
        previous = draws;
        assert_eq!(*map.spray_rng.borrow(), expected, "frame {frame}");
    }
}

#[test]
fn enter_bullet_impact_keeps_smoke_and_sparks_independent_of_marks() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    map.prepare_demo_sprays();
    assert_eq!(map.impact_anims.smoke.len(), 3);
    *map.spray_rng.get_mut() = crate::engine::runtime::MsvcrtRandom::seeded(1);
    let (pos, smoke) = map.bullet_impact([0., 0., -1.], [1., 2., 0.], [0., 0., 1.], 0., false, true);
    assert_eq!(pos, [1., 2., 0.2]);
    assert_eq!(smoke, 18467);
    assert_eq!(map.effect_rolls::<1>(), [19169]);
    assert_eq!(map.particle_sprays.get_mut()[0].emitter_origin, pos);
    assert!(map.surface_marks.get_mut().is_empty());
}

#[test]
fn enter_teleporter_reuses_suspended_pool_in_snapshot_order() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    map.prepare_demo_sprays();
    let pad = (129, 0, 6, b"teleporter".as_slice(), [224., -1872., 28.], 0.);
    map.update_demo_sprays([pad].into_iter());
    // Original frame 29: spawn spray ends at draw 6081; pad emits 15 particles.
    *map.spray_rng.get_mut() = crate::engine::runtime::MsvcrtRandom::seeded(1);
    map.advance_effect_rng(6081);
    map.particle_sprays.get_mut()[0].step_with_time(0.05, 2.55, map.spray_rng.get_mut());
    assert_eq!(map.particle_sprays.get_mut()[0].particles.len(), 15);
    map.update_demo_sprays(std::iter::empty());
    let next = (134, 0, 6, pad.3, [1408., 176., -24.], 0.);
    let spark = (127, 0, 4, b"SparkN02".as_slice(), [-397., -127., 96.], 0.);
    map.update_demo_sprays([spark, next].into_iter());
    let sprays = map.particle_sprays.get_mut();
    assert_eq!(sprays.len(), 2);
    assert_eq!(sprays[1].emitter_origin, next.4);
    assert_eq!(sprays[1].particles.len(), 15);
}

#[test]
fn enter_demo_only_advances_recorded_client_sprays() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    map.prepare_demo_sprays();
    let origin = [576.0, 900.0, 65.0];
    let fire = (149, 0, 8, b"BurnYN03".as_slice(), origin, 0.0);
    map.update_demo_sprays(std::iter::once(fire));
    {
        let mut sprays = map.particle_sprays.borrow_mut();
        assert_eq!(sprays.len(), 1);
        assert_eq!(sprays[0].emitter_origin, origin);
        sprays[0].step_with_time(0.05, 0.05, &mut map.spray_rng.borrow_mut());
        assert_eq!(sprays[0].particles.len(), 7);
    }
    map.update_demo_sprays(std::iter::once(fire));
    assert_eq!(map.particle_sprays.borrow()[0].particles.len(), 7);
    map.update_demo_sprays(std::iter::empty());
    assert!(!map.particle_sprays.borrow()[0].enabled);
    map.update_demo_sprays(std::iter::once(fire));
    assert_eq!(map.particle_sprays.borrow()[0].particles.len(), 7);
    map.update_demo_sprays(std::iter::once((149, 1, 8, fire.3, origin, 0.)));
    assert_eq!(map.particle_sprays.borrow().len(), 1);
    assert!(map.particle_sprays.borrow()[0].particles.is_empty());
}

#[test]
fn enter_burn_client_effects_parse_and_step() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let bytes = std::fs::read(data.join("Maps/enter.SLV")).unwrap();
    let meta = SlvMetadata::parse(&bytes).unwrap();
    let objects_text = String::from_utf8_lossy(&meta.objects);
    let entities = parse_entities(&objects_text);
    let sprays = parse_client_effect_sprays(&entities, Some(&scripts));
    let mut burns: Vec<_> = sprays
        .into_iter()
        .filter(|s| s.config.mode == ParticleSprayMode::PolySegs)
        .collect();
    assert!(!burns.is_empty(), "enter.SLV should have Burn* PolySegs sprays");
    assert!(burns.iter().any(|b| b.config.texture_name.as_deref() == Some(b"lens/31".as_slice())));
    burns[0].step_with_time(0.05, 0.05, &mut crate::engine::runtime::MsvcrtRandom::seeded(1));
    assert!(!burns[0].particles.is_empty());
}

#[test]
fn leonova_trigger_submodels_are_hidden_exposing_tesla3_solar_panels() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let map = load_slv_map("Leonova", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    assert!(map.surfaces.iter().any(|s| s.tesla_layers.is_some()));
    // Trigger hurt submodels (*7, *8) sit over the solar panels with `env7`
    // (`y in 200..824` or `1096..1720`, `z in -2896..-2824`); verify their
    // flat `z = -2824` cap surfaces are not loaded as visible geometry.
    assert!(!map.surfaces.iter().any(|s| {
        s.tesla_layers.is_none()
            && s.overlay.is_some()
            && (s.center[2] - (-2824.0)).abs() < 1.0
            && s.center[0] < -600.0
            && s.center[0] > -1450.0
            && ((s.center[1] - 512.0).abs() < 10.0 || (s.center[1] - 1408.0).abs() < 10.0)
    }));
}

#[test]
fn animated_wall_uses_available_texture_when_first_frame_is_missing() {
    let animation = WallAnimation { frames: vec![0, 7, 0, 9], frame_seconds: 1.0 };
    assert_eq!(animated_wall_texture(0, Some(&animation), 0.0), 7);
    assert_eq!(animated_wall_texture(0, Some(&animation), 1.0), 7);
    assert_eq!(animated_wall_texture(0, Some(&animation), 2.0), 7);
    assert_eq!(animated_wall_texture(0, Some(&animation), 3.0), 9);
    assert_eq!(animated_wall_texture(5, Some(&animation), 2.0), 5);
    assert_eq!(animated_wall_texture(0, Some(&animation), f32::NAN), 7);
    let missing = WallAnimation { frames: vec![0, 0], frame_seconds: 1.0 };
    assert_eq!(animated_wall_texture(0, Some(&missing), 0.0), 0);
    assert_eq!(animated_wall_texture(5, None, 0.0), 5);
}

#[test]
fn recognized_opaque_materials_respect_no_lightmap() {
    let mut scripts = EffectorScriptIndex::default();
    scripts.add_script_bytes(br#"
      .Effector 'unlit' (
        ShineMap ( NoLightmap ) Params ( ) Layer '0' ( Map = test/unlit )
      )
      .Effector 'lit' (
        Params ( ) Layer '0' ( Map = $lightmap )
        Layer '1' ( Map = test/lit Blend 'DST_COLOR ZERO' )
      )
      .Effector 'unknown' (
        ShineMap ( NoLightmap ) Layer '0' ( Map = test/unlit UnknownDirective )
      )
    "#).unwrap();
    assert_eq!(recognized_wall_uses_lightmap(scripts.get("unlit").unwrap()), Some(false));
    assert_eq!(recognized_wall_uses_lightmap(scripts.get("lit").unwrap()), Some(true));
    assert_eq!(recognized_wall_uses_lightmap(scripts.get("unknown").unwrap()), None);
}

#[test]
fn additive_fallback_preserves_source_blend_factor() {
    let tokens = |blend: &str| vec!["layer".into(), "(".into(), "map".into(), "=".into(),
        "t00/test".into(), "blend".into(), blend.into(), ")".into()];
    let (_, one) = fallback_script_texture(&tokens("ONE ONE")).unwrap();
    let (_, alpha) = fallback_script_texture(&tokens("SRC_ALPHA ONE")).unwrap();
    assert_eq!(additive_blend_factors(one), Some((GL_ONE, GL_ONE)));
    assert_eq!(additive_blend_factors(alpha), Some((GL_SRC_ALPHA, GL_ONE)));
    assert_eq!(additive_blend_factors(SurfaceBlend::Alpha(0.5)), None);
}

#[test]
fn enter_environment_overlays_load_and_missing_textures_are_omitted() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut next = 1;
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| {
        let id = next;
        next += 1;
        Some(id)
    }).unwrap();
    assert!(map.surfaces.iter().any(|s| s.tint == [204./255., 229./255., 25./255., 1.0]
        && s.overlay.is_none()
        && s.extra_wall_layers.iter().filter(|l| l.tex_gen == TexGenMode::Environment
            && l.blend == crate::renderer::formats::resource::WallEffectBlend::Additive
            && !l.tc_mods.is_empty()).count() == 1),
        "LightingN11 must draw its modulated reflection exactly once");
    assert!(map.surfaces.iter().any(|s| s.blend == SurfaceBlend::Additive
        && s.tex_gen == TexGenMode::Environment && s.additive_env_layers.is_empty()
        && s.extra_wall_layers.len() == 3
        && s.extra_wall_layers.iter().all(|l| l.tex_gen == TexGenMode::Environment)),
        "LightingN10 must submit its four layers only once");
    assert!(map.surfaces.iter().any(|s| s.overlay.is_some_and(|o| !o.additive)));
    assert!(map.surfaces.iter().any(|s| s.overlay.is_some_and(|o| {
        !o.additive && o.scale == [0.5, 0.7] && o.alpha == 45.0 / 255.0
            && s.extra_wall_layers.iter().all(|l| l.texture_id != o.texture_id)
    })), "EnvN03 must draw chrome once with truncated fixed alpha");
    let missing = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    assert!(missing.surfaces.iter().all(|s| s.overlay.is_none()));
}

#[test]
fn translucent_depth_uses_view_and_moving_brush_transforms() {
    let view = [1., 0., 0., 0., 0., 1., 1., 0., 0., 0., 1., 0., 0., 0., -5., 1.];
    let rot = RotatingBrush { submodel: 1, targetname: None, origin: [0., 10., 0.], axis: [0., 0., 1.], speed: 90.,
        starts_on: true, active: true, base_angle: 0., changed_at: 0., damage: 0,
        simulation_time: None,
        first_node: 0, bounds_min: [0.; 3], bounds_max: [0.; 3],
        sounds: MoverSoundSet::default(), door_target_angle: None, door_wait: 0., door_phase: LiftPhase::Bottom,
        door_angle: 0., door_automatic: false, trigger_min: [0.; 3], trigger_max: [0.; 3],
        portal_areas: None, portal_open: false };
    let lift = Lift { submodel: 1, demo_translation: None, targetname: None, target: None, spawnflags: 0, first_node: 0, initial_bounds_min: [0.; 3], bounds_min: [0.; 3], bounds_max: [0.; 3],
        trigger_min: [0.; 3], trigger_max: [0.; 3], extra_triggers: Vec::new(), wait: 3.0, distance: 0.,
        direction: [0., 1., 0.], automatic: false, speed: 0., offset: 3.,
        phase: LiftPhase::Bottom, sounds: MoverSoundSet::default(),
        waypoints: Vec::new(), waypoint_idx: 0, waypoint_wait: 0., train_time: 0., train_leg: None,
        correction: None,
        door_time: 0., door_leg: None, door_correction: None,
        trigger_cooldown_until: 0., trigger_cooldown_sec: 0.,
        damage: 0., damage_cooldown: 0.,
        portal_areas: None, portal_open: false };
    let depth = surface_eye_depth([2., 0., 1.], Some(&rot), Some(&lift), 1., &view);
    assert!((depth - 11.).abs() < 0.0001);
    let mut items = [(depth, "near"), (-20., "far"), (depth, "same")];
    sort_back_to_front(&mut items);
    assert_eq!(items.map(|(_, name)| name), ["far", "near", "same"]);
}

#[test]
fn enter_additive_sequences_advance_and_wrap() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut next = 1;
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| {
        let id = next;
        next += 1;
        Some(id)
    }).unwrap();
    let surface = map.surfaces.iter().find(|s| matches!(s.blend, SurfaceBlend::Additive)
        && s.animation.as_ref().is_some_and(|a| a.frames.len() > 1))
        .expect("animated additive surface");
    let animation = surface.animation.as_ref().unwrap();
    assert_ne!(surface.texture_at(0.0), surface.texture_at(animation.frame_seconds * 1.1));
    assert_eq!(surface.texture_at(0.0),
        surface.texture_at(animation.frame_seconds * (animation.frames.len() as f32 + 0.1)));
    assert_eq!(surface.texture_at(f32::NAN), surface.texture_id);
}

#[test]
fn enter_lightmapped_sequences_advance_and_wrap() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut next = 1;
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| {
        let id = next;
        next += 1;
        Some(id)
    }).unwrap();
    let surface = map.surfaces.iter().find(|s| matches!(s.blend, SurfaceBlend::Opaque)
        && s.animation.as_ref().is_some_and(|a| a.frames.len() > 1))
        .expect("animated lightmapped surface");
    let animation = surface.animation.as_ref().unwrap();
    assert_ne!(surface.texture_at(0.0), surface.texture_at(animation.frame_seconds * 1.1));
    assert_eq!(surface.texture_at(0.0),
        surface.texture_at(animation.frame_seconds * (animation.frames.len() as f32 + 0.1)));
    assert_eq!(surface.texture_at(f32::NAN), surface.texture_id);
}

#[test]
fn enter_doors_move_and_remain_solid() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("Enter", &data, None, |_| None).unwrap();
    assert_eq!(map.lifts.len(), 3);
    assert!(map.surfaces.iter().any(|s| s.mover == Some(0)));
    assert!(map.surfaces.iter().any(|s| s.mover == Some(1)));
    let closed = [-336.0, -568.0, 64.0];
    assert!(map.point_solid(closed));
    assert!(map.box_solid([-336.0, -568.0, 0.0], PLAYER_RADIUS, PLAYER_HEIGHT));
    let mut feet = [-288.0, -610.0, 0.0];
    let mut velocity = [0.0; 3];
    let sound = map.step_lifts(&mut feet, &mut velocity, 0.5);
    assert!(sound.started && !sound.stopped && !sound.moving);
    assert!(map.lifts[0].offset > 70.0 && map.lifts[1].offset > 70.0);
    assert!(!map.point_solid(closed));
    assert!(map.point_solid([-416.0, -568.0, 64.0]));
    assert_eq!(map.step_lifts(&mut feet, &mut velocity, 0.1), DoorSounds::default());
    feet = [0.0, 0.0, 0.0];
    // With OG's 1.0s auto-door trigger debounce (0x1007006a) and arrival+3.0s deadline
    // (0.328 + 3.0 = 3.328s), stepping 2.9s from t=0.6s lands mid-close (t=3.5s).
    let sound = map.step_lifts(&mut feet, &mut velocity, 2.9);
    assert!(!sound.started && sound.moving && !sound.stopped);
    let sound = map.step_lifts(&mut feet, &mut velocity, 0.5);
    assert!(!sound.started && !sound.moving && sound.stopped);
    assert!(map.point_solid(closed));
    feet = [-288.0, -610.0, 0.0];
    let sound = map.step_lifts(&mut feet, &mut velocity, 0.1);
    assert!(sound.started && sound.moving && !sound.stopped);
}

#[test]
fn enter_lift_moves_its_brush_and_carries_player_both_ways() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("Enter", &data, None, |_| None).unwrap();
    assert_eq!(map.lifts.len(), 3);
    assert!((map.lifts[2].distance - 182.0).abs() < 0.1);
    assert!(map.surfaces.iter().any(|s| s.mover == Some(2)));
    let mut feet = [1376.0, 928.0, -249.0];
    let mut velocity = [0.0; 3];
    assert!(map.point_solid([1376.0, 928.0, -252.0]));
    let start_sound = map.step_lifts(&mut feet, &mut velocity, 0.5);
    assert!(start_sound.started && start_sound.moving && !start_sound.stopped);
    assert!(start_sound.one_shots.iter().any(|(p, _)| p == "elevator/fast_platf_start.wav"));
    assert!(start_sound.active_loops.iter().any(|(p, _)| p == "elevator/fast_platf_go.wav"));
    assert!((feet[2] + 149.0).abs() < 0.1);
    assert!(!map.point_solid([1376.0, 928.0, -252.0]));
    assert!(map.point_solid([1376.0, 928.0, -152.0]));
    let top_sound = map.step_lifts(&mut feet, &mut velocity, 0.5);
    assert!(top_sound.stopped);
    assert!(top_sound.one_shots.iter().any(|(p, _)| p == "elevator/fast_platf_end.wav"));
    assert!((feet[2] + 67.0).abs() < 0.1);
    let down_start = map.step_lifts(&mut feet, &mut velocity, 3.0);
    assert!(down_start.started);
    let down_stop = map.step_lifts(&mut feet, &mut velocity, 1.0);
    assert!(down_stop.stopped);
    assert!((feet[2] + 249.0).abs() < 0.1);
}

#[test]
fn func_door_and_plat_respect_wait_extra_triggers_and_inset_plat_bounds() {
    let make_sub = || crate::renderer::formats::slv::Submodel {
        bounds_min: [0.0, 0.0, 0.0],
        bounds_max: [100.0, 100.0, 100.0],
        origin: [0.0; 3],
        radius: 0.0,
        source_words: [0; 3],
    };
    let submodels = vec![make_sub(), make_sub(), make_sub()];
    let objects = concat!(
        r#"{ "classname" "func_door" "model" "*1" "angle" "-1" "speed" "100" "lip" "8" "wait" "1.5" "targetname" "d1" }"#, "\n",
        r#"{ "classname" "trigger_multiple" "target" "d1" "origin" "0 0 0" }"#, "\n",
        r#"{ "classname" "trigger_multiple" "target" "d1" "origin" "500 0 0" }"#, "\n",
        r#"{ "classname" "func_door" "model" "*2" "angle" "-1" "speed" "100" "lip" "8" "wait" "-1" }"#, "\n",
        r#"{ "classname" "func_plat" "model" "*2" "lip" "8" }"#, "\n",
    );
    let parsed = super::super::loader_entities::parse_lifts(objects.as_bytes(), &submodels);
    assert_eq!(parsed.len(), 3);
    // Distance uses full inflated bounds (100 - 8 = 92), no -2.0 trim.
    let d1 = &parsed[0].1;
    assert!((d1.distance - 92.0).abs() < 1e-4, "expected 92.0, got {}", d1.distance);
    assert!((d1.wait - 1.5).abs() < 1e-4);
    assert_eq!(d1.extra_triggers.len(), 1);
    let stay_open = &parsed[1].1;
    assert!((stay_open.wait + 1.0).abs() < 1e-4);
    let plat = &parsed[2].1;
    assert!((plat.distance - 92.0).abs() < 1e-4);
    // CreateDoorTriggerVolumeEntity (0x100710f0): 25u XY inset, z_max = bounds_max[2] + 8.
    assert_eq!(plat.trigger_min, [25.0, 25.0, 8.0]);
    assert_eq!(plat.trigger_max, [75.0, 75.0, 108.0]);
    assert_eq!(plat.bounds_min, [0.0, 0.0, -92.0]);
    assert_eq!(plat.bounds_max, [100.0, 100.0, 8.0]);
    assert_eq!(plat.translation(), [0.0, 0.0, -92.0]);
    let mut raised = plat.clone();
    raised.offset = raised.distance;
    assert_eq!(raised.translation(), [0.0; 3]);

    // Runtime check with minimal LoadedMap using Enter so we exercise advance_lifts end-to-end.
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("Enter", &data, None, |_| None).unwrap();
    // Second trigger_multiple activates lift d1; custom wait=1.5 starts descending after 1.5s.
    map.lifts[2].automatic = false;
    map.lifts[2].wait = 1.5;
    map.lifts[2].trigger_min = [-50.0, -50.0, -50.0];
    map.lifts[2].trigger_max = [50.0, 50.0, 50.0];
    map.lifts[2].extra_triggers = vec![([400.0, 400.0, 0.0], [500.0, 500.0, 100.0])];
    let mut feet = [450.0, 450.0, 10.0];
    let mut vel = [0.0; 3];
    map.step_lifts(&mut feet, &mut vel, 0.1);
    assert_eq!(map.lifts[2].phase, LiftPhase::Up);
    map.step_lifts(&mut feet, &mut vel, 1.0);
    assert!(matches!(map.lifts[2].phase, LiftPhase::Waiting(_)));
    feet = [900.0, 900.0, 0.0];
    map.step_lifts(&mut feet, &mut vel, 1.0);
    assert!(matches!(map.lifts[2].phase, LiftPhase::Waiting(_)));
    map.step_lifts(&mut feet, &mut vel, 0.6);
    assert_eq!(map.lifts[2].phase, LiftPhase::Down);

    // Negative wait holds door open indefinitely.
    map.lifts[2].offset = 0.0;
    map.lifts[2].phase = LiftPhase::Bottom;
    map.lifts[2].wait = -1.0;
    feet = [450.0, 450.0, 10.0];
    map.step_lifts(&mut feet, &mut vel, 0.1);
    map.step_lifts(&mut feet, &mut vel, 1.0);
    feet = [900.0, 900.0, 0.0];
    map.step_lifts(&mut feet, &mut vel, 100.0);
    assert!(matches!(map.lifts[2].phase, LiftPhase::Waiting(t) if t.is_infinite()));
}

#[test]
fn bots_trigger_and_ride_lifts_without_advancing_them_multiple_times() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let entries = [crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300").unwrap()];
    map.spawn_bot_previews(data, &entries, false, |_| None);
    assert_eq!(map.bots.len(), 1);
    map.bots[0].feet = [1376.0, 928.0, -249.0];
    map.bots[0].velocity = [0.0; 3];
    let mut player = [0.0, 0.0, 0.0];
    let mut velocity = [0.0; 3];
    map.step_lifts(&mut player, &mut velocity, 0.5);
    assert!((map.bots[0].feet[2] + 149.0).abs() < 0.1);
    assert!((map.lifts[2].offset - 100.0).abs() < 0.1);
    map.step_lifts(&mut player, &mut velocity, 0.5);
    map.step_lifts(&mut player, &mut velocity, 3.0);
    map.step_lifts(&mut player, &mut velocity, 1.0);
    assert!((map.bots[0].feet[2] + 249.0).abs() < 0.1);
    map.bots[0].health = 0;
    map.step_lifts(&mut player, &mut velocity, 0.5);
    assert_eq!(map.lifts[2].offset, 0.0);
}

#[test]
fn enter_lift_works_with_player_physics() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("Enter", &data, None, |_| None).unwrap();
    let mut feet = [1376.0, 928.0, -247.0];
    let mut velocity = [0.0; 3];
    let mut grounded = true;
    let mut high = feet[2];
    let mut returned = false;
    let mut grounded_frames = 0usize;
    for frame in 0..360 {
        map.step_lifts(&mut feet, &mut velocity, 1.0 / 60.0);
        map.step_player(&mut feet, &mut velocity, &mut grounded,
            [0.0; 2], false, false, 0.0, 1.0 / 60.0);
        if frame >= 10 && grounded {
            grounded_frames += 1;
        }
        high = high.max(feet[2]);
        returned |= high > -75.0 && feet[2] < -220.0;
    }
    assert!(high > -75.0, "player did not ascend: {high}");
    assert!(returned, "player did not descend: {feet:?}");
    assert!(grounded_frames >= 340, "player should stay grounded while riding lift, got {grounded_frames}/350");

    // Falling onto the lift from top + 5.0 must land quickly instead of slowly sinking.
    let mut drop_feet = [1376.0, 928.0, -243.0];
    let mut drop_vel = [0.0, 0.0, -50.0];
    let mut drop_grounded = false;
    for _ in 0..8 {
        map.step_lifts(&mut drop_feet, &mut drop_vel, 1.0 / 60.0);
        map.step_player(&mut drop_feet, &mut drop_vel, &mut drop_grounded,
            [0.0; 2], false, false, 0.0, 1.0 / 60.0);
    }
    assert!(drop_grounded, "player landing on lift from +5 units should ground within 8 frames: feet={drop_feet:?}");
}

#[test]
fn enter_lift_does_not_pass_through_player_holding_jump() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("Enter", &data, None, |_| None).unwrap();
    let mut feet = [1376.0, 928.0, -247.0];
    let mut velocity = [0.0; 3];
    let mut grounded = true;
    for frame in 0..180 {
        map.step_lifts(&mut feet, &mut velocity, 1.0 / 60.0);
        map.step_player(&mut feet, &mut velocity, &mut grounded,
            [0.0; 2], true, false, 0.0, 1.0 / 60.0);
        let top = map.lifts[2].bounds_max[2] - 1.0 + map.lifts[2].offset;
        assert!(feet[2] >= top - 2.0,
            "frame {frame}: feet {feet:?}, platform top {top}, velocity {velocity:?}");
    }
}

#[test]
fn holding_jump_on_fast_elevators_preserves_og_arc_and_jump_count() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let cases = [
        ("Enter",  "*13", [1376.0,   928.0, -247.9875], 150usize, 5usize, -9.7371f32,   0.0f32),
        ("towers", "*4",  [-256.0, -1360.0,   -1.9875], 180usize, 7usize, 732.0541f32, -2.0f32),
        ("dem",    "*13", [-845.0,   -45.0, -615.9875], 150usize, 4usize, -183.6503f32, 0.0f32),
    ];
    let dt = (1.0 / 60.0f64) as f32;
    for (map_name, model_name, start, ticks, expected_jumps, expected_peak_z, top_bias) in cases {
        let mut map = load_slv_map(map_name, &data, Some(data.parent().unwrap()), |_| None).unwrap();
        let sub_idx: usize = model_name[1..].parse().unwrap();
        let lift_idx = map.lifts.iter().position(|l| l.submodel == sub_idx)
            .unwrap_or_else(|| panic!("{map_name} missing lift {model_name}"));
        let mut sim_time = 0.0f32;
        while sim_time < 1.2f32 {
            sim_time += dt;
        }
        map.set_sim_time(sim_time);
        for lift in &mut map.lifts {
            lift.door_time = sim_time;
        }
        let mut feet = start;
        let mut vel = [0.0f32; 3];
        let mut grounded = true;
        let mut ducked = false;
        let mut jump_held = false;
        let mut knockback_time = 0.0f32;
        let mut landing_time = 0.0f32;
        let mut jumps = 0usize;
        let mut peak_z = feet[2];
        for frame in 0..ticks {
            let prev_time = sim_time;
            sim_time += dt;
            let pm_dt = (sim_time - prev_time).clamp(0.001, 0.2);
            map.set_sim_time(sim_time);
            let prev_grounded = grounded;
            map.step_lifts_og_motion(&mut feet, &mut vel, dt);
            map.step_rotators_og_motion(&mut feet, dt);
            // Match Shine.ini `Space = jump`: buttons=0x0002 with up_move=0 (clears PMF_JUMP_HELD).
            map.step_player_with_actors_full(
                &mut feet, &mut vel, &mut grounded,
                [0.0, 0.0], true, false, 0.0, pm_dt, &[],
                &mut knockback_time, &mut landing_time,
                Some(0.0), false, Some(&mut ducked), Some(&mut jump_held), true,
            );
            map.step_lifts_og_triggers(feet);
            map.step_rotators_og_triggers(feet);
            if prev_grounded && !grounded {
                jumps += 1;
            }
            peak_z = peak_z.max(feet[2]);
            let lift = &map.lifts[lift_idx];
            let top = lift.bounds_max[2] - 1.0 + top_bias + lift.offset;
            assert!(feet[2] >= top - 2.0,
                "{map_name} frame {frame}: feet {feet:?} fell below lift top {top}");
        }
        assert_eq!(jumps, expected_jumps, "{map_name}: jump count mismatch (got {jumps}, expected {expected_jumps})");
        assert!((peak_z - expected_peak_z).abs() < 0.2,
            "{map_name}: peak_z {peak_z:.4} != expected OG {expected_peak_z:.4}");
    }
}

#[test]
fn enter_elevator_cycles_up_and_down_while_player_stands_on_it() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let start = [1376.0f32, 928.0, -247.9875];
    let duration = 13.0f64;

    // OG frame order across 20/60/120Hz.
    for hz in [20u32, 60, 120] {
        let mut map = load_slv_map("Enter", &data, Some(data.parent().unwrap()), |_| None).unwrap();
        let lift_idx = map.lifts.iter().position(|l| l.submodel == 13)
            .expect("Enter missing lift *13");
        let dt = (1.0 / hz as f64) as f32;
        let mut sim_time = 0.0f32;
        while sim_time < 1.2f32 {
            sim_time += dt;
        }
        map.set_sim_time(sim_time);
        map.set_lift_time(sim_time);
        let mut feet = start;
        let mut vel = [0.0f32; 3];
        let mut grounded = true;
        let mut ducked = false;
        let mut jump_held = false;
        let mut knockback_time = 0.0f32;
        let mut landing_time = 0.0f32;
        let mut prev_phase = map.lifts[lift_idx].phase;
        let mut top_arrivals = 0usize;
        let mut descents = 0usize;
        let mut retriggers = 0usize;
        let mut peak_z = feet[2];
        let mut min_after_peak = feet[2];
        let ticks = (duration * hz as f64).round() as usize;
        for frame in 0..ticks {
            let prev_time = sim_time;
            sim_time += dt;
            let pm_dt = (sim_time - prev_time).clamp(0.001, 0.2);
            map.set_sim_time(sim_time);
            map.step_lifts_og_motion(&mut feet, &mut vel, dt);
            map.step_rotators_og_motion(&mut feet, dt);
            map.step_player_with_actors_full(
                &mut feet, &mut vel, &mut grounded,
                [0.0, 0.0], false, false, 0.0, pm_dt, &[],
                &mut knockback_time, &mut landing_time,
                Some(0.0), false, Some(&mut ducked), Some(&mut jump_held), true,
            );
            map.step_lifts_og_triggers(feet);
            map.step_rotators_og_triggers(feet);
            let lift = &map.lifts[lift_idx];
            let phase = lift.phase;
            if matches!(phase, LiftPhase::Waiting(_)) && !matches!(prev_phase, LiftPhase::Waiting(_)) {
                top_arrivals += 1;
            }
            if phase == LiftPhase::Down && prev_phase != LiftPhase::Down {
                descents += 1;
            }
            if phase == LiftPhase::Up && prev_phase == LiftPhase::Down {
                retriggers += 1;
            }
            prev_phase = phase;
            assert!(grounded, "OG {hz}Hz frame {frame}: lost ground at feet={feet:?} offset={}", lift.offset);
            let expected_z = start[2] + lift.offset;
            assert!((feet[2] - expected_z).abs() < 0.15,
                "OG {hz}Hz frame {frame}: feet[2]={:.4} != expected {expected_z:.4} (offset={:.4})",
                feet[2], lift.offset);
            peak_z = peak_z.max(feet[2]);
            if top_arrivals > 0 {
                min_after_peak = min_after_peak.min(feet[2]);
            }
        }
        assert!(top_arrivals >= 2, "OG {hz}Hz: expected >= 2 top arrivals, got {top_arrivals}");
        assert!(descents >= 2, "OG {hz}Hz: expected >= 2 descents, got {descents}");
        assert!(retriggers >= 2, "OG {hz}Hz: expected >= 2 Down->Up re-triggers, got {retriggers}");
        assert!(peak_z >= -66.1 && peak_z <= -65.8, "OG {hz}Hz: unexpected peak_z={peak_z:.4}");
        assert!(min_after_peak < -220.0, "OG {hz}Hz: did not carry player down, min_after_peak={min_after_peak:.4}");
    }

    // Live ShineNative gameplay path (`step_brush_frame` + `step_player_timed`) at 60Hz.
    let mut map = load_slv_map("Enter", &data, Some(data.parent().unwrap()), |_| None).unwrap();
    let lift_idx = map.lifts.iter().position(|l| l.submodel == 13)
        .expect("Enter missing lift *13");
    let dt = (1.0 / 60.0f64) as f32;
    let mut feet = start;
    let mut vel = [0.0f32; 3];
    let mut grounded = true;
    let mut knockback_time = 0.0f32;
    let mut landing_time = 0.0f32;
    let mut prev_phase = map.lifts[lift_idx].phase;
    let mut top_arrivals = 0usize;
    let mut descents = 0usize;
    let mut retriggers = 0usize;
    let mut peak_z = feet[2];
    let mut min_after_peak = feet[2];
    let ticks = (duration * 60.0).round() as usize;
    for frame in 0..ticks {
        let elapsed = (frame as f32 + 1.0) * dt;
        map.step_brush_frame(&mut feet, &mut vel, 1.1 + elapsed, dt);
        map.step_rotators(&mut feet, dt);
        map.step_player_timed(
            &mut feet, &mut vel, &mut grounded,
            [0.0, 0.0], false, false, 0.0, dt,
            &mut knockback_time, &mut landing_time,
        );
        let lift = &map.lifts[lift_idx];
        let phase = lift.phase;
        if matches!(phase, LiftPhase::Waiting(_)) && !matches!(prev_phase, LiftPhase::Waiting(_)) {
            top_arrivals += 1;
        }
        if phase == LiftPhase::Down && prev_phase != LiftPhase::Down {
            descents += 1;
        }
        if phase == LiftPhase::Up && prev_phase == LiftPhase::Down {
            retriggers += 1;
        }
        prev_phase = phase;
        assert!(grounded, "live 60Hz frame {frame}: lost ground at feet={feet:?} offset={}", lift.offset);
        let expected_z = start[2] + lift.offset;
        assert!((feet[2] - expected_z).abs() < 0.15,
            "live 60Hz frame {frame}: feet[2]={:.4} != expected {expected_z:.4} (offset={:.4})",
            feet[2], lift.offset);
        peak_z = peak_z.max(feet[2]);
        if top_arrivals > 0 {
            min_after_peak = min_after_peak.min(feet[2]);
        }
    }
    assert!(top_arrivals >= 2, "live 60Hz: expected >= 2 top arrivals, got {top_arrivals}");
    assert!(descents >= 2, "live 60Hz: expected >= 2 descents, got {descents}");
    assert!(retriggers >= 2, "live 60Hz: expected >= 2 Down->Up re-triggers, got {retriggers}");
    assert!(peak_z >= -66.1 && peak_z <= -65.8, "live 60Hz: unexpected peak_z={peak_z:.4}");
    assert!(min_after_peak < -220.0, "live 60Hz: did not carry player down, min_after_peak={min_after_peak:.4}");
}

#[test]
fn enter_elevator_descends_and_stops_at_bottom_when_player_steps_off_at_top() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("Enter", &data, Some(data.parent().unwrap()), |_| None).unwrap();
    let lift_idx = map.lifts.iter().position(|l| l.submodel == 13)
        .expect("Enter missing lift *13");
    let dt = (1.0 / 60.0f64) as f32;
    let mut sim_time = 0.0f32;
    while sim_time < 1.2f32 {
        sim_time += dt;
    }
    map.set_sim_time(sim_time);
    map.set_lift_time(sim_time);
    let mut feet = [1376.0f32, 928.0, -247.9875];
    let mut vel = [0.0f32; 3];
    let mut grounded = true;
    let mut ducked = false;
    let mut jump_held = false;
    let mut knockback_time = 0.0f32;
    let mut landing_time = 0.0f32;

    // Ride up to the top until the lift enters Waiting.
    let mut reached_top = false;
    for _ in 0..180 {
        let prev_time = sim_time;
        sim_time += dt;
        let pm_dt = (sim_time - prev_time).clamp(0.001, 0.2);
        map.set_sim_time(sim_time);
        map.step_lifts_og_motion(&mut feet, &mut vel, dt);
        map.step_rotators_og_motion(&mut feet, dt);
        map.step_player_with_actors_full(
            &mut feet, &mut vel, &mut grounded,
            [0.0, 0.0], false, false, 0.0, pm_dt, &[],
            &mut knockback_time, &mut landing_time,
            Some(0.0), false, Some(&mut ducked), Some(&mut jump_held), true,
        );
        map.step_lifts_og_triggers(feet);
        map.step_rotators_og_triggers(feet);
        if matches!(map.lifts[lift_idx].phase, LiftPhase::Waiting(_)) {
            reached_top = true;
            break;
        }
    }
    assert!(reached_top, "lift *13 never reached Waiting at top");
    assert!((feet[2] + 65.9875).abs() < 0.15, "unexpected top feet={feet:?}");

    // Step off onto the upper walkway outside *13 and *14.
    feet = [1150.0, 928.0, -65.9875];
    vel = [0.0; 3];
    let mut saw_down = false;
    let mut saw_bottom = false;
    for frame in 0..270 {
        sim_time += dt;
        map.set_sim_time(sim_time);
        map.step_lifts_og_motion(&mut feet, &mut vel, dt);
        map.step_rotators_og_motion(&mut feet, dt);
        map.step_lifts_og_triggers(feet);
        map.step_rotators_og_triggers(feet);
        let lift = &map.lifts[lift_idx];
        if lift.phase == LiftPhase::Down {
            saw_down = true;
        }
        if saw_down && lift.phase == LiftPhase::Bottom {
            saw_bottom = true;
            assert_eq!(lift.offset, 0.0, "frame {frame}: Bottom lift offset should be 0.0");
        }
        if saw_bottom {
            assert_eq!(lift.phase, LiftPhase::Bottom,
                "frame {frame}: lift should stay at Bottom when nobody triggers it");
            assert_eq!(lift.offset, 0.0,
                "frame {frame}: lift offset should remain 0.0 at Bottom");
        }
    }
    assert!(saw_down, "lift *13 never descended after player stepped off at top");
    assert!(saw_bottom, "lift *13 never stopped at Bottom after descending");
}

#[test]
fn shipped_elevators_cycle_up_and_down_while_player_stands_on_them() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let cases = [
        ("Enter",    13usize, [1376.0f32,   928.0, -247.9875], -247.9875f32, 7.5f64),
        ("Cross",     6,      [ 216.0,     -704.0,    4.0125],    4.0125,    7.5),
        ("Orcstone",  1,      [   0.0,     -400.0,   -1.9318],   -1.9318,    8.5),
        // Refinery *21 sits 4u recessed below the surrounding floor lip (-191.84); OG snaps up to -191.84 until offset >= 4.0.
        ("Refinery", 21,      [ 904.0,       80.0, -195.8400], -191.8400,    8.0),
        ("Requiem",   4,      [ 288.0,      392.0,    0.2352],    0.2352,    8.0),
        ("af",        4,      [-1208.0,    -656.0,    0.0125],    0.0125,    7.5),
        ("dem",      13,      [-845.0,      -45.0, -615.9875], -615.9875,    6.0),
        ("kraft",     1,      [-528.0,      160.0, -119.9875], -119.9875,    5.5),
        ("kraft",     6,      [   0.0,      564.0, -487.9875], -487.9875,    6.5),
        ("mining",    5,      [ 304.0,     3128.0,   96.0125],   96.0125,    7.0),
        ("rng",      17,      [ 696.0,        0.0,    8.0125],    8.0125,    6.0),
        ("towers",    2,      [   0.0,        0.0, -193.7651], -193.7651,    9.0),
        ("towers",    4,      [-256.0,    -1360.0,   -1.9875],   -1.9875,    7.0),
        ("trial",     1,      [ 932.0,     1360.0,  -71.9875],  -71.9875,    7.5),
    ];
    let dt = (1.0 / 60.0f64) as f32;
    for (map_name, sub_idx, start, floor_z, duration) in cases {
        let mut map = load_slv_map(map_name, &data, Some(data.parent().unwrap()), |_| None).unwrap();
        let lift_idx = map.lifts.iter().position(|l| l.submodel == sub_idx)
            .unwrap_or_else(|| panic!("{map_name} missing lift *{sub_idx}"));
        let target_dist = map.lifts[lift_idx].distance;
        let mut sim_time = 0.0f32;
        while sim_time < 1.2f32 {
            sim_time += dt;
        }
        map.set_sim_time(sim_time);
        map.set_lift_time(sim_time);
        let mut feet = start;
        let mut vel = [0.0f32; 3];
        let mut grounded = true;
        let mut ducked = false;
        let mut jump_held = false;
        let mut knockback_time = 0.0f32;
        let mut landing_time = 0.0f32;
        let mut prev_phase = map.lifts[lift_idx].phase;
        let mut stage = 0u8; // 0: start, 1: Up, 2: Waiting, 3: Down, 4: Up again
        let mut peak_offset = 0.0f32;
        let ticks = (duration * 60.0).round() as usize;
        for frame in 0..ticks {
            let prev_time = sim_time;
            sim_time += dt;
            let pm_dt = (sim_time - prev_time).clamp(0.001, 0.2);
            map.set_sim_time(sim_time);
            map.step_lifts_og_motion(&mut feet, &mut vel, dt);
            map.step_rotators_og_motion(&mut feet, dt);
            map.step_player_with_actors_full(
                &mut feet, &mut vel, &mut grounded,
                [0.0, 0.0], false, false, 0.0, pm_dt, &[],
                &mut knockback_time, &mut landing_time,
                Some(0.0), false, Some(&mut ducked), Some(&mut jump_held), true,
            );
            map.step_lifts_og_triggers(feet);
            map.step_rotators_og_triggers(feet);
            let lift = &map.lifts[lift_idx];
            let phase = lift.phase;
            stage = match (stage, prev_phase, phase) {
                (0, _, LiftPhase::Up) => 1,
                (1, _, LiftPhase::Waiting(_)) => 2,
                (2, _, LiftPhase::Down) => 3,
                (3, LiftPhase::Down, LiftPhase::Up) => 4,
                _ => stage,
            };
            prev_phase = phase;
            peak_offset = peak_offset.max(lift.offset);
            assert!(grounded, "{map_name} *{sub_idx} frame {frame}: lost ground at feet={feet:?} offset={}", lift.offset);
            let expected_z = (start[2] + lift.offset).max(floor_z);
            assert!((feet[2] - expected_z).abs() < 0.15,
                "{map_name} *{sub_idx} frame {frame}: feet[2]={:.4} != expected {expected_z:.4} (offset={:.4})",
                feet[2], lift.offset);
        }
        assert_eq!(stage, 4, "{map_name} *{sub_idx}: did not complete Up->Waiting->Down->Up cycle (stage={stage})");
        assert!((peak_offset - target_dist).abs() < 0.1,
            "{map_name} *{sub_idx}: peak_offset {peak_offset:.4} != distance {target_dist:.4}");
    }
}

#[test]
fn enter_teleporter_railing_intersects_whole_player_box() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let map = load_slv_map("Enter", &data, None, |_| None).unwrap();
    let feet = [722.0, 962.0, -192.0];
    // This solid post sits between all nine old XY samples.
    assert!(map.point_solid([728.0, 976.0, -143.0]));
    for dx in [-PLAYER_RADIUS, 0.0, PLAYER_RADIUS] {
        for dy in [-PLAYER_RADIUS, 0.0, PLAYER_RADIUS] {
            for z in (1..64).step_by(8) {
                assert!(!map.point_solid([feet[0] + dx, feet[1] + dy, feet[2] + z as f32]));
            }
        }
    }
    assert!(map.box_solid(feet, PLAYER_RADIUS, PLAYER_HEIGHT));

    let mut feet = [722.0, 950.0, -192.0];
    let mut velocity = [0.0, 360.0, 0.0];
    let mut grounded = false;
    map.step_player(&mut feet, &mut velocity, &mut grounded,
        [0.0, 1.0], false, true, 0.0, 0.1);
    assert!(feet[1] < 960.0, "walked through the post: {feet:?}");
}

#[test]
fn glass_blocks_player_until_destroyed_and_again_after_respawn() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("tmm_ctf", &data.join("Maps"), Some(data), |_| None).unwrap();
    let start = [1454., 1704., 144.];
    let end = [1534., 1704., 144.];
    let center = [1494., 1704., 144.];
    let hit = map.trace_player_box(start, end, &[]).unwrap();
    assert!(!hit.start_solid && hit.fraction < 0.5 && hit.normal[0] < -0.9, "{hit:?}");
    assert!(map.box_solid(center, PLAYER_RADIUS, PLAYER_HEIGHT));
    let eye = [1454., 1704., 176.];
    assert!(map.damage_breakable_ray(eye, [1., 0., 0.], 80., 10000).unwrap().1);
    let clear = map.trace_player_box(start, end, &[]).unwrap();
    assert_eq!(clear.fraction, 1., "{clear:?}");
    assert!(!map.box_solid(center, PLAYER_RADIUS, PLAYER_HEIGHT));
    map.step_breakables(10.);
    assert_eq!(map.trace_player_box(start, end, &[]).unwrap().fraction, hit.fraction);
    assert!(map.box_solid(center, PLAYER_RADIUS, PLAYER_HEIGHT));
}

#[test]
fn refinery_glass_uses_entity_origin_for_collision_and_damage() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Refinery", &data.join("Maps"), Some(data), |_| None).unwrap();
    // Sample inside the narrow window, away from its solid frame.
    let center = [-152., 413., 160.];
    assert!(map.box_solid(center, 2., 8.));
    assert!(map.damage_breakable_ray([-152., 403., 160.], [0., 1., 0.], 20., 10000).unwrap().1);
    assert!(!map.box_solid(center, 2., 8.));
}

#[test]
fn standalone_point_coronas_load_without_wall_geometry() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let map = load_slv_map("af", &data, data.parent(), |_| Some(1)).unwrap();
    let lamps: Vec<_> = map.map_effect_flares.iter()
        .filter(|f| f.normal == [0.0; 3] && f.emit_point).collect();
    assert_eq!(lamps.len(), 20);
    let lamp = lamps.iter().find(|f| f.center == [888.0, 160.0, 104.0]).unwrap();
    assert_eq!(lamp.color, [1.0, 0.5555556, 0.0]);
    assert_eq!(lamp.scale, -1.0);
}

#[test]
fn corona_visibility_uses_scene_time_and_resets_after_clipping() {
    let mut state = CoronaOcclusion::default();
    for (frame, time, visible, expected) in [
        (1, 1.0, false, 0.0), (2, 1.05, true, 0.008), (3, 1.10, true, 0.408),
        (4, 1.10, true, 0.408), (5, 1.20, true, 1.0), (6, 1.25, true, 1.0),
        (7, 1.30, false, 0.992), (8, 1.35, false, 0.592), (10, 1.45, true, 0.008),
    ] {
        assert!((state.alpha(frame, time, visible, 8.0) - expected).abs() < 0.00001);
    }
}

#[test]
fn enter_breakable_lights_composite_lightmap_styles() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let bytes = std::fs::read(data.join("enter.SLV")).unwrap();
    let metadata = SlvMetadata::parse(&bytes).unwrap();
    let entities_text = String::from_utf8_lossy(&metadata.objects);
    let entities = parse_entities(&entities_text);
    let light_styles = parse_light_styles(&entities);
    let breakables = parse_breakables(&entities, &metadata.submodels);
    let lit = LitGeometry::parse(&bytes, 0, false).unwrap();
    let surfaces = &lit.geometry.surfaces;
    let flares: Vec<_> = surfaces.iter().filter_map(|s| s.flare_index(surfaces))
        .map(|i| surfaces[i].compiled_flare().unwrap()).collect();
    assert_eq!(flares.len(), 56);
    assert_eq!(flares[0].origin, [-320.0, -440.0, 527.0]);
    assert_eq!(flares[0].normal, [0.0, 0.0, -1.0]);
    assert_eq!(flares[0].color, [1.0, 0.0, 0.0]);
    assert_eq!(flares[0].style, 128);
    let corlamp_styles: Vec<i32> = lit.geometry.surfaces.iter().filter_map(|surf| {
        let ti = surf.texture_info as usize;
        let name = String::from_utf8_lossy(&lit.geometry.texture_info[ti].name);
        if !name.eq_ignore_ascii_case("corlamp") { return None; }
        let flare_idx = usize::try_from(i32::from_le_bytes(surf.disk_record[128..132].try_into().unwrap())).ok()?;
        if flare_idx == 0 { return None; }
        let fs = lit.geometry.surfaces.get(flare_idx)?;
        let style = i32::from_le_bytes(fs.disk_record[132..136].try_into().unwrap());
        (style >= 128).then_some(style)
    }).collect();
    assert!(!corlamp_styles.is_empty(), "enter.SLV CorLamp surfaces should reference breakable flare lightstyles >= 128");
    assert!((flare_fade_factor(0.0, 0.0, 10.0) - 1.0).abs() < 1e-6);
    assert!((flare_fade_factor(10.0, 30.0, 10.0) - 1.0).abs() < 1e-6);
    assert!((flare_fade_factor(10.0, 30.0, 10.125) - 0.5).abs() < 1e-6);
    assert!((flare_fade_factor(10.0, 30.0, 10.25) - 0.0).abs() < 1e-6);
    assert!((flare_fade_factor(10.0, 30.0, 15.0) - 0.0).abs() < 1e-6);
    assert!((flare_fade_factor(10.0, 30.0, 29.5) - 0.5).abs() < 1e-6);
    assert!((flare_fade_factor(10.0, 30.0, 9.0) - 1.0).abs() < 1e-6);
    assert!((flare_fade_factor(10.0, 30.0, 30.0) - 1.0).abs() < 1e-6);
    assert!(!light_styles.is_empty(), "enter.SLV should have toggled light_styles");
    assert!(!breakables.is_empty(), "enter.SLV should have func_breakable entities");
    let base_maps = lit.static_lightmaps.as_ref().expect("enter.SLV static lightmaps");
    let atlases = lit.style_atlases.as_ref().expect("enter.SLV SLStyles");
    assert!(!atlases.placements.is_empty());

    let (lm_idx, refs) = lit.geometry.surfaces.iter().find_map(|surf| {
        let lm = lightmap::surface_lightmap(surf.lightmap, base_maps.len())?;
        let range = surf.style_range(atlases.placements.len());
        if range.is_empty() { return None; }
        Some((lm, range.collect::<Vec<_>>()))
    }).expect("enter.SLV surface with SLStyles");

    let mut on_rgba = vec![0u8; lightmap::RGBA_BYTES];
    let mut off_rgba = vec![0u8; lightmap::RGBA_BYTES];
    lightmap::composite_lightmap_styles(
        &base_maps[lm_idx],
        &mut on_rgba,
        &atlases.placements,
        &refs,
        &atlases.images,
        |_| [1.0, 1.0, 1.0],
    );
    lightmap::composite_lightmap_styles(
        &base_maps[lm_idx],
        &mut off_rgba,
        &atlases.placements,
        &refs,
        &atlases.images,
        |_| [0.0, 0.0, 0.0],
    );
    assert_eq!(off_rgba, base_maps[lm_idx]);
    assert_ne!(on_rgba, off_rgba, "SLStyles should brighten the lightmap when enabled");
}

#[test]
fn effector_light_styles_parse_and_animate_at_10hz() {
    let parsed = parse_pipe_delimited_light_style("|1|0|0.5 0.25 0.1|");
    assert_eq!(parsed, vec![[1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [0.5, 0.25, 0.1]]);
    let mut anim = HashMap::new();
    anim.insert(1, parsed);
    anim.insert(128, anim[&1].clone());
    let sample = |index, tick, flags| light_style_rgb(&[], &anim, &HashMap::new(), index, tick, flags);
    assert_eq!(sample(1, 0, [true, false]), [1.0; 3]);
    assert_eq!(sample(1, 1, [true, false]), [0.0; 3]);
    assert_eq!(sample(1, 2, [true, false]), [0.5, 0.25, 0.1]);
    assert_eq!(sample(1, 3, [true, false]), [1.0; 3]);
    assert_eq!(sample(1, 0, [false, true]), [0.0; 3]);
    assert_eq!(sample(128, 0, [true, false]), [0.0; 3]);
    assert_eq!(sample(128, 2, [false, true]), [0.5, 0.25, 0.1]);

    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() { return; }
    let scripts = EffectorScriptIndex::scan_directory(&data).unwrap();
    let styles = parse_effector_light_styles(Some(&scripts));
    assert_eq!(styles.get(&0).map(Vec::as_slice), Some(&[[1.0, 1.0, 1.0]][..]));
    assert_eq!(styles.get(&1).map(Vec::as_slice), Some(&[[1.0, 1.0, 1.0], [0.0, 0.0, 0.0]][..]));
    assert!(styles.get(&4).is_some_and(|f| f.len() > 10 && f[0] == [1.0, 0.0, 0.0]));
    assert!(styles.contains_key(&16));
}

