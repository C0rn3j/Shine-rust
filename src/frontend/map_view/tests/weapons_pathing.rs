//! `map_view` test submodule: weapons_pathing.

use std::collections::HashMap;
use std::path::Path;

use crate::renderer::formats::effector::EffectorScriptIndex;
use crate::renderer::formats::resource::*;
use crate::renderer::formats::slv::SlvMetadata;

use super::super::*;
use super::super::types::*;
use super::super::loader::*;


#[test]
fn shipped_first_person_weapons_have_arm_and_weapon_materials() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    for w in WEAPONS {
        let name = w.hand_smd.trim_start_matches("hands/").trim_end_matches(".smd");
        let root = Path::new(&data).join("models").join(name);
        let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&std::fs::read(root.join(format!("{name}.smd"))).unwrap()).unwrap();
        assert!(mesh.prepare_rigid_player_preview(), "{name}");
        let s = mesh.skeleton.as_ref().unwrap();
        assert_eq!(s.bone_materials.len(), s.vertex_ranges.len(), "{name}");
        assert!(s.vertex_ranges.iter().zip(&s.bone_materials).any(|(r,m)| r.1 > 0 && m.is_some()), "{name}");
        assert!(s.vertex_ranges.iter().zip(&s.bone_materials).any(|(r,m)| r.1 > 0 && m.is_none()), "{name}");
        assert!(mesh.faces.iter().all(|(face, _)| s.vertex_ranges.iter().any(|&range|
            crate::renderer::formats::smd::face_in_vertex_range(*face, range))), "{name}");
    }
}

#[test]
fn loaded_map_uses_dedicated_first_person_weapon_meshes() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    for (index, weapon) in WEAPONS.iter().enumerate() {
        let model = map.hand_models[index].as_ref().unwrap();
        let view = model.view.as_ref().unwrap();
        assert!(!view.groups.is_empty(), "{}", weapon.name);
        assert!(view.groups.iter().all(|group| group.texture != 0 && !group.corners.is_empty()), "{}", weapon.name);
        if [2, 5, 6].contains(&index) {
            assert!(view.groups.iter().any(|group| group.chrome_texture != 0), "{}", weapon.name);
        }
        let (idle, _) = view_weapon_pose(view, index, None, false).expect("shipped idle pose");
        let (_, first, last) = VIEW_WEAPON_FRAMES[index];
        let duration = (last - first) as f32 * view.action.as_ref().unwrap().frame_time.unwrap();
        let time = duration.min(weapon.fire_interval) * 0.5;
        let (firing, _) = view_weapon_pose(view, index, Some(time), false).expect("shipped firing pose");
        assert_eq!(idle.len(), view.mesh.vertices.len());
        assert!(idle.iter().zip(&firing).any(|(a, b)| a != b), "{}", weapon.name);
    }
}

#[test]
fn shotgun_reload_moves_rendered_mesh_vertices_when_available() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    let view = map.hand_models[2].as_ref().unwrap().view.as_ref().unwrap();
    let frame_time = map.view_weapon_frame_time(2);
    let (idle, _) = view_weapon_pose(view, 2, None, true).unwrap();
    let (reload, _) = view_weapon_pose(view, 2, Some(shotgun_cycle_times(frame_time).0 + 10.0 * frame_time * 0.8), true).unwrap();
    let max_movement = view.groups.iter().flat_map(|group| &group.corners)
        .map(|&(index, _)| {
            let i = index as usize;
            (0..3).map(|axis| (idle[i][axis] - reload[i][axis]).powi(2)).sum::<f32>().sqrt()
        }).fold(0.0_f32, f32::max);
    assert!(max_movement > 1.0, "reload moved rendered vertices only {max_movement}");
}
#[test]
fn grenade_post_fire_moves_rendered_mesh_vertices_when_available() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    let view = map.hand_models[3].as_ref().unwrap().view.as_ref().unwrap();
    let frame_time = map.view_weapon_frame_time(3);
    let (idle, _) = view_weapon_pose(view, 3, None, false).unwrap();
    let (reload, _) = view_weapon_pose(view, 3, Some(grenade_cycle_times(frame_time).0 + 8.0 * frame_time), false).unwrap();
    let max_movement = view.groups.iter().flat_map(|group| &group.corners)
        .map(|&(index, _)| {
            let i = index as usize;
            (0..3).map(|axis| (idle[i][axis] - reload[i][axis]).powi(2)).sum::<f32>().sqrt()
        }).fold(0.0_f32, f32::max);
    assert!(max_movement > 1.0, "post-fire moved rendered vertices only {max_movement}");
}
#[test]
fn elektra_release_moves_rendered_mesh_vertices_when_available() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    let view = map.hand_models[7].as_ref().unwrap().view.as_ref().unwrap();
    let frame_time = map.view_weapon_frame_time(7);
    let (start, _) = release_weapon_pose(view, 7, 0.0).unwrap();
    let (later, _) = release_weapon_pose(view, 7, 5.0 * frame_time).unwrap();
    let max_movement = view.groups.iter().flat_map(|group| &group.corners)
        .map(|&(index, _)| {
            let i = index as usize;
            (0..3).map(|axis| (start[i][axis] - later[i][axis]).powi(2)).sum::<f32>().sqrt()
        }).fold(0.0_f32, f32::max);
    assert!(max_movement > 0.01, "release moved rendered vertices only {max_movement}");
}
#[test]
fn hyperblaster_release_moves_rendered_mesh_vertices_when_available() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    let view = map.hand_models[6].as_ref().unwrap().view.as_ref().unwrap();
    let frame_time = map.view_weapon_frame_time(6);
    let (start, _) = release_weapon_pose(view, 6, 0.0).unwrap();
    let (later, _) = release_weapon_pose(view, 6, 15.0 * frame_time).unwrap();
    let max_movement = view.groups.iter().flat_map(|group| &group.corners)
        .map(|&(index, _)| {
            let i = index as usize;
            (0..3).map(|axis| (start[i][axis] - later[i][axis]).powi(2)).sum::<f32>().sqrt()
        }).fold(0.0_f32, f32::max);
    assert!(max_movement > 0.01, "release moved rendered vertices only {max_movement}");
}
#[test]
fn blaster_box_hits_nearest_bot_without_crossing_world_impact() {
    let start = [0.0, 19.0, 32.0];
    let end = [200.0, 19.0, 32.0];
    let actors = [(0, [140.0, 0.0, 0.0]), (1, [80.0, 0.0, 0.0])];
    // The center ray misses, but the four-unit projectile extent grazes.
    assert!(player_ray_distance(start, [1.0, 0.0, 0.0], actors[1].1, 200.0).is_none());
    let (index, fraction) = nearest_projectile_actor(start, end, 1.0, actors.into_iter()).unwrap();
    assert_eq!(index, 1);
    assert!((fraction - (60.0 - 0.0125) / 200.0).abs() < 0.00001);
    assert!(nearest_projectile_actor(start, end, fraction, actors.into_iter()).is_none());
    assert!(nearest_projectile_actor(start, end, 0.2, actors.into_iter()).is_none());
    let overlap = nearest_projectile_actor([80.0, 0.0, 32.0], end, 1.0, actors.into_iter()).unwrap();
    assert_eq!(overlap, (1, 0.0));
}

#[test]
fn actor_box_sweep_blocks_slides_and_supports_vertical_contact() {
    use super::super::{slide_move_candidate, trace_actor_box};
    use crate::renderer::formats::slv::BrushTrace;
    let target = [100.0, 0.0, 0.0];
    let hit = trace_actor_box([0.0, 0.0, 0.0], [200.0, 0.0, 0.0], target).unwrap();
    assert_eq!(hit.normal, [-1.0, 0.0, 0.0]);
    assert!((hit.fraction - (68.0 - 0.0125) / 200.0).abs() < 0.00001);
    assert!(trace_actor_box([0.0, 0.0, 100.0], [200.0, 0.0, 100.0], target).is_none());
    let landing = trace_actor_box([100.0, 0.0, 100.0], [100.0, 0.0, 0.0], target).unwrap();
    assert_eq!(landing.normal, [0.0, 0.0, 1.0]);
    assert!(trace_actor_box(target, target, target).unwrap().all_solid);
    let escaping = trace_actor_box(target, [200.0, 0.0, 0.0], target).unwrap();
    assert!(escaping.start_solid && !escaping.all_solid);
    let mut position = [0.0, 0.0, 0.0];
    let mut velocity = [200.0, 50.0, 0.0];
    slide_move_candidate(&mut position, &mut velocity, 0.5, 0.0, None, |start, end| {
        trace_actor_box(start, end, target).unwrap_or(BrushTrace {
            fraction: 1.0, normal: [0.0; 3], start_solid: false, all_solid: false,
        })
    });
    assert!(position[0] < 68.0 && position[0] > 67.0, "{position:?}");
    assert!(position[1] > 20.0, "{position:?}");
}

#[test]
fn live_player_movement_collides_with_living_bot_but_not_dead_bot() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = std::path::Path::new(&dir);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let entries = [crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300").unwrap()];
    map.spawn_bot_previews(data, &entries, false, |_| None);
    map.gravity = 0.0;
    let start = map.spawn_pos;
    let direction = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]]
        .into_iter().find(|dir| {
            let end = [start[0] + dir[0] * 120.0, start[1] + dir[1] * 120.0, start[2]];
            map.trace_player_box(start, end, &[]).is_ok_and(|hit| hit.fraction == 1.0 && !hit.start_solid)
        }).expect("spawn needs an unobstructed direction for this test");
    map.bots[0].feet = [start[0] + direction[0] * 80.0, start[1] + direction[1] * 80.0, start[2]];
    let run = |map: &LoadedMap| {
        let mut feet = start;
        let mut velocity = [direction[0] * 320.0, direction[1] * 320.0, 0.0];
        let mut ground = false;
        map.step_player(&mut feet, &mut velocity, &mut ground, [0.0; 2], false, false, 0.0, 0.25);
        (feet[0] - start[0]) * direction[0] + (feet[1] - start[1]) * direction[1]
    };
    let blocked = run(&map);
    map.bots[0].health = 0;
    let unblocked = run(&map);
    assert!(blocked < 49.0 && blocked > 47.0, "blocked={blocked}");
    assert!(unblocked > 79.0, "unblocked={unblocked}");
    let player = [start[0] + direction[0] * 80.0, start[1] + direction[1] * 80.0, start[2]];
    map.bots[0].feet = start;
    map.bots[0].velocity = [direction[0] * 320.0, direction[1] * 320.0, 0.0];
    map.bots[0].on_ground = false;
    map.bots[0].health = 100;
    map.step_bots(player, false, false, 0.25, None);
    let feet = map.bots[0].feet;
    let bot_travel = (feet[0] - start[0]) * direction[0] + (feet[1] - start[1]) * direction[1];
    assert!(bot_travel < 49.0 && bot_travel > 47.0, "bot travel={bot_travel}");
}

#[test]
fn ground_slope_projection_preserves_speed_through_slide() {
    let normal = [-0.6, 0.0, 0.8];
    let mut velocity = [200.0, 0.0, 0.0];
    super::super::project_ground_velocity(&mut velocity, normal);
    assert!(velocity[2] > 100.0, "{velocity:?}");
    assert!((velocity.iter().map(|v| v * v).sum::<f32>().sqrt() - 200.0).abs() < 0.001);
    let projected = velocity;
    let mut position = [0.0; 3];
    super::super::slide_move_candidate(&mut position, &mut velocity, 0.1, 0.0, Some(normal), |_, _| {
        crate::renderer::formats::slv::BrushTrace {
            fraction: 1.0, normal: [0.0; 3], start_solid: false, all_solid: false,
        }
    });
    assert!(position[2] > 0.0);
    assert_eq!(velocity, projected);
    let mut separating = [-100.0, 0.0, 0.0];
    super::super::project_ground_velocity(&mut separating, normal);
    assert_eq!(separating, [-100.0, 0.0, 0.0]);
}

#[test]
fn gravity_trigger_uses_original_default_and_additive_touch_correction() {
    let objects = br#"
      { "classname" "trigger_gravity" "origin" "0 0 0" "gravity" "170" }
      { "classname" "trigger_gravity" "origin" "0 0 0" "gravity" "0" }
      { "classname" "trigger_gravity" "origin" "1000 0 0" "gravity" "300" }
    "#;
    let triggers = super::super::parse_gravity_triggers(objects, &[]);
    assert_eq!(triggers.len(), 3);
    assert_eq!(triggers[1].gravity, 400.0);
    let delta = super::super::gravity_trigger_velocity_delta(&triggers, [0.0; 3], 800.0, 0.1);
    assert!((delta - 103.0).abs() < 0.001);
    assert_eq!(super::super::gravity_trigger_velocity_delta(&triggers, [500.0, 0.0, 0.0], 800.0, 0.1), 0.0);
}

#[test]
fn gravity_trigger_modifies_live_player_velocity_after_movement() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
    let mut feet = map.spawn_pos;
    let mut velocity = [0.0; 3];
    let mut grounded = false;
    let mut baseline_feet = feet;
    let mut baseline_velocity = velocity;
    let mut baseline_grounded = grounded;
    map.step_player(&mut baseline_feet, &mut baseline_velocity, &mut baseline_grounded, [0.0; 2], false, false, 0.0, 0.01);
    map.gravity_triggers.push(super::super::GravityTrigger {
        bounds_min: [-100000.0; 3], bounds_max: [100000.0; 3], gravity: 170.0,
        active: true, targetname: None,
    });
    map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], false, false, 0.0, 0.01);
    assert_eq!(feet, baseline_feet);
    assert!((velocity[2] - baseline_velocity[2] - (map.gravity - 170.0) * 0.01).abs() < 0.001);
}

#[test]
fn gravity_controls_toggle_on_entry_and_respect_initial_run() {
    let objects = br#"
      { "classname" "trigger_gravity" "targetname" "lowgrav" "origin" "0 0 0" "gravity" "200" "run" "0" }
      { "classname" "trigger_multiple" "target" "LOWGRAV" "origin" "0 0 0" }
    "#;
    let mut triggers = super::super::parse_gravity_triggers(objects, &[]);
    let mut controls = super::super::parse_gravity_controls(objects, &[], &triggers);
    assert_eq!(controls.len(), 1);
    assert_eq!(super::super::gravity_trigger_velocity_delta(&triggers, [0.0; 3], 800.0, 0.1), 0.0);
    super::super::update_gravity_controls(&mut controls, &mut triggers, [0.0; 3]);
    assert!((super::super::gravity_trigger_velocity_delta(&triggers, [0.0; 3], 800.0, 0.1) - 60.0).abs() < 0.001);
    super::super::update_gravity_controls(&mut controls, &mut triggers, [0.0; 3]);
    assert!(triggers[0].active);
    super::super::update_gravity_controls(&mut controls, &mut triggers, [1000.0, 0.0, 0.0]);
    super::super::update_gravity_controls(&mut controls, &mut triggers, [0.0; 3]);
    assert!(!triggers[0].active);
}

#[test]
fn step_slide_candidate_climbs_swept_brush() {
    use crate::renderer::formats::slv::{BrushTrace, Plane, trace_convex_brush};
    fn box_planes(min: [f32; 3], max: [f32; 3]) -> Vec<Plane> {
        (0..3).flat_map(|axis| {
            let mut n = [0.0; 3];
            n[axis] = 1.0;
            let mut neg = [0.0; 3];
            neg[axis] = -1.0;
            [Plane { normal: n, distance: max[axis], source_type: 0, sign_bits: 0 },
             Plane { normal: neg, distance: -min[axis], source_type: 0, sign_bits: 0 }]
        }).collect()
    }
    let floor = box_planes([-100.0, -100.0, -100.0], [100.0, 100.0, 0.0]);
    let step = box_planes([5.0, -100.0, 0.0], [20.0, 100.0, 8.0]);
    let mut p = [0.0, 0.0, 1.0];
    let mut v = [10.0, 0.0, 0.0];
    super::super::step_slide_candidate(&mut p, &mut v, 1.0, 0.0, None, |start, end| {
        let mut out = BrushTrace { fraction: 1.0, normal: [0.0; 3], start_solid: false, all_solid: false };
        for planes in [&floor, &step] {
            if let Some(hit) = trace_convex_brush(planes, start, end, [0.0; 3], [0.0; 3]) {
                out.all_solid |= hit.all_solid;
                out.start_solid |= hit.start_solid;
                if hit.fraction < out.fraction { out.fraction = hit.fraction; out.normal = hit.normal; }
            }
        }
        out
    });
    assert!((p[0] - 10.0).abs() < 0.01, "{p:?}");
    assert!((p[2] - 8.0125).abs() < 0.01, "{p:?}");
}

#[test]
fn step_slide_candidate_retries_from_raised_origin() {
    use crate::renderer::formats::slv::BrushTrace;
    let clear = BrushTrace { fraction: 1.0, normal: [0.0; 3], start_solid: false, all_solid: false };
    let wall = BrushTrace { fraction: 0.5, normal: [-1.0, 0.0, 0.0], ..clear };
    let floor = BrushTrace { fraction: 0.5, normal: [0.0, 0.0, 1.0], ..clear };
    let mut calls = Vec::new();
    let mut p = [0.0; 3];
    let mut v = [10.0, 0.0, 0.0];
    super::super::step_slide_candidate(&mut p, &mut v, 1.0, 0.0, None, |start, end| {
        calls.push((start, end));
        match calls.len() { 1 => wall, 2 => clear, 3 => floor, 4 => clear, 5 => clear, 6 => floor, _ => panic!("unexpected trace") }
    });
    assert_eq!(calls.len(), 6);
    assert_eq!(calls[3], ([0.0, 0.0, 18.0], [0.0, 0.0, 18.0]));
    assert_eq!(calls[4].0, [0.0, 0.0, 18.0]);
    assert_eq!(p, [10.0, 0.0, 9.0]);
}

#[test]
fn step_slide_candidate_does_not_step_upward_without_ground() {
    use crate::renderer::formats::slv::BrushTrace;
    let clear = BrushTrace { fraction: 1.0, normal: [0.0; 3], start_solid: false, all_solid: false };
    let mut count = 0;
    let mut p = [0.0; 3];
    let mut v = [10.0, 0.0, 10.0];
    super::super::step_slide_candidate(&mut p, &mut v, 1.0, 0.0, None, |_, _| {
        count += 1;
        if count == 1 { BrushTrace { fraction: 0.5, normal: [-1.0, 0.0, 0.0], ..clear } } else { clear }
    });
    assert_eq!(count, 3);
    assert!((p[0] - 5.0).abs() < 0.01);
    assert_eq!(p[2], 10.0);
}

#[test]
fn slide_candidate_integrates_gravity_without_collision() {
    use crate::renderer::formats::slv::BrushTrace;
    let mut p = [0.0; 3];
    let mut v = [10.0, 0.0, 20.0];
    let blocked = super::super::slide_move_candidate(&mut p, &mut v, 0.5, 40.0, None,
        |_, _| BrushTrace { fraction: 1.0, normal: [0.0; 3], start_solid: false, all_solid: false });
    assert!(!blocked);
    assert_eq!(p, [5.0, 0.0, 5.0]);
    assert_eq!(v, [10.0, 0.0, 0.0]);
}

#[test]
fn slide_candidate_preserves_motion_along_wall() {
    use crate::renderer::formats::slv::BrushTrace;
    let mut p = [0.0; 3];
    let mut v = [10.0, 4.0, 0.0];
    let blocked = super::super::slide_move_candidate(&mut p, &mut v, 1.0, 0.0, None, |start, end| {
        let fraction = if end[0] > 5.0 { (5.0 - start[0]) / (end[0] - start[0]) } else { 1.0 };
        BrushTrace { fraction, normal: [-1.0, 0.0, 0.0], start_solid: false, all_solid: false }
    });
    assert!(blocked);
    assert!(p[0] <= 5.0 && p[0] > 4.9);
    assert!((p[1] - 4.0).abs() < 0.001);
    assert!(v[0].abs() < 0.02);
    assert_eq!(v[1], 4.0);
}

#[test]
fn slide_candidate_stops_at_two_wall_corner() {
    use crate::renderer::formats::slv::BrushTrace;
    let mut p = [0.0; 3];
    let mut v = [10.0, 10.0, 2.0];
    let blocked = super::super::slide_move_candidate(&mut p, &mut v, 1.0, 0.0, None, |start, end| {
        let mut hit = BrushTrace { fraction: 1.0, normal: [0.0; 3], start_solid: false, all_solid: false };
        for axis in 0..2 {
            if end[axis] > 5.0 {
                let fraction = ((5.0 - start[axis]) / (end[axis] - start[axis])).max(0.0);
                if fraction < hit.fraction {
                    hit.fraction = fraction;
                    hit.normal = if axis == 0 { [-1.0, 0.0, 0.0] } else { [0.0, -1.0, 0.0] };
                }
            }
        }
        hit
    });
    assert!(blocked);
    assert!(p[0] <= 5.0 && p[1] <= 5.0);
    assert!((p[2] - 2.0).abs() < 0.01);
    assert!(v[0].abs() < 0.02 && v[1].abs() < 0.02);
}

#[test]
fn sampled_step_cannot_pass_through_ceiling() {
    let hit = super::super::try_sampled_step([0.0; 3], 0, 4.0, 18.0, |p|
        (p[0] < 1.0 && p[2] >= 6.0 && p[2] <= 12.0) || (p[0] >= 1.0 && p[2] < 8.0));
    assert_eq!(hit, None);
}

#[test]
fn sampled_step_climbs_obstacle_and_stops_above_it() {
    let hit = super::super::try_sampled_step([0.0; 3], 0, 4.0, 18.0, |p|
        p[0] >= 1.0 && p[2] < 8.0);
    assert_eq!(hit, Some([4.0, 0.0, 8.0]));
}

#[test]
fn archaic_future_red_base_patches_stop_player() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    assert!(!map.patch_collision.is_empty());
    for xy in [[2000., 31.], [2090., -111.]] {
        let mut feet = [xy[0], xy[1], 303.];
        let mut velocity = [0.; 3];
        let mut ground = false;
        for _ in 0..120 {
            map.step_player(&mut feet, &mut velocity, &mut ground, [0.; 2], false, false, 0., 1. / 60.);
        }
        assert!(ground && feet[2] >= 254., "fell through at {xy:?}: {feet:?}");
    }
    assert!(map.patch_collision.iter().any(|p| p.overlaps([2080., -145., 280.], [2100., -120., 340.])));
}

#[test]
fn static_world_patch_collision_is_not_map_specific() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    for name in ["af", "enter"] {
        let map = load_slv_map(name, &data.join("Maps"), Some(data), |_| None).unwrap();
        assert!(!map.patch_collision.is_empty(), "{name} has no static patch collision");
    }
}
#[test]
fn bots_collect_pickups_and_armor_absorbs_combat_damage() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let entries = [crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300").unwrap()];
    map.spawn_bot_previews(data, &entries, false, |_| None);
    let bot = &mut map.bots[0];
    bot.feet = [100.0, 100.0, 0.0];
    bot.health = 60;
    let make = |kind| PickupItem { origin: [100.0, 100.0, 0.0], yaw: 0.0, kind,
        entity_slot: None,
        model_index: 0, respawn_timer: 0.0, despawn_timer: None, drop_to_floor: false,
        mins: [-16.0; 3], maxs: [16.0; 3] };
    map.pickups = vec![make(PickupKind::Health { amount: 25, overheal: false }),
        make(PickupKind::Armor { amount: 50, max_armor: 100 }),
        make(PickupKind::Weapon { weapon_idx: 2, ammo_amount: 10 }),
        make(PickupKind::Ammo { weapon_idx: 2, amount: 5 })];
    assert!(map.step_pickups([0.0; 3], 100, 0, 0.1).is_empty());
    assert_eq!((map.bots[0].health, map.bots[0].armor), (85, 50));
    assert!(map.bots[0].owned_weapons[2]);
    assert_eq!(map.bots[0].ammo[2], 15);
    assert_eq!(
        map.pickups.iter().map(|p| p.respawn_timer).collect::<Vec<_>>(),
        vec![30.0, 20.0, 30.0, 30.0],
    );
    map.bots[0].apply_combat_damage(20);
    assert_eq!((map.bots[0].health, map.bots[0].armor), (75, 40));
    map.bots[0].apply_combat_damage(2);
    assert_eq!(map.bots[0].take_voice(), Some(BotVoice::Pain(74)));
    assert_eq!(map.bots[0].take_voice(), None);
    map.bots[0].apply_combat_damage(2);
    assert_eq!(map.bots[0].take_voice(), None, "pain sounds are rate-limited");
    map.bots[0].apply_combat_damage(999);
    assert_eq!(map.bots[0].take_voice(), Some(BotVoice::Death));
    map.bots[0].health = 0;
    map.pickups[0].respawn_timer = 0.0;
    map.step_pickups([0.0; 3], 100, 0, 0.1);
    assert_eq!(map.pickups[0].respawn_timer, 0.0);
}

#[test]
fn player_team_materials_preserve_default_outside_team_games() {
    let mut scripts = EffectorScriptIndex::default();
    scripts.add_script_bytes(b".Effector 'kc_301f_blue0' ( Layer '0' ( Map = player/blue ) ) .Effector 'kc_301f_red0' ( Layer '0' ( Map = player/red ) )").unwrap();
    let select = |mode, team| player_team_texture_name(b"kc_301f_default0", mode, team, Some(&scripts));
    assert_eq!(select(true, Some(b"1")), Some(b"player/blue".to_vec()));
    assert_eq!(select(true, Some(b"2")), Some(b"player/red".to_vec()));
    assert_eq!(select(false, Some(b"1")), None);
    assert_eq!(select(true, None), None);
    assert_eq!(select(true, Some(b"3")), None);
    assert_eq!(player_team_texture_name(b"unknown_default0", true, Some(b"1"), Some(&scripts)), None);
}

#[test]
fn shipped_player_team_materials_resolve() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let scripts = EffectorScriptIndex::scan_directory(Path::new(&dir)).unwrap();
    for model in ["ron", "cat", "baster", "robot", "fatman", "kc_301f", "paul", "rock_ray", "rd_600m"] {
        let default = format!("{model}_default0");
        for team in [b"1".as_slice(), b"2".as_slice()] {
            assert!(player_team_texture_name(default.as_bytes(), true, Some(team), Some(&scripts)).is_some(), "{model}");
        }
    }
}

#[test]
fn ctf_maps_provide_team_spawns_and_create_bots() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    assert!(!map.team_spawns[0].is_empty() && !map.team_spawns[1].is_empty());
    assert!(map.ctf_bases.is_some(), "CTF flag bases are missing");
    assert!(map.ctf_flag_models[0].is_some() && map.ctf_flag_models[1].is_some(), "CTF flag SMD models are missing");
    let [blue_base, red_base] = map.ctf_bases.unwrap();
    let data_scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    assert!(additive_wall_sequence(data_scripts.get("FireN04").unwrap()).is_some());
    let slv_bytes = std::fs::read(data.join("Maps/af.slv")).unwrap();
    let meta = SlvMetadata::parse(&slv_bytes).unwrap();
    let obj_text = String::from_utf8_lossy(&meta.objects);
    let ents = parse_entities(&obj_text);
    let mut cache = HashMap::new();
    let mut owned = Vec::new();
    let map_flares = parse_map_effect_flares(&ents, Some(&data_scripts), &mut cache, &mut owned, |_| Some(1));
    assert_eq!(map_flares.len(), 20, "AF should load 20 LampFlareN90 map_effect flares");
    assert!((blue_base[2] - 276.0).abs() < 0.25, "blue base should drop to stand: {blue_base:?}");
    assert!((red_base[2] - 276.0).abs() < 0.25, "red base should drop to stand: {red_base:?}");
    assert_eq!(map.ctf_flag_models[0].as_ref().unwrap().color, [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(map.ctf_flag_models[1].as_ref().unwrap().color, [1.0, 0.0, 0.0, 1.0]);
    // Archaic Future flag stand top (`wreck` effector) must be opaque, not alpha-blended.
    let stand_top = map.surfaces.iter().find(|s| {
        s.bounds_min[0] <= blue_base[0] && s.bounds_max[0] >= blue_base[0]
            && s.bounds_min[1] <= blue_base[1] && s.bounds_max[1] >= blue_base[1]
            && (s.bounds_max[2] - 260.0).abs() < 0.5
    }).expect("AF blue flag stand top");
    assert!(matches!(stand_top.blend, SurfaceBlend::Opaque), "stand top blend={:?}", stand_top.blend);
    map.select_blue_team_spawn();
    let bots = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=kc_301f n=KC").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=LR300 n=LR300").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Ron n=Ron").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Cat n=Cat").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=2 s=0 m=Paul n=Paul").unwrap(),
    ];
    let warnings = map.spawn_bot_previews(data, &bots, true, |_| None);
    assert_eq!(map.bots.len(), 5, "{warnings:?}");
}

#[test]
fn ctf_bots_on_af_navigate_via_waypoints_without_getting_stuck() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    let [blue_base, red_base] = map.ctf_bases.unwrap();
    map.select_blue_team_spawn();
    let bots = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=kc_301f n=KC").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=LR300 n=LR300").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Ron n=Ron").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Cat n=Cat").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=2 s=0 m=Paul n=Paul").unwrap(),
    ];
    map.spawn_bot_previews(data, &bots, true, |_| None);
    let graph = &map.bot_patrol_graph;
    assert!(!graph.is_empty(), "af_rmp.map should load");
    let dist3 = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt();
    let nearest = |p: [f32; 3]| {
        graph.iter().enumerate().min_by(|(_, a), (_, b)| dist3(a.origin, p).total_cmp(&dist3(b.origin, p))).unwrap().0
    };
    let b_idx = nearest(blue_base);
    let r_idx = nearest(red_base);
    println!("blue_base={blue_base:?} nearest={b_idx} {:?} dist={:.1}", graph[b_idx].origin, dist3(blue_base, graph[b_idx].origin));
    println!("red_base={red_base:?} nearest={r_idx} {:?} dist={:.1}", graph[r_idx].origin, dist3(red_base, graph[r_idx].origin));
    // Check BFS reachability both ways.
    let bfs_len = |s: usize, g: usize| {
        let mut vis = vec![false; graph.len()];
        let mut q = std::collections::VecDeque::from([(s, 0usize)]);
        vis[s] = true;
        while let Some((n, d)) = q.pop_front() {
            if n == g { return Some(d); }
            for &nx in &graph[n].neighbors {
                if nx < graph.len() && !vis[nx] { vis[nx] = true; q.push_back((nx, d + 1)); }
            }
        }
        None
    };
    println!("BFS blue->red: {:?}, red->blue: {:?}", bfs_len(b_idx, r_idx), bfs_len(r_idx, b_idx));
    let mut ctf = crate::engine::ctf::CtfMatch::new(blue_base, red_base);
    let initial: Vec<_> = map.bots.iter().map(|b| b.feet).collect();
    for (i, b) in map.bots.iter().enumerate() {
        let team = String::from_utf8_lossy(b.roster.option(b"t").unwrap_or(b"?"));
        println!("bot[{i}] team={team} start={:?}", b.feet);
    }
    // Step 15 seconds (450 ticks at 30 Hz) with player parked far from combat.
    let spawn = map.spawn_pos;
    for _ in 0..450 {
        map.step_bots(spawn, true, false, 1.0 / 30.0, Some(&ctf));
        let actors: Vec<_> = map.bots.iter().enumerate().map(|(i, b)| {
            let team = if b.roster.option(b"t") == Some(b"2") { crate::engine::ctf::Team::Red } else { crate::engine::ctf::Team::Blue };
            crate::engine::ctf::Actor { id: i + 1, team, position: b.feet, alive: b.health > 0, deaths: b.deaths }
        }).collect();
        ctf.step(&actors, 1.0 / 30.0);
    }
    for (i, b) in map.bots.iter().enumerate() {
        let team = String::from_utf8_lossy(b.roster.option(b"t").unwrap_or(b"?"));
        let enemy = if b.roster.option(b"t") == Some(b"2") { blue_base } else { red_base };
        println!(
            "bot[{i}] team={team} end={:?} yaw={:.1} hp={} progress={:.1} dist_to_enemy_base={:.1}",
            b.feet, b.yaw, b.health, dist3(initial[i], enemy) - dist3(b.feet, enemy), dist3(b.feet, enemy)
        );
    }
    let stuck_spot = [-1552.0f32, -259.0, 47.0];
    for (i, b) in map.bots.iter().enumerate() {
        if b.roster.option(b"t") == Some(b"1") {
            assert!(dist3(b.feet, stuck_spot) > 80.0, "blue bot[{i}] stuck near wall at {:?}", b.feet);
        }
    }
}

#[test]
fn mining_elevator_cursor_does_not_retain_the_lower_mover_waypoint() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("mining", &data.join("Maps"), Some(data), |_| None).unwrap();
    let bots = [crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=1 s=0 m=LR300 n=PF115").unwrap()];
    map.spawn_bot_previews(data, &bots, true, |_| None);
    let lower = map.bot_patrol_graph.iter().find(|p|
        (p.origin[0] - 300.8).abs() < 1.0 && (p.origin[1] - 3128.1).abs() < 1.0
    ).expect("captured lower mover waypoint").origin;
    let upper = map.bot_patrol_graph.iter().find(|p|
        (p.origin[0] - 200.2).abs() < 1.0 && (p.origin[1] - 3140.3).abs() < 1.0
    ).expect("upper neighboring waypoint").origin;
    assert!(map.waypoint_on_lift(lower));
    let mut bot = map.bots.remove(0);
    bot.feet = [302.0, 3144.0, 93.0];
    bot.on_ground = true;
    bot.active_nav_path = vec![lower, upper];
    bot.nav_path_cursor = 0;
    map.advance_nav_path_cursor(&mut bot);
    assert_eq!(bot.nav_path_cursor, 0, "bot should wait for the upper floor");
    let lift = map.lifts.iter_mut().find(|lift| lift.targetname.as_deref() == Some("l4"))
        .expect("captured mover");
    lift.offset = 176.0;
    bot.feet = [302.0, 3144.0, 269.0];
    map.advance_nav_path_cursor(&mut bot);
    assert_eq!(bot.nav_path_cursor, 1, "bot remains directed at the lower lift waypoint");
}

#[test]
fn mining_defender_exits_elevator_without_an_enemy() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("mining", &data.join("Maps"), Some(data), |_| None).unwrap();
    let [blue, red] = map.ctf_bases.unwrap();
    let bots = [crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=1 s=0 m=LR300 n=PF115").unwrap()];
    map.spawn_bot_previews(data, &bots, true, |_| None);
    map.pickups.clear();
    let lower = map.bot_patrol_graph.iter().find(|p| p.source_id == 510).unwrap().origin;
    let upper = map.bot_patrol_graph.iter().find(|p| p.source_id == 371).unwrap().origin;
    let lift = map.lifts.iter_mut().find(|lift| lift.targetname.as_deref() == Some("l4")).unwrap();
    lift.offset = 176.0;
    lift.phase = LiftPhase::Waiting(3.0);
    let start = [302.0, 3144.0, 269.0];
    let bot = &mut map.bots[0];
    bot.feet = start;
    bot.on_ground = true;
    bot.ctf_defend_returning = true;
    bot.active_nav_path = vec![lower, upper, blue];
    bot.nav_path_target = Some(blue);
    bot.nav_path_cursor = 0;
    let ctf = crate::engine::ctf::CtfMatch::new(blue, red);
    let mut player = [5000.0, 5000.0, 500.0];
    let mut velocity = [0.0; 3];
    let mut max_horizontal = 0.0f32;
    for _ in 0..180 {
        map.step_lifts(&mut player, &mut velocity, 1.0 / 30.0);
        map.step_bots(player, true, false, 1.0 / 30.0, Some(&ctf));
        let feet = map.bots[0].feet;
        max_horizontal = max_horizontal.max((feet[0] - start[0]).hypot(feet[1] - start[1]));
    }
    assert!(max_horizontal > 80.0, "defender did not leave lift: {:?}, max displacement {max_horizontal}", map.bots[0].feet);
}

#[test]
fn recursive_path_steps_preserve_refpoint_identity() {
    use super::super::sim::{RecursivePathStep, compute_og_recursive_path, compute_og_recursive_path_steps};
    use crate::engine::bot_logic::PatrolPoint;
    let graph = vec![
        PatrolPoint { origin: [0.0, 0.0, 0.0], neighbors: vec![1], ..Default::default() },
        PatrolPoint { origin: [100.0, 0.0, 0.0], neighbors: vec![2], ..Default::default() },
        PatrolPoint { origin: [200.0, 0.0, 0.0], ..Default::default() },
        PatrolPoint { origin: [100.0, 0.0, 0.0], ..Default::default() },
    ];
    let target = [200.0, 0.0, 0.0];
    let mut seed = 1;
    let steps = compute_og_recursive_path_steps(&graph, [0.0; 3], target, &mut seed);
    assert_eq!(steps, vec![RecursivePathStep::RefPoint(1), RecursivePathStep::RefPoint(2), RecursivePathStep::Destination(target)]);
    let mut seed = 1;
    assert_eq!(compute_og_recursive_path(&graph, [0.0; 3], target, &mut seed),
        vec![[100.0, 0.0, 0.0], target, target]);
}

#[test]
fn ctf_base_defender_walks_when_no_items_are_available() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    let [blue_base, red_base] = map.ctf_bases.unwrap();
    map.select_blue_team_spawn();
    let bots = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=kc_301f n=KC").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=LR300 n=LR300").unwrap(),
    ];
    map.spawn_bot_previews(data, &bots, true, |_| None);
    map.bots[0].feet = blue_base;
    map.pickups.clear();
    let ctf = crate::engine::ctf::CtfMatch::new(blue_base, red_base);
    for _ in 0..30 {
        map.step_bots([5000.0, 5000.0, 500.0], true, false, 1.0 / 30.0, Some(&ctf));
    }
    assert!(map.bots[0].patrol_target.is_some(),
        "the defender without item candidates should select a walk target");
}

#[test]
fn ctf_base_defender_on_af_does_not_get_stuck_at_ledge() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    let [blue_base, red_base] = map.ctf_bases.unwrap();
    map.select_blue_team_spawn();
    let bots = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=kc_301f n=KC").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=LR300 n=LR300").unwrap(),
    ];
    map.spawn_bot_previews(data, &bots, true, |_| None);
    let spot = [-1884.0f32, -219.0, 303.0];
    // Place bot[0] (BaseDefender, KC id=1; LR300 id=2 is Commander/Carrier) directly at the reported stuck spot.
    map.bots[0].feet = spot;
    map.bots[1].feet = [0.0, 0.0, 50.0];
    let ctf = crate::engine::ctf::CtfMatch::new(blue_base, red_base);
    let mut max_disp = 0.0f32;
    let initial_yaw = map.bots[0].yaw;
    for _ in 0..360 {
        map.step_bots([5000.0, 5000.0, 500.0], true, false, 1.0 / 30.0, Some(&ctf));
        map.step_pickups([5000.0, 5000.0, 500.0], 100, 0, 1.0 / 30.0);
        let d = (map.bots[0].feet[0] - spot[0]).hypot(map.bots[0].feet[1] - spot[1]);
        max_disp = max_disp.max(d);
    }
    let end = map.bots[0].feet;
    let end_d = (end[0] - spot[0]).hypot(end[1] - spot[1]);
    let dist_to_base = (end[0] - blue_base[0]).hypot(end[1] - blue_base[1]);
    println!(
        "BaseDefender start={spot:?} end={end:?} end_disp={end_d:.1} max_disp={max_disp:.1} dist_to_base={dist_to_base:.1} yaw={:.1} (init {initial_yaw:.1}) armed={} armor={}",
        map.bots[0].yaw,
        map.bots[0].owned_weapons[1..].iter().any(|&w| w),
        map.bots[0].armor,
    );
    assert!(end_d > 64.0 || max_disp > 100.0, "BaseDefender stuck at {end:?} (end_disp={end_d:.1}, max_disp={max_disp:.1})");
    assert!(
        map.bots[0].owned_weapons[1..].iter().any(|&w| w) || map.bots[0].armor > 0,
        "BaseDefender should gear up via OB_FindItem instead of standing empty-handed at {end:?}"
    );
}

#[test]
fn ctf_base_defender_on_af_does_not_oscillate_for_30s() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    let [blue_base, red_base] = map.ctf_bases.unwrap();
    map.select_blue_team_spawn();
    let bots = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=kc_301f n=KC").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=LR300 n=LR300").unwrap(),
    ];
    map.spawn_bot_previews(data, &bots, true, |_| None);
    let _rng = super::super::types::ScopedDeterministicRng::constant(16383);
    let ctf = crate::engine::ctf::CtfMatch::new(blue_base, red_base);
    let mut samples: Vec<[f32; 3]> = Vec::new();
    let mut sim_time = 1.0f32;
    for tick in 0..900 {
        sim_time += 1.0 / 30.0;
        map.set_sim_time(sim_time);
        map.set_rotator_time(sim_time);
        map.step_bots([5000.0, 5000.0, 500.0], true, false, 1.0 / 30.0, Some(&ctf));
        map.step_pickups([5000.0, 5000.0, 500.0], 100, 0, 1.0 / 30.0);
        if tick % 15 == 0 {
            samples.push(map.bots[0].feet);
        }
    }
    let mut reversals = 0usize;
    let mut last_dir = 0i8;
    let mut anchor = samples[0];
    for &p in &samples[15..] {
        let dy = p[1] - anchor[1];
        if dy.abs() > 250.0 {
            let dir = if dy > 0.0 { 1 } else { -1 };
            if last_dir != 0 && dir != last_dir {
                reversals += 1;
            }
            last_dir = dir;
            anchor = p;
        }
    }
    // One clean outbound+inbound `weapon_railgun` round-trip along `af`'s U-shaped upper
    // walkway (`y: +160 -> -622 -> -226 -> -523 -> -127`) has 3 legitimate Y-sign changes
    // (`own_w >= 2`), whereas true 2.0s turnaround oscillation produces 6+ reversals.
    assert!(
        reversals <= 4,
        "BaseDefender oscillated {reversals} times over 30s (final pos={:?}, own_w={})",
        map.bots[0].feet,
        map.bots[0].owned_weapons[1..].iter().filter(|&&w| w).count(),
    );
}

#[test]
fn og_recursive_path_on_af_finds_upper_floor_railgun_route() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    let start = [-1921.6, -222.0, 255.0];
    let target = [-1408.0, -32.0, 293.0];
    let mut seed = 0x1234_5678u32;
    let path = super::super::sim::compute_og_recursive_path(&map.bot_patrol_graph, start, target, &mut seed);
    assert!(
        !path.is_empty() && path.len() <= 16,
        "expected short upper-floor path on af, got {} steps: {:?}",
        path.len(),
        path
    );
    assert!(
        path.iter().all(|p| p[2] > 200.0),
        "expected path to stay on upper floor (z > 200), got {:?}",
        path
    );
}

#[test]
fn og_fasttrace_trigger_hurt_transition_and_nofenvpoi_parsing() {
    use super::super::sim::{RecursivePathStep, compute_og_fasttrace_path_steps};
    use crate::engine::bot_logic::{PatrolPoint, patrol_graph};

    // Graph: 0 -> 1 (hurt) -> 2 (hurt) -> 3 (goal), plus safe detour 0 -> 4 -> 5 -> 3.
    let graph = vec![
        PatrolPoint { origin: [0.0, 0.0, 0.0], neighbors: vec![1, 4], ..Default::default() },
        PatrolPoint { origin: [100.0, 0.0, 0.0], neighbors: vec![2], has_trigger_hurt: true, ..Default::default() },
        PatrolPoint { origin: [200.0, 0.0, 0.0], neighbors: vec![3], has_trigger_hurt: true, ..Default::default() },
        PatrolPoint { origin: [300.0, 0.0, 0.0], neighbors: vec![], ..Default::default() },
        PatrolPoint { origin: [100.0, 100.0, 0.0], neighbors: vec![5], ..Default::default() },
        PatrolPoint { origin: [200.0, 100.0, 0.0], neighbors: vec![3], ..Default::default() },
    ];
    let mut fr = 0u8;
    let steps = compute_og_fasttrace_path_steps(&graph, [0.0; 3], [300.0, 0.0, 0.0], &mut fr);
    assert_eq!(
        steps,
        vec![
            RecursivePathStep::RefPoint(4),
            RecursivePathStep::RefPoint(5),
            RecursivePathStep::RefPoint(3),
            RecursivePathStep::Destination([300.0, 0.0, 0.0]),
        ],
        "must avoid hurt->hurt when starting from safe node"
    );
    assert!(fr > 0, "g_byFastRandIndex must advance");

    // Starting inside hurt (`leaving_hurt = true`) allows escaping across hurt->hurt->safe.
    let mut fr2 = 0u8;
    let escape = compute_og_fasttrace_path_steps(&graph, [100.0, 0.0, 0.0], [300.0, 0.0, 0.0], &mut fr2);
    assert_eq!(
        escape,
        vec![
            RecursivePathStep::RefPoint(2),
            RecursivePathStep::RefPoint(3),
            RecursivePathStep::Destination([300.0, 0.0, 0.0]),
        ],
        "must allow hurt->hurt escape while leaving_hurt is true"
    );

    // `nofenvpoi` parses into `PatrolPoint::env_point_count`.
    let parsed = patrol_graph(
        br#"{ "classname" "refpoint" "origin" "0 0 0" "num" "1" "nofneis" "0" "referenceneis" "" "nofenvpoi" "42" }"#,
    )
    .expect("parse refpoint");
    assert_eq!(parsed[0].env_point_count, 42);
}

#[test]
fn og_recursive_path_avoids_consecutive_trigger_hurt_nodes() {
    use super::super::sim::{RecursivePathStep, compute_og_recursive_path_steps};
    use crate::engine::bot_logic::PatrolPoint;

    // Graph: 0 -> 1 (hurt) -> 2 (hurt) -> 3 (goal), plus safe detour 0 -> 4 -> 5 -> 3.
    let graph = vec![
        PatrolPoint { origin: [0.0, 0.0, 0.0], neighbors: vec![1, 4], ..Default::default() },
        PatrolPoint { origin: [100.0, 0.0, 0.0], neighbors: vec![2], has_trigger_hurt: true, ..Default::default() },
        PatrolPoint { origin: [200.0, 0.0, 0.0], neighbors: vec![3], has_trigger_hurt: true, ..Default::default() },
        PatrolPoint { origin: [300.0, 0.0, 0.0], neighbors: vec![], ..Default::default() },
        PatrolPoint { origin: [100.0, 100.0, 0.0], neighbors: vec![5], ..Default::default() },
        PatrolPoint { origin: [200.0, 100.0, 0.0], neighbors: vec![3], ..Default::default() },
    ];
    let mut seed = 0x1234_5678u32;
    let steps = compute_og_recursive_path_steps(&graph, [0.0; 3], [300.0, 0.0, 0.0], &mut seed);
    assert_eq!(
        steps,
        vec![
            RecursivePathStep::RefPoint(4),
            RecursivePathStep::RefPoint(5),
            RecursivePathStep::RefPoint(3),
            RecursivePathStep::Destination([300.0, 0.0, 0.0]),
        ],
        "recursive search must avoid hurt->hurt when starting from safe node"
    );

    // Starting inside hurt (`leaving_hurt = true`) allows escaping across hurt->hurt->safe.
    let mut seed2 = 0x8765_4321u32;
    let escape = compute_og_recursive_path_steps(&graph, [100.0, 0.0, 0.0], [300.0, 0.0, 0.0], &mut seed2);
    assert_eq!(
        escape,
        vec![
            RecursivePathStep::RefPoint(2),
            RecursivePathStep::RefPoint(3),
            RecursivePathStep::Destination([300.0, 0.0, 0.0]),
        ],
        "recursive search must allow hurt->hurt escape while leaving_hurt is true"
    );
}

#[test]
fn og_fasttrace_path_on_af_matches_og_hop_counts() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let rmp_bytes = std::fs::read(data.join("BotMaps/af_rmp.map")).expect("BotMaps/af_rmp.map");
    let graph = crate::engine::bot_logic::patrol_graph(&rmp_bytes).expect("parse af_rmp.map");
    let mut fr = 0u8;
    let baster = super::super::sim::compute_og_fasttrace_path_steps(
        &graph,
        [-1776.0, -320.0, 0.0],
        [1984.0, -16.0, 276.1],
        &mut fr,
    );
    let lr300 = super::super::sim::compute_og_fasttrace_path_steps(
        &graph,
        [2128.0, 8.0, 256.0],
        [-1952.0, 16.0, 276.0],
        &mut fr,
    );
    assert_eq!(baster.len(), 49, "expected OG af Baster path length 49, got {}", baster.len());
    assert_eq!(lr300.len(), 52, "expected OG af LR300 path length 52, got {}", lr300.len());
}

#[test]
fn og_fasttrace_besttrace_prefers_lower_cost_floor_over_ladder_shortcut() {
    use crate::engine::bot_logic::PatrolPoint;

    // 0 -> 1 (ladder, +4.5) -> 3 -> 5 -> 6 reaches intermediate node 3 at depth 1 (cost 5.5).
    // 0 -> 2 (floor) -> 4 (floor) -> 3 relaxes node 3 at depth 2 (cost 2.0 < 5.5,
    // `depth <= bfs_hops[3]`, `stop_depth == 64` before goal 6 is hit), matching `1010d5e0.c`.
    let graph = vec![
        PatrolPoint { origin: [0.0, 0.0, 0.0], neighbors: vec![1, 2], poi_type: 6, ..Default::default() },
        PatrolPoint { origin: [100.0, 0.0, 50.0], neighbors: vec![3], poi_type: 7, ..Default::default() },
        PatrolPoint { origin: [50.0, 100.0, 0.0], neighbors: vec![4], poi_type: 6, ..Default::default() },
        PatrolPoint { origin: [200.0, 0.0, 0.0], neighbors: vec![5], poi_type: 6, ..Default::default() },
        PatrolPoint { origin: [150.0, 100.0, 0.0], neighbors: vec![3], poi_type: 6, ..Default::default() },
        PatrolPoint { origin: [300.0, 0.0, 0.0], neighbors: vec![6], poi_type: 6, ..Default::default() },
        PatrolPoint { origin: [400.0, 0.0, 0.0], neighbors: vec![], poi_type: 6, ..Default::default() },
    ];
    let mut fr = 0u8;
    let steps = super::super::sim::compute_og_fasttrace_path_steps(
        &graph,
        [0.0, 0.0, 0.0],
        [400.0, 0.0, 0.0],
        &mut fr,
    );
    let nodes: Vec<usize> = steps
        .iter()
        .filter_map(|s| match s {
            super::super::sim::RecursivePathStep::RefPoint(i) => Some(*i),
            super::super::sim::RecursivePathStep::Destination(_) => None,
        })
        .collect();
    assert_eq!(nodes, vec![2, 4, 3, 5, 6], "besttrace must relax node 3 onto lower-cost floor route");
}

#[test]
fn og_fasttrace_func_door_mover_links_are_one_way() {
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
    let graph = crate::engine::bot_logic::patrol_graph(rmp).expect("parse mover graph");
    assert_eq!(graph[0].static_neighbor_count, 0);
    assert_eq!(graph[0].resolved_mgm_links, vec![(1, 0)]);
    assert_eq!(graph[1].resolved_mgm_frame_exits, vec![2]);
    assert_eq!(graph[2].resolved_mgm_links, vec![(1, 1)]);

    // Forward direction (1 -> 2 via frame 0 state==1 -> 3 via frame 1 state!=1) must succeed.
    let mut fr = 0u8;
    let fwd = super::super::sim::compute_og_fasttrace_path_steps(
        &graph,
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 200.0],
        &mut fr,
    );
    let fwd_nodes: Vec<usize> = fwd
        .iter()
        .filter_map(|s| match s {
            super::super::sim::RecursivePathStep::RefPoint(i) => Some(*i),
            super::super::sim::RecursivePathStep::Destination(_) => None,
        })
        .collect();
    assert_eq!(fwd_nodes, vec![1, 2], "entry frame state==1 and exit frame state!=1 allow upward traversal");

    // Reverse direction (3 -> 2 via frame 1 state==0 on func_door -> 1 via frame 0 state==1) must fail.
    let mut fr = 0u8;
    let rev = super::super::sim::compute_og_fasttrace_path_steps(
        &graph,
        [0.0, 0.0, 200.0],
        [0.0, 0.0, 0.0],
        &mut fr,
    );
    assert!(rev.is_empty(), "func_door mover link must not allow backward entry via state!=1 frame: {rev:?}");

    // Recursive search (`ideal_path_search.cpp:89-163`) must enforce the same 3-phase one-way rules.
    let mut seed = 1u32;
    let rec_fwd = super::super::sim::compute_og_recursive_path_steps(
        &graph,
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 200.0],
        &mut seed,
    );
    let rec_fwd_nodes: Vec<usize> = rec_fwd
        .iter()
        .filter_map(|s| match s {
            super::super::sim::RecursivePathStep::RefPoint(i) => Some(*i),
            super::super::sim::RecursivePathStep::Destination(_) => None,
        })
        .collect();
    assert_eq!(rec_fwd_nodes, vec![1, 2], "recursive search must allow valid func_door entry + exit");
    let rec_rev = super::super::sim::compute_og_recursive_path_steps(
        &graph,
        [0.0, 0.0, 200.0],
        [0.0, 0.0, 0.0],
        &mut seed,
    );
    assert!(rec_rev.is_empty(), "recursive search must reject state!=1 func_door entry / state==1 exit: {rec_rev:?}");
}

#[test]
fn projectile_lead_aim_point_and_rocket_safety_match_og() {
    use super::super::sim_bots::{resolve_projectile_lead_aim_point, rocket_fire_blocked_for_safety};

    let start = [0.0, 0.0, 0.0];
    let target = [300.0, 0.0, 0.0];
    let pred = [300.0, 200.0, 0.0];

    // Clear line to predicted point keeps full lead.
    let clear = resolve_projectile_lead_aim_point(start, target, pred, false, 0.0, |_, _| None);
    assert_eq!(clear, pred);

    // Blocked full lead falls back to midpoint when midpoint is clear (`hit_tolerance = 0.0`).
    let mid_expected = [300.0, 100.0, 0.0];
    let mid = resolve_projectile_lead_aim_point(start, target, pred, false, 0.0, |_, b| {
        if (b[1] - 200.0).abs() < 1.0 {
            Some([150.0, 100.0, 0.0])
        } else {
            None
        }
    });
    assert_eq!(mid, mid_expected);

    // Both full lead and midpoint blocked fall back to direct target.
    let direct = resolve_projectile_lead_aim_point(start, target, pred, false, 0.0, |_, b| {
        Some([b[0] * 0.25, b[1] * 0.25, 0.0])
    });
    assert_eq!(direct, target);

    // Rocket mode clamps predicted target movement against world geometry first.
    let clamped = resolve_projectile_lead_aim_point(start, target, pred, true, 0.0, |a, b| {
        if a == target && b == pred {
            Some([300.0, 80.0, 0.0])
        } else {
            None
        }
    });
    assert_eq!(clamped, [300.0, 80.0, 0.0]);

    // RL_3 splash tolerance (`0x100b40c0:224`, `R = missile_radius * 0.7 + 8.0`).
    let splash_hit = [300.0, 160.0, 0.0];
    let rl3 = resolve_projectile_lead_aim_point(start, target, pred, true, 113.0, |a, b| {
        if a == start && b == pred { Some(splash_hit) } else { None }
    });
    assert_eq!(rl3, splash_hit);

    // Rocket ladder safety on LOS-lost branch only (`0x100b40c0`).
    assert!(rocket_fire_blocked_for_safety(true, true));
    assert!(!rocket_fire_blocked_for_safety(true, false));
    assert!(!rocket_fire_blocked_for_safety(false, true));
    assert!(!rocket_fire_blocked_for_safety(false, false));
}

#[test]
fn deterministic_rng_msvc_lcg_matches_og_sequence() {
    use super::super::types::{ScopedDeterministicRng, lcg_unit_f32};
    let mut seed = 123u32;
    {
        let _g = ScopedDeterministicRng::constant(16383);
        assert_eq!(lcg_unit_f32(&mut seed), 16383.0 / 32767.0);
        assert_eq!(lcg_unit_f32(&mut seed), 16383.0 / 32767.0);
    }
    {
        let _g = ScopedDeterministicRng::lcg(1);
        let mut expected = 1u32;
        for _ in 0..5 {
            expected = expected.wrapping_mul(214_013).wrapping_add(2_531_011);
            let want = ((expected >> 16) & 0x7fff) as f32 / 32767.0;
            assert_eq!(lcg_unit_f32(&mut seed).to_bits(), want.to_bits());
        }
    }
}

#[test]
fn og_recursive_path_teleporter_one_way_guard_and_fallback_scoring() {
    use super::super::sim::{RecursivePathStep, compute_og_recursive_path_steps};
    use crate::engine::bot_logic::PatrolPoint;

    // 0 -> 1(teleport) <-> 2(triggerless), 1 -> 3(goal). Guard must block backtracking 1 -> 2 when
    // exploring from 0 -> 1, and still reach 3 cleanly.
    let tp_graph = vec![
        PatrolPoint { origin: [0.0, 0.0, 0.0], neighbors: vec![1], ..Default::default() },
        PatrolPoint { origin: [100.0, 0.0, 0.0], neighbors: vec![2, 3], has_teleport: true, ..Default::default() },
        PatrolPoint { origin: [50.0, 50.0, 0.0], neighbors: vec![1, 3], ..Default::default() },
        PatrolPoint { origin: [200.0, 0.0, 0.0], neighbors: vec![], ..Default::default() },
    ];
    let mut seed = 1u32;
    let steps = compute_og_recursive_path_steps(&tp_graph, [0.0; 3], [200.0, 0.0, 0.0], &mut seed);
    assert_eq!(
        steps,
        vec![
            RecursivePathStep::RefPoint(1),
            RecursivePathStep::RefPoint(3),
            RecursivePathStep::Destination([200.0, 0.0, 0.0]),
        ]
    );

    // Fallback start selection (`0x100dbe50`): node 0 is isolated, nodes 1 & 2 are equidistant
    // from start; node 2 has higher `env_point_count` so it wins over node 1.
    let fb_graph = vec![
        PatrolPoint { origin: [0.0, 0.0, 0.0], neighbors: vec![], env_point_count: 0, ..Default::default() },
        PatrolPoint { origin: [100.0, 0.0, 0.0], neighbors: vec![3], env_point_count: 0, ..Default::default() },
        PatrolPoint { origin: [0.0, 100.0, 0.0], neighbors: vec![3], env_point_count: 100, ..Default::default() },
        PatrolPoint { origin: [500.0, 500.0, 0.0], neighbors: vec![], env_point_count: 10, ..Default::default() },
    ];
    let fb_steps = compute_og_recursive_path_steps(&fb_graph, [0.0; 3], [500.0, 500.0, 0.0], &mut seed);
    assert_eq!(fb_steps.first(), Some(&RecursivePathStep::RefPoint(2)));
}

#[test]
fn og_dm_spawn_selection_on_enter_matches_shineeng() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=1 s=0 n=Shooter").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 n=Target").unwrap(),
    ];
    let _g = super::super::types::ScopedDeterministicRng::constant(16383);
    map.spawn_bots_og_rules(data, &roster, false, false, |_| None);
    assert_eq!(map.bots.len(), 2);
    assert_eq!(map.bots[0].feet, [832.0, 704.0, -223.0], "og_dm_spawns={:?}", map.og_dm_spawns);
    assert!((map.bots[0].yaw.rem_euclid(360.0)).abs() < 1e-3);
    assert_eq!(map.bots[1].feet, [-160.0, 64.0, 33.0], "og_dm_spawns={:?}", map.og_dm_spawns);
    assert!((map.bots[1].yaw.rem_euclid(360.0) - 270.0).abs() < 1e-3);
}

#[test]
fn og_ctf_team_spawn_selection_uses_first_unused_order() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    assert!(map.og_team_spawns[0].len() >= 2 && !map.og_team_spawns[1].is_empty());
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=1 s=0 n=B1").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 n=B2").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 n=R1").unwrap(),
    ];
    map.spawn_bots_og_rules(data, &roster, true, true, |_| None);
    assert_eq!(map.bots.len(), 3);
    assert_eq!(map.bots[0].feet, map.og_team_spawns[0][0].0);
    assert_eq!(map.bots[1].feet, map.og_team_spawns[0][1].0);
    assert_eq!(map.bots[2].feet, map.og_team_spawns[1][0].0);
}

#[test]
fn legacy_og_bugs_flag_toggles_rl_skill_0_cooldown_bypass() {
    use super::super::sim_bots::bot_weapon_fire_cooldown;
    let mut burst = 0.0;
    let mut pause = 0.0;
    let fixed = bot_weapon_fire_cooldown(5, 0, 0.8, 0.0, 0, true, &mut burst, &mut pause);
    assert!((fixed - 3.15).abs() < 1e-4, "expected fixed RL skill-0 cooldown 3.15, got {fixed}");

    let _g = crate::engine::bot_logic::ScopedLegacyOgBugs::enter(true);
    let legacy = bot_weapon_fire_cooldown(5, 0, 0.8, 0.0, 0, true, &mut burst, &mut pause);
    assert!((legacy - 0.8).abs() < 1e-4, "expected legacy RL skill-0 bypass 0.8, got {legacy}");
}

#[test]
fn ctf_flag_visuals_match_og_rotation_carried_offset_and_dlights() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    let bots = [crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Ron n=Ron").unwrap()];
    map.spawn_bot_previews(data, &bots, true, |_| None);
    map.bots[0].feet = [100.0, 200.0, 50.0];
    map.bots[0].yaw = 90.0;

    let mut ctf = crate::engine::ctf::CtfMatch::new([10.0, 20.0, 30.0], [300.0, 400.0, 30.0]);
    let home = map.ctf_flag_visuals(&ctf, 1.0);
    assert_eq!(home[0].origin, [10.0, 20.0, 30.0]);
    assert!((home[0].yaw - 230.0).abs() < 1e-4);
    assert!(home[0].visible_in_first_person);
    assert!(home[0].dlight.is_none());

    // Local player carrying Red flag: hidden in first person, emits red dlight at z+25.
    ctf.flags[1] = crate::engine::ctf::FlagState::Carried {
        actor: 0,
        deaths: 0,
        last_position: [50.0, 60.0, 70.0],
    };
    // Bot 0 (actor=1) carrying Blue flag: behind back (-10 forward, +16 Z), yaw + 45, blue dlight.
    ctf.flags[0] = crate::engine::ctf::FlagState::Carried {
        actor: 1,
        deaths: 0,
        last_position: [0.0; 3],
    };
    let carried = map.ctf_flag_visuals(&ctf, 0.5);
    assert!(carried[0].visible_in_first_person);
    assert!((carried[0].origin[0] - 100.0).abs() < 1e-4);
    assert!((carried[0].origin[1] - 190.0).abs() < 1e-4);
    assert!((carried[0].origin[2] - 66.0).abs() < 1e-4);
    assert!((carried[0].yaw - 135.0).abs() < 1e-4);
    let (b_pos, b_rad, b_col) = carried[0].dlight.unwrap();
    assert_eq!(b_pos, [100.0, 200.0, 75.0]);
    assert!((200.0..=231.0).contains(&b_rad));
    assert_eq!(b_col, [0.2, 0.2, 1.0]);

    assert!(!carried[1].visible_in_first_person);
    let (r_pos, r_rad, r_col) = carried[1].dlight.unwrap();
    assert_eq!(r_pos, [50.0, 60.0, 95.0]);
    assert!((200.0..=231.0).contains(&r_rad));
    assert_eq!(r_col, [1.0, 0.2, 0.2]);
}

#[test]
fn sphere_map_entity_axis_uv_matches_rendogl_formula() {
    use super::super::render::sphere_map_entity_axis_uv;
    // yaw = 0 -> forward=(1,0,0), left=(0,1,0), up=(0,0,1)
    assert_eq!(sphere_map_entity_axis_uv([1.0, 0.0, 0.0], 0.0), [1.0, 0.5]);
    assert_eq!(sphere_map_entity_axis_uv([0.0, 1.0, 0.0], 0.0), [0.5, 1.0]);
    assert_eq!(sphere_map_entity_axis_uv([0.0, 0.0, 1.0], 0.0), [0.5, 0.5]);
    // yaw = 90 -> forward=(0,1,0), left=(-1,0,0), up=(0,0,1)
    let uv = sphere_map_entity_axis_uv([1.0, 0.0, 0.0], 90.0);
    assert!((uv[0] - 0.5).abs() < 1e-6);
    assert!((uv[1] - 1.0).abs() < 1e-6);
    let uv_y = sphere_map_entity_axis_uv([0.0, 1.0, 0.0], 90.0);
    assert!((uv_y[0] - 0.0).abs() < 1e-6);
    assert!((uv_y[1] - 0.5).abs() < 1e-6);
}

#[test]
fn ray_intersects_only_standing_player_bounds() {
    assert_eq!(player_ray_distance([-40.0, 0.0, 32.0], [1.0, 0.0, 0.0], [0.0; 3], 100.0), Some(24.0));
    assert_eq!(player_ray_distance([-40.0, 20.0, 32.0], [1.0, 0.0, 0.0], [0.0; 3], 100.0), None);
    assert_eq!(player_ray_distance([-40.0, 0.0, 70.0], [1.0, 0.0, 0.0], [0.0; 3], 100.0), None);
    assert_eq!(player_ray_distance([-40.0, 0.0, 32.0], [1.0, 0.0, 0.0], [0.0; 3], 20.0), None);
}

#[test]
fn bot_triggers_apply_cooldowns_and_respawn_damage() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let entries = [crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300").unwrap()];
    map.spawn_bot_previews(data, &entries, false, |_| None);
    let mut bot = map.bots.pop().expect("shipped bot");
    let origin = bot.feet;
    let bounds_min = origin.map(|x| x - 100.0);
    let bounds_max = origin.map(|x| x + 100.0);
    map.teleports = vec![TeleportTrigger { bounds_min, bounds_max, dest_origin: origin,
        dest_yaw: 90.0, max_speed: Some(50.0) }];
    map.jumppads.clear();
    map.hurts.clear();
    bot.velocity = [100.0, 0.0, 0.0];
    map.step_bot_triggers(&mut bot, 0.01, false);
    assert!((bot.velocity[1] - 50.0).abs() < 0.001);
    assert_eq!(bot.yaw, 90.0);
    bot.velocity = [10.0, 0.0, 0.0];
    map.step_bot_triggers(&mut bot, 0.01, false);
    assert_eq!(bot.velocity, [10.0, 0.0, 0.0], "teleport cooldown");
    map.teleports.clear();
    map.jumppads = vec![JumpPadTrigger { bounds_min, bounds_max,
        velocity: [0.0, 0.0, 500.0], continuous_push: false }];
    map.hurts = vec![HurtTrigger { bounds_min, bounds_max, damage: 60, interval: 0.5, active: true, targetname: None, toggleable: false,
        bypass_armor: false, next_touch: Default::default() }];
    map.step_bot_triggers(&mut bot, 0.01, false);
    assert_eq!(bot.velocity, [0.0, 0.0, 500.0]);
    assert_eq!(bot.health, 40);
    assert_eq!(bot.take_voice(), Some(BotVoice::Pain(40)));
    map.step_bot_triggers(&mut bot, 0.01, false);
    assert_eq!(bot.health, 40, "hazard cooldown");
    assert_eq!(bot.take_voice(), None);
    map.hurt_clock += 0.5;
    map.step_bot_triggers(&mut bot, 0.5, false);
    assert_eq!(bot.health, 0);
    assert_eq!(bot.take_voice(), Some(BotVoice::Death));
    assert_eq!(bot.respawn_timer, BOT_RESPAWN_DELAY);
    assert_eq!(bot.deaths, 1);
    assert_eq!(bot.frags, -1);
}

#[test]
fn enter_loads_first_mission_bot_previews() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let entries = [
        b"Mario t=1 s=9 m=lr300 n=Instructor c=1".as_slice(),
        b"Baster t=2 s=0 m=Fatman n=Fatman c=2".as_slice(),
    ].map(|s| crate::engine::bot_logic::BotRosterEntry::parse(s).unwrap());
    let warnings = map.spawn_bot_previews(data, &entries, true, |_| None);
    assert_eq!(map.bots.len(), 2, "{warnings:?}; spawns: {:?}", map.bot_spawns);
    assert_eq!(map.bot_patrol_graph.len(), 551);
    assert_ne!(map.bots[0].feet, map.bots[1].feet);
    assert!(!map.bots[0].logic.is_empty());
    map.bots[0].feet = map.spawn_pos;
    let eye = [map.spawn_pos[0], map.spawn_pos[1], map.spawn_pos[2] + PLAYER_EYE_HEIGHT];
    assert!(map.damage_bot_ray(eye, [1.0, 0.0, 0.0], 100.0, 100).is_some());
    assert_eq!(map.bots[0].health, 0);
    let spawn = map.spawn_pos;
    map.step_bots(spawn, true, false, 2.0, None);
    assert_eq!(map.bots[0].health, 0, "deadline is strictly after death + 2 seconds");
    map.step_bots(spawn, true, false, 0.01, None);
    assert_eq!(map.bots[0].health, 100);
    assert!(map.bot_spawns.iter().any(|spawn| spawn.0 == map.bots[0].feet)
        || map.team_spawns[0].iter().any(|spawn| spawn.0 == map.bots[0].feet));
    // Put both teams within unobstructed view near the real player spawn.
    let origin = map.spawn_pos;
    let eye = [origin[0], origin[1], origin[2] + PLAYER_EYE_HEIGHT];
    let second = [[48.0, 0.0], [-48.0, 0.0], [0.0, 48.0], [0.0, -48.0]]
        .into_iter().map(|d| [origin[0] + d[0], origin[1] + d[1], origin[2]])
        .find(|p| {
            let delta = [p[0] - origin[0], p[1] - origin[1], 0.0];
            !map.box_solid(*p, PLAYER_RADIUS, PLAYER_HEIGHT)
                && map.trace_ray(eye, [delta[0] / 48.0, delta[1] / 48.0, 0.0], 48.0).is_none()
        }).expect("open position near player spawn");
    map.bots[0].feet = origin;
    map.bots[1].feet = second;
    map.bots[0].yaw = (second[1] - origin[1]).atan2(second[0] - origin[0]).to_degrees();
    map.bots[1].yaw = (origin[1] - second[1]).atan2(origin[0] - second[0]).to_degrees();
    map.bots[0].fire_cooldown = 0.0;
    map.bots[1].fire_cooldown = 0.0;
    let result = map.step_bots(origin, true, false, 0.01, None);
    assert_eq!(result.shots.len(), 2, "both attacks, including bot-on-bot fire, emit a sound event");
    assert!(result.shots.iter().all(|&(pos, _)| pos[2].is_finite()));
    let quiet = map.step_bots(origin, true, false, 0.01, None);
    assert!(quiet.shots.is_empty(), "cooldown must not repeat sound events");
    map.bots[0].owned_weapons[5] = true;
    map.bots[0].ammo[5] = 3;
    assert_eq!(map.bots[0].select_combat_weapon(400.0), 5);
    // OG `EvaluateBotFightingWeaponScores` (`0x100b9760`): no dead `< 150u` gate; RL still beats
    // Pistol at 100u (`560 > -500`), while Shotgun beats RL at point-blank (`-30` penalty).
    assert_eq!(map.bots[0].select_combat_weapon(100.0), 5);
    map.bots[0].owned_weapons[2] = true;
    map.bots[0].ammo[2] = 10;
    assert_eq!(map.bots[0].select_combat_weapon(100.0), 2);
    map.bots[0].owned_weapons[2] = false;
    map.bots[0].ammo[2] = 0;
    map.bots[0].owned_weapons[5] = false;
    map.bots[0].ammo[5] = 0;
    let damage: i32 = result.player_damage.iter().map(|(_, damage)| damage).sum();
    assert!(damage > 0, "enemy bot should attack the player");
    assert!(map.bots[1].health < 100, "friendly bot should attack the enemy");
    assert!(matches!(map.bots[1].take_voice(), Some(BotVoice::Pain(_))));
    map.bots[0].feet = origin;
    map.bots[1].feet = second;
    map.bots[0].yaw = (second[1] - origin[1]).atan2(second[0] - origin[0]).to_degrees();
    map.bots[1].yaw = (origin[1] - second[1]).atan2(origin[0] - second[0]).to_degrees();
    map.bots[0].fire_cooldown = 0.0;
    map.bots[1].fire_cooldown = 0.0;
    // Reset prior combat targets so bots[1] evaluates the idle player as on line 1099
    // (with OG's non-inverted `R_*_Fighting` rule `0x10079850`, an enemy bot actively
    // shooting bots[1] wins +150 over an idle player).
    map.bots[0].combat_target = None;
    map.bots[1].combat_target = None;
    let impossible_damage: i32 = map.step_bots(origin, true, true, 0.01, None).player_damage.iter().map(|(_, damage)| damage).sum();
    // Skill 0 bot fires Pistol (base 6, impossible 9); lead falloff truncates 6 -> 5 and 9 -> 8 at ~60u.
    assert!(impossible_damage > damage, "impossible difficulty should boost bot hitscan damage after falloff ({impossible_damage} vs {damage})");
    assert_eq!(impossible_damage, 8);
    map.bots[0].feet = origin;
    map.bots[1].feet = second;
    map.bots[0].yaw = (second[1] - origin[1]).atan2(second[0] - origin[0]).to_degrees();
    map.bots[0].fire_cooldown = 0.0;
    map.bots[1].health = 1;
    let deaths = map.bots[1].deaths;
    let frags = map.bots[0].frags;
    map.step_bots(origin, true, false, 0.01, None);
    assert_eq!(map.bots[1].deaths, deaths + 1);
    assert_eq!(map.bots[0].frags, frags + 1);
    assert_eq!(map.bots[1].take_voice(), Some(BotVoice::Death));
    // Verify bot projectiles ignore their owner bot (SpawnOwnedProjectileEntity pOwner).
    map.bots[0].health = 100;
    map.bots[1].health = 100;
    let owner_eye = [origin[0], origin[1], origin[2] + PLAYER_EYE_HEIGHT];
    let to_second = [second[0] - origin[0], second[1] - origin[1], 0.0];
    assert!(map.damage_bot_ray_kind_ignoring(owner_eye, to_second, 200.0, 10, Some(0)).is_some());
    assert_eq!(map.bots[0].health, 100, "owner bot must not be hit by its own projectile ray");
    assert_eq!(map.bots[1].health, 90);
    let end_second = [second[0], second[1], owner_eye[2]];
    assert!(map.damage_bot_blaster_kind_ignoring(owner_eye, end_second, 1.0, 10, Some(0)).is_some());
    assert_eq!(map.bots[0].health, 100, "owner bot must not be hit by its own blaster projectile");
    assert_eq!(map.bots[1].health, 80);
    map.bots[1].health = 100;
    map.bots[1].pain_voice_cooldown = 0.0;
    map.bots[1].client_pain_sound_cooldown = 0.0;
    let before = map.bots[1].health;
    let center = [map.bots[1].feet[0], map.bots[1].feet[1], map.bots[1].feet[2] + PLAYER_HEIGHT * 0.5];
    map.damage_bots_splash(center, 100.0, 10);
    assert_eq!(map.bots[1].health, before - 10);
    assert!(matches!(map.bots[1].take_voice(), Some(BotVoice::Pain(_))));

    // Sonic (8) shares HyperBlaster cell ammo (slot 6) and requires > w_sonic_shot_size (`0x100b9760`).
    map.bots[0].owned_weapons[8] = true;
    map.bots[0].ammo[6] = 100;
    assert_ne!(map.bots[0].select_combat_weapon(1200.0), 8);
    map.bots[0].ammo[6] = 101;
    assert_eq!(map.bots[0].select_combat_weapon(1200.0), 8);
}

