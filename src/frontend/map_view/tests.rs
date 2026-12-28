use std::collections::HashMap;
use std::path::Path;

use crate::renderer::formats::effector::EffectorScriptIndex;
use crate::renderer::formats::resource::*;
use crate::renderer::formats::slv::{CollisionData, SlvMetadata};
use crate::renderer::formats::slv_geometry::LitGeometry;

use super::*;
use super::gl::*;
use super::types::*;
use super::loader::*;
use super::sim::*;
use super::render::*;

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
    use super::{slide_move_candidate, trace_actor_box};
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
    super::project_ground_velocity(&mut velocity, normal);
    assert!(velocity[2] > 100.0, "{velocity:?}");
    assert!((velocity.iter().map(|v| v * v).sum::<f32>().sqrt() - 200.0).abs() < 0.001);
    let projected = velocity;
    let mut position = [0.0; 3];
    super::slide_move_candidate(&mut position, &mut velocity, 0.1, 0.0, Some(normal), |_, _| {
        crate::renderer::formats::slv::BrushTrace {
            fraction: 1.0, normal: [0.0; 3], start_solid: false, all_solid: false,
        }
    });
    assert!(position[2] > 0.0);
    assert_eq!(velocity, projected);
    let mut separating = [-100.0, 0.0, 0.0];
    super::project_ground_velocity(&mut separating, normal);
    assert_eq!(separating, [-100.0, 0.0, 0.0]);
}

#[test]
fn gravity_trigger_uses_original_default_and_additive_touch_correction() {
    let objects = br#"
      { "classname" "trigger_gravity" "origin" "0 0 0" "gravity" "170" }
      { "classname" "trigger_gravity" "origin" "0 0 0" "gravity" "0" }
      { "classname" "trigger_gravity" "origin" "1000 0 0" "gravity" "300" }
    "#;
    let triggers = super::parse_gravity_triggers(objects, &[]);
    assert_eq!(triggers.len(), 3);
    assert_eq!(triggers[1].gravity, 400.0);
    let delta = super::gravity_trigger_velocity_delta(&triggers, [0.0; 3], 800.0, 0.1);
    assert!((delta - 103.0).abs() < 0.001);
    assert_eq!(super::gravity_trigger_velocity_delta(&triggers, [500.0, 0.0, 0.0], 800.0, 0.1), 0.0);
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
    map.gravity_triggers.push(super::GravityTrigger {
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
    let mut triggers = super::parse_gravity_triggers(objects, &[]);
    let mut controls = super::parse_gravity_controls(objects, &[], &triggers);
    assert_eq!(controls.len(), 1);
    assert_eq!(super::gravity_trigger_velocity_delta(&triggers, [0.0; 3], 800.0, 0.1), 0.0);
    super::update_gravity_controls(&mut controls, &mut triggers, [0.0; 3]);
    assert!((super::gravity_trigger_velocity_delta(&triggers, [0.0; 3], 800.0, 0.1) - 60.0).abs() < 0.001);
    super::update_gravity_controls(&mut controls, &mut triggers, [0.0; 3]);
    assert!(triggers[0].active);
    super::update_gravity_controls(&mut controls, &mut triggers, [1000.0, 0.0, 0.0]);
    super::update_gravity_controls(&mut controls, &mut triggers, [0.0; 3]);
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
    super::step_slide_candidate(&mut p, &mut v, 1.0, 0.0, None, |start, end| {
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
    super::step_slide_candidate(&mut p, &mut v, 1.0, 0.0, None, |start, end| {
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
    super::step_slide_candidate(&mut p, &mut v, 1.0, 0.0, None, |_, _| {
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
    let blocked = super::slide_move_candidate(&mut p, &mut v, 0.5, 40.0, None,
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
    let blocked = super::slide_move_candidate(&mut p, &mut v, 1.0, 0.0, None, |start, end| {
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
    let blocked = super::slide_move_candidate(&mut p, &mut v, 1.0, 0.0, None, |start, end| {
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
    let hit = super::try_sampled_step([0.0; 3], 0, 4.0, 18.0, |p|
        (p[0] < 1.0 && p[2] >= 6.0 && p[2] <= 12.0) || (p[0] >= 1.0 && p[2] < 8.0));
    assert_eq!(hit, None);
}

#[test]
fn sampled_step_climbs_obstacle_and_stops_above_it() {
    let hit = super::try_sampled_step([0.0; 3], 0, 4.0, 18.0, |p|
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
    for _ in 0..450 {
        map.step_bots(map.spawn_pos, true, false, 1.0 / 30.0, Some(&ctf));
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
    use super::sim::{RecursivePathStep, compute_og_recursive_path, compute_og_recursive_path_steps};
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
    let _rng = super::types::ScopedDeterministicRng::constant(16383);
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
    let path = super::sim::compute_og_recursive_path(&map.bot_patrol_graph, start, target, &mut seed);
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
    use super::sim::{RecursivePathStep, compute_og_fasttrace_path_steps};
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
    use super::sim::{RecursivePathStep, compute_og_recursive_path_steps};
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
    let baster = super::sim::compute_og_fasttrace_path_steps(
        &graph,
        [-1776.0, -320.0, 0.0],
        [1984.0, -16.0, 276.1],
        &mut fr,
    );
    let lr300 = super::sim::compute_og_fasttrace_path_steps(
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
    let steps = super::sim::compute_og_fasttrace_path_steps(
        &graph,
        [0.0, 0.0, 0.0],
        [400.0, 0.0, 0.0],
        &mut fr,
    );
    let nodes: Vec<usize> = steps
        .iter()
        .filter_map(|s| match s {
            super::sim::RecursivePathStep::RefPoint(i) => Some(*i),
            super::sim::RecursivePathStep::Destination(_) => None,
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
    let fwd = super::sim::compute_og_fasttrace_path_steps(
        &graph,
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 200.0],
        &mut fr,
    );
    let fwd_nodes: Vec<usize> = fwd
        .iter()
        .filter_map(|s| match s {
            super::sim::RecursivePathStep::RefPoint(i) => Some(*i),
            super::sim::RecursivePathStep::Destination(_) => None,
        })
        .collect();
    assert_eq!(fwd_nodes, vec![1, 2], "entry frame state==1 and exit frame state!=1 allow upward traversal");

    // Reverse direction (3 -> 2 via frame 1 state==0 on func_door -> 1 via frame 0 state==1) must fail.
    let mut fr = 0u8;
    let rev = super::sim::compute_og_fasttrace_path_steps(
        &graph,
        [0.0, 0.0, 200.0],
        [0.0, 0.0, 0.0],
        &mut fr,
    );
    assert!(rev.is_empty(), "func_door mover link must not allow backward entry via state!=1 frame: {rev:?}");
}

#[test]
fn projectile_lead_aim_point_and_rocket_safety_match_og() {
    use super::sim_bots::{resolve_projectile_lead_aim_point, rocket_fire_blocked_for_safety};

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
    use super::types::{ScopedDeterministicRng, lcg_unit_f32};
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
    use super::sim::{RecursivePathStep, compute_og_recursive_path_steps};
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
    let _g = super::types::ScopedDeterministicRng::constant(16383);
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
    use super::sim_bots::bot_weapon_fire_cooldown;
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
    use super::render::sphere_map_entity_axis_uv;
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
    map.step_bots(map.spawn_pos, true, false, 2.0, None);
    assert_eq!(map.bots[0].health, 0, "deadline is strictly after death + 2 seconds");
    map.step_bots(map.spawn_pos, true, false, 0.01, None);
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

#[test]
fn tactical_hit_location_and_bleed_rules_match_og() {
    assert_eq!(tactical_hit_location_and_multiplier(10.0, 0.0, PLAYER_EYE_HEIGHT), (2, 0.5));
    assert_eq!(tactical_hit_location_and_multiplier(40.0, 0.0, PLAYER_EYE_HEIGHT), (0, 1.0));
    assert_eq!(tactical_hit_location_and_multiplier(60.0, 0.0, PLAYER_EYE_HEIGHT), (3, 1.4));

    let mut rules = WeaponRulesOverrides::default();
    rules.tactical_mode = true;
    assert_eq!(tactical_bleed_dps(&[20, 0, 0, 0], &rules), 0.0);
    let dps = tactical_bleed_dps(&[40, 0, 0, 0], &rules);
    assert!((dps - 1.4).abs() < 1e-4);

    let scr = b".ModGame 'Tactical'\n(\ntct_critical_piersing = 20\ntct_piersing_damage = 1\ntct_piersing_factor = 0.02\ntct_drop_of_blood = 0.1\n)\n";
    let parsed = parse_weapon_rules_from_script(scr, "Tactical");
    assert!(parsed.tactical_mode);
    assert!((parsed.tct_critical_piersing - 20.0).abs() < 1e-4);
    assert!((parsed.tct_piersing_factor - 0.02).abs() < 1e-4);

    assert!((tactical_jump_speed(270.0, 20, &rules) - 270.0).abs() < 1e-4);
    assert!((tactical_jump_speed(270.0, 65, &rules) - 195.0).abs() < 1e-4);
    assert!((tactical_jump_speed(270.0, 120, &rules) - 120.0).abs() < 1e-4);
    assert_ne!(viewmodel_bob_angles(0.5, 200.0, 1.0, 0), [0.0; 3]);
}

#[test]
fn armor_absorption_and_bot_rocket_jump_match_og() {
    // Arcade armor: absorbs 0.7x damage, consumes (0.7*dmg - 2.0).
    let mut armor = 50;
    let absorbed = apply_armor_absorption(20, &mut armor, false, 0);
    assert_eq!(absorbed, 14);
    assert_eq!(armor, 38);
    // A single armor point still enables the full reduction for this hit.
    let mut last_point = 1;
    assert_eq!(apply_armor_absorption(89, &mut last_point, false, 0), 62);
    assert_eq!(last_point, 0);

    // Tactical torso (loc=0): absorbs 0.75 + armor*0.0005, consumes 0.25*dmg - 1.0.
    let mut armor_tct = 100;
    let abs_torso = apply_armor_absorption(40, &mut armor_tct, true, 0);
    assert_eq!(abs_torso, 32); // 40 * 0.80 = 32
    assert_eq!(armor_tct, 91); // 100 - (10 - 1) = 91

    // Tactical head/limbs (loc=3): absorbs 0.15x, consumes 0.1*dmg - 0.5.
    let mut armor_head = 100;
    let abs_head = apply_armor_absorption(40, &mut armor_head, true, 3);
    assert_eq!(abs_head, 6);
    assert_eq!(armor_head, 96);

    // Bot rocket jump conditions (CheckBotCanRocketJump 0x100e1a30).
    let mut bot = BotActor {
        roster: crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300 s=5").unwrap(),
        logic: Vec::new(),
        ideal_profile: Default::default(),
        feet: [0.0; 3],
        yaw: 0.0,
        health: 80,
        armor: 50,
        owned_weapons: [true, false, false, false, false, true, false, false, false],
        ammo: [999, 0, 0, 0, 0, 4, 0, 0, 0],
        frags: 0,
        deaths: 0,
        respawn_timer: 0.0,
        velocity: [0.0; 3],
        on_ground: true,
        partial_ground: false,
        knockback_time: 0.,
        landing_time: 0.,
        fire_cooldown: 0.0,
        fire_burst_elapsed: 0.0,
        fire_pause_remaining: 0.0,
        fire_animation_remaining: 0.0,
        aiming: false,
        aim_pitch: 0.0,
        switch_animation_remaining: 0.0,
        reload_sound_timer: None,
        hyperblaster_stop_timer: None,
        active_weapon: 5,
        crouching: false,
        pain_animation_remaining: 0.0,
        anim: PlayerAnimState::default(),
        death_variant: 0,
        death_raw_health: 0,
        pending_voice: None,
        gibbed_now: false,
        gibbed: false,
        drop_weapon_pending: false,
        water_level: 0,
        air_timer: 20.0,
        drown_tick_timer: 0.0,
        underwater_sound_timer: 0.0,
        step_sound_cooldown: 0.0,
        bob_cycle: 0.0,
        pain_voice_cooldown: 0.0,
        patrol_index: 0,
        stuck_time: 0.0,
        patrol_target: None,
        patrol_previous: None,
        strafe_side: false,
        deviation: Default::default(),
        teleport_cooldown: 0.0,
        jumppad_cooldown: 0.0,
        hurt_cooldown: 0.0,
        respawn_button_state: 0,
        hit_location_damage: [0; 4],
        hit_location_bleed: [0; 4],
        bleed_drop_timer: 0.0,
        bleed_accum: 0.0,
        body_group_damage: [0.0; 8],
        body_group_levels: [0; 8],
        patrol_turn: 0,
        dom_recent_points: [None; 3],
        dom_recent_cursor: 0,
        dom_active_point: None,
        dom_last_failed_point: None,
        last_enemy_pos: None,
        last_enemy_lost_time: 0.0,
        ctf_defend_returning: false,
        ctf_defend_timer: 0.0,
        ctf_carrier_defend_target: None,
        item_states: std::collections::HashMap::new(),
        visible_wp_cache: crate::engine::bot_logic::VisibleWaypointsCache::default(),
        active_pickup_target: None,
        find_item_think_timer: 0.0,
        active_nav_path: Vec::new(),
        nav_path_cursor: 0,
        nav_path_target: None,
        walk_recent_clusters: Vec::new(),
        walk_timeout: 0.0,
        combat_target: None,
        combat_target_elapsed: 2.0,
        fighting_pros_target: None,
        ai: Default::default(),
        boomer_timer: 0.0,
        protector_timer: 0.0,
        protector_regen_timer: 0.0,
        fatality_timer: 0.0,
        medipacks: 0,
    };
    let mut rules = WeaponRulesOverrides::default();
    rules.tct_self_radius_damage_factor = 0.5;
    assert!(bot.can_rocket_jump(5, &rules));
    assert!(!bot.can_rocket_jump(4, &rules));
    rules.tactical_mode = true;
    assert!(!bot.can_rocket_jump(5, &rules));
    rules.tactical_mode = false;
    bot.health = 39;
    assert!(!bot.can_rocket_jump(5, &rules));
}

#[test]
fn respawns_rotate_avoid_occupants_and_respect_teams() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let point = |x| ([x, 0.0, 0.0], x);
    map.bot_spawns = vec![point(0.0), point(100.0), point(200.0)];
    map.team_spawns = [vec![point(300.0), point(400.0)], vec![point(500.0), point(600.0)]];
    assert_eq!(map.choose_spawn(false, Some(b"2"), &[]), point(0.0));
    assert_eq!(map.choose_spawn(false, None, &[[100.0, 0.0, 0.0]]), point(200.0));
    assert_eq!(map.choose_spawn(false, None, &[]), point(0.0));
    assert_eq!(map.choose_spawn(true, Some(b"1"), &[]), point(300.0));
    assert_eq!(map.choose_spawn(true, Some(b"1"), &[]), point(400.0));
    assert_eq!(map.choose_spawn(true, Some(b"2"), &[[500.0, 0.0, 0.0]]), point(600.0));
    assert_eq!(map.choose_spawn(true, Some(b"2"), &[[500.0, 0.0, 0.0], [600.0, 0.0, 0.0]]), point(500.0));
}

#[test]
fn worldspawn_gravity_uses_map_value_and_default() {
    let text = r#"{ "classname" "trigger_gravity" "sv_gravity" "12" }
                  { "SV_GRAVITY" "170" "classname" "WorldSpawn" }"#;
    assert_eq!(worldspawn_gravity(&parse_entities(text)), 170.0);
    assert_eq!(worldspawn_gravity(&parse_entities(r#"{ "classname" "worldspawn" }"#)), 800.0);
    assert_eq!(worldspawn_gravity(&parse_entities(r#"{ "classname" "worldspawn" "sv_gravity" "NaN" }"#)), 800.0);
}

#[test]
fn movement_friction_and_acceleration_preserve_strafe_momentum() {
    let settings = MovementSettings::from_worldspawn(&[]);
    let mut velocity = [320.0, 0.0, 0.0];
    apply_ground_friction(&mut velocity, [0.0, 0.0, 1.0], settings, 0.1);
    assert!((velocity[0] - 128.0).abs() < 0.001);
    accelerate_horizontal(&mut velocity, [0.0, 1.0], 320.0, 2.0, 0.1);
    assert!((velocity[1] - 64.0).abs() < 0.001);
    let mut airborne = [320.0, 0.0, 0.0];
    accelerate_horizontal(&mut airborne, [0.0, 1.0], 320.0, 2.0, 0.1);
    assert!(airborne[0].hypot(airborne[1]) > 320.0);
    accelerate_horizontal(&mut airborne, [1.0, 0.0], 320.0, 2.0, 0.1);
    assert_eq!(airborne[0], 320.0);
}

#[test]
fn ground_friction_scales_slope_tangent_but_preserves_normal_velocity() {
    let settings = MovementSettings::from_worldspawn(&[]);
    let normal = [-0.6, 0.0, 0.8];
    let mut velocity = [68.0, 0.0, 76.0]; // tangent [80, 0, 60] plus 20 along normal
    let total_speed = (68.0_f32.powi(2) + 76.0_f32.powi(2)).sqrt();
    let expected_tangent = 100.0 - total_speed * 0.1 * settings.friction;
    apply_ground_friction(&mut velocity, normal, settings, 0.1);
    let along_normal = velocity[0] * normal[0] + velocity[2] * normal[2];
    assert!((along_normal - 20.0).abs() < 0.001, "{velocity:?}");
    assert!((velocity[0] - (-12.0 + expected_tangent * 0.8)).abs() < 0.001);
    assert!((velocity[2] - (16.0 + expected_tangent * 0.6)).abs() < 0.001);
    let mut slow = [-11.6, 0.0, 16.3];
    apply_ground_friction(&mut slow, normal, settings, 0.1);
    assert!((slow[0] + 12.0).abs() < 0.001 && (slow[2] - 16.0).abs() < 0.001);
}

#[test]
fn medipack_tactical_healing_and_buhhh_kick_match_og() {
    let scr = b".ModGame 'Tactical'\n(\ntct_buhhh_kick_factor = 0.5\ntct_medipack_power = 100\ntct_medipack_piersing_factor = 0.1\ntct_medipack_damage_factor = 0.2\n)\n";
    let rules = parse_weapon_rules_from_script(scr, "Tactical");
    assert!((rules.tct_buhhh_kick_factor - 0.5).abs() < 1e-4);

    let mut health = 60;
    let mut organ_dmg = [0, 0, 50, 0];
    let mut organ_bleed = [30, 0, 20, 0];
    apply_medipack_tactical_healing(&mut health, 100, &mut organ_dmg, &mut organ_bleed, &rules);
    // 50 bleed * 0.1 = 5 power -> clears all bleed, 95 power left -> 47.5 HP (capped to 100) + rest heals leg damage.
    assert_eq!(organ_bleed, [0, 0, 0, 0]);
    assert_eq!(health, 100);
    assert_eq!(organ_dmg[2], 0);
}

#[test]
fn worldspawn_movement_settings_override_defaults_case_insensitively() {
    let entities = parse_entities(r#"{ "classname" "worldspawn" "pl_AirAccelerate" "4" "pl_maxairspeed" "100" }"#);
    let settings = MovementSettings::from_worldspawn(&entities);
    assert_eq!(settings.air_acceleration, 4.0);
    assert_eq!(settings.max_air_speed, 100.0);
    assert_eq!(settings.jump_speed, 300.0);
}

#[test]
fn tactical_organ_state_bits_and_sonic_prepare_cvar_match_og() {
    // Torso=20 (lvl 1), Arms=55 (lvl 2 + bleed), Legs=10 (lvl 0 + bleed), Head=0 (lvl 0), auto_heal=true.
    let bits = tactical_organ_state_bits([20, 55, 10, 0], [5, 25, 21, 0], 20.0, true);
    assert_eq!(bits & 0x7, 1);
    assert_eq!((bits >> 3) & 0x7, 2 | 4);
    assert_eq!((bits >> 6) & 0x7, 4);
    assert_eq!((bits >> 9) & 0x7, 0);
    assert_ne!(bits & 0x4000, 0);

    let scr = b".ModGame 'Tactical'\n(\nw_sonicpreparebuhhhtime = 0.7\n)\n";
    let rules = parse_weapon_rules_from_script(scr, "Tactical");
    assert!((rules.sonic_prepare_buhhh_time - 0.7).abs() < 1e-4);
}

#[test]
fn sonic_shockwave_impulse_matches_og() {
    let scr = b".ModGame 'Tactical'\n(\nw_sonicmaxquakeamplitude = 350\nw_sonicquakewavelength = 128\nw_sonicquake_h_waveamplitude = 0.5\nw_sonicmaxwindspeed = 800\n)\n";
    let rules = parse_weapon_rules_from_script(scr, "Tactical");
    assert_eq!(rules.sonic_max_quake_amplitude, 350.0);
    assert_eq!(rules.sonic_quake_wavelength, 128.0);
    assert!((rules.sonic_quake_h_wave_amplitude - 0.5).abs() < 1e-4);
    assert_eq!(rules.sonic_max_wind_speed, 800.0);

    let mut bot = BotActor {
        roster: crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300 s=5").unwrap(),
        logic: Vec::new(),
        ideal_profile: Default::default(),
        feet: [32.0, 0.0, 0.0],
        yaw: 0.0,
        health: 80,
        armor: 50,
        owned_weapons: [true; 9],
        ammo: [999; 9],
        frags: 0,
        deaths: 0,
        respawn_timer: 0.0,
        velocity: [0.0; 3],
        on_ground: true,
        partial_ground: false,
        knockback_time: 0.,
        landing_time: 0.,
        fire_cooldown: 0.0,
        fire_burst_elapsed: 0.0,
        fire_pause_remaining: 0.0,
        fire_animation_remaining: 0.0,
        aiming: false,
        aim_pitch: 0.0,
        switch_animation_remaining: 0.0,
        reload_sound_timer: None,
        hyperblaster_stop_timer: None,
        active_weapon: 0,
        crouching: false,
        pain_animation_remaining: 0.0,
        anim: PlayerAnimState::default(),
        death_variant: 0,
        death_raw_health: 0,
        pending_voice: None,
        gibbed_now: false,
        gibbed: false,
        drop_weapon_pending: false,
        water_level: 0,
        air_timer: 20.0,
        drown_tick_timer: 0.0,
        underwater_sound_timer: 0.0,
        step_sound_cooldown: 0.0,
        bob_cycle: 0.0,
        pain_voice_cooldown: 0.0,
        patrol_index: 0,
        stuck_time: 0.0,
        patrol_target: None,
        patrol_previous: None,
        strafe_side: false,
        deviation: Default::default(),
        teleport_cooldown: 0.0,
        jumppad_cooldown: 0.0,
        hurt_cooldown: 0.0,
        respawn_button_state: 0,
        hit_location_damage: [0; 4],
        hit_location_bleed: [0; 4],
        bleed_drop_timer: 0.0,
        bleed_accum: 0.0,
        body_group_damage: [0.0; 8],
        body_group_levels: [0; 8],
        patrol_turn: 0,
        dom_recent_points: [None; 3],
        dom_recent_cursor: 0,
        dom_active_point: None,
        dom_last_failed_point: None,
        last_enemy_pos: None,
        last_enemy_lost_time: 0.0,
        ctf_defend_returning: false,
        ctf_defend_timer: 0.0,
        ctf_carrier_defend_target: None,
        item_states: std::collections::HashMap::new(),
        visible_wp_cache: crate::engine::bot_logic::VisibleWaypointsCache::default(),
        active_pickup_target: None,
        find_item_think_timer: 0.0,
        active_nav_path: Vec::new(),
        nav_path_cursor: 0,
        nav_path_target: None,
        walk_recent_clusters: Vec::new(),
        walk_timeout: 0.0,
        combat_target: None,
        combat_target_elapsed: 2.0,
        fighting_pros_target: None,
        ai: Default::default(),
        boomer_timer: 0.0,
        protector_timer: 0.0,
        protector_regen_timer: 0.0,
        fatality_timer: 0.0,
        medipacks: 0,
    };
    let cloud = super::SonicCloud::new([0.;3], None, &rules);
    bot.velocity = cloud.quake(bot.feet, &rules);
    assert_eq!(bot.velocity[2], rules.sonic_damage * (1. - (32_f32 / 256.).powi(2)));
    assert!((bot.velocity[0] + bot.velocity[2]).abs() < 1e-5);
}

#[test]
fn directional_damage_kick_matches_og() {
    // Unknown attacker -> negative pitch kick, zero roll.
    let (p0, r0) = compute_directional_damage_kick(80, 10, None, [0.0; 3], 0.0, 0.0);
    assert_eq!((p0, r0), (-5.0, 0.0));

    // Attacker directly ahead (cam_yaw=0 -> forward is +Y) -> negative pitch kick.
    let (p1, r1) = compute_directional_damage_kick(20, 8, Some([0.0, 100.0, 0.0]), [0.0; 3], 0.0, 0.0);
    assert!((p1 + 8.0).abs() < 1e-4);
    assert!(r1.abs() < 1e-4);
}

#[test]
fn shipped_worldspawn_gravity_values() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let maps = Path::new(&dir).join("Maps");
    for (name, expected) in [("leonova", 170.0), ("enter", 800.0)] {
        let path = find_map_file_ci(&maps, name).unwrap();
        let metadata = SlvMetadata::parse(&std::fs::read(path).unwrap()).unwrap();
        let text = String::from_utf8_lossy(&metadata.objects);
        assert_eq!(worldspawn_gravity(&parse_entities(&text)), expected);
    }
}

#[test]
fn airborne_acceleration_and_gravity_are_applied_to_player() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let mut feet = map.spawn_pos;
    if let Ok(hit) = map.trace_player_box(feet, [feet[0], feet[1], feet[2] - 64.0], &[]) {
        feet[2] -= hit.fraction * 64.0;
    }
    let mut velocity = [320.0, 0.0, 0.0];
    let mut grounded = true;
    map.step_player(&mut feet, &mut velocity, &mut grounded,
                    [0.0, 1.0], true, false, 0.0, 0.01);
    assert!(!grounded);
    assert!((velocity[2] - 292.0).abs() < 0.001);
    assert!((velocity[1] - 6.4).abs() < 0.001);
}

#[test]
fn shipped_enter_world_brush_trace_runs_at_spawn() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let start = [map.spawn_pos[0], map.spawn_pos[1], map.spawn_pos[2] + 8.0];
    let end = [start[0], start[1], start[2] - 256.0];
    let hit = map.collision.trace_world_brushes(start, end,
        [-PLAYER_RADIUS, -PLAYER_RADIUS, 1.0], [PLAYER_RADIUS, PLAYER_RADIUS, PLAYER_HEIGHT - 1.0],
        map.first_node, CONTENTS_SOLID_MASK).unwrap();
    assert!(hit.fraction >= 0.0 && hit.fraction < 1.0, "{hit:?}");
    assert!(hit.normal[2] >= 0.7, "{hit:?}");
    let combined = map.trace_player_box(start, end, &[]).unwrap();
    assert!(combined.fraction <= hit.fraction, "{combined:?}");
    assert!(combined.normal.iter().all(|v| v.is_finite()));
}

#[test]
fn hyperblaster_swept_box_hits_enter_floor_before_its_center() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let start = [map.spawn_pos[0], map.spawn_pos[1], map.spawn_pos[2] + 48.0];
    let end = [start[0], start[1], start[2] - 256.0];
    let point = map.trace_world_box(start, end, [0.0; 3], [0.0; 3]).unwrap();
    let blaster = map.trace_world_box(start, end, [-4.0; 3], [4.0; 3]).unwrap();
    assert!(!blaster.start_solid, "{blaster:?}");
    assert!(blaster.fraction < point.fraction && point.fraction < 1.0, "{blaster:?} {point:?}");
    assert!(((point.fraction - blaster.fraction) * 256.0 - 4.0).abs() < 0.1);
}

#[test]
fn parses_info_player_start_from_sobjects() {
    let objects = br#"
    {
        "classname" "worldspawn"
        "message" "Entering to Trial"
    }
    {
        "classname" "info_player_deathmatch"
        "origin" "100 200 300"
        "angle" "90"
    }
    {
        "classname" "info_player_start"
        "origin" "-128.5 64 256.25"
        "angle" "180"
    }
    "#;
    let (pos, angle) = parse_spawn_point(objects).expect("spawn point");
    assert_eq!(pos, [-128.5, 64.0, 256.25]);
    assert_eq!(angle, 180.0);
}

#[test]
fn finds_shipped_enter_map_case_insensitively() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() {
        return;
    }
    let found = find_map_file_ci(&data, "Enter").expect("enter.SLV");
    assert!(found.is_file());
}

#[test]
fn enter_slv_spawn_lands_on_solid_floor_and_does_not_fall_through() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() {
        return;
    }
    let map = load_slv_map("Enter", &data, data.parent(), |_| None).expect("load enter.SLV");
    let mut feet = map.spawn_pos;
    let mut vel = [0.0f32; 3];
    let mut on_ground = false;
    // Simulate 2 seconds of gravity (120 frames at 60 Hz)
    for _ in 0..120 {
        map.step_player(&mut feet, &mut vel, &mut on_ground, [0.0, 0.0], false, false, 0.0, 1.0 / 60.0);
    }
    assert!(on_ground, "player should land on solid floor, feet={feet:?}");
    assert!(feet[2] >= -4.0 && feet[2] <= 40.0, "unexpected floor height feet={feet:?}");
}

#[test]
fn enter_stationary_player_remains_at_rest_after_landing() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
    for dt in [1.0 / 30.0, 1.0 / 60.0, 1.0 / 144.0] {
        let mut feet = map.spawn_pos;
        let mut velocity = [0.0; 3];
        let mut grounded = false;
        for _ in 0..600 {
            map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], false, false, 0.0, dt);
        }
        let start = feet;
        for frame in 0..300 {
            map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], false, false, 0.0, dt);
            assert!((feet[2] - start[2]).abs() < 0.001,
                "dt={dt} frame={frame} start={start:?} feet={feet:?} velocity={velocity:?} grounded={grounded}");
        }
    }
}

#[test]
fn enter_live_swept_movement_walks_and_stays_grounded() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
    let mut feet = map.spawn_pos;
    let mut velocity = [0.0; 3];
    let mut grounded = false;
    for _ in 0..120 {
        map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], false, false, 0.0, 1.0 / 60.0);
    }
    assert!(grounded, "{feet:?}");
    let start = feet;
    for _ in 0..12 {
        map.step_player(&mut feet, &mut velocity, &mut grounded, [1.0, 0.0], false, false, 0.0, 1.0 / 60.0);
    }
    assert!(feet.iter().all(|v| v.is_finite()));
    assert!((feet[0] - start[0]).abs() > 0.1, "start={start:?}, end={feet:?}");
    assert!(grounded, "start={start:?}, end={feet:?}");
}

#[test]
fn enter_released_strafe_tap_does_not_accelerate_on_landing() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
    for hz in [20, 60, 120] {
        for side in [-1., 1.] {
            let mut feet = [-160., 64., 4.0125];
            let mut velocity = [0.0_f32; 3];
            let mut grounded = true;
            let (mut knock, mut land) = (0., 0.);
            for tick in 0..hz {
                let tapping = (13 * hz / 20..14 * hz / 20).contains(&tick);
                let before = velocity[0].hypot(velocity[1]);
                let wish = if tapping { [side, 0.] } else { [0.; 2] };
                map.step_player_timed(&mut feet, &mut velocity, &mut grounded, wish,
                    tick == 0, false, 0., 1. / hz as f32, &mut knock, &mut land);
                if tapping {
                    assert!(!grounded && velocity[2] < 0. && velocity[0] * side > 0.);
                } else if tick >= 14 * hz / 20 {
                    assert!(velocity[0].hypot(velocity[1]) <= before + 0.001,
                        "{hz} Hz tick {tick}: speed {before} became {velocity:?}");
                }
            }
            assert!(grounded && velocity[0] == 0. && velocity[1] == 0.);
        }
    }
}

#[test]
fn enter_held_jump_repeats_after_landing_and_stops_on_release() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
    let mut feet = map.spawn_pos;
    let mut velocity = [0.0; 3];
    let mut grounded = false;
    for _ in 0..120 {
        map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], false, false, 0.0, 1.0 / 60.0);
    }
    assert!(grounded);
    let mut jumps = 0;
    for _ in 0..360 {
        let was_grounded = grounded;
        map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], true, false, 0.0, 1.0 / 60.0);
        if was_grounded && !grounded && velocity[2] > 0.0 { jumps += 1; }
    }
    assert!(jumps >= 2, "held jump should repeat, got {jumps}");
    for _ in 0..180 {
        map.step_player(&mut feet, &mut velocity, &mut grounded, [0.0; 2], false, false, 0.0, 1.0 / 60.0);
    }
    assert!(grounded, "released jump should leave player grounded");
}

#[test]
fn skips_nodraw_clgauge_and_resolves_scripted_textures() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() {
        return;
    }
    let scripts = EffectorScriptIndex::scan_directory(&data).unwrap();
    assert!(classify_material(b"T00/CLGAUGE", SURF_NODRAW, Some(&scripts)).is_none());
    assert!(classify_material(b"T00/CLIP", 0x200010, Some(&scripts)).is_none());
    assert!(classify_material(b"T00/TRIGGER", 0, Some(&scripts)).is_none());
    let (tex, _) = classify_material(b"FireCtfBlueN01", 0x200000, Some(&scripts)).expect("FireCtfBlueN01");
    assert_eq!(tex, b"test/bluegradient1");
}

#[test]
fn masked_and_flare_materials_keep_their_wall_rendering_modes() {
    let mut scripts = EffectorScriptIndex::default();
    scripts.add_script_bytes(br#"
        .Effector 'grate' (
          ShineMap ( TransHole LMRes = 16 LFType = alpha LFPerPixel )
          Params ( )
          Layer '0' ( Map = test/grate Blend 'ONE ZERO' AlphaFunc = GE128 DepthMask RgbGen = identity )
          Layer '1' ( Map = $lightmap RgbGen = identity Blend 'DST_COLOR ZERO' DepthFunc = equal )
        )
        .Effector 'lamp' (
          ShineMap ( SurfLight = 100 ) Params ( )
          Flare ( Flare = lensflaren06 RgbStyle 'Fixed' ( .2 .2 1 1 ) ColorScale = 1 )
          Layer '0' ( Map = $lightmap )
          Layer '1' ( Map = probe/light_001 Blend 'DST_COLOR ZERO' )
        )
    "#).unwrap();
    assert_eq!(classify_material(b"grate", 0, Some(&scripts)),
        Some((b"test/grate".to_vec(), SurfaceBlend::Cutout)));
    assert_eq!(classify_material(b"lamp", 0, Some(&scripts)),
        Some((b"probe/light_001".to_vec(), SurfaceBlend::Opaque)));
}

#[test]
fn fixed_corona_preview_is_bounded_and_requires_the_expected_effect() {
    let mut scripts = EffectorScriptIndex::default();
    scripts.add_script_bytes(br#"
      .Effector 'LensFlareN06' (
        ClientEffect 'PolyBlend' ( Trace Scale = -1.5 Orients (0) )
        Layer '0' ( Map = lens/6 Blend 'ONE ONE' )
      )
      .Effector 'lamp' (
        ShineMap ( SurfLight = 100 ) Params ( )
        Flare ( Flare = lensflaren06 RgbStyle 'Fixed' ( .2 .2 1 1 ) ColorScale = 1 )
        Layer '0' ( Map = $lightmap )
        Layer '1' ( Map = probe/light_001 Blend 'DST_COLOR ZERO' )
      )
    "#).unwrap();
    let lamp = scripts.get("lamp").unwrap();
    assert_eq!(fixed_corona_color(lamp, &scripts), Some([0.2, 0.2, 1.0]));
    assert_eq!(fixed_corona_color(lamp, &EffectorScriptIndex::default()), None);
    let mut invalid = lamp.to_vec();
    let i = invalid.iter().position(|t| t == ".2").unwrap();
    invalid[i] = "2".into();
    assert_eq!(fixed_corona_color(&invalid, &scripts), None);
}

#[test]
fn shipped_blue_corona_is_recognized_when_available() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let scripts = EffectorScriptIndex::scan_directory(Path::new(&data)).unwrap();
    assert_eq!(fixed_corona_color(scripts.get("flare22").unwrap(), &scripts), Some([0.2, 0.2, 1.0]));
    let texture = crate::renderer::formats::resource::load_named_texture_source(
        &Path::new(&data).join("Textures"), b"lens/6", 32 * 1024 * 1024, 8 * 1024 * 1024,
    ).unwrap();
    assert!(texture.width > 0 && texture.height > 0);
}

#[test]
fn flare_parser_supports_offset_identity_lightstyle_and_emit_type() {
    let mut scripts = EffectorScriptIndex::default();
    scripts.add_script_bytes(br#"
        .Effector 'LensFlareN06' (
          ClientEffect PolyBlend ( Layer '0' ( Map = lens/6 ) )
        )
        .Effector 'lamp_ext' (
          ShineMap ( SurfLight = 100 ) Params ( )
          Flare ( Flare = lensflaren06 RgbStyle 'Identity' ColorScale = 0.5 Offset = 4.5 EmitType = Point )
        )
        .Effector 'lamp_style' (
          ShineMap ( SurfLight = 100 ) Params ( )
          Flare ( Flare = lensflaren06 RgbStyle 'LightStyle' 33 ColorScale = 0.75 )
        )
        .Effector 'lamp_poly' (
          Flare ( Flare = lensflaren06 RgbStyle Identity EmitType = Poly )
        )
    "#).unwrap();
    let ext = parse_surface_flare(scripts.get("lamp_ext").unwrap(), &scripts).unwrap();
    assert_eq!(ext.color, [0.5, 0.5, 0.5]);
    assert_eq!(ext.offset, 4.5);
    assert!(ext.emit_point);
    assert_eq!(ext.light_style, None);

    let styled = parse_surface_flare(scripts.get("lamp_style").unwrap(), &scripts).unwrap();
    assert_eq!(styled.color, [0.75, 0.75, 0.75]);
    assert_eq!(styled.offset, 0.0);
    assert!(styled.emit_point);
    assert!(!parse_surface_flare(scripts.get("lamp_poly").unwrap(), &scripts).unwrap().emit_point);
    assert_eq!(styled.light_style, Some(33));
}

#[test]
fn enter_corona_n01_and_lighting_n10_n11_scripts_parse_when_available() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let scripts = EffectorScriptIndex::scan_directory(Path::new(&data)).unwrap();

    let n05 = parse_surface_flare(scripts.get("LampFlareN05").unwrap(), &scripts).unwrap();
    assert_eq!(n05.texture, b"lens/14");
    assert_eq!(n05.scale, -1.0);
    assert_eq!(n05.color, [0.0, 0.0, 2.0]);

    let cor = parse_surface_flare(scripts.get("CorLamp").unwrap(), &scripts).unwrap();
    assert_eq!(cor.texture, b"lens/6");
    assert_eq!(cor.scale, -1.5);
    assert!((cor.color[2] - 1.0).abs() < 1e-6);

    let n10 = lighting_n10_layers(scripts.get("LightingN10").unwrap()).unwrap();
    assert_eq!(n10.len(), 4);
    assert_eq!(n10[0].rotate_deg_per_sec, 10.0);
    assert_eq!(n10[3].alpha, 0.4);

    let (tex, tint, wave, overlay) = lighting_n11_script(scripts.get("LightingN11").unwrap()).unwrap();
    assert_eq!(tex, b"t50/wyell01");
    assert_eq!(tint, [0.8, 0.9, 0.1, 1.0]);
    assert_eq!(wave.amp, 2.0);
    assert_eq!(overlay.name, b"t98/lasr02g5");
    assert_eq!(overlay.scale, [-1.0, -1.0]);

    for n in ["LightingN12", "LightingN13", "LightingN16"] {
        assert!(lighting_n11_script(scripts.get(n).unwrap()).is_some(), "{n}");
    }
    let n22 = lighting_n10_layers(scripts.get("LightingN22").unwrap()).unwrap();
    assert_eq!(n22.len(), 1);
    assert!(n22[0].turbulence);
    assert!(red_ctf_script(scripts.get("FireCtfRedN01").unwrap()));
    assert_eq!(
        single_layer_additive_tcmod(scripts.get("LightingN14").unwrap()),
        Some((b"t98/lasr04g4".to_vec(), [0.5, 0.5], 1000.0)),
    );
    assert_eq!(
        single_layer_additive_tcmod(scripts.get("LightingN15").unwrap()),
        Some((b"t98/lasr04g4".to_vec(), [0.5, 0.5], -1000.0)),
    );
}

#[test]
fn breakable_light_toggles_targeted_lightstyle_on_destruction() {
    let entities = parse_entities(
        "{ \"classname\" \"light\" \"targetname\" \"lamp_a\" \"style\" \"32\" \"spawnflags\" \"0\" }\n\
         { \"classname\" \"func_breakable\" \"model\" \"*1\" \"inithealth\" \"25\" \"target\" \"lamp_a\" }\n"
    );
    let submodels = vec![
        crate::renderer::formats::slv::Submodel { bounds_min: [-512.0; 3], bounds_max: [512.0; 3], origin: [0.0; 3], radius: 512.0, source_words: [0; 3] },
        crate::renderer::formats::slv::Submodel { bounds_min: [32.0, -8.0, 0.0], bounds_max: [48.0, 8.0, 16.0], origin: [0.0; 3], radius: 16.0, source_words: [0; 3] },
    ];
    let light_styles = parse_light_styles(&entities);
    let breakables = parse_breakables(&entities, &submodels);
    assert_eq!(light_styles.len(), 1);
    assert!(light_styles[0].on);
    assert_eq!(breakables.len(), 1);

    let mut map = LoadedMap {
        hurt_clock: 0.0,
        name: "test".into(),
        gravity: 800.0,
        movement: MovementSettings::from_worldspawn(&entities),
        surfaces: Vec::new(),
        fog_equal: Vec::new(),
        overlay_surfaces: Vec::new(),
        detail_surfaces: Vec::new(),
        liquid_colors: Default::default(),
        fog_only: Vec::new(),
        sky: None,
        fog_texture: 0,
        view_fogs: Vec::new(),
        owned_textures: Vec::new(),
        purple_fire: None,
        blue_fire: None,
        red_fire: None,
        spark_procedures: std::cell::RefCell::new(Vec::new()),
        live_spark_rng: Default::default(),
        procedure_leaves: Vec::new(),
        queue_faces: Vec::new(),
        live_spark_start: Default::default(),
        water_procedures: std::cell::RefCell::new(Vec::new()),
        lava: None,
        collision: CollisionData {
            planes: Vec::new(),
            brush_sides: Vec::new(),
            brushes: Vec::new(),
            leaf_brushes: Vec::new(),
            leaves: Vec::new(),
            nodes: Vec::new(),
        },
        patch_collision: Vec::new(),
        first_node: 0,
        spawn_pos: [0.0; 3],
        spawn_yaw: 0.0,
        bot_spawns: Vec::new(),
        team_spawns: [Vec::new(), Vec::new()],
        og_dm_spawns: Vec::new(),
        og_team_spawns: [Vec::new(), Vec::new()],
        spawn_cursors: std::array::from_fn(|_| std::cell::Cell::new(0)),
        ctf_bases: None,
        dom_points: Vec::new(),
        dom_scores: [0, 0],
        dom_clock: Default::default(),
        dom_commander: Default::default(),
        sv_game_type: "DM".to_string(),
        developer_cvar: 0.0,
        ee_event_queue: Vec::new(),
        bot_patrol_graph: Vec::new(),
        bot_refpoint_clusters: Vec::new(),
        fast_rand_idx: 0,
        surface_count: 0,
        triangle_count: 0,
        jumppads: Vec::new(),
        teleports: Vec::new(),
        teleporter_sprays: std::cell::RefCell::new(Vec::new()),
        teleporter_effect_texture: 0,
        particle_sprays: std::cell::RefCell::new(Vec::new()),
        demo_spray_templates: Default::default(),
        poly_blends: Vec::new(),
        sky_planets: Vec::new(),
        sun_dir: [0.441835, 0.56807, 0.694313],
        sun_flare: Vec::new(),
        sky_texture_infos: Vec::new(),
        world_detail: 1,
        impact_anims: ImpactAnimSet::default(),
        map_effect_flares: Vec::new(),
        break_spray: None,
        break_flashes: std::cell::RefCell::new(Vec::new()),
        break_seed: std::cell::Cell::new(1),
        has_intermission_candidates: false,
        spray_rng: std::cell::RefCell::new(crate::engine::runtime::MsvcrtRandom::seeded(1)),
        spray_alpha: Default::default(),
        last_break_sound: None,
        target_speakers: Vec::new(),
        surface_materials: Vec::new(),
        surface_material_sounds: Vec::new(),
        surface_flags: Vec::new(),
        powerup_respawned: false,
        hurts: Vec::new(),
        gravity_triggers: Vec::new(),
        gravity_controls: Vec::new(),
        lifts: Vec::new(),
        rotators: Vec::new(),
        rotator_time: 0.0,
        rotator_triggers: Vec::new(),
        effect_triggers: Vec::new(),
        trigger_relays: Vec::new(),
        pending_triggers: Vec::new(),
        rotator_damage_cooldown: 0.0,
        rotator_one_shots: Vec::new(),
        area_portals: AreaPortalGraph::default(),
        locked_pvs_pos: std::cell::Cell::new(None),
        sonic_preshot_start: std::cell::Cell::new(None),
        light_styles,
        animated_light_styles: HashMap::new(),
        base_lightmaps: Vec::new(),
        lightmap_ids: Vec::new(),
        no_mipmaps_textures: Vec::new(),
        style_atlases: None,
        lightmap_style_refs: Vec::new(),
        lightmaps_dirty: std::cell::Cell::new(false),
        last_light_styles_opt: std::cell::Cell::new([true, false]),
        last_lightstyle_tick: std::cell::Cell::new(0),
        breakables,
        debris_model: None,
        gib_models: Vec::new(),
        robot_gib_models: Vec::new(),
        cartridge_model: None,
        grenade_model: None,
        rocket_model: None,
        debris_fragments: std::cell::RefCell::new(Vec::new()),
        replay_brass: Vec::new(),
        pending_brass_sounds: std::cell::RefCell::new(Vec::new()),
        pending_gib_sounds: std::cell::RefCell::new(Vec::new()),
        world_effects: std::cell::RefCell::new(Vec::new()),
        curved_effects: std::cell::RefCell::new(Vec::new()),
        screen_blood_until: std::cell::Cell::new(0.0),
        screen_blood_amount: std::cell::Cell::new(5.0),
        screen_blood_offset: std::cell::Cell::new([0.0, 0.0]),
        smoke_trail_texture: 0,
        dlight_spot_texture: 0,
        detail_mask: 0,
        smoke_puffs: std::cell::RefCell::new(Vec::new()),
        last_flare_time: std::cell::Cell::new(0.0),
        corona_frame: Default::default(),
        pickup_models: Vec::new(),
        pickup_simple_icons: HashMap::new(),
        torch_model: None,
        torches: Vec::new(),
        trees: Vec::new(),
        pickups: Vec::new(),
        entity_slots: Default::default(),
        ctf_flag_models: [None, None],
        dom_mark_models: [None, None, None],
        hand_models: Default::default(),
        local_player_model: None,
        local_player_anim: std::cell::RefCell::new(PlayerAnimState::default()),
        local_player_anim_time: std::cell::Cell::new(-1.0),
        local_player_prev_fire_age: std::cell::Cell::new(None),
        player_corpses: Vec::new(),
        player_corpse_cursor: 0,
        bot_models: Vec::new(),
        bots: Vec::new(),
        visibility: None,
        light_grid: None,
        surface_marks: std::cell::RefCell::new(Vec::new()),
        hb_waves: std::cell::RefCell::new(Vec::new()),
        last_time: std::cell::Cell::new(0.0),
        demo_smd_models: std::collections::HashMap::new(),
        demo_entities: Vec::new(),
    };

    let (hit1, broke1) = map.damage_breakable_ray([0.0, 0.0, 8.0], [1.0, 0.0, 0.0], 128.0, 10).unwrap();
    assert!((hit1[0] - 32.0).abs() < 1e-4);
    assert!(!broke1);
    assert!(map.light_styles[0].on);

    let (_hit2, broke2) = map.damage_breakable_ray([0.0, 0.0, 8.0], [1.0, 0.0, 0.0], 128.0, 20).unwrap();
    assert!(broke2);
    assert!(map.breakables[0].broken);
    assert!(!map.light_styles[0].on);
    assert!(map.damage_breakable_ray([0.0, 0.0, 8.0], [1.0, 0.0, 0.0], 128.0, 20).is_none());

    // SampleWorldAndDynamicLightingAtPoint (0x20049420): no-light-grid fallback,
    // zero-distance dlight contribution, and unclamped direct light.
    let (amb0, dir0, _) = map.sample_light_grid_and_dlights_scaled([0.0, 0.0, 0.0], &[], 0.5, 1.0);
    assert!((amb0[0] - 182.0 / 255.0).abs() < 1e-5);
    assert!((dir0[0] - 150.0 / 255.0).abs() < 1e-5);
    let dlights = [([0.0, 0.0, 0.0], 128.0, [1.0, 0.5, 0.0])];
    let (amb1, dir1, _) = map.sample_light_grid_and_dlights_scaled([0.0, 0.0, 0.0], &dlights, 0.5, 1.0);
    let expected_contrib = (128.0f32 * 128.0 * 16.0) / (16.0 * 16.0) / 255.0;
    assert!((amb1[0] - 182.0 / 255.0).abs() < 1e-5);
    assert!((dir1[0] - (150.0 / 255.0 + expected_contrib)).abs() < 1e-4);
    assert!(dir1[0] > 1.0, "direct light must stay unclamped until per-vertex dot shading");
}

#[test]
fn shipped_lightflows_use_the_low_opacity_preview_when_available() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let scripts = EffectorScriptIndex::scan_directory(Path::new(&data)).unwrap();
    for (name, texture, top) in [
        ("flown01", b"t22/fire01v0".as_slice(), 25),
        ("lightflown01", b"t10/watr02c4".as_slice(), 25),
        ("lightflown02", b"t10/watr02cf".as_slice(), 25),
        ("lightflown03", b"t10/watr02c8".as_slice(), 25),
        ("lightflown04", b"t22/fire02r0".as_slice(), 30),
        ("lightflown05", b"t09/lite11e0".as_slice(), 30),
    ] {
        assert_eq!(classify_material(name.as_bytes(), 0, Some(&scripts)),
            Some((texture.to_vec(), SurfaceBlend::VertDecay(VertDecay { top, bottom: 0, height: 1 }))));
    }
}

#[test]
fn lightflow_preview_rejects_unmodeled_decay_and_layers() {
    let script = "ShineMap ( NoLightmap ) Params ( NoSpots Cull = None ) \
        Layer '0' ( Map = t10/watr02cf Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' \
        AlphaGen 'VertDecay' (0.1 0 1) )";
    let tokenize = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
    assert_eq!(lightflow_wall_preview(&tokenize(script)), Some((b"t10/watr02cf".to_vec(),
        VertDecay { top: 25, bottom: 0, height: 1 })));
    assert!(lightflow_wall_preview(&tokenize(&script.replace("NoSpots ", ""))).is_some());
    assert!(lightflow_wall_preview(&tokenize(&script.replace("0.1 0 1", "0.1 0 0"))).is_none());
    assert!(lightflow_wall_preview(&tokenize(&script.replace("Cull = None", "Cull = Front"))).is_none());
    assert!(lightflow_wall_preview(&tokenize(&format!("{script} Layer '1' ( Map = t00/x )"))).is_none());
}

#[test]
fn vert_decay_fades_from_batch_maximum_to_bottom_alpha() {
    let decay = VertDecay { top: 200, bottom: 20, height: 10 };
    assert_eq!(vert_decay_alpha(decay, 100.0, 100.0), Some(200));
    assert_eq!(vert_decay_alpha(decay, 100.0, 95.0), Some(110));
    assert_eq!(vert_decay_alpha(decay, 100.0, 90.0), Some(20));
    assert_eq!(vert_decay_alpha(decay, 100.0, 80.0), Some(20));
    assert_eq!(vert_decay_alpha(decay, 100.0, 101.0), Some(200));
    assert_eq!(vert_decay_alpha(decay, f32::NAN, 1.0), None);
}

#[test]
fn sky_script_recognizes_cloudless_and_colored_sky() {
    let tokens = |s: &str| crate::renderer::formats::effector::tokenize_effector_script(s.as_bytes()).unwrap();
    let bare = tokens("Params ( SkyBox = t99/sky50 )");
    let (_, name, gradient, _, _, _) = sky_script(&bare).unwrap();
    assert!(name.is_empty());
    assert_eq!(gradient.colors, [[1.0; 3]; 4]);
    let cloud = tokens("Params ( SkyBox = t99/sky01 ) Layer '0' ( Map = t99/cloud_up CloudsDepth = 2048 CloudsSize = 4 CloudsSpeed = 0.25 SkyPointColor ( 0.9 0.5 0.2 ) )");
    let (base, texture, gradient, speed, depth, size) = sky_script(&cloud).unwrap();
    assert_eq!((base, texture), (b"t99/sky01".to_vec(), b"t99/cloud_up".to_vec()));
    assert_eq!(gradient.colors, [[0.9, 0.5, 0.2]; 4]);
    assert_eq!((speed, depth, size), (0.25, 2048.0, 4.0));
    assert!(sky_script(&tokens("Params ( SkyBox = ../invalid )")).is_none());
}

#[test]
fn cloud_plane_uses_original_extent_and_script_parameters() {
    let quad = cloud_preview_quad(2048.0, 4.0, 0.25, 0.0);
    assert_eq!(quad[0], ([-1024.0, -1024.0, 128.0], [0.0, 0.0]));
    assert_eq!(quad[2], ([1024.0, 1024.0, 128.0], [8.0, 8.0]));
    let animated = cloud_preview_quad(2100.0, 2.0, 0.25, 20.0);
    assert_eq!(animated[0], ([-1024.0, -1024.0, 131.25], [0.25, -0.25]));
    assert_eq!(animated[2].1, [4.25, 3.75]);
}

#[test]
fn shipped_sky_materials_and_archaic_future_surfaces_are_detected() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let (base, cloud, gradient, speed, depth, size) = sky_script(scripts.get("EveYellowGal").unwrap()).unwrap();
    assert_eq!(base, b"t99/sky01");
    assert_eq!(cloud, b"t99/cloud_up");
    assert_eq!(gradient.colors, [[0.98, 0.54, 0.20], [0.50, 0.32, 0.15], [0.15, 0.10, 0.08], [0.0; 3]]);
    assert_eq!(gradient.point, [3500., 2000.]);
    assert_eq!(gradient.zones, [4000., 6000.]);
    assert_eq!(speed, 0.25);
    assert_eq!((depth, size), (2048.0, 4.0));
    for suffix in ["_ft", "_bk", "_lf", "_rt", "_dn"] {
        let name = format!("t99/sky01{suffix}");
        crate::renderer::formats::resource::load_named_texture_source(
            &data.join("Textures"), name.as_bytes(), 32 * 1024 * 1024, 8 * 1024 * 1024,
        ).unwrap();
    }
    let map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    assert!(map.sky.is_some());
    assert!(map.surfaces.iter().any(|s| s.blend == SurfaceBlend::Sky));

    let mut sky_maps = 0;
    let mut unsupported = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(data.join("Maps")).unwrap().flatten() {
        let path = entry.path();
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("slv")) { continue; }
        let bytes = std::fs::read(&path).unwrap();
        let lit = LitGeometry::parse(&bytes, 0, false).unwrap();
        for info in &lit.geometry.texture_info {
            let name = String::from_utf8_lossy(&info.name);
            if let Some(tokens) = scripts.get(&name) {
                if tokens.iter().any(|t| t == "skybox") {
                    sky_maps += 1;
                    if sky_script(tokens).is_none() {
                        unsupported.insert(name.to_string());
                    }
                }
            }
        }
    }
    assert!(sky_maps > 1);
    assert!(unsupported.is_empty(), "unsupported sky scripts: {unsupported:?}");
}

#[test]
fn shipped_sky_and_spark_lightning_scripts_are_recognized() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    for (sky_name, expected_bolt, expected_tex) in [
        ("InfRedGalLi", "li03", b"lightning/lightning_r01".as_slice()),
        ("NightBlueLi", "li02", b"lightning/lightning_b01".as_slice()),
        ("StormBlueLi", "li03", b"lightning/lightning_r01".as_slice()),
    ] {
        let spec = sky_lightning_script(scripts.get(sky_name).unwrap()).unwrap();
        assert_eq!(spec.effector_name, expected_bolt);
        assert_eq!(spec.distance, [3200.0, 32000.0]);
        assert_eq!(spec.delay, [5.0, 9.0]);
        let (tex, depth, size) = sky_lightning_bolt_layer(scripts.get(&spec.effector_name).unwrap()).unwrap();
        assert_eq!(tex, expected_tex);
        assert_eq!((depth, size), (2048.0, 1.0));
        let mut rt = SkyLightningRuntime::new(1, depth, size, spec);
        assert!(rt.update(0.1).is_none());
        let mut flashed = false;
        for step in 1..200 {
            if rt.update(step as f32 * 0.1).is_some() {
                flashed = true;
                break;
            }
        }
        assert!(flashed, "{sky_name} should trigger a flash within 20s");
    }
    assert_eq!(
        generic_spark_proc_spec(scripts.get("Hell10").unwrap()),
        Some((b"test/firegradient10".to_vec(), "sparks::hellfire10")),
    );
    assert_eq!(
        generic_spark_proc_spec(scripts.get("HellBlue01").unwrap()),
        Some((b"test/hellbluegradient01".to_vec(), "sparks::helllightning01")),
    );
    assert_eq!(
        generic_spark_proc_spec(scripts.get("HellRed01").unwrap()),
        Some((b"test/hellredgradient01".to_vec(), "sparks::helllightning01")),
    );
}

#[test]
fn shipped_map_vert_decay_materials_are_recognized() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let mut found = std::collections::BTreeSet::new();
    let mut unsupported = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(data.join("Maps")).unwrap().flatten() {
        let path = entry.path();
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("slv")) { continue; }
        let name = path.file_stem().unwrap().to_string_lossy();
        let bytes = std::fs::read(&path).unwrap();
        let lit = LitGeometry::parse(&bytes, 0, false).unwrap();
        for info in &lit.geometry.texture_info {
            let material = String::from_utf8_lossy(&info.name);
            if let Some(tokens) = scripts.get(&material) {
                if tokens.iter().any(|token| token == "vertdecay") {
                    found.insert(material.to_ascii_lowercase());
                    if lightflow_wall_preview(tokens).is_none() {
                        unsupported.insert(format!("{name}: {material}"));
                    }
                }
            }
        }
    }
    assert!(found.contains("flown01"));
    assert!(unsupported.is_empty(), "unsupported map VertDecay scripts: {unsupported:?}");
}

#[test]
fn enter_fluorescent_lightflow_bottom_fades_with_its_connected_sides() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let bottom = map.surfaces.iter().find(|surf| {
        matches!(surf.blend, SurfaceBlend::VertDecay(_))
            && surf.vertices.iter().all(|v| v.position[2] == -24.0)
            && surf.vertices.iter().any(|v| v.position[0] == 1080.0 && v.position[1] == 520.0)
    }).expect("fluorescent fixture lightflow bottom");
    assert_eq!(bottom.decay_max_z, 156.0);
    let SurfaceBlend::VertDecay(decay) = bottom.blend else { unreachable!() };
    assert!(bottom.vertices.iter().all(|v| vert_decay_alpha(decay, bottom.decay_max_z, v.position[2]) == Some(0)));
}

#[test]
fn archaic_future_purple_lightflow_bottom_fades() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    let bottoms: Vec<_> = map.surfaces.iter().filter(|s|
        matches!(s.blend, SurfaceBlend::VertDecay(_))
            && s.vertices.iter().all(|v| v.position[2] == 0.0)).collect();
    assert_eq!(bottoms.len(), 2);
    for surface in bottoms {
        assert_eq!(surface.decay_max_z, 304.0);
        let SurfaceBlend::VertDecay(decay) = surface.blend else { unreachable!() };
        assert!(surface.vertices.iter().all(|v|
            vert_decay_alpha(decay, surface.decay_max_z, v.position[2]) == Some(0)));
    }
}

#[test]
fn blood_preview_is_bounded_and_expires() {
    let origin = [10.0, 20.0, 30.0];
    assert_eq!(blood_preview_particles(origin, 0.5), vec![origin; 5]);
    let later = blood_preview_particles(origin, 0.25);
    assert_eq!(later.len(), 5);
    assert_ne!(later[0], origin);
    assert_eq!(later, blood_preview_particles(origin, 0.25));
    assert!(blood_preview_particles(origin, 0.0).is_empty());
    assert!(blood_preview_particles(origin, f32::NAN).is_empty());
    assert!(blood_preview_particles([f32::INFINITY, 0.0, 0.0], 0.5).is_empty());
}

#[test]
fn airborne_gib_trails_expand_sink_and_fade_for_two_seconds() {
    let trail = BloodTrail { origin: [2., 4., 80.], start: 5., seed: 35, oil: false, sprite: Default::default() };
    let initial = trail.state(5.).unwrap();
    let mid = trail.state(6.).unwrap();
    let late = trail.state(6.9).unwrap();
    assert_eq!(initial.radius, 21.);
    assert_eq!(mid.radius, 22.);
    assert_eq!(late.radius, 23.);
    assert_eq!(mid.origin, [2., 4., 55.]);
    assert_eq!(mid.color, [251. / 255., 251. / 255., 251. / 255., 127. / 255.]);
    assert_eq!(late.angle_deg, initial.angle_deg);
    assert!(late.radius > mid.radius && late.origin[2] < mid.origin[2] && late.color[3] < 0.1);
    assert!(trail.state(7.).is_none());
}

#[test]
fn air_blood_sprite_animates_expands_fades_and_sinks() {
    let origin = [10.0, 20.0, 100.0];
    let sprite = AirBloodSprite::default();
    let start = sprite.evaluate(0.0, origin, 1.0, 1.0, 5, 42).expect("start state");
    let mid = sprite.evaluate(0.5, origin, 0.5, 1.0, 5, 42).expect("mid state");
    assert_eq!(sprite.evaluate(0.5, origin, 0.5, 1.0, 5, 42), Some(mid));
    let end = sprite.evaluate(0.99, origin, 0.01, 1.0, 5, 42).expect("near-end state");
    assert_eq!(start.variant_idx, 0);
    assert_eq!(mid.variant_idx, 2);
    assert_eq!(end.variant_idx, 4);
    assert_eq!([start.radius, mid.radius, end.radius], [21., 22., 23.]);
    assert!((start.origin[2] - 100.0).abs() < 1e-4);
    assert!((mid.origin[2] - 75.0).abs() < 1e-4);
    assert!((end.origin[2] - 50.5).abs() < 1e-4);
    assert!((start.color[3] - 1.0).abs() < 1e-4);
    assert_eq!(mid.color, [1., 1., 1., 127. / 255.]);
    assert_eq!(end.color[3], 2. / 255.);
    assert_eq!(start.angle_deg, mid.angle_deg);
    assert_eq!(mid.angle_deg, end.angle_deg);
    assert!(sprite.evaluate(1.0, origin, 0.0, 1.0, 5, 42).is_none());
    assert!(sprite.evaluate(1.0, origin, 0.5, 1.0, 0, 42).is_none());
}

#[test]
fn air_blood_growth_counts_client_frames_at_different_rates() {
    for hz in [20, 60, 120] {
        let mut sprite = AirBloodSprite::default();
        sprite.angle_deg = Some(-255.42894);
        for frame in 1..=9 {
            let now = frame as f32 / hz as f32;
            let state = sprite.evaluate(now, [0.; 3], 1. - now, 1., 5, 42).unwrap();
            assert_eq!(state.radius, 20. + frame as f32);
            assert_eq!(state.angle_deg, -255.42894);
            assert_eq!(sprite.step(now), state.radius);
        }
    }
}

#[test]
fn shipped_held_weapons_separate_body_and_flash_faces() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let models = Path::new(&data).join("models");
    for weapon in WEAPONS {
        let bytes = std::fs::read(models.join(weapon.hand_smd)).unwrap();
        let mesh = crate::renderer::formats::smd::SmdModelData::parse(&bytes).unwrap();
        let (triangles, flash_triangles) = held_weapon_triangles(&mesh, weapon.hand_smd).unwrap();
        let body = mesh.skeleton.as_ref().unwrap().vertex_ranges[0];
        let body_faces = mesh.faces.iter().filter(|(face, _)|
            crate::renderer::formats::smd::face_in_vertex_range(*face, body)).count();
        assert!(body_faces > 0);
        assert_eq!(triangles.len(), body_faces * 3);
        let flash = mesh.skeleton.as_ref().unwrap().shipped_hand_flash_range(weapon.hand_smd.as_bytes()).unwrap();
        let flash_faces = mesh.faces.iter().filter(|(face, _)|
            crate::renderer::formats::smd::face_in_vertex_range(*face, flash)).count();
        assert_eq!(flash_triangles.len(), flash_faces * 3);
        if weapon.hand_smd == "hands/pistol.smd" {
            assert!(flash_faces > 0);
            assert!(body_faces < mesh.faces.len());
            // In the shipped pistol, vertex 47 is the muzzle lip and
            // vertex 0 is the heel of the grip. Both must survive.
            let point = |vertex| {
                let corner = mesh.faces.iter().flat_map(|(face, _)| face)
                    .position(|&i| i == vertex).unwrap();
                triangles[corner].0
            };
            let (muzzle, grip) = (point(47), point(0));
            assert!(muzzle[1] > grip[1] + 10.0 && muzzle[2] > grip[2]);
        }
    }
}

#[test]
fn pickup_visual_rotation_distinguishes_weapons_and_ammo() {
    let weapon = PickupKind::Weapon { weapon_idx: 2, ammo_amount: 10 };
    let armor = PickupKind::Armor { amount: 25, max_armor: 100 };
    let ammo = PickupKind::Ammo { weapon_idx: 2, amount: 10 };
    let health = PickupKind::Health { amount: 25, overheal: false };
    assert_eq!(pickup_visual_yaw(weapon, 30.0, 1.0), 205.78125);
    assert_eq!(pickup_visual_yaw(weapon, 0.0, 2.03833), 358.2421875);
    assert_eq!(pickup_visual_yaw(weapon, 0.0, 2.1884766), 24.609375);
    assert_eq!(pickup_visual_yaw(weapon, 30.0, 2.048), 30.0);
    assert_eq!(pickup_visual_yaw(armor, 30.0, 1.0), 120.0);
    assert_eq!(pickup_visual_yaw(PickupKind::Powerup(PowerupKind::Fatality), 30.0, 1.0), 120.0);
    assert_eq!(pickup_visual_yaw(PickupKind::Powerup(PowerupKind::Boomer), 30.0, 1.0), 120.0);
    assert_eq!(pickup_visual_yaw(PickupKind::Powerup(PowerupKind::Protector), 30.0, 1.0), 120.0);
    assert_eq!(pickup_visual_yaw(ammo, 30.0, 1.0), 30.0);
    assert_eq!(pickup_visual_yaw(health, 30.0, 1.0), 30.0);
}

#[test]
fn pickup_drop_uses_box_extent_and_keeps_start_solid_or_missing_floor() {
    use crate::renderer::formats::slv::{BrushSide, Leaf, Plane};
    let planes: Vec<_> = [
        ([1., 0., 0.], 100.), ([-1., 0., 0.], 100.),
        ([0., 1., 0.], 100.), ([0., -1., 0.], 100.),
        ([0., 0., 1.], 0.), ([0., 0., -1.], 10.),
    ].into_iter().map(|(normal, distance)| Plane { normal, distance, source_type: 3, sign_bits: 0 }).collect();
    let leaf = Leaf { cluster: 0, area: 0, bounds_min: [-1000; 3], bounds_max: [1000; 3],
        first_leaf_face: 0, leaf_face_count: 0, source_28: 0, source_2a: 1, source_2c: 0 };
    let collision = CollisionData { planes, brush_sides: (0..6).map(|plane| BrushSide { plane, texture_info: -1, surface_flags: 0 }).collect(),
        brushes: vec![[0, 6, 1]], leaf_brushes: vec![0], leaves: vec![leaf], nodes: vec![] };
    let min = [-2., -2., -5.];
    let max = [2., 2., 5.];
    let dropped = drop_pickup_to_world(&collision, !0, [0., 0., 100.], min, max);
    assert!((dropped[2] - 5.).abs() < 0.02, "{dropped:?}");
    assert_eq!(drop_pickup_to_world(&collision, !0, [0., 0., 2.], min, max), [0., 0., 2.]);
    assert_eq!(drop_pickup_to_world(&collision, !0, [300., 0., 100.], min, max), [300., 0., 100.]);
}

#[test]
fn pickup_drop_centers_asymmetric_health_bounds() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() {
        return;
    }
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(&data), |_| None).unwrap();
    // Drop onto an isolated horizontal floor using Gameplay01's medikit bounds.
    use crate::renderer::formats::slv::{BrushSide, Leaf, Plane};
    map.collision = CollisionData {
        planes: vec![Plane { normal: [0., 0., 1.], distance: 0., source_type: 2, sign_bits: 0 }],
        brush_sides: vec![BrushSide { plane: 0, texture_info: -1, surface_flags: 0 }],
        brushes: vec![[0, 1, 1]],
        leaf_brushes: vec![0],
        leaves: vec![Leaf { cluster: 0, area: 0, bounds_min: [-2000; 3], bounds_max: [2000; 3],
            first_leaf_face: 0, leaf_face_count: 0, source_28: 0, source_2a: 1, source_2c: 0 }],
        nodes: vec![],
    };
    map.first_node = !0;
    map.patch_collision.clear();
    map.lifts.clear();
    map.rotators.clear();
    let dropped = map.drop_pickup_to_world_and_objects([0., 0., 48.],
        [-28.358154, -16.912994, 0.001125], [23.611237, 17.458014, 26.031246]);
    assert_eq!(dropped, [0., 0., 0.011372894]);
}

#[test]
fn enter_slv_pickups_use_their_model_bind_orientation() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() {
        return;
    }
    let map = load_slv_map("Enter", &data.join("Maps"), Some(&data), |_| None).unwrap();
    let health = map.pickups.iter().find(|p| matches!(p.kind, PickupKind::Health { amount: 25, .. })).unwrap();
    let shotgun = map.pickups.iter().find(|p| matches!(p.kind, PickupKind::Weapon { weapon_idx: 2, .. })).unwrap();
    let health = &map.pickup_models[health.model_index].mesh;
    let shotgun = &map.pickup_models[shotgun.model_index].mesh;
    // health25 stands on its base; the shotgun barrel runs along world X at zero yaw.
    assert!(health.bounds_min[2].abs() < 0.1);
    assert!((health.bounds_max[2] - 26.03).abs() < 0.1);
    assert!((shotgun.bounds_max[0] - shotgun.bounds_min[0] - 80.41).abs() < 0.1);
    assert!((shotgun.bounds_max[2] - shotgun.bounds_min[2] - 23.39).abs() < 0.1);
}

#[test]
fn enter_slv_parses_jumppad_teleports_and_hurt_triggers() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() {
        return;
    }
    let map = load_slv_map("Enter", &data, data.parent(), |_| None).expect("load enter.SLV");
    assert_eq!(map.jumppads.len(), 1);
    assert!(map.jumppads[0].velocity[2] > 700.0, "jumppad should launch upward: {:?}", map.jumppads[0].velocity);
    assert_eq!(map.teleports.len(), 2);
    assert_eq!(map.hurts.len(), 1);
    assert_eq!(map.hurts[0].damage, 101);
    assert!(map.pickups.len() >= 18, "expected pickups in enter.SLV, got {}", map.pickups.len());
}

#[test]
fn enter_rotating_brushes_are_positioned_and_assigned_to_surfaces() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    assert_eq!(map.rotators.len(), 2);
    let mirror = &map.rotators[0];
    assert_eq!(mirror.origin, [224.0, -1664.0, 64.0]);
    assert_eq!(mirror.axis, [0.0, 0.0, 1.0]);
    assert_eq!(mirror.speed, 35.0);
    assert!(mirror.starts_on);
    assert!(map.surfaces.iter().any(|s| s.rotator == Some(0)));
    assert!(map.surfaces.iter().any(|s| s.rotator == Some(1)));
    let p = mirror.transform_point([10.0, 0.0, 0.0], 90.0 / 35.0);
    assert!((p[0] - 224.0).abs() < 0.001 && (p[1] + 1654.0).abs() < 0.001);
    assert_eq!(map.rotators[1].axis, [0.0, 0.0, -1.0]);
}

#[test]
fn refinery_grinder_pitch_rotators_match_engine_axis_sign() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let map = load_slv_map("Refinery", &data.join("Maps"), Some(data), |_| None).unwrap();
    assert_eq!(map.rotators.len(), 2);
    // spawnflags 9 (START_ON | pitch): AnglesToForwardRightUpVectors maps +pitch to +Y rotation
    // (forward (1,0,0) -> (cos a, 0, -sin a)).
    assert_eq!(map.rotators[0].axis, [0.0, 1.0, 0.0]);
    let p0 = map.rotators[0].rotate_vector([1.0, 0.0, 0.0], 90.0 / map.rotators[0].speed, false);
    assert!(p0[0].abs() < 0.001 && p0[1].abs() < 0.001 && (p0[2] + 1.0).abs() < 0.001);
    // spawnflags 11 (START_ON | REVERSE | pitch): -Y rotation.
    assert_eq!(map.rotators[1].axis, [0.0, -1.0, 0.0]);
    let p1 = map.rotators[1].rotate_vector([1.0, 0.0, 0.0], 90.0 / map.rotators[1].speed, false);
    assert!(p1[0].abs() < 0.001 && p1[1].abs() < 0.001 && (p1[2] - 1.0).abs() < 0.001);
}

#[test]
fn enter_and_refinery_spark_client_effects_parse_and_step() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);

    let enter = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let enter_sprays = enter.particle_sprays.borrow();
    let enter_sparks: Vec<_> = enter_sprays
        .iter()
        .filter(|s| s.config.mode != ParticleSprayMode::PolySegs)
        .collect();
    assert_eq!(enter_sparks.len(), 1);
    assert_eq!(enter_sparks[0].emitter_origin, [-397.0, -127.0, 96.0]);
    assert_eq!(enter_sparks[0].config.mode, ParticleSprayMode::Lines);
    assert_eq!(enter_sparks[0].config.total_particles, 30);
    assert_eq!(enter_sparks[0].config.blend_src, GL_SRC_ALPHA);
    assert_eq!(enter_sparks[0].config.blend_dst, GL_ONE_MINUS_SRC_ALPHA);
    drop(enter_sprays);
    enter.particle_sprays.borrow_mut()[0].step_with_time(0.1, 0.1, &mut enter.spray_rng.borrow_mut());
    assert!(!enter.particle_sprays.borrow()[0].particles.is_empty());

    let refinery = load_slv_map("Refinery", &data.join("Maps"), Some(data), |_| None).unwrap();
    let ref_sprays = refinery.particle_sprays.borrow();
    let ref_spark = ref_sprays
        .iter()
        .find(|s| s.emitter_origin == [478.0, 165.0, 444.0])
        .expect("Refinery should have SparksN* spray at [478, 165, 444]");
    assert_eq!(ref_spark.config.mode, ParticleSprayMode::Lines);
    assert_eq!(ref_spark.config.blend_src, GL_ONE);
    assert_eq!(ref_spark.config.blend_dst, GL_ONE);
    drop(ref_sprays);
    refinery.particle_sprays.borrow_mut()[0].step_with_time(0.1, 0.1, &mut refinery.spray_rng.borrow_mut());
    assert!(!refinery.particle_sprays.borrow()[0].particles.is_empty());
}

#[test]
fn enter_rotating_brush_collision_follows_visual_pose() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let rot = &map.rotators[0];
    let mut point = None;
    for x in (-48..=48).step_by(4) {
        for y in (-8..=8).step_by(2) {
            for z in (-52..=60).step_by(4) {
                let p = [x as f32, y as f32, z as f32];
                if map.collision.find_point_leaf(p, rot.first_node).ok()
                    .and_then(|leaf| map.collision.point_contents_in_leaf(leaf, p).ok())
                    .is_some_and(|c| c & CONTENTS_SOLID_MASK != 0) {
                    point = Some(p);
                    break;
                }
            }
            if point.is_some() { break; }
        }
        if point.is_some() { break; }
    }
    let local = point.expect("rotator has solid BSP");
    let time = 90.0 / rot.speed;
    let world = rot.transform_point(local, time);
    map.set_rotator_time(time);
    assert!(map.point_solid(world));
    assert!(map.box_solid([world[0], world[1], world[2] - 2.0], 0.1, 4.0));
    let round_trip = map.rotators[0].local_point(world, time);
    assert!((0..3).all(|i| (round_trip[i] - local[i]).abs() < 0.001));
}

#[test]
fn enter_mirror_surface_has_a_texture_fallback() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let (texture, _) = classify_material(b"MirrorN03", 0x800, Some(&scripts))
        .expect("portal mirror should have a visible fallback");
    assert_eq!(texture.to_ascii_lowercase(), b"t07/glas02e0");
    let source = crate::renderer::formats::resource::load_named_texture_source(
        &data.join("Textures"), &texture, 32 * 1024 * 1024, 8 * 1024 * 1024,
    );
    assert!(source.is_ok());
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    assert!(map.surfaces.iter().filter(|s| s.rotator == Some(0)).count() >= 18);
}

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
    map.spawn_player_corpse_with_state(air_pos, [0.0; 3], false, 0.0, 20.0, 2.0, 1, 0, false);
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
        let (tex, proc_name) = super::loader_materials::generic_spark_proc_spec(&tokens)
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
        let (_, proc_name) = super::loader_materials::generic_spark_proc_spec(tokens)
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
    assert!(map.particle_sprays.borrow().is_empty());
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
    assert!(map.surfaces.iter().any(|s| s.tint == [0.8, 0.9, 0.1, 1.0]
        && s.overlay.is_none()
        && s.extra_wall_layers.iter().filter(|l| l.tex_gen == TexGenMode::Environment
            && l.blend == crate::renderer::formats::resource::WallEffectBlend::Additive
            && !l.tc_mods.is_empty()).count() == 1),
        "LightingN11 must draw its modulated reflection exactly once");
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
    let parsed = super::loader_entities::parse_lifts(objects.as_bytes(), &submodels);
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

#[test]
fn part_break0_parses_polysegs_and_one_shot_budget() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() { return; }
    let scripts = EffectorScriptIndex::scan_directory(&data).unwrap();
    let tokens = scripts.get("partBreak0").expect("partBreak0 effector");
    let cfg = parse_particle_spray_config(tokens).expect("partBreak0 ParticleSpray config");
    assert_eq!(cfg.mode, ParticleSprayMode::PolySegs);
    assert_eq!(cfg.total_particles, 40);
    assert_eq!(cfg.emitter_life, Some(-1.0));
    assert!((cfg.segm_offs - 0.25).abs() < 1e-6);
    assert_eq!(cfg.segms_max, 4);

    let mut spray = ParticleSprayInstance::new([0.0; 3], 0.0, cfg);
    let mut rng = crate::engine::runtime::MsvcrtRandom::seeded(1);
    assert_eq!(spray.max_total_emits, Some(40));
    assert!(!spray.finished());
    for _ in 0..10 {
        spray.step_with_time(1.0 / 60.0, 0.0, &mut rng);
    }
    assert_eq!(spray.emitted_total, 40);
    for _ in 0..40 {
        spray.step_with_time(1.0 / 60.0, 0.0, &mut rng);
    }
    assert!(spray.finished());
}

#[test]
fn target_speaker_parses_and_steps_loops_and_periodic_sounds() {
    let entities = parse_entities(concat!(
        r#"{ "classname" "target_speaker" "origin" "0 0 0" "noise0" "ambient\torch1.wav" "spawnflags" "1" "volume" "256" }"#,
        "\n",
        r#"{ "classname" "target_speaker" "origin" "100 0 0" "noise0" "ambient/wind1.wav" "noise1" "ambient/wind3.wav" "tradius" "1.0" "randomwait" "0.0" "spawnflags" "4" }"#,
    ));
    let mut speakers = parse_target_speakers(&entities);
    assert_eq!(speakers.len(), 2);
    assert!((speakers[0].volume - 0.5).abs() < 1e-6);

    let mut saw_one_shot = false;
    let mut saw_loop = false;
    for _ in 0..10 {
        let (one_shots, loops) = step_target_speaker_list(&mut speakers, [0.0, 0.0, 0.0], 0.2);
        if !one_shots.is_empty() {
            saw_one_shot = true;
        }
        if loops.iter().any(|(p, g, _)| p == "ambient/torch1.wav" && (*g - 0.5).abs() < 1e-4) {
            saw_loop = true;
        }
    }
    assert!(saw_loop, "looping target_speaker should emit active loop");
    assert!(saw_one_shot, "periodic target_speaker should emit weighted one-shot");
    let (_, far_loops) = step_target_speaker_list(&mut speakers, [1050.0, 0.0, 0.0], 0.2);
    assert!(
        !far_loops.iter().any(|(p, _, _)| p == "ambient/torch1.wav"),
        "positional target_speaker must clip at g_flSound_nominal_clip_dist (1000.0)"
    );
    speakers[0].loop_active = false;
    let (_, toggled_loops) = step_target_speaker_list(&mut speakers, [0.0, 0.0, 0.0], 0.2);
    assert!(
        !toggled_loops.iter().any(|(p, _, _)| p == "ambient/torch1.wav"),
        "toggled-off looping target_speaker must stop emitting"
    );

    let wait_entities = parse_entities(
        r#"{ "classname" "target_speaker" "origin" "0 0 0" "noise0" "ambient/strange2.wav" "wait" "30" "randomwait" "3" "spawnflags" "0" "targetname" "Bell" }"#,
    );
    let wait_speakers = parse_target_speakers(&wait_entities);
    assert_eq!(wait_speakers.len(), 1);
    assert!((wait_speakers[0].tradius - 30.0).abs() < 1e-6);
    assert_eq!(wait_speakers[0].targetname.as_deref(), Some("bell"));
    assert!(!wait_speakers[0].loop_active);
}

#[test]
fn trigger_hurt_start_off_and_toggle_respects_spawnflags() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let submodels = vec![
        crate::renderer::formats::slv::Submodel {
            bounds_min: [-32.0, -32.0, -32.0],
            bounds_max: [32.0, 32.0, 32.0],
            origin: [0.0; 3],
            radius: 32.0,
            source_words: [0; 3],
        },
        crate::renderer::formats::slv::Submodel {
            bounds_min: [-16.0, -16.0, 0.0],
            bounds_max: [16.0, 16.0, 64.0],
            origin: [0.0; 3],
            radius: 16.0,
            source_words: [0; 3],
        },
    ];
    let entities = concat!(
        r#"{ "classname" "trigger_hurt" "model" "*1" "dmg" "25" "spawnflags" "3" "targetname" "hurt_toggle" }"#,
    );
    let (_, _, hurts) = parse_map_triggers(entities.as_bytes(), &submodels);
    map.hurts = hurts;
    assert_eq!(map.hurts.len(), 1);
    assert!(!map.hurts[0].active, "START_OFF (1) should disable trigger_hurt initially");
    assert!(map.check_hurt([0.0, 0.0, 8.0]).is_none());

    map.trigger_targets("hurt_toggle");
    assert_eq!(map.check_hurt([0.0, 0.0, 8.0]), Some((25, 0.1)));

    map.trigger_targets("hurt_toggle");
    assert!(map.check_hurt([0.0, 0.0, 8.0]).is_none(), "TOGGLE (2) should allow toggling off again");
}

#[test]
fn guards_healing_beams_preserve_negative_damage() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let map = load_slv_map("guards", &data.join("Maps"), Some(data), |_| None).unwrap();
    let healing: Vec<_> = map.hurts.iter().filter(|h| h.damage < 0).collect();
    assert_eq!(healing.len(), 4, "Guards.slv should load 4 stand-in healing beams near the flags");
    for h in healing {
        assert_eq!(h.damage, -2);
        assert_eq!(h.interval, 1.0);
        assert!(h.active);
    }
    assert_eq!(map.check_hurt([-2624.0, 256.0, 280.0]), Some((-2, 1.0)));
    assert_eq!(map.check_hurt([2624.0, -128.0, 280.0]), Some((-2, 1.0)));
}

#[test]
fn func_train_waits_and_teleports_on_path_corner_flags() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let submodels = vec![
        crate::renderer::formats::slv::Submodel {
            bounds_min: [-1000.0; 3],
            bounds_max: [1000.0; 3],
            origin: [0.0; 3],
            radius: 1000.0,
            source_words: [0; 3],
        },
        crate::renderer::formats::slv::Submodel {
            bounds_min: [-10.0, -10.0, -10.0],
            bounds_max: [10.0, 10.0, 10.0],
            origin: [0.0; 3],
            radius: 10.0,
            source_words: [0; 3],
        },
    ];
    let entities = concat!(
        r#"{ "classname" "func_train" "model" "*1" "target" "c1" "speed" "100" }"#, "\n",
        r#"{ "classname" "path_corner" "targetname" "c1" "origin" "0 0 0" "target" "c2" }"#, "\n",
        r#"{ "classname" "path_corner" "targetname" "c2" "origin" "100 0 0" "wait" "0.5" "target" "c3" }"#, "\n",
        r#"{ "classname" "path_corner" "targetname" "c3" "origin" "300 0 0" "spawnflags" "1" "target" "c1" }"#, "\n",
    );
    map.lifts = parse_lifts(entities.as_bytes(), &submodels).into_iter().map(|(_, l)| l).collect();
    assert_eq!(map.lifts.len(), 1);
    let mut feet = [0.0, 0.0, 500.0];
    let mut vel = [0.0; 3];
    map.step_lifts(&mut feet, &mut vel, 1.0);
    // Reached c2 (wait=0.5), should now be waiting at c2.
    assert!(map.lifts[0].waypoint_wait > 0.4, "train should pause at c2 wait=0.5");
    map.step_lifts(&mut feet, &mut vel, 0.6);
    // Wait expired -> advances past teleport c3 back to c1!
    assert_eq!(map.lifts[0].waypoint_wait, 0.0);
    assert_eq!(map.lifts[0].waypoint_idx, 2, "should teleport to c3");
    assert!((map.lifts[0].bounds_min[0] - 300.0).abs() < 1e-4, "train bounds_min should align to c3 origin");
    let enter_map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    assert_eq!(enter_map.ground_surface_material([137.0, 900.0, 31.0]), None);
    let mut down_vel = [0.0f32, 0.0, -300.0];
    project_ground_velocity(&mut down_vel, [0.0, 0.0, 1.0]);
    assert!(down_vel[2].abs() < 1e-4, "project_ground_velocity must not reflect downward velocity upward: {down_vel:?}");

    let mut seed = 0x1234_5678u32;
    let mut next_u32 = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seed
    };
    let mut feet = [-224.0f32, -384.0, 3.0];
    let mut vel = [0.0f32; 3];
    let mut grounded = false;
    let mut hold_left = 0u32;
    let mut wait_left = 5u32;
    let mut wish = [0.0f32, 0.0];
    for step in 0..3_000 {
        if step % 37 == 0 {
            let ang = ((next_u32() >> 16) as f32 / 65535.0) * std::f32::consts::TAU;
            wish = if (next_u32() & 3) == 0 { [0.0, 0.0] } else { [ang.cos(), ang.sin()] };
        }
        if hold_left > 0 {
            hold_left -= 1;
        } else if wait_left > 0 {
            wait_left -= 1;
            if wait_left == 0 {
                hold_left = 1 + (next_u32() % 12);
                wait_left = 20 + (next_u32() % 60);
            }
        }
        let jump = hold_left > 0;
        let dt = 0.004 + ((next_u32() >> 16) as f32 / 65535.0) * 0.025;
        let pre_vz = vel[2];
        enter_map.step_player(&mut feet, &mut vel, &mut grounded, wish, jump, false, 0.0, dt);
        assert!(
            jump || vel[2] <= pre_vz + 20.0 || vel[2] <= 5.0,
            "unexpected upward bounce without jump at step={step}: pre_vz={pre_vz} -> vz={} feet={feet:?}",
            vel[2]
        );
    }
}

#[test]
fn refinery_crane_moves_between_waypoints_and_door_frame_does_not_stick() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Refinery", &data.join("Maps"), Some(data), |_| None).unwrap();
    assert!(!map.lifts.is_empty());
    let mut feet = [342.0f32, -379.0, -1.0];
    let mut vel = [0.0f32; 3];
    let mut grounded = false;
    let (sy, cy) = 105.0f32.to_radians().sin_cos();
    for frame in 0..60 {
        let jump = frame == 3 || frame == 4;
        map.step_player(&mut feet, &mut vel, &mut grounded, [cy, sy], jump, false, 0.0, 1.0 / 60.0);
    }
    let mid = feet;
    for _ in 0..45 {
        map.step_player(&mut feet, &mut vel, &mut grounded, [-cy, -sy], false, false, 0.0, 1.0 / 60.0);
    }
    let moved_back = ((feet[0] - mid[0]).powi(2) + (feet[1] - mid[1]).powi(2)).sqrt();
    assert!(feet[2] < 5.0 && moved_back > 20.0, "jumping into Refinery door frame should not freeze in mid-air: mid={mid:?} feet={feet:?} moved_back={moved_back}");

    // Crane (func_train) should stay above z=24 and smoothly move back up after its 5s wait.
    let mut dummy_feet = [0.0f32; 3];
    let mut dummy_vel = [0.0f32; 3];
    let mut min_z = f32::INFINITY;
    for _ in 0..50 {
        map.step_lifts(&mut dummy_feet, &mut dummy_vel, 0.1);
        min_z = min_z.min(map.lifts[0].bounds_min[2] + map.lifts[0].direction[2] * map.lifts[0].offset);
    }
    assert!(min_z >= 30.0, "Refinery crane should not go through the floor: min_z={min_z}");
    // Wait 5s at bottom, then verify it moves back upward smoothly (not snapping).
    for _ in 0..55 {
        map.step_lifts(&mut dummy_feet, &mut dummy_vel, 0.1);
    }
    let z_after_wait = map.lifts[0].bounds_min[2] + map.lifts[0].direction[2] * map.lifts[0].offset;
    assert!(z_after_wait > 32.0 && z_after_wait < 120.0, "Refinery crane should move back up smoothly: z={z_after_wait}");
}

#[test]
fn area_portal_graph_toggles_connectivity_with_ref_counts() {
    let mut graph = AreaPortalGraph {
        num_areas: 3,
        connections: vec![0; 9],
        area_flood: vec![0; 3],
    };
    graph.rebuild_flood();
    assert!(!graph.areas_connected(0, 1));
    assert!(!graph.areas_connected(1, 2));
    graph.set_portal(0, 1, true);
    graph.set_portal(1, 2, true);
    assert!(graph.areas_connected(0, 2));
    graph.set_portal(0, 1, false);
    assert!(!graph.areas_connected(0, 1));
    assert!(graph.areas_connected(1, 2));
}

#[test]
fn third_person_camera_clamps_pitch_and_backs_off() {
    let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
    let maps_dir = data_dir.join("Maps");
    let Ok(map) = super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };
    let eye = [map.spawn_pos[0], map.spawn_pos[1], map.spawn_pos[2] + super::PLAYER_EYE_HEIGHT];
    let (cam, out_yaw, out_pitch) = map.calculate_third_person_camera(eye, map.spawn_yaw - 90.0, 80.0, 50.0, 0.0);
    assert!((out_yaw - (map.spawn_yaw - 90.0)).abs() < 1e-4);
    assert!(out_pitch.is_finite() && out_pitch.abs() <= 89.0);
    assert_ne!(cam, eye);
}

#[test]
fn dropped_weapon_slots_survive_frame_cleanup_and_cool_down_after_collection() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.join("Maps").is_dir() { return; }
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(&data), |_| None).unwrap();
    map.pickups.clear();
    map.entity_slots.time = 4.;
    map.drop_weapon_at(map.spawn_pos, 5, 10);
    let slot = map.pickups[0].entity_slot.unwrap();
    map.entity_slots.finish_frame(4., map.pickups.iter().filter_map(|p| p.entity_slot));
    map.entity_slots.time = 7.;
    let other = map.entity_slots.allocate(7.).unwrap();
    assert_ne!(other, slot);
    let origin = map.pickups[0].origin;
    assert_eq!(map.step_pickups(origin, 100, 0, 0.05).len(), 1);
    assert!(map.pickups.is_empty());
    assert_ne!(map.entity_slots.allocate(9.), Some(slot));
    assert_eq!(map.entity_slots.allocate(9.01), Some(slot));
}

#[test]
fn drop_weapon_at_spawns_one_shot_pickup_and_despawns_after_45s() {
    let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
    let maps_dir = data_dir.join("Maps");
    let Ok(mut map) = super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };
    let before = map.pickups.len();
    map.drop_weapon_at(map.spawn_pos, 0, 99);
    assert_eq!(map.pickups.len(), before);
    map.drop_weapon_at(map.spawn_pos, 2, 10);
    assert_eq!(map.pickups.len(), before + 1);
    assert!(matches!(map.pickups.last().unwrap().kind, super::PickupKind::Weapon { weapon_idx: 2, ammo_amount: 10 }));
    assert!(map.step_pickups([0.0; 3], 100, 0, 45.0).is_empty());
    assert_eq!(map.pickups.len(), before);
}

#[test]
fn load_local_player_model_resolves_model_and_team_skin() {
    let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
    let maps_dir = data_dir.join("Maps");
    let Ok(mut map) = super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };
    let mut uploaded = Vec::new();
    assert!(map.load_local_player_model(&data_dir, b"lr300", true, Some(b"1"), |tex| {
        uploaded.push(String::from_utf8_lossy(tex).into_owned());
        Some(42)
    }));
    let model = map.local_player_model.as_ref().expect("local player model loaded");
    assert_eq!(model.model.texture_id, 42);
    assert!(uploaded.iter().any(|t| t.to_ascii_lowercase().contains("blue")), "expected blue team skin, got {uploaded:?}");
    assert!(super::is_robotic_player_model(b"lr300"));
    assert!(!super::is_robotic_player_model(b"baster"));
}

#[test]
fn spawn_player_gibs_creates_type6_gib_fragments() {
    let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
    let maps_dir = data_dir.join("Maps");
    let Ok(map) = super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };
    assert_eq!(map.gib_models.len(), 8, "shipped human gibs table should load 8 models");
    assert_eq!(map.robot_gib_models.len(), 8, "shipped lr300 gibs table should load 8 models");
    assert_eq!(map.impact_anims.mark_blood.len(), 4, "BloodMark0..3 should load");
    assert_eq!(map.impact_anims.mark_oil.len(), 4, "OilMark0..3 should load");
    assert_ne!(map.impact_anims.mark_blood_flow, 0, "markBloodFlow0 should load");
    assert!(map.impact_anims.blood_trail.iter().all(Option::is_some), "BloodTrail0..1 should load");
    assert_eq!(map.impact_anims.blood.len(), 5);
    assert_eq!(map.impact_anims.oil.len(), 5);
    for kind in [WorldEffectKind::BloodTrail, WorldEffectKind::OilTrail] {
        map.spawn_world_effect(kind, map.spawn_pos, None, 2.0);
    }
    map.advance_world_effects(3.5);
    {
        let effects = map.world_effects.borrow();
        assert!(matches!(&effects[..], [
            MovingWorldEffect::BloodTrail(BloodTrail { oil: false, .. }),
            MovingWorldEffect::BloodTrail(BloodTrail { oil: true, .. }),
        ]));
    }
    map.advance_world_effects(4.0);
    assert!(map.world_effects.borrow().is_empty());
    assert!(map.debris_fragments.borrow().is_empty());
    map.spawn_player_gibs(map.spawn_pos);
    {
        let frags = map.debris_fragments.borrow();
        assert_eq!(frags.len(), 8);
        assert!(frags.iter().all(|f| matches!(f.kind, super::DebrisKind::Gib(i) if i < map.gib_models.len())));
    }
    map.debris_fragments.borrow_mut().clear();
    map.spawn_player_gibs_ex(map.spawn_pos, true);
    {
        let frags = map.debris_fragments.borrow();
        assert_eq!(frags.len(), 8);
        assert!(frags.iter().all(|f| matches!(f.kind, super::DebrisKind::RobotGib(i) if i < map.robot_gib_models.len())));
    }
}

#[test]
fn bot_gibbing_matches_og_threshold_and_corpse_explode() {
    let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
    let maps_dir = data_dir.join("Maps");
    let Ok(mut map) = super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };
    let bot_pos = [map.spawn_pos[0], map.spawn_pos[1] + 128.0, map.spawn_pos[2]];
    let eye_pos = [map.spawn_pos[0], map.spawn_pos[1], map.spawn_pos[2] + 32.0];
    let mk_bot = |health| BotActor {
        roster: crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=baster s=5").unwrap(),
        logic: Vec::new(),
        ideal_profile: Default::default(),
        feet: bot_pos,
        yaw: 0.0,
        health,
        armor: 0,
        owned_weapons: [true; 9],
        ammo: [999; 9],
        frags: 0,
        deaths: 0,
        respawn_timer: 0.0,
        velocity: [0.0; 3],
        on_ground: true,
        partial_ground: false,
        knockback_time: 0.,
        landing_time: 0.,
        fire_cooldown: 0.0,
        fire_burst_elapsed: 0.0,
        fire_pause_remaining: 0.0,
        fire_animation_remaining: 0.0,
        aiming: false,
        aim_pitch: 0.0,
        switch_animation_remaining: 0.0,
        reload_sound_timer: None,
        hyperblaster_stop_timer: None,
        active_weapon: 2,
        crouching: false,
        pain_animation_remaining: 0.0,
        anim: PlayerAnimState::default(),
        death_variant: 0,
        death_raw_health: 0,
        pending_voice: None,
        gibbed_now: false,
        gibbed: false,
        drop_weapon_pending: false,
        water_level: 0,
        air_timer: 20.0,
        drown_tick_timer: 0.0,
        underwater_sound_timer: 0.0,
        step_sound_cooldown: 0.0,
        bob_cycle: 0.0,
        pain_voice_cooldown: 0.0,
        patrol_index: 0,
        stuck_time: 0.0,
        patrol_target: None,
        patrol_previous: None,
        strafe_side: false,
        deviation: Default::default(),
        teleport_cooldown: 0.0,
        jumppad_cooldown: 0.0,
        hurt_cooldown: 0.0,
        respawn_button_state: 0,
        hit_location_damage: [0; 4],
        hit_location_bleed: [0; 4],
        bleed_drop_timer: 0.0,
        bleed_accum: 0.0,
        body_group_damage: [0.0; 8],
        body_group_levels: [0; 8],
        patrol_turn: 0,
        dom_recent_points: [None; 3],
        dom_recent_cursor: 0,
        dom_active_point: None,
        dom_last_failed_point: None,
        last_enemy_pos: None,
        last_enemy_lost_time: 0.0,
        ctf_defend_returning: false,
        ctf_defend_timer: 0.0,
        ctf_carrier_defend_target: None,
        item_states: std::collections::HashMap::new(),
        visible_wp_cache: crate::engine::bot_logic::VisibleWaypointsCache::default(),
        active_pickup_target: None,
        find_item_think_timer: 0.0,
        active_nav_path: Vec::new(),
        nav_path_cursor: 0,
        nav_path_target: None,
        walk_recent_clusters: Vec::new(),
        walk_timeout: 0.0,
        combat_target: None,
        combat_target_elapsed: 2.0,
        fighting_pros_target: None,
        ai: Default::default(),
        boomer_timer: 0.0,
        protector_timer: 0.0,
        protector_regen_timer: 0.0,
        fatality_timer: 0.0,
        medipacks: 0,
    };

    // 1. PlayerDie (0x10116d40): flGib_health = -50.0.
    //    100 - 149 = -49 -> dead non-gibbed (cDeadflag == 1).
    let mut b1 = mk_bot(100);
    b1.apply_raw_health_damage(149);
    assert_eq!(b1.health, 0);
    assert!(!b1.gibbed);
    assert!(!b1.take_gibbed());
    assert_eq!(b1.take_voice(), Some(BotVoice::Death));

    // Any positive damage on a dead non-gibbed corpse triggers CommitPlayerEntityRespawnState (PlayerExplode).
    b1.apply_raw_health_damage(1);
    assert!(b1.gibbed);
    assert!(b1.take_gibbed());
    assert_eq!(b1.take_voice(), None, "corpse gib must not queue a second death voice");

    // 100 - 150 = -50 -> instant gib on death.
    let mut b2 = mk_bot(100);
    b2.apply_raw_health_damage(150);
    assert_eq!(b2.health, 0);
    assert!(b2.gibbed);
    assert!(b2.take_gibbed());

    // 2. Shotgun burst (16 x 15 dmg) kills and gibs a 100 HP bot on the next pellet; remaining pellets pass through.
    map.bots = vec![mk_bot(100)];
    let mut hits = 0;
    for _ in 0..16 {
        if map.damage_bot_ray_tactical(eye_pos, [0.0, 1.0, 0.0], 512.0, 15, 8, None).is_some() {
            hits += 1;
        }
    }
    assert_eq!(hits, 8, "7 pellets kill (100 -> -5), 8th pellet gibs corpse, 9..16 pass through");
    assert_eq!(map.bots[0].health, 0);
    assert_eq!(map.bots[0].deaths, 1, "gibbing the corpse must not double-count deaths");
    assert!(map.bots[0].gibbed);
    assert!(map.bots[0].take_gibbed());

    // 3. Splash damage uses -50 threshold (not amount >= 50) and gibs corpses on follow-up splash.
    map.bots = vec![mk_bot(100)];
    let rules = super::WeaponRulesOverrides::default();
    map.damage_bots_splash_with_rules(bot_pos, 200.0, 102, None, &rules);
    assert_eq!(map.bots[0].health, 0);
    assert!(!map.bots[0].gibbed, "splash leaving raw health > -50 should not instant-gib");
    map.damage_bots_splash_with_rules(bot_pos, 200.0, 20, None, &rules);
    assert!(map.bots[0].gibbed, "follow-up splash must gib non-gibbed corpse");
    assert_eq!(map.bots[0].deaths, 1);

    // 4. Telefrag gibs dead non-gibbed corpses without double-counting kills/deaths.
    map.bots = vec![BotActor { health: 0, gibbed: false, deaths: 1, ..mk_bot(0) }];
    let killed = map.telefrag_bots_at(bot_pos);
    assert!(killed.is_empty());
    assert!(map.bots[0].gibbed);
    assert!(map.bots[0].take_gibbed());
    assert_eq!(map.bots[0].deaths, 1);

    // 5. CopyPlayerToBodyQue (0x101175c0): corpse health = raw_health + 60, gibs at <= 0.
    map.player_corpses.clear();
    map.player_corpse_cursor = 0;
    map.spawn_player_corpse_with_health(bot_pos, 0.0, 10.0, 2.0, -25, true);
    assert_eq!(map.player_corpses[0].health, 35);
    assert!(map.damage_player_corpses_ray(eye_pos, [0.0, 1.0, 0.0], 512.0, 20).is_some());
    assert_eq!(map.player_corpses[0].health, 15);
    assert!(map.take_gibbed_corpses().is_empty());
    assert_eq!(map.damage_player_corpses_ray(eye_pos, [0.0, 1.0, 0.0], 512.0, 15).map(|(_, r)| r), Some(true));
    assert_eq!(map.take_gibbed_corpses(), vec![(bot_pos, true)]);
    assert!(map.player_corpses.is_empty());

    // Splash and telefrag also gib bodyque corpses.
    map.spawn_player_corpse_with_health(bot_pos, 0.0, 10.0, 2.0, 0, false);
    assert_eq!(map.player_corpses[0].health, 60);
    map.damage_player_corpses_splash(bot_pos, 200.0, 80);
    assert_eq!(map.take_gibbed_corpses(), vec![(bot_pos, false)]);
    map.spawn_player_corpse_with_health(bot_pos, 0.0, 10.0, 2.0, 0, false);
    map.telefrag_player_corpses_at(bot_pos);
    assert_eq!(map.take_gibbed_corpses(), vec![(bot_pos, false)]);

    // 6. Closest-hit priority & ServerFireHitscanAndSpawnImpact (0x1011b060) pPlayer_state != NULL blood gate:
    //    bodyque corpse in front of an alive bot absorbs the hit and emits no blood/oil until gibbed.
    let behind_pos = [bot_pos[0], bot_pos[1] + 96.0, bot_pos[2]];
    map.bots = vec![BotActor { feet: behind_pos, health: 100, ..mk_bot(0) }];
    map.player_corpses.clear();
    map.player_corpse_cursor = 0;
    map.spawn_player_corpse_with_health(bot_pos, 0.0, 10.0, 2.0, -30, false);
    assert_eq!(map.player_corpses[0].health, 30);
    let (_, blood, oil) = map.damage_bot_or_corpse_ray_tactical(eye_pos, [0.0, 1.0, 0.0], 512.0, 12, 0, None).unwrap();
    assert!(!blood && !oil, "non-gibbing hit on bodyque corpse must not emit blood/oil");
    assert_eq!(map.bots[0].health, 100, "bot behind bodyque corpse must not be hit");
    assert_eq!(map.player_corpses[0].health, 18);
    let (_, blood, oil) = map.damage_bot_or_corpse_ray_tactical(eye_pos, [0.0, 1.0, 0.0], 512.0, 18, 0, None).unwrap();
    assert!(blood && !oil, "gibbing hit on human bodyque corpse emits blood");
    assert_eq!(map.take_gibbed_corpses(), vec![(bot_pos, false)]);
}

#[test]
fn camera_pitch_matches_original_forward_and_frustum() {
    // enter-sp-2bots, first presented DLL frame and frame 50.
    for (yaw, pitch, expected) in [
        (175.1001, -5.322918, [-0.08504689, -0.99204886, 0.09276886]),
        (10.691, 14.187272, [-0.17984957, 0.95267206, -0.24509203]),
    ] {
        let (forward, right, up) = camera_axes(yaw, pitch);
        for i in 0..3 {
            assert!((forward[i] - expected[i]).abs() < 0.0001);
            assert!((cross3(right, forward)[i] - up[i]).abs() < 0.0001);
        }
        let planes = frustum_planes_world([0.0; 3], yaw, pitch, 0.0, 15.0, 1.0);
        assert!(!aabb_outside_frustum(&planes, expected, expected));
        let opposite = [expected[0], expected[1], -expected[2]];
        assert!(aabb_outside_frustum(&planes, opposite, opposite));
    }
}

#[test]
fn frustum_aabb_culling_rejects_behind_and_outside_bounds() {
    let planes = frustum_planes_world([0.0, 0.0, 0.0], 0.0, 0.0, 0.0, 90.0, 1.0);
    // Directly in front (+Y) should be visible
    assert!(!aabb_outside_frustum(&planes, [-10.0, 50.0, -10.0], [10.0, 70.0, 10.0]));
    // Completely behind (-Y) should be culled
    assert!(aabb_outside_frustum(&planes, [-10.0, -70.0, -10.0], [10.0, -50.0, 10.0]));
    // Far to the right (+X) outside 45-deg half-FOV should be culled
    assert!(aabb_outside_frustum(&planes, [100.0, 10.0, -5.0], [120.0, 20.0, 5.0]));

    // Just above the top edge (z=102..106 at y=100, 90-deg vFOV) is culled without bob,
    // but kept visible when view bob pitches up by 5 degrees or lifts the camera by 6 units.
    let top_edge_min = [-5.0, 99.0, 102.0];
    let top_edge_max = [5.0, 101.0, 106.0];
    assert!(aabb_outside_frustum(&planes, top_edge_min, top_edge_max));
    let pitched_planes = frustum_planes_world([0.0, 0.0, 0.0], 0.0, -5.0, 0.0, 90.0, 1.0);
    assert!(!aabb_outside_frustum(&pitched_planes, top_edge_min, top_edge_max));
    let bobbed_planes = frustum_planes_world([0.0, 0.0, 6.0], 0.0, 0.0, 0.0, 90.0, 1.0);
    assert!(!aabb_outside_frustum(&bobbed_planes, top_edge_min, top_edge_max));

    // With +90 deg roll on a 16:9 frustum (tan_v = 1.0, tan_h = 1.777), eye +Y (top) points
    // toward world +X and eye -X (left) points toward world +Z.
    let unrolled_wide = frustum_planes_world([0.0, 0.0, 0.0], 0.0, 0.0, 0.0, 90.0, 16.0 / 9.0);
    let rolled_wide = frustum_planes_world([0.0, 0.0, 0.0], 0.0, 0.0, 90.0, 90.0, 16.0 / 9.0);
    let high_z = [-5.0, 99.0, 150.0];
    let high_z_max = [5.0, 101.0, 155.0];
    assert!(aabb_outside_frustum(&unrolled_wide, high_z, high_z_max));
    assert!(!aabb_outside_frustum(&rolled_wide, high_z, high_z_max));
    let far_x = [150.0, 99.0, -5.0];
    let far_x_max = [155.0, 101.0, 5.0];
    assert!(!aabb_outside_frustum(&unrolled_wide, far_x, far_x_max));
    assert!(aabb_outside_frustum(&rolled_wide, far_x, far_x_max));
}

#[test]
fn parse_portal_cameras_resolves_target_portal_and_rotation() {
    let ents = parse_entities(
        r#"
        {
            "classname" "target_portal"
            "targetname" "cam_dest"
            "origin" "100 200 300"
            "angles" "10 90 0"
        }
        {
            "classname" "func_portal"
            "model" "*1"
            "target" "cam_dest"
            "rotate" "25"
        }
        "#,
    );
    let submodels = vec![
        crate::renderer::formats::slv::Submodel { bounds_min: [0.0; 3], bounds_max: [0.0; 3], origin: [0.0; 3], radius: 0.0, source_words: [0; 3] },
        crate::renderer::formats::slv::Submodel { bounds_min: [0.0; 3], bounds_max: [10.0; 3], origin: [0.0; 3], radius: 10.0, source_words: [0, 0, 1] },
    ];
    let cams = parse_portal_cameras(&ents, &submodels);
    assert_eq!(cams.len(), 1);
    assert_eq!(cams[0].0, 1);
    assert_eq!(cams[0].1.target_origin, [100.0, 200.0, 300.0]);
    assert_eq!(cams[0].1.target_angles, [10.0, 90.0, 0.0]);
    assert_eq!(cams[0].1.rotate_speed, 25.0);
}

#[test]
fn damage_bots_splash_tracks_bot_vs_bot_kills_and_self_suicide() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let entries = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Gregor m=ron").unwrap(),
    ];
    map.spawn_bot_previews(data, &entries, false, |_| None);
    let spawn = map.bots[0].feet;
    map.bots[0].health = 50;
    map.bots[0].armor = 0;
    map.bots[1].feet = [spawn[0] + 20.0, spawn[1], spawn[2]];
    map.bots[1].health = 40;
    map.bots[1].armor = 0;

    let kills = map.damage_bots_splash_with_rules(
        [spawn[0] + 10.0, spawn[1], spawn[2] + 24.0],
        120.0,
        150,
        Some(0),
        &WeaponRulesOverrides::default(),
    );
    assert_eq!(kills, vec![(0, 0), (0, 1)]);
    assert_eq!(map.bots[0].health, 0);
    assert_eq!(map.bots[1].health, 0);
    // Bot 0 suicided (-1) and killed bot 1 (+1) -> net 0 frags, 1 death each.
    assert_eq!(map.bots[0].frags, 0);
    assert_eq!(map.bots[0].deaths, 1);
    assert_eq!(map.bots[1].deaths, 1);
}

#[test]
fn target_bot_under_crosshair_and_telefrag_work_as_expected() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let entries = [crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=lr300").unwrap()];
    map.spawn_bot_previews(data, &entries, false, |_| None);
    let bpos = map.bots[0].feet;
    assert_eq!(
        map.target_bot_under_crosshair([bpos[0] - 80.0, bpos[1], bpos[2] + 32.0], [1.0, 0.0, 0.0], 512.0),
        Some(0),
    );
    assert_eq!(map.telefrag_bots_at(bpos), vec![0]);
    assert_eq!(map.bots[0].health, 0);
    assert_eq!(map.bots[0].deaths, 1);
}

#[test]
fn armor_pickups_cap_at_200_even_from_197() {
    let (_, combat) = pickup_spec_for_classname("item_armor_combat").unwrap();
    let (_, jacket) = pickup_spec_for_classname("item_armor_jacket").unwrap();
    assert_eq!(combat, PickupKind::Armor { amount: 50, max_armor: 200 });
    assert_eq!(jacket, PickupKind::Armor { amount: 25, max_armor: 200 });
}

#[test]
fn pickup_respawn_delays_and_ammo_values_match_original() {
    assert_eq!(PickupKind::Armor { amount: 50, max_armor: 200 }.respawn_delay(), 20.0);
    assert_eq!(PickupKind::Health { amount: 25, overheal: false }.respawn_delay(), 30.0);
    assert_eq!(PickupKind::Health { amount: 100, overheal: true }.respawn_delay(), 120.0);
    assert_eq!(PickupKind::Weapon { weapon_idx: 5, ammo_amount: 5 }.respawn_delay(), 10.0);
    assert_eq!(PickupKind::Weapon { weapon_idx: 8, ammo_amount: 100 }.respawn_delay(), 90.0);
    assert_eq!(PickupKind::Powerup(PowerupKind::Fatality).respawn_delay(), 120.0);
    assert_eq!(pickup_spec_for_classname("weapon_supersonic").unwrap().1, PickupKind::Weapon { weapon_idx: 8, ammo_amount: 100 });
    assert_eq!(pickup_spec_for_classname("ammo_bullets").unwrap().1, PickupKind::Ammo { weapon_idx: 1, amount: 50 });
    assert_eq!(pickup_spec_for_classname("ammo_rockets").unwrap().1, PickupKind::Ammo { weapon_idx: 5, amount: 5 });
    assert_eq!(pickup_spec_for_classname("item_health_small").unwrap().1, PickupKind::Health { amount: 10, overheal: false });
    assert_eq!(pickup_spec_for_classname("item_health").unwrap().1, PickupKind::Health { amount: 25, overheal: false });
    assert_eq!(pickup_spec_for_classname("item_health_large").unwrap().1, PickupKind::Health { amount: 50, overheal: false });
    assert_eq!(pickup_spec_for_classname("item_health_mega").unwrap().1, PickupKind::Health { amount: 100, overheal: true });
    assert_eq!(pickup_spec_for_classname("item_health_small").unwrap().1.simple_icon_name(), "si_health_t");
    assert_eq!(pickup_spec_for_classname("item_health").unwrap().1.simple_icon_name(), "si_health_s");
    assert_eq!(pickup_spec_for_classname("item_health_large").unwrap().1.simple_icon_name(), "si_health_l");
    assert_eq!(pickup_spec_for_classname("item_health_mega").unwrap().1.simple_icon_name(), "si_health_h");
    assert_eq!(pickup_spec_for_classname("item_armor_combat").unwrap().1.simple_icon_name(), "si_armor_1");
    assert_eq!(pickup_spec_for_classname("item_armor_body").unwrap().1.simple_icon_name(), "si_armor_2");
    assert_eq!(pickup_spec_for_classname("weapon_supersonic").unwrap().1.simple_icon_name(), "si_sonic");
    assert_eq!(pickup_spec_for_classname("weapon_pistol").unwrap().1.simple_icon_z_offset(), 0.0);
    assert_eq!(pickup_spec_for_classname("ammo_bullets").unwrap().1.simple_icon_z_offset(), 27.0);
    assert_eq!(pickup_spec_for_classname("item_armor_body").unwrap().1.simple_icon_z_offset(), 38.0);
    assert_eq!(pickup_spec_for_classname("item_health_small").unwrap().1.simple_icon_z_offset(), 20.0);
}

#[test]
fn trial_installation_fatality_pickup_overlaps_player_via_item_aabb() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return; };
    let data = Path::new(&data);
    let mut map = load_slv_map("trial", &data.join("Maps"), Some(data), |_| Some(1))
        .expect("load trial.slv");
    let idx = map
        .pickups
        .iter()
        .position(|p| {
            p.kind == PickupKind::Powerup(PowerupKind::Fatality)
                && (p.origin[0] - 1248.0).abs() < 4.0
                && (p.origin[1] - 592.0).abs() < 4.0
        })
        .expect("trial.slv should contain item_fatality near (1248, 592, -224)");
    let item = &map.pickups[idx];
    eprintln!(
        "trial item_fatality: origin={:?} mins={:?} maxs={:?} abs_max_z={}",
        item.origin,
        item.mins,
        item.maxs,
        item.origin[2] + item.maxs[2]
    );
    assert!(
        item.origin[2] + item.maxs[2] >= -193.0,
        "item_fatality AABB should reach player feet at z=-193"
    );
    let collected = map.step_pickups([1254.0, 602.0, -193.0], 100, 0, 0.016);
    assert_eq!(collected, vec![PickupKind::Powerup(PowerupKind::Fatality)]);
}

#[test]
fn bot_animation_slots_use_weapon_specific_standing_and_running_actions() {
    let make_action = |name: &[u8]| crate::renderer::formats::sma::Action {
        name: name.to_vec(),
        frame_time: Some(0.1),
        track_count: 1,
        tracks: vec![crate::renderer::formats::sma::BoneTrack {
            bone_name: b"Legs".to_vec(),
            keys: vec![crate::renderer::formats::sma::KeyFrame {
                frame: 5, flags: 0, rotation: [0.0; 3], translation: [0.0; 3],
            }],
        }],
    };
    let actions = vec![
        make_action(b"staying_legs"),
        make_action(b"running_legs"),
        make_action(b"staying_pistol"),
        make_action(b"running_pistol2"),
        make_action(b"staying_shotgun2"),
        make_action(b"running_shotgun2"),
    ];
    let stay = bot_animation_slots(&actions, [0.0, 0.0, 0.0], 0.25, None, 2, 0.0).unwrap();
    assert!(actions[stay[1].action_index].name.eq_ignore_ascii_case(b"staying_shotgun2"));
    let run = bot_animation_slots(&actions, [200.0, 0.0, 0.0], 0.25, None, 2, 0.0).unwrap();
    assert!(actions[run[1].action_index].name.eq_ignore_ascii_case(b"running_shotgun2"));
}

#[test]
fn lava_wall_preview_parses_green_sludge_tint() {
    let tokens: Vec<String> = [
        "shinemap", "(", "nolightmap", ")", "params", "(", "sort", "=", "water",
        "cull", "=", "twosided", ")", "layer", "0", "(", "map", "=", "liquids/lava01",
        "procedure", "=", "lava01", "blend", "src_alpha one_minus_src_alpha",
        "rgbgen", "fixed", "(", "0.01", "1", "0.01", "1", ")",
        "texcoordmod", "(", "turbulence", "(", "const", "=", "0", "scale", "=", "0.2",
        "start", "=", "0", "freq", "=", "0.02", ")", "stretch", "(", "form", "=", "1",
        "const", "=", "1", "scale", "=", "0.1", "start", "=", "64", "freq", "=", "0.05", ")", ")", ")",
    ].into_iter().map(str::to_string).collect();
    let (tex, tint) = crate::renderer::formats::resource::lava_wall_preview(&tokens).unwrap();
    assert_eq!(tex, b"liquids/lava01");
    assert_eq!(tint, [0.01, 1.0, 0.01, 1.0]);
}

#[test]
fn pool_n01_water_proc_spec_skips_lightmap_layer() {
    let tokens: Vec<String> = [
        "layer", "0", "(", "map", "=", "$lightmap", ")",
        "layer", "1", "(", "map", "=", "t98/flor05a3",
        "procedure", "=", "proforpool01", "blend", "dst_color zero", ")",
    ].into_iter().map(str::to_string).collect();
    assert_eq!(
        water_proc_spec(&tokens),
        Some((b"t98/flor05a3".to_vec(), "water::proforpool01"))
    );
}

#[test]
fn fontain_blue_90_rotates_var_start_pos_and_spawns_plane_collide_sparks() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let tokens = scripts.get("FontainBlue90").expect("shipped FontainBlue90");
    let cfg = parse_particle_spray_config(tokens).expect("FontainBlue90 ParticleSpray");
    assert_eq!(cfg.mode, ParticleSprayMode::Lines);
    let collide = cfg.collide_plane.as_ref().expect("Collide Plane");
    assert_eq!(collide.plane_offset, [0.0, 0.0, -64.0]);
    assert_eq!(collide.num_sparks, 2);
    assert_eq!(collide.sparks.mode, ParticleSprayMode::Polygons);

    let mut inst = ParticleSprayInstance::new([-188.0, 538.0, -284.0], 270.0, cfg);
    let mut rng = crate::engine::runtime::MsvcrtRandom::seeded(1);
    inst.step_with_time(1.0 / 60.0, 0.0, &mut rng);
    // With angle=270, VarStartPos (0, 12, 0.5) spreads across X rather than staying at x=0.
    assert!(inst.particles.iter().any(|p| !p.is_spark && p.origin[0].abs() > 0.1));
    // Step ~1s so droplets fall 64 units to the pool plane and spawn bouncing sparks.
    for _ in 0..40 {
        inst.step_with_time(1.0 / 60.0, 0.0, &mut rng);
    }
    assert!(inst.particles.iter().any(|p| p.is_spark && p.velocity[2] > 0.0));
}

#[test]
fn enter_walk_down_ramp_from_392_neg360_51_does_not_stick_at_high_fps() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
    for dt in [1.0 / 60.0f32, 1.0 / 144.0, 1.0 / 240.0] {
        let mut feet = [392.0, -360.0, 51.0];
        let mut vel = [0.0f32; 3];
        let mut on_ground = false;
        for _ in 0..30 {
            map.step_player(&mut feet, &mut vel, &mut on_ground, [0.0, 0.0], false, false, 0.0, 1.0 / 60.0);
        }
        for _ in 0..(1.0 / dt) as usize {
            map.step_player(&mut feet, &mut vel, &mut on_ground, [1.0, 0.0], false, false, 0.0, dt);
        }
        assert!(feet[0] > 600.0 && feet[2] < -40.0, "got stuck at dt={dt}: feet={feet:?} vel={vel:?}");
    }
}

#[test]
fn corpse_flow_growth_steps_one_unit_per_frame() {
    let mut flow = PoolGrowth {
        normal: [0.0, 0.0, 1.0],
        angle: 0.0,
        radius: PoolGrowth::INITIAL_RADIUS,
        last_time: None,
    };
    assert_eq!(flow.step(0.05), 5.0);
    // Repeated evaluation in the same frame (e.g. mirror pass) does not double-step.
    assert_eq!(flow.step(0.05), 5.0);
    assert_eq!(flow.step(0.10), 6.0);
}

#[test]
fn corpse_flow_expands_once_on_landing_and_bakes_in_place() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |name| {
        Some(if name.eq_ignore_ascii_case(b"blood/blood_7oil") { 2 } else { 1 })
    }).unwrap();
    for (oil, texture) in [(false, 1), (true, 2)] {
        // Drop onto the solid ramp; the spawn platform is a cutout grate.
        let feet = [430.0, -360.0, 60.0];
        map.push_bodyque_corpse(feet, [0.; 3], false, 0., 0., 0., 0, -1, oil, Some(0), [0; 8]);
        map.emit_corpse_flows(true);
        assert!(map.surface_marks.borrow().is_empty());
        for _ in 0..60 {
            map.step_player_corpses(1.0 / 60.0);
            map.emit_corpse_flows(true);
        }
        let mut marks = map.surface_marks.borrow_mut();
        assert_eq!(marks.len(), 1, "{:?}", map.player_corpses);
        let mut mark = marks.pop().unwrap();
        assert_eq!(mark.tex_id, texture);
        let extent = |m: &SurfaceMark| m.polygons.iter().flat_map(|p| &p.verts)
            .map(|(p, _)| (p[0] - m.origin[0]).hypot(p[1] - m.origin[1])).fold(0.0, f32::max);
        let start = extent(&mark);
        map.update_pool_geometry(&mut mark, 0.4);
        let mid = extent(&mark);
        assert!(start > 0.0 && mid > start && mark.flow.is_some(), "{start} -> {mid} at {:?}", mark.origin);
        map.update_pool_geometry(&mut mark, 1.6);
        assert!(extent(&mark) > mid && mark.flow.is_none());
    }
}

#[test]
fn blood_decal_on_enter_slope_clips_to_sloped_triangle() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
    map.impact_anims.mark_blood = vec![1];
    map.splatter_blood_nearby([430.0, -360.0, 10.0], [0.0, 0.0, -1.0], false);
    let marks = map.surface_marks.borrow();
    assert!(!marks.is_empty(), "expected blood mark on slope");
    let mark = marks.last().unwrap();
    assert!(!mark.polygons.is_empty(), "expected clipped polygon");
    let mut min_z = f32::INFINITY;
    let mut max_z = f32::NEG_INFINITY;
    for poly in &mark.polygons {
        for &(p, _) in &poly.verts {
            min_z = min_z.min(p[2]);
            max_z = max_z.max(p[2]);
        }
    }
    assert!(max_z - min_z > 2.0, "blood mark on slope should tilt along Z, got z range {min_z}..{max_z}");
}

#[test]
fn decal_and_hyperblaster_effectors_parse_from_shipped_data() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() { return; }
    let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(&data).unwrap();
    let orient_table = vec![OrientBasis::default()];
    for name in [
        "S/bullet_mrk",
        "S/burn_med_mrk",
        "HB_Mark",
        "HBFly",
        "HBfly_trail",
        "waterBubble0",
        "HBExpWave",
        "PlSprFriend",
    ] {
        let tokens = scripts.get(name).unwrap_or_else(|| panic!("missing effector '{name}'"));
        let spec = crate::renderer::formats::resource::parse_effector_sprite_spec(tokens, &orient_table)
            .unwrap_or_else(|| panic!("failed to parse effector '{name}'"));
        assert!(!spec.frames.is_empty(), "effector '{name}' has no texture frames");
    }
    let tex_dir = data.join("Textures");
    let loaded = crate::renderer::formats::resource::load_named_texture_source(&tex_dir, b"gfx/pulser_ribbon", 32 * 1024 * 1024, 8 * 1024 * 1024);
    eprintln!("gfx/pulser_ribbon: {:?}", loaded.as_ref().map(|t| (t.width, t.height, t.pixels.len())));
    for name in ["polyBeamBlaster0", "polyBeamMgun0", "polyBeamSonic0", "PulserRibbon"] {
        let spec = scripts.get(name).and_then(|t| crate::renderer::formats::resource::parse_poly_blend_spec(t, &orient_table));
        eprintln!("beam '{name}': {spec:?}");
    }
}

#[test]
fn elektra_pulser_ribbon_spawns_and_loads_texture() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(&data), |name| {
        if name.eq_ignore_ascii_case(b"gfx/pulser_ribbon") { Some(42) } else { Some(1) }
    }).unwrap();
    eprintln!("pulser_ribbon loaded: {:?}", map.impact_anims.pulser_ribbon.as_ref().map(|(s, f)| (s.width, s.height, s.blend_src, s.blend_dst, f.clone())));
    let test_basis = CameraBasis {
        eye: [0.0, 0.0, 48.0],
        fwd: [0.0, 1.0, 0.0],
        right: [1.0, 0.0, 0.0],
        up: [0.0, 0.0, 1.0],
        fov: 90.0,
        aspect: 4.0 / 3.0,
    };
    let test_pose = ViewWeaponPose { fire_elapsed: Some(0.1), release_elapsed: None, shotgun_reload: false };
    let barrel = map.view_weapon_barrel_world_pos(7, test_basis, test_pose);
    eprintln!("elektra barrel: {barrel:?}");
    let sonic_barrel = map.view_weapon_barrel_world_pos(8, test_basis, test_pose);
    eprintln!("sonic barrel: {sonic_barrel:?}");
    // Fallback offset when no bone is found is [0.0, 14.0, 44.0].
    assert_ne!(sonic_barrel, [0.0, 14.0, 44.0], "Sonic should resolve Basebone2 instead of fallback offset");
    map.spawn_pulser_ribbon_and_mark(barrel, [0.0, 200.0, 48.0], [0.0, -1.0, 0.0], 1.0);
    let curved = map.curved_effects.borrow();
    eprintln!("curved count: {}, first: {:?}", curved.len(), curved.first().map(|c| (c.p0, c.p1, c.p2, c.p3, c.v1, c.v2, c.radius, c.duration, c.flags, &c.frames)));
    assert_eq!(curved.len(), 1);
}

#[test]
fn walking_diagonally_up_enter_slope_does_not_drift_sideways() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let map = load_slv_map("Enter", &data, data.parent(), |_| None).unwrap();
    let wish = [-0.95f32, 0.312];
    let mut feet = [700.0, -360.0, -50.0];
    let mut vel = [0.0f32; 3];
    let mut on_ground = false;
    for _ in 0..30 {
        map.step_player(&mut feet, &mut vel, &mut on_ground, [0.0, 0.0], false, false, 0.0, 1.0 / 60.0);
    }
    for _ in 0..60 {
        map.step_player(&mut feet, &mut vel, &mut on_ground, wish, false, false, 0.0, 1.0 / 144.0);
    }
    assert!(on_ground, "player should stay grounded while walking up slope");
    assert!(vel[2].abs() < 1e-4, "grounded slope velocity should flatten Z without upward bounce, got {vel:?}");
    let ratio = vel[1] / vel[0].abs();
    assert!((ratio - (0.312 / 0.95)).abs() < 0.05, "diagonal up-slope movement drifted sideways: ratio={ratio:.3}, vel={vel:?}");
}

#[test]
fn blade_button_triggers_death_doors() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("blade", &data, data.parent(), |_| None).unwrap();
    let death_doors: Vec<usize> = map
        .lifts
        .iter()
        .enumerate()
        .filter(|(_, l)| l.targetname.as_deref() == Some("death"))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(death_doors.len(), 2, "expected two func_door lifts targeted by 'death'");
    for &i in &death_doors {
        assert!(!map.lifts[i].automatic, "death doors should not open automatically");
        assert_eq!(map.lifts[i].phase, LiftPhase::Bottom);
    }
    // Step onto button *11 (bounds x: 863..897, y: -17..17, z: -113..-105).
    let mut button_feet = [880.0, 0.0, -106.0];
    let mut vel = [0.0f32; 3];
    map.set_rotator_time(1.0);
    map.step_rotators(&mut button_feet, 1.0 / 60.0);
    for &i in &death_doors {
        assert_eq!(map.lifts[i].phase, LiftPhase::Up, "stepping on red button should open death doors");
    }
    let _ = map.step_lifts(&mut button_feet, &mut vel, 0.1);
    for &i in &death_doors {
        assert!(map.lifts[i].offset > 1.0, "death door should translate open after button press");
    }
    let button_lift_idx = map
        .effect_triggers
        .iter()
        .find(|t| t.is_button && t.target == "death")
        .and_then(|t| t.button_lift)
        .expect("Blade Run red button should be backed by a moving Lift");
    assert!(
        (map.lifts[button_lift_idx].distance - 4.0).abs() < 1e-4,
        "Blade Run button travel should match OG (8.0 inflated height - 4.0 default lip = 4.0), got {}",
        map.lifts[button_lift_idx].distance
    );
    let pressed_z = map.lifts[button_lift_idx].translation()[2];
    assert!(
        pressed_z < -0.5,
        "stepping on Blade Run button should visually press it down, got translation z={pressed_z}"
    );
    // Advance past the button wait (3.0s) and return travel so it pops back up to rest.
    for _ in 0..80 {
        let _ = map.step_lifts(&mut button_feet, &mut vel, 0.1);
    }
    assert_eq!(map.lifts[button_lift_idx].phase, LiftPhase::Bottom);
    assert!(
        map.lifts[button_lift_idx].translation()[2].abs() < 1e-4,
        "Blade Run button should return back up to rest position"
    );
    let sniper = map
        .pickups
        .iter()
        .find(|p| matches!(p.kind, PickupKind::Weapon { weapon_idx: 4, .. }))
        .expect("expected sniper rifle pickup on Blade Run");
    assert!(
        sniper.origin[2] > 190.0 && sniper.origin[2] < 240.0,
        "sniper rifle should rest on top of the closed death trap doors (~z=193..220), got {:?}",
        sniper.origin
    );
    // Blade Run mega medkit (EQU.ses 'medikithuge') omits RgbGen, so OG renders it Identity (unlit white)
    // instead of applying directional LightingDiffuse shading (0x200747d0 flag 0x8000000 / 0x2004a2d0 mode 0).
    let medkit = map
        .pickups
        .iter()
        .find(|p| matches!(p.kind, PickupKind::Health { amount: 100, overheal: true }))
        .expect("expected mega medkit pickup on Blade Run");
    assert!(
        !map.pickup_models[medkit.model_index].lighting_diffuse,
        "medikithuge omits RgbGen=LightingDiffuse and should render Identity"
    );
}

#[test]
fn blade_jump_pads_have_arrow_layers() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut next_id = 1u32;
    let map = load_slv_map("blade", &data, data.parent(), |_| {
        let id = next_id;
        next_id += 1;
        Some(id)
    }).unwrap();
    let anim_count = map.surfaces.iter()
        .filter(|s| s.extra_wall_layers.iter().any(|l| l.animation.is_some()))
        .count();
    assert_eq!(anim_count, 10, "expected all 10 JumpArowN04 jump pads to load with animated arrow layers");
}

#[test]
fn cross_jump_pads_load_over_flare_n01_additive_blue_stars() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut next_id = 1u32;
    let map = load_slv_map("Cross", &data, data.parent(), |_| {
        let id = next_id;
        next_id += 1;
        Some(id)
    }).unwrap();
    let star_pads: Vec<_> = map.surfaces.iter()
        .filter(|s| matches!(s.blend, SurfaceBlend::Additive)
            && s.animation.as_ref().is_some_and(|a| a.frames.len() == 6 && (a.frame_seconds - 0.05).abs() < 1e-5)
            // Fixed RGB is truncated to bytes by wall_tint before modulation.
            && (s.tint[0] - 25.0 / 255.0).abs() < 1e-5
            && (s.tint[1] - 0.2).abs() < 1e-5
            && (s.tint[2] - 1.0).abs() < 1e-5
            && s.cull_mode == 2)
        .collect();
    assert_eq!(star_pads.len(), 3, "expected all 3 OverFlareN01 blue star jump pads in Cross.slv");
}

#[test]
fn cross_medkit_trigger_opens_rotating_doors() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("Cross", &data, data.parent(), |_| Some(1)).unwrap();
    let open01_indices: Vec<usize> = map.rotators.iter().enumerate()
        .filter(|(_, r)| r.targetname.as_deref() == Some("open01") && r.door_target_angle.is_some())
        .map(|(i, _)| i)
        .collect();
    assert_eq!(open01_indices.len(), 2, "expected 2 func_door_rotating gates with targetname open01");
    for &i in &open01_indices {
        assert!(!map.rotators[i].door_automatic, "targeted doors should wait for trigger_multiple");
        assert_eq!(map.rotators[i].door_angle, 0.0);
        assert_eq!(
            map.rotators[i].sounds,
            MoverSoundSet::default(),
            "func_door_rotating open01 gate {i} should have no default sounds (OG 0x10071df0)"
        );
    }

    // Step player into trigger_multiple *5 (-1184..-1120, -640..-512, 288..384).
    let mut feet = [-1152.0f32, -576.0, 296.0];
    let _ = map.step_rotators(&mut feet, 0.2);
    let (one_shots, loops) = map.take_rotator_sounds();
    assert!(one_shots.is_empty(), "open01 rotating gates should not emit one-shot door sounds: {one_shots:?}");
    assert!(loops.is_empty(), "open01 rotating gates should not emit looping door sounds: {loops:?}");
    for &i in &open01_indices {
        assert!(
            map.rotators[i].door_angle > 10.0,
            "open01 gate {i} should swing open after entering trigger_multiple: angle={}",
            map.rotators[i].door_angle
        );
    }
}

#[test]
fn domination_scoring_uses_total_over_owned_interval() {
    let mut clock = DominationClock::default();
    let mut scores = [0, 0];
    let mut points = [1, 0, 0].map(|owner_team| DominationPoint { origin: [0.0; 3], owner_team });
    clock.step(4.0, &points, &mut scores);
    clock.step(1.0, &points, &mut scores); // arm at 5 for 11
    points[1].owner_team = 1;
    points[2].owner_team = 1;
    clock.step(6.0, &points, &mut scores); // equality, no rescaling
    clock.step(0.05, &points, &mut scores); // between polls
    assert_eq!(scores, [0, 0]);
    clock.step(0.05, &points, &mut scores);
    assert_eq!(scores, [1, 0]);
    clock.step(2.1, &points, &mut scores);
    assert_eq!(scores, [2, 0]);
    points.fill(DominationPoint { origin: [0.0; 3], owner_team: 0 });
    clock.step(10.0, &points, &mut scores);
    points[0].owner_team = 1;
    points[1].owner_team = 2;
    clock.step(0.1, &points, &mut scores); // recapture vs first possession
    assert_eq!(scores, [3, 0]);
    clock.step(30.0, &points, &mut scores); // both due, no catch-up
    assert_eq!(scores, [4, 1]);
}

#[test]
fn domination_waypoint_goal_routes_through_patrol_graph() {
    use crate::engine::bot_logic::PatrolPoint;
    let graph = vec![
        PatrolPoint { origin: [0.0, 0.0, 0.0], neighbors: vec![1], ..Default::default() },
        PatrolPoint { origin: [0.0, 200.0, 0.0], neighbors: vec![0, 2], ..Default::default() },
        PatrolPoint { origin: [200.0, 200.0, 0.0], neighbors: vec![1], ..Default::default() },
    ];
    let target = [210.0, 200.0, 0.0];
    // From node 0, first hop toward node 2 must go through corner node 1.
    assert_eq!(domination_next_waypoint_goal(&graph, [5.0, 5.0, 0.0], target), [0.0, 200.0, 0.0]);
    // Once near node 2, steer directly onto the control point origin.
    assert_eq!(domination_next_waypoint_goal(&graph, [195.0, 200.0, 0.0], target), target);
}

#[test]
fn domination_waypoint_goal_does_not_oscillate_across_voronoi_boundary() {
    use crate::engine::bot_logic::PatrolPoint;
    let pp = |origin, neighbors| PatrolPoint {
        origin,
        neighbors,
        radius: 0.0,
        has_trigger_hurt: false,
        has_breakaway: false,
        has_teleport: false,
        has_jumppad: false,
        has_door_trigger: false,
        has_water: false,
        poi_type: 0,
        ladder_dir: None,
        ..Default::default()
    };
    // Mirrors `enter_rmp.map` nodes 274 (1191,941,-222) -> elevator 548 (1407,941,-218) -> 287 (1409,737,-34),
    // while nearby 275 (1321,955,-225) routes back through 274.
    let graph = vec![
        pp([1191.2, 940.7, -222.0], vec![1, 2]), // 0: 274
        pp([1321.4, 955.3, -225.2], vec![0]),    // 1: 275
        pp([1407.0, 940.9, -218.0], vec![3]),    // 2: 548 (elevator)
        pp([1409.0, 737.1, -34.0], vec![]),      // 3: 287 (upper floor)
    ];
    let target = [1408.0, 640.0, -33.0];
    let mut seed = 42u32;
    let og_path = super::sim::compute_og_recursive_path(&graph, [1255.0, 941.0, -253.0], target, &mut seed);
    assert_eq!(og_path, vec![[1407.0, 940.9, -218.0], [1409.0, 737.1, -34.0], target]);
    let rd_path = super::sim::compute_reverse_dijkstra_path(&graph, [1255.0, 941.0, -253.0], target, |_, _| true);
    assert_eq!(rd_path, vec![[1407.0, 940.9, -218.0], [1409.0, 737.1, -34.0], target]);
    // Unreachable disconnected goal returns empty path in OgRecursive mode.
    let mut seed2 = 7u32;
    let disconnected = vec![pp([0.0, 0.0, 0.0], vec![]), pp([500.0, 0.0, 0.0], vec![])];
    assert!(super::sim::compute_og_recursive_path(&disconnected, [0.0, 0.0, 0.0], [500.0, 0.0, 0.0], &mut seed2).is_empty());
}

#[test]
fn domination_blue_teammate_bot_does_not_attack_player() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("blade", &data, data.parent(), |_| Some(1)).unwrap();
    let roster = [crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=9 m=kc_301f n=TestBlue").unwrap()];
    let _ = map.spawn_bot_previews(data.parent().unwrap(), &roster, true, |_| Some(1));
    assert_eq!(map.bots.len(), 1);
    let player_feet = [0.0, 0.0, 0.0];
    map.bots[0].feet = [80.0, 0.0, 0.0];
    map.bots[0].fire_cooldown = 0.0;
    let res = map.step_bots_with_rules_and_projectiles(
        player_feet,
        100.0,
        true,
        false,
        0.1,
        None,
        &WeaponRulesOverrides::default(),
        &[],
    );
    assert!(res.player_damage.is_empty(), "Blue teammate bot must not damage player in team mode");
}

#[test]
fn fall_damage_matches_og_compute_and_formula() {
    use super::types::{calculate_fall_damage_from_speed, compute_fall_impact_speed, SURF_NO_FALL_DAMAGE};

    // Level floor, standing, dry: speed = 700 -> quantized 700.0
    let spd = compute_fall_impact_speed(100.0, 100.0, [0.0, 0.0, -700.0], 800.0, false, 0, [0.0, 0.0, 1.0], 0);
    assert_eq!(spd, Some(700.0));

    // Ducking doubles delta in ComputePlayerCrashLandDamage (0x10121b00)
    let duck_spd = compute_fall_impact_speed(100.0, 100.0, [0.0, 0.0, -350.0], 800.0, true, 0, [0.0, 0.0, 1.0], 0);
    assert_eq!(duck_spd, Some(700.0));

    // Water attenuation: level 1 -> 0.5x, level 2 -> 0.25x, level 3 -> None
    assert_eq!(compute_fall_impact_speed(100.0, 100.0, [0.0, 0.0, -800.0], 800.0, false, 1, [0.0, 0.0, 1.0], 0), Some(400.0));
    assert_eq!(compute_fall_impact_speed(100.0, 100.0, [0.0, 0.0, -1000.0], 800.0, false, 2, [0.0, 0.0, 1.0], 0), Some(250.0));
    assert_eq!(compute_fall_impact_speed(100.0, 100.0, [0.0, 0.0, -1000.0], 800.0, false, 3, [0.0, 0.0, 1.0], 0), None);

    // Surface flag 0x1000000 suppresses fall event
    assert_eq!(compute_fall_impact_speed(100.0, 100.0, [0.0, 0.0, -1000.0], 800.0, false, 0, [0.0, 0.0, 1.0], SURF_NO_FALL_DAMAGE), None);

    // Threshold: <= 200.0 emits no event
    assert_eq!(compute_fall_impact_speed(100.0, 100.0, [0.0, 0.0, -200.0], 800.0, false, 0, [0.0, 0.0, 1.0], 0), None);

    // CalculateFallDamageFromSpeed (0x10114480): Arcade linear vs Tactical quadratic
    assert_eq!(calculate_fall_damage_from_speed(600.0, false), 0.0);
    assert!((calculate_fall_damage_from_speed(700.0, false) - 6.0).abs() < 1e-4);
    assert_eq!(calculate_fall_damage_from_speed(570.0, true), 0.0);
    assert!((calculate_fall_damage_from_speed(700.0, true) - 40.0).abs() < 1e-4);
}

#[test]
fn mirror_clip_and_frustum_reflection_helpers() {
    use super::render::{aabb_behind_clip_plane, aabb_outside_frustum, frustum_planes_world, reflect_frustum_planes};

    // Clip plane y >= 0
    let clip = [0.0, 1.0, 0.0, 0.0];
    assert!(aabb_behind_clip_plane(clip, [-10.0, -20.0, -10.0], [10.0, -1.0, 10.0]));
    assert!(!aabb_behind_clip_plane(clip, [-10.0, -20.0, -10.0], [10.0, 5.0, 10.0]));
    assert!(!aabb_behind_clip_plane(clip, [-10.0, 1.0, -10.0], [10.0, 20.0, 10.0]));

    // Camera at (0, -100, 0) looking +Y (yaw = 0) at mirror plane y = 0 (normal = (0, -1, 0)).
    // Reflected camera is at (0, +100, 0) looking -Y.
    let planes = frustum_planes_world([0.0, -100.0, 0.0], 0.0, 0.0, 0.0, 90.0, 1.0);
    let refl = reflect_frustum_planes(&planes, [0.0, -1.0, 0.0], [0.0, 100.0, 0.0]);
    // Point behind the reflected camera (y = +150) is outside reflected frustum.
    assert!(aabb_outside_frustum(&refl, [-5.0, 140.0, -5.0], [5.0, 160.0, 5.0]));
    // Point in front of the reflected camera toward the mirror (y = 0) is inside.
    assert!(!aabb_outside_frustum(&refl, [-5.0, -5.0, -5.0], [5.0, 5.0, 5.0]));
}

#[test]
fn enter_mirror_pvs_culls_occluded_views() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    let vis = map.visibility.as_ref().expect("Enter.SLV should have SVisibility PVS");
    let mirror_indices: Vec<usize> = map
        .surfaces
        .iter()
        .enumerate()
        .filter(|(_, s)| s.is_portal_surface())
        .map(|(i, _)| i)
        .collect();
    assert!(!mirror_indices.is_empty(), "Enter.SLV should have mirror surface(s)");
    let m_idx = mirror_indices[0];
    let mirror = &map.surfaces[m_idx];
    let rot_ref = mirror.rotator.and_then(|i| map.rotators.get(i));
    let mut n = mirror.vertices[0].normal;
    if let Some(rot) = rot_ref {
        let o = rot.transform_point([0.0, 0.0, 0.0], 0.0);
        let t = rot.transform_point(n, 0.0);
        n = [t[0] - o[0], t[1] - o[1], t[2] - o[2]];
    }
    let n_len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    n = [n[0] / n_len, n[1] / n_len, n[2] / n_len];
    let p_center = rot_ref.map(|r| r.transform_point(mirror.center, 0.0)).unwrap_or(mirror.center);

    // Front of mirror must always be PVS-visible to itself.
    let front_eye = [p_center[0] + n[0] * 32.0, p_center[1] + n[1] * 32.0, p_center[2] + n[2] * 32.0];
    let front_src = map.pvs_source_leaf(front_eye);
    assert!(map.surface_pvs_visible_from_leaf(front_src, mirror, n, rot_ref, [0.0; 3], 0.0, true));

    // Check how many static surfaces in Enter get culled behind the mirror plane + PVS.
    let d = -(n[0] * p_center[0] + n[1] * p_center[1] + n[2] * p_center[2]);
    let clip_eq = [f64::from(n[0]), f64::from(n[1]), f64::from(n[2]), f64::from(d)];
    let mut total_static = 0usize;
    let mut kept_static = 0usize;
    for (i, surf) in map.surfaces.iter().enumerate() {
        if i == m_idx || surf.is_portal_surface() || surf.mover.is_some() || surf.rotator.is_some() {
            continue;
        }
        total_static += 1;
        if super::render::aabb_behind_clip_plane(clip_eq, surf.bounds_min, surf.bounds_max) {
            continue;
        }
        let sn = surf.vertices.first().map(|v| v.normal).unwrap_or([0.0; 3]);
        if !map.surface_pvs_visible_from_leaf(front_src, surf, sn, None, [0.0; 3], 0.0, true) {
            continue;
        }
        kept_static += 1;
    }
    let culled_spawns = map
        .bot_spawns
        .iter()
        .filter(|(pos, _)| {
            let src = map.pvs_source_leaf([pos[0], pos[1], pos[2] + 32.0]);
            !map.surface_pvs_visible_from_leaf(src, mirror, n, rot_ref, [0.0; 3], 0.0, true)
        })
        .count();
    eprintln!(
        "Enter mirror diagnostic: clusters={}, mirrors={}, total_static={}, kept_static={}, culled_spawns={}/{}",
        vis.num_clusters,
        mirror_indices.len(),
        total_static,
        kept_static,
        culled_spawns,
        map.bot_spawns.len()
    );
    assert!(kept_static < total_static, "mirror pass culling should reduce static surfaces drawn");
}

#[test]
fn enter_mirror_rotator_crush_logic_matches_og() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let mirror = &map.rotators[0];
    assert_eq!(mirror.origin, [224.0, -1664.0, 64.0]);
    assert_eq!(mirror.speed, 35.0);
    assert!(mirror.active);
    assert!(mirror.door_target_angle.is_none(), "Enter mirror is a func_rotating, not func_door_rotating");
    assert!(mirror.damage > 0, "Enter mirror must have positive crush damage (default 2), got {}", mirror.damage);
    let dmg = mirror.damage;
    let bmin = mirror.bounds_min;
    let bmax = mirror.bounds_max;
    let origin = mirror.origin;

    // Place player just outside the rotating mirror blade face at angle=0 so rotation hits them.
    let mid_x = origin[0] + (bmin[0] + bmax[0]) * 0.5 + 32.0;
    let mid_z = origin[2] + (bmin[2] + bmax[2]) * 0.5 - PLAYER_HEIGHT * 0.5;
    let mut feet = [mid_x, origin[1] + bmax[1] + PLAYER_RADIUS + 0.5, mid_z];
    let mut blocked_hits = 0usize;
    let mut pushed_moves = 0usize;
    let dt = 1.0 / 60.0;
    let mut t = 0.0f32;
    for _ in 0..60 {
        let before = feet;
        t += dt;
        map.set_rotator_time(t);
        let d = map.step_rotators(&mut feet, dt);
        if d > 0 {
            assert_eq!(d, dmg);
            blocked_hits += 1;
        }
        if (feet[0] - before[0]).abs() > 1e-4 || (feet[1] - before[1]).abs() > 1e-4 {
            pushed_moves += 1;
        }
    }
    assert!(
        pushed_moves > 0 || blocked_hits > 0,
        "expected Enter mirror (origin={origin:?}, bmin={bmin:?}, bmax={bmax:?}, dmg={dmg}) to push or crush player"
    );

    // Pin the mirror in a solid world leaf so pushing cannot clear the player:
    // OG HandleRotatingBrushBlocked (0x10071a20) must roll back angle and deal dmg every frame (no cooldown).
    let mut pinned = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    pinned.rotators[0].base_angle = 0.0;
    pinned.rotators[0].changed_at = 0.0;
    let rot_ref = &pinned.rotators[0];
    let mut p_feet = [mid_x, origin[1] + bmax[1] + PLAYER_RADIUS - 0.5, mid_z];
    let mut found_solid = false;
    'search: for dx in (-20..=20).step_by(4) {
        for dy in (-20..=20).step_by(4) {
            let cand = [mid_x + dx as f32, origin[1] + dy as f32, mid_z];
            let min = [cand[0] - PLAYER_RADIUS, cand[1] - PLAYER_RADIUS, cand[2] + 1.0];
            let max = [cand[0] + PLAYER_RADIUS, cand[1] + PLAYER_RADIUS, cand[2] + PLAYER_HEIGHT - 1.0];
            if rotator_box_contents(&pinned.collision, rot_ref, min, max, dt) & CONTENTS_SOLID_MASK != 0 {
                p_feet = cand;
                found_solid = true;
                break 'search;
            }
        }
    }
    assert!(found_solid, "expected to find a solid sample point overlapping Enter mirror brush");
    // Pin the mirror in a solid world leaf so pushing cannot clear the player:
    // OG HandleRotatingBrushBlocked (0x10071a20) must roll back angle and deal dmg every frame (no cooldown).
    for sample in [
        p_feet,
        [p_feet[0], p_feet[1], p_feet[2] + 10.0],
        pinned.rotators[0].rotate_point_by_delta(p_feet, 35.0 * dt),
    ] {
        if let Ok(leaf) = pinned.collision.find_point_leaf(sample, pinned.first_node) {
            pinned.collision.leaves[leaf].cluster = -1;
            pinned.collision.leaves[leaf].source_2c = 1;
        }
    }
    pinned.set_rotator_time(dt);
    let d1 = pinned.step_rotators(&mut p_feet, dt);
    assert_eq!(d1, dmg, "expected frame 1 crush damage={dmg}, got {d1}");
    assert!(
        (pinned.rotators[0].angle(dt) - 0.0).abs() < 1e-3,
        "expected blocked mirror to roll back angle to 0.0, got {}",
        pinned.rotators[0].angle(dt)
    );
    pinned.set_rotator_time(dt * 2.0);
    let d2 = pinned.step_rotators(&mut p_feet, dt);
    assert_eq!(d2, dmg, "expected frame 2 crush damage={dmg} with no cooldown, got {d2}");
}

#[test]
fn surf_slick_skips_ground_friction() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let mut feet = map.spawn_pos;
    let mut vel = [0.0f32, 0.0, -50.0];
    let mut on_ground = false;
    for _ in 0..30 {
        map.step_player(&mut feet, &mut vel, &mut on_ground, [0.0, 0.0], false, false, 0.0, 1.0 / 60.0);
    }
    assert!(on_ground, "expected player to settle on Enter floor");

    // Verify normal floor applies friction.
    let mut vel_normal = [200.0f32, 0.0, 0.0];
    let mut feet_normal = feet;
    let mut g_normal = true;
    map.step_player(&mut feet_normal, &mut vel_normal, &mut g_normal, [0.0, 0.0], false, false, 0.0, 1.0 / 60.0);
    assert!(vel_normal[0] < 195.0, "expected normal floor friction to slow player, got {}", vel_normal[0]);

    // Mark all surface flags on Enter with SURF_SLICK (0x02) and verify friction is skipped.
    for f in &mut map.surface_flags {
        *f |= SURF_SLICK;
    }
    let mut vel_slick = [200.0f32, 0.0, 0.0];
    let mut feet_slick = feet;
    let mut g_slick = true;
    map.step_player(&mut feet_slick, &mut vel_slick, &mut g_slick, [0.0, 0.0], false, false, 0.0, 1.0 / 60.0);
    assert!(
        vel_slick[0] > vel_normal[0],
        "expected SURF_SLICK to preserve horizontal speed (slick={} vs normal={})",
        vel_slick[0],
        vel_normal[0]
    );
}

#[test]
fn cross_candle_surface_mark_has_no_facet_edge_gaps() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }
    let mut map = load_slv_map("Cross", &data, data.parent(), |_| Some(1)).unwrap();
    map.impact_anims.mark_bullet = 1;
    // Project a bullet decal straight onto the front of the middle Cross candle.
    map.project_surface_mark([-568.0, -836.0, 310.0], [0.0, 1.0, 0.0], 8.0, SurfaceMarkKind::Bullet, [1.0; 4]);
    let marks = map.surface_marks.borrow();
    let mark = marks.last().expect("expected projected candle mark");
    // Collect vertices lying on the candle (y > -845.0, excluding the back wall at y = -848.0).
    let candle_polys: Vec<_> = mark.polygons.iter()
        .filter(|poly| poly.verts.iter().all(|(p, _)| p[1] > -845.0))
        .collect();
    assert!(candle_polys.len() >= 4, "expected decal to span multiple candle facets, got {}", candle_polys.len());
    // Every vertex on an octagonal candle facet edge should lie directly on the candle surface
    // (radius 4 around x=-568, y=-840 -> front face at y=-836, never pushed outward by 0.25).
    for poly in &candle_polys {
        for &(p, _) in &poly.verts {
            assert!(
                p[1] <= -835.99,
                "candle decal vertex pushed off surface (would crack facet edges): {p:?}"
            );
        }
    }
    // Check that the front vertical seam vertices (x=-565 / x=-571) appear with identical positions
    // across adjacent polygons (shared watertight edge).
    let front_edge_verts: Vec<[f32; 3]> = candle_polys.iter()
        .flat_map(|poly| poly.verts.iter().map(|&(p, _)| p))
        .filter(|p| (p[0] - (-565.0)).abs() < 0.05 && (p[1] - (-837.0)).abs() < 0.05)
        .collect();
    assert!(front_edge_verts.len() >= 2, "expected shared vertices along candle vertical edge");
    let first = front_edge_verts[0];
    for v in &front_edge_verts[1..] {
        let dist = ((v[0] - first[0]).powi(2) + (v[1] - first[1]).powi(2)).sqrt();
        assert!(dist < 1e-3, "adjacent candle decal facets separated by {dist}: {first:?} vs {v:?}");
    }
    // Verify trace_ray hits the middle candle patch instead of passing through to the back wall.
    let start = [-574.0f32, -755.0, 311.0];
    let target = [-568.0f32, -840.0, 311.0];
    let d = [target[0] - start[0], target[1] - start[1], target[2] - start[2]];
    let len = (d[0]*d[0] + d[1]*d[1] + d[2]*d[2]).sqrt();
    let dir = [d[0]/len, d[1]/len, d[2]/len];
    let hit = map.trace_ray(start, dir, 200.0).expect("expected trace_ray to hit middle candle");
    assert!(hit[1] > -845.0, "expected bullet ray to hit candle front (~-836), not back wall (-848): {hit:?}");
}

#[test]
fn og_bot_weapon_fire_cooldowns_and_burst_pause() {
    let mut burst = 0.0f32;
    let mut pause = 0.0f32;

    // Parallel timers (`max`, NOT `+`) per OG `AICallback_*_Fire_Check*` (`0x100af630`–`0x100b6360`).
    // Pistol (0): max(wdef_interval, (9 - skill) * 0.22).
    let p0 = sim::bot_weapon_fire_cooldown(0, 0, 0.25, 0.8, 0, true, &mut burst, &mut pause);
    let p9 = sim::bot_weapon_fire_cooldown(0, 9, 0.25, 0.8, 0, true, &mut burst, &mut pause);
    assert!((p0 - 1.98).abs() < 1e-4, "p0={p0}");
    assert!((p9 - 0.25).abs() < 1e-4, "p9={p9}");

    // Shotgun (2): max(wdef_interval, 0.35, (9 - skill) * 0.20).
    let sg5 = sim::bot_weapon_fire_cooldown(2, 5, 0.2, 0.8, 1, true, &mut burst, &mut pause);
    let sg9 = sim::bot_weapon_fire_cooldown(2, 9, 0.2, 0.8, 1, true, &mut burst, &mut pause);
    assert!((sg5 - 0.80).abs() < 1e-4, "sg5={sg5}");
    assert!((sg9 - 0.35).abs() < 1e-4, "sg9={sg9}");

    // Rifle (4): max(fire_interval, rifle_delay, (9 - skill) * 0.20).
    let r4 = sim::bot_weapon_fire_cooldown(4, 4, 0.5, 1.0, 0, true, &mut burst, &mut pause);
    assert!((r4 - 1.0).abs() < 1e-4, "r4={r4}");

    // Grenade (3) and Rocket (5): max(wdef_interval, (9 - skill) * 0.35).
    let gl0 = sim::bot_weapon_fire_cooldown(3, 0, 0.7, 0.8, 0, true, &mut burst, &mut pause);
    let rl9 = sim::bot_weapon_fire_cooldown(5, 9, 0.8, 0.8, 3, true, &mut burst, &mut pause);
    assert!((gl0 - 3.15).abs() < 1e-4, "gl0={gl0}");
    assert!((rl9 - 0.8).abs() < 1e-4, "rl9={rl9}");

    // Elektra (7) and Machinegun (1): tier-0 visible bursts for 1.5 + s * 0.2, then pauses
    // for (9 - s) * 0.2; Elektra uses wdef_interval (not hardcoded 0.1).
    burst = 0.0;
    pause = 0.0;
    for _ in 0..45 {
        let cd = sim::bot_weapon_fire_cooldown(7, 0, 0.033, 0.8, 0, true, &mut burst, &mut pause);
        assert!((cd - 0.033).abs() < 1e-4);
    }
    let _ = sim::bot_weapon_fire_cooldown(7, 0, 0.033, 0.8, 0, true, &mut burst, &mut pause);
    assert!((pause - 1.8).abs() < 1e-4, "elektra tier-0 pause={pause}");
    burst = 0.0;
    pause = 0.0;
    for _ in 0..14 {
        let cd = sim::bot_weapon_fire_cooldown(1, 0, 0.1, 0.8, 0, true, &mut burst, &mut pause);
        assert!((cd - 0.1).abs() < 1e-4);
        assert_eq!(pause, 0.0);
    }
    let _ = sim::bot_weapon_fire_cooldown(1, 0, 0.1, 0.8, 0, true, &mut burst, &mut pause);
    assert!((pause - 1.8).abs() < 1e-4, "mg tier-0 pause={pause}");
    // Tier-1 visible branch fires continuously with no burst/pause.
    burst = 0.0;
    pause = 0.0;
    for _ in 0..30 {
        let cd = sim::bot_weapon_fire_cooldown(1, 5, 0.1, 0.8, 1, true, &mut burst, &mut pause);
        assert!((cd - 0.1).abs() < 1e-4);
        assert_eq!(pause, 0.0);
    }

    // Skill-tiered aim-cone dot thresholds match OG AICallback_*_Fire_Check*.
    assert!((sim::bot_weapon_aim_dot_threshold(6, 0) - 0.65).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(0, 0) - 0.75).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(1, 0) - 0.75).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(2, 4) - 0.75).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(2, 5) - 0.85).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(7, 0) - 0.75).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(3, 0) - 0.85).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(5, 3) - 0.85).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(5, 4) - 0.75).abs() < 1e-5);
    assert!((sim::bot_weapon_aim_dot_threshold(4, 0) - 0.95).abs() < 1e-5);
    assert!(sim::bot_weapon_aim_dot_threshold(8, 0) > 0.98);

    // Turn-rate clamp wraps cleanly into (-180, 180] and caps per-step rotation.
    assert!((sim::bot_turn_toward_yaw(170.0, -170.0, 32.0) - (-170.0)).abs() < 1e-4);
    assert!((sim::bot_turn_toward_yaw(0.0, 90.0, 32.0) - 32.0).abs() < 1e-4);
    assert!((sim::bot_turn_toward_yaw(0.0, -90.0, 32.0) - (-32.0)).abs() < 1e-4);

    // OG pistol spread + skill wobble causes misses at long range (600u) instead of 100% aimbot.
    let rules = WeaponRulesOverrides::default();
    let eye = [0.0, 0.0, PLAYER_EYE_HEIGHT];
    let target_feet = [600.0, 0.0, 0.0];
    let mut s0_hits = 0usize;
    let mut s9_hits = 0usize;
    for i in 0..200u32 {
        let d0 = sim::bot_apply_og_aim_and_spread([1.0, 0.0, 0.0], 0, 0, &rules, i.wrapping_mul(17));
        if player_ray_distance(eye, d0, target_feet, 650.0).is_some() { s0_hits += 1; }
        let d9 = sim::bot_apply_og_aim_and_spread([1.0, 0.0, 0.0], 0, 9, &rules, i.wrapping_mul(17));
        if player_ray_distance(eye, d9, target_feet, 650.0).is_some() { s9_hits += 1; }
    }
    assert!(s0_hits < 150, "skill 0 pistol should miss regularly at 600u, got {s0_hits}/200");
    assert!(s9_hits > s0_hits, "skill 9 ({s9_hits}/200) should be more accurate than skill 0 ({s0_hits}/200)");
}

#[test]
fn ponr_bots_trigger_wooden_barrier_and_pass() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("PONR", &data.join("Maps"), Some(data), |_| None).unwrap();
    let bots = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 m=LR300 n=LR300").unwrap(),
    ];
    map.spawn_bot_previews(data, &bots, true, |_| None);
    let [blue_base, red_base] = map.ctf_bases.unwrap();
    let ctf = crate::engine::ctf::CtfMatch::new(blue_base, red_base);
    // Place the bot inside the gatehouse trigger_multiple (`etrig[0]`, target "t3"),
    // north of the wooden barrier `rot[0]` (origin y=2692), with local player far away.
    map.bots[0].feet = [-2209.0, 2850.0, -513.0];
    let mut far_player = [5000.0f32, 5000.0, 500.0];
    let mut max_barrier_angle = 0.0f32;
    for tick in 0..180 {
        let dt = 1.0 / 30.0;
        map.set_rotator_time(tick as f32 * dt);
        map.step_rotators(&mut far_player, dt);
        map.step_bots(far_player, true, false, dt, Some(&ctf));
        max_barrier_angle = max_barrier_angle.max(map.rotators[0].door_angle);
    }
    assert!(
        max_barrier_angle > 50.0,
        "PONR wooden barrier rot[0] (t3) should open when bots enter trigger_multiple, max_angle={max_barrier_angle:.1}"
    );
}

#[test]
fn ponr_bot_parses_ladder_metadata_and_does_not_freeze_at_ladder_base() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("PONR", &data.join("Maps"), Some(data), |_| None).unwrap();
    let bots = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 m=LR300 n=LR300").unwrap(),
    ];
    map.spawn_bot_previews(data, &bots, true, |_| None);
    let ladder_wp = map.bot_patrol_graph.iter().find(|n| {
        n.poi_type == 7
            && (n.origin[0] - (-2625.8)).abs() < 2.0
            && (n.origin[1] - 2847.6).abs() < 2.0
    });
    assert!(ladder_wp.is_some(), "expected poitype==7 ladder waypoint wp[2276] in ponr_rmp.map");
    assert_eq!(ladder_wp.unwrap().ladder_dir, Some([0.0, -1.0, 0.0]));

    let [blue_base, red_base] = map.ctf_bases.unwrap();
    let ctf = crate::engine::ctf::CtfMatch::new(blue_base, red_base);
    let start = [-2621.0f32, 2851.0, -513.0];
    map.bots[0].feet = start;
    let mut max_z = start[2];
    let mut max_dxy = 0.0f32;
    for _ in 0..180 {
        map.step_bots([5000.0, 5000.0, 500.0], true, false, 1.0 / 30.0, Some(&ctf));
        max_z = max_z.max(map.bots[0].feet[2]);
        max_dxy = max_dxy.max((map.bots[0].feet[0] - start[0]).hypot(map.bots[0].feet[1] - start[1]));
    }
    assert!(
        max_z > start[2] + 40.0 || max_dxy > 48.0,
        "bot should climb or move past PONR ladder wp[2276], start={start:?} end={:?} max_z={max_z:.1} max_dxy={max_dxy:.1}",
        map.bots[0].feet
    );
}

#[test]
fn ctf_bots_do_not_freeze_on_ramps_or_oscillate_early() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=1 s=0 m=Cat n=Cat").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=LR300 n=LR300").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Baster n=Baster").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=2 s=0 m=Cat n=Cat2").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Gregor t=2 s=0 m=LR300 n=LR300_2").unwrap(),
    ];
    let dt = 1.0 / 30.0;
    let ticks = 30 * 30; // 30 seconds headless simulation

    let results: Vec<Result<(), String>> = std::thread::scope(|s| {
        let roster = &roster;
        let handles: Vec<_> = ["tmm_ctf", "af", "mining"]
            .into_iter()
            .map(|map_name| {
                s.spawn(move || -> Result<(), String> {
                    let mut map = load_slv_map(map_name, &data.join("Maps"), Some(data), |_| None)
                        .map_err(|e| format!("failed to load {map_name}: {e}"))?;
                    let [blue_base, red_base] = map
                        .ctf_bases
                        .ok_or_else(|| format!("{map_name} missing ctf_bases"))?;
                    let ctf = crate::engine::ctf::CtfMatch::new(blue_base, red_base);
                    map.spawn_bot_previews(data, roster, true, |_| None);

                    let n = map.bots.len();
                    let mut anchor_pos: Vec<[f32; 3]> = map.bots.iter().map(|b| b.feet).collect();
                    let mut still_ticks: Vec<usize> = vec![0; n];
                    let mut max_still_ticks: Vec<usize> = vec![0; n];
                    let mut max_still_info: Vec<String> = vec![String::new(); n];
                    let mut last_target: Vec<Option<[f32; 3]>> = vec![None; n];
                    let mut target_flips: Vec<usize> = vec![0; n];

                    let mut dummy_feet = [9999.0f32, 9999.0, 9999.0];
                    let mut dummy_vel = [0.0f32; 3];
                    for tick in 0..ticks {
                        // Place spectator player far outside the map so combat with player doesn't mask nav bugs.
                        map.step_lifts(&mut dummy_feet, &mut dummy_vel, dt);
                        map.step_bots(dummy_feet, true, false, dt, Some(&ctf));
                        map.step_pickups(dummy_feet, 0, 0, dt);
                        for (i, b) in map.bots.iter().enumerate() {
                            if b.health <= 0 {
                                still_ticks[i] = 0;
                                anchor_pos[i] = b.feet;
                                continue;
                            }
                            let d3 = ((b.feet[0] - anchor_pos[i][0]).powi(2)
                                + (b.feet[1] - anchor_pos[i][1]).powi(2)
                                + (b.feet[2] - anchor_pos[i][2]).powi(2))
                            .sqrt();
                            let at_base = b.nav_path_target.is_some_and(|t| {
                                (t[0] - blue_base[0]).hypot(t[1] - blue_base[1]) < 48.0
                                    || (t[0] - red_base[0]).hypot(t[1] - red_base[1]) < 48.0
                            });
                            let on_vertical_lift = map.waypoint_on_lift(b.feet)
                                || b
                                    .active_nav_path
                                    .get(b.nav_path_cursor)
                                    .is_some_and(|&wp| map.waypoint_on_lift(wp));
                            if d3 < 24.0 && b.nav_path_target.is_some() && !at_base && !on_vertical_lift {
                                still_ticks[i] += 1;
                                if still_ticks[i] > max_still_ticks[i] {
                                    max_still_ticks[i] = still_ticks[i];
                                    max_still_info[i] = format!(
                                        "t={:.1}s pos=({:.0},{:.0},{:.0}) tgt={:?} wp={:?} stuck={:.2}",
                                        tick as f32 * dt,
                                        b.feet[0],
                                        b.feet[1],
                                        b.feet[2],
                                        b.nav_path_target,
                                        b.active_nav_path.get(b.nav_path_cursor).copied(),
                                        b.stuck_time,
                                    );
                                }
                            } else {
                                still_ticks[i] = 0;
                                anchor_pos[i] = b.feet;
                            }
                            if b.nav_path_target != last_target[i] {
                                if last_target[i].is_some() && b.nav_path_target.is_some() {
                                    target_flips[i] += 1;
                                }
                                last_target[i] = b.nav_path_target;
                            }
                        }
                    }

                    for i in 0..n {
                        // Allow up to 4.0s for riding a slow elevator shaft (`mining` ~2.5s).
                        if max_still_ticks[i] >= 120 {
                            return Err(format!(
                                "{map_name} bot={i} froze for {:.1}s: {}",
                                max_still_ticks[i] as f32 * dt,
                                max_still_info[i]
                            ));
                        }
                        if target_flips[i] > 20 {
                            return Err(format!(
                                "{map_name} bot={i} oscillated nav target {} times in 30s",
                                target_flips[i]
                            ));
                        }
                    }
                    Ok(())
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for res in results {
        if let Err(msg) = res {
            panic!("{msg}");
        }
    }
}

#[test]
#[ignore]
fn all_maps_bots_do_not_freeze_or_oscillate() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let maps_dir = data.join("Maps");
    let mut map_names: Vec<String> = std::fs::read_dir(&maps_dir)
        .expect("read Maps dir")
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("slv")) {
                p.file_stem().and_then(|s| s.to_str()).map(str::to_owned)
            } else {
                None
            }
        })
        .collect();
    map_names.sort();
    if let Ok(filter) = std::env::var("SHINE_SOAK_MAPS") {
        let wanted: Vec<String> = filter
            .split(',')
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        if !wanted.is_empty() {
            map_names.retain(|m| wanted.iter().any(|w| m.eq_ignore_ascii_case(w)));
            assert!(
                !map_names.is_empty(),
                "SHINE_SOAK_MAPS={filter:?} matched 0 maps in {}",
                maps_dir.display()
            );
        }
    }

    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=1 s=0 m=Cat n=Cat").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=LR300 n=LR300").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Baster n=Baster").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=2 s=0 m=Cat n=Cat2").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Gregor t=2 s=0 m=LR300 n=LR300_2").unwrap(),
    ];
    let dt = 1.0 / 30.0;
    let ticks = 30 * 30;
    let failures = std::sync::Mutex::new(Vec::new());
    let next_idx = std::sync::atomic::AtomicUsize::new(0);
    let workers = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(map_names.len().max(1));

    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let idx = next_idx.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(map_name) = map_names.get(idx) else {
                        break;
                    };
                    let mut map = match load_slv_map(map_name, &maps_dir, Some(data), |_| None) {
                        Ok(m) => m,
                        Err(e) => {
                            eprintln!("[SKIP] {map_name}: load failed: {e}");
                            continue;
                        }
                    };
                    let ctf = map
                        .ctf_bases
                        .map(|[blue_base, red_base]| crate::engine::ctf::CtfMatch::new(blue_base, red_base));
                    let team_game = ctf.is_some() || !map.dom_points.is_empty();
                    let mode = if ctf.is_some() {
                        "CTF"
                    } else if !map.dom_points.is_empty() {
                        "DOM"
                    } else {
                        "TDM"
                    };
                    map.spawn_bot_previews(data, &roster, team_game, |_| None);
                    if map.bots.is_empty() {
                        eprintln!("[SKIP] {map_name} ({mode}): no bot spawns");
                        continue;
                    }

                    let n = map.bots.len();
                    let mut anchor_pos: Vec<[f32; 3]> = map.bots.iter().map(|b| b.feet).collect();
                    let mut still_ticks: Vec<usize> = vec![0; n];
                    let mut max_still_ticks: Vec<usize> = vec![0; n];
                    let mut max_still_info: Vec<String> = vec![String::new(); n];
                    let mut last_target: Vec<Option<[f32; 3]>> = vec![None; n];
                    let mut target_flips: Vec<usize> = vec![0; n];
                    let mut flip_pairs: Vec<std::collections::HashMap<([i32; 3], [i32; 3]), usize>> =
                        vec![std::collections::HashMap::new(); n];
                    let mut dummy_feet = [9999.0f32, 9999.0, 9999.0];
                    let mut dummy_vel = [0.0f32; 3];

                    for tick in 0..ticks {
                        map.step_lifts(&mut dummy_feet, &mut dummy_vel, dt);
                        map.step_bots(dummy_feet, team_game, false, dt, ctf.as_ref());
                        map.step_pickups(dummy_feet, 0, 0, dt);
                        if !map.dom_points.is_empty() {
                            map.step_domination(dummy_feet, false, dt);
                        }
                        for (i, b) in map.bots.iter().enumerate() {
                            if b.health <= 0 {
                                still_ticks[i] = 0;
                                anchor_pos[i] = b.feet;
                                continue;
                            }
                            let at_base = ctf.as_ref().is_some_and(|c| {
                                b.nav_path_target.is_some_and(|t| {
                                    (t[0] - c.bases[0][0]).hypot(t[1] - c.bases[0][1]) < 48.0
                                        || (t[0] - c.bases[1][0]).hypot(t[1] - c.bases[1][1]) < 48.0
                                })
                            });
                            let d3 = ((b.feet[0] - anchor_pos[i][0]).powi(2)
                                + (b.feet[1] - anchor_pos[i][1]).powi(2)
                                + (b.feet[2] - anchor_pos[i][2]).powi(2))
                            .sqrt();
                            let on_vertical_lift = map.waypoint_on_lift(b.feet)
                                || b
                                    .active_nav_path
                                    .get(b.nav_path_cursor)
                                    .is_some_and(|&wp| map.waypoint_on_lift(wp));
                            if d3 < 24.0 && b.nav_path_target.is_some() && !at_base && !on_vertical_lift {
                                still_ticks[i] += 1;
                                if still_ticks[i] > max_still_ticks[i] {
                                    max_still_ticks[i] = still_ticks[i];
                                    max_still_info[i] = format!(
                                        "t={:.1}s pos=({:.0},{:.0},{:.0}) tgt={:?} wp={:?} stuck={:.2}",
                                        tick as f32 * dt,
                                        b.feet[0],
                                        b.feet[1],
                                        b.feet[2],
                                        b.nav_path_target,
                                        b.active_nav_path.get(b.nav_path_cursor).copied(),
                                        b.stuck_time,
                                    );
                                }
                            } else {
                                still_ticks[i] = 0;
                                anchor_pos[i] = b.feet;
                            }
                            if b.nav_path_target != last_target[i] {
                                if let (Some(prev), Some(curr)) = (last_target[i], b.nav_path_target) {
                                    target_flips[i] += 1;
                                    let q = |p: [f32; 3]| [p[0].round() as i32, p[1].round() as i32, p[2].round() as i32];
                                    let (a, c) = (q(prev), q(curr));
                                    let key = if a <= c { (a, c) } else { (c, a) };
                                    *flip_pairs[i].entry(key).or_insert(0) += 1;
                                }
                                last_target[i] = b.nav_path_target;
                            }
                        }
                    }

                    let describe_target = |q: [i32; 3]| -> String {
                        let pt = [q[0] as f32, q[1] as f32, q[2] as f32];
                        if let Some(p) = map.pickups.iter().find(|p| {
                            (p.origin[0] - pt[0]).abs() <= 4.0
                                && (p.origin[1] - pt[1]).abs() <= 4.0
                                && (p.origin[2] - pt[2]).abs() <= 4.0
                        }) {
                            return format!("{:?}@({},{},{})", p.kind, q[0], q[1], q[2]);
                        }
                        if let Some([b, r]) = map.ctf_bases {
                            if (b[0] - pt[0]).hypot(b[1] - pt[1]) <= 16.0 {
                                return format!("blue_flag@({},{},{})", q[0], q[1], q[2]);
                            }
                            if (r[0] - pt[0]).hypot(r[1] - pt[1]) <= 16.0 {
                                return format!("red_flag@({},{},{})", q[0], q[1], q[2]);
                            }
                        }
                        format!("({},{},{})", q[0], q[1], q[2])
                    };

                    let mut local_failures = Vec::new();
                    for i in 0..n {
                        let bot_label = format!(
                            "{}/{}",
                            String::from_utf8_lossy(map.bots[i].roster.option(b"n").unwrap_or(&map.bots[i].roster.logic)),
                            String::from_utf8_lossy(&map.bots[i].roster.logic),
                        );
                        if max_still_ticks[i] >= 120 {
                            local_failures.push(format!(
                                "{map_name} ({mode}) bot={i} ({bot_label}) froze for {:.1}s: {}",
                                max_still_ticks[i] as f32 * dt,
                                max_still_info[i]
                            ));
                        }
                        if target_flips[i] > 20 {
                            let top_pair = flip_pairs[i]
                                .iter()
                                .max_by_key(|(_, cnt)| **cnt)
                                .map(|(&(a, c), &cnt)| format!(" [top: {} <-> {} ({cnt}x)]", describe_target(a), describe_target(c)))
                                .unwrap_or_default();
                            local_failures.push(format!(
                                "{map_name} ({mode}) bot={i} ({bot_label}) oscillated nav target {} times in 30s{top_pair}",
                                target_flips[i]
                            ));
                        }
                    }
                    if !local_failures.is_empty() {
                        failures.lock().unwrap().extend(local_failures);
                    }
                }
            });
        }
    });

    let mut failures = failures.into_inner().unwrap();
    failures.sort();
    assert!(
        failures.is_empty(),
        "all-maps bot soak found {} issue(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn bot_shotgun_emits_reload_sound_only_with_remaining_ammo() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let entries = [
        b"Mario t=1 s=9 m=lr300 n=Instructor c=1".as_slice(),
        b"Baster t=2 s=0 m=Fatman n=Fatman c=2".as_slice(),
    ].map(|s| crate::engine::bot_logic::BotRosterEntry::parse(s).unwrap());
    map.spawn_bot_previews(data, &entries, true, |_| None);
    let origin = map.spawn_pos;
    let eye = [origin[0], origin[1], origin[2] + PLAYER_EYE_HEIGHT];
    let target = [[48.0, 0.0], [-48.0, 0.0], [0.0, 48.0], [0.0, -48.0]]
        .into_iter().map(|d| [origin[0] + d[0], origin[1] + d[1], origin[2]])
        .find(|p| {
            let delta = [p[0] - origin[0], p[1] - origin[1], 0.0];
            !map.box_solid(*p, PLAYER_RADIUS, PLAYER_HEIGHT)
                && map.trace_ray(eye, [delta[0] / 48.0, delta[1] / 48.0, 0.0], 48.0).is_none()
        }).expect("open position near player spawn");
    let yaw = (target[1] - origin[1]).atan2(target[0] - origin[0]).to_degrees();
    let far_player = [origin[0] + 10000.0, origin[1] + 10000.0, origin[2]];

    // Case 1: ammo remains after firing -> reload sound fires after 13.0 * ft.
    map.bots[0].feet = origin;
    map.bots[0].yaw = yaw;
    map.bots[0].owned_weapons = [true, false, true, false, false, false, false, false, false];
    map.bots[0].ammo[2] = 2;
    map.bots[0].active_weapon = 2;
    map.bots[0].fire_cooldown = 0.0;
    map.bots[1].feet = target;
    map.bots[1].health = 100;
    map.bots[1].fire_cooldown = 10.0;
    let first = map.step_bots(far_player, true, false, 0.01, None);
    assert!(first.shots.iter().any(|&(_, w)| w == 2), "bot should fire shotgun");
    assert!(
        !first.surface_sounds.iter().any(|&(p, _)| p == "weapon/shotgun/shotgun_reload.wav"),
        "reload sound must wait until after fire animation ends"
    );
    let ft = map.view_weapon_frame_time(2);
    let steps = (13.0_f32 * ft / 0.02_f32).ceil() as usize + 2;
    let mut heard_reload = false;
    for _ in 0..steps {
        map.bots[0].fire_cooldown = 10.0;
        map.bots[1].fire_cooldown = 10.0;
        let step = map.step_bots(far_player, true, false, 0.02, None);
        if step.surface_sounds.iter().any(|&(p, _)| p == "weapon/shotgun/shotgun_reload.wav") {
            heard_reload = true;
            break;
        }
    }
    assert!(heard_reload, "bot shotgun must emit reload sound when ammo remains");

    // Case 2: firing the last shell (ammo 1 -> 0) -> no reload sound.
    map.bots[0].feet = origin;
    map.bots[0].yaw = yaw;
    map.bots[0].ammo[2] = 1;
    map.bots[0].active_weapon = 2;
    map.bots[0].fire_cooldown = 0.0;
    map.bots[0].reload_sound_timer = None;
    map.bots[1].feet = target;
    map.bots[1].health = 100;
    map.bots[1].fire_cooldown = 10.0;
    let last_shot = map.step_bots(far_player, true, false, 0.01, None);
    assert!(last_shot.shots.iter().any(|&(_, w)| w == 2), "bot should fire last shotgun shell");
    let mut heard_empty_reload = false;
    for _ in 0..steps {
        map.bots[0].fire_cooldown = 10.0;
        map.bots[1].fire_cooldown = 10.0;
        let step = map.step_bots(far_player, true, false, 0.02, None);
        if step.surface_sounds.iter().any(|&(p, _)| p == "weapon/shotgun/shotgun_reload.wav") {
            heard_empty_reload = true;
            break;
        }
    }
    assert!(!heard_empty_reload, "bot shotgun must not emit reload sound when out of ammo");
}

#[test]
fn bot_gl_hyperblaster_and_weapon_change_sounds_match_og() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let entries = [
        b"Mario t=1 s=9 m=lr300 n=Instructor c=1".as_slice(),
        b"Baster t=2 s=0 m=Fatman n=Fatman c=2".as_slice(),
    ].map(|s| crate::engine::bot_logic::BotRosterEntry::parse(s).unwrap());
    map.spawn_bot_previews(data, &entries, true, |_| None);
    let origin = map.spawn_pos;
    let eye = [origin[0], origin[1], origin[2] + PLAYER_EYE_HEIGHT];
    let target = [[48.0, 0.0], [-48.0, 0.0], [0.0, 48.0], [0.0, -48.0]]
        .into_iter().map(|d| [origin[0] + d[0], origin[1] + d[1], origin[2]])
        .find(|p| {
            let delta = [p[0] - origin[0], p[1] - origin[1], 0.0];
            !map.box_solid(*p, PLAYER_RADIUS, PLAYER_HEIGHT)
                && map.trace_ray(eye, [delta[0] / 48.0, delta[1] / 48.0, 0.0], 48.0).is_none()
        }).expect("open position near player spawn");
    let yaw = (target[1] - origin[1]).atan2(target[0] - origin[0]).to_degrees();
    let far_player = [origin[0] + 10000.0, origin[1] + 10000.0, origin[2]];

    // Grenade launcher reload sound + weapon/change.wav on switch from pistol (0 -> 3).
    map.bots[0].feet = origin;
    map.bots[0].yaw = yaw;
    map.bots[0].owned_weapons = [true, false, false, true, false, false, true, false, false];
    map.bots[0].ammo[3] = 2;
    map.bots[0].ammo[6] = 0;
    map.bots[0].active_weapon = 0;
    map.bots[0].fire_cooldown = 0.0;
    map.bots[1].feet = target;
    map.bots[1].health = 100;
    map.bots[1].fire_cooldown = 10.0;
    // OG `CheckOrRequestBotWeapon` (`0x100af500`): switching tick emits `weapon/change.wav`
    // and requests the weapon without firing; next tick after the switch delay fires GL.
    let gl_switch = map.step_bots(far_player, true, false, 0.01, None);
    assert_eq!(map.bots[0].active_weapon, 3, "bot should switch to grenade launcher");
    assert!(
        gl_switch.surface_sounds.iter().any(|&(p, _)| p == "weapon/change.wav"),
        "switching weapons should emit weapon/change.wav"
    );
    let gl_fire = map.step_bots(far_player, true, false, 0.11, None);
    assert!(gl_fire.shots.iter().any(|&(_, w)| w == 3), "bot should fire grenade launcher");
    let gl_ft = map.view_weapon_frame_time(3);
    let gl_steps = (9.0_f32 * gl_ft / 0.02_f32).ceil() as usize + 2;
    let mut heard_gl_reload = false;
    for _ in 0..gl_steps {
        map.bots[0].fire_cooldown = 10.0;
        map.bots[1].fire_cooldown = 10.0;
        let step = map.step_bots(far_player, true, false, 0.02, None);
        if step.surface_sounds.iter().any(|&(p, _)| p == "weapon/gl/reload.wav") {
            heard_gl_reload = true;
            break;
        }
    }
    assert!(heard_gl_reload, "bot grenade launcher must emit reload sound when ammo remains");

    // Hyperblaster spin-up (`start_1.wav`) and spin-down (`stop.wav`).
    map.bots[0].feet = origin;
    map.bots[0].yaw = yaw;
    map.bots[0].ammo[3] = 0;
    map.bots[0].ammo[6] = 10;
    map.bots[0].active_weapon = 6;
    map.bots[0].fire_cooldown = 0.0;
    map.bots[0].reload_sound_timer = None;
    map.bots[0].hyperblaster_stop_timer = None;
    map.bots[1].feet = target;
    map.bots[1].health = 100;
    map.bots[1].fire_cooldown = 10.0;
    let hb1 = map.step_bots(far_player, true, false, 0.01, None);
    assert!(hb1.shots.iter().any(|&(_, w)| w == 6), "bot should fire hyperblaster");
    assert!(
        hb1.surface_sounds.iter().any(|&(p, _)| p == "weapon/hyperblaster/start_1.wav"),
        "hyperblaster start must emit start_1.wav"
    );
    // Second consecutive shot refreshes the timer without repeating start_1.wav.
    map.bots[0].fire_cooldown = 0.0;
    map.bots[1].health = 100;
    let hb2 = map.step_bots(far_player, true, false, 0.01, None);
    assert!(
        !hb2.surface_sounds.iter().any(|&(p, _)| p == "weapon/hyperblaster/start_1.wav"),
        "continuous hyperblaster fire must not repeat start_1.wav"
    );
    // Stopping fire emits stop.wav after ~0.25s.
    let mut heard_stop = false;
    for _ in 0..16 {
        map.bots[0].fire_cooldown = 10.0;
        map.bots[1].fire_cooldown = 10.0;
        let step = map.step_bots(far_player, true, false, 0.02, None);
        if step.surface_sounds.iter().any(|&(p, _)| p == "weapon/hyperblaster/stop.wav") {
            heard_stop = true;
            break;
        }
    }
    assert!(heard_stop, "hyperblaster stop must emit stop.wav");
}

#[test]
fn ammo_pickup_blocked_at_max_ammo() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let ammo_kind = PickupKind::Ammo { weapon_idx: 2, amount: 10 };
    map.pickups = vec![PickupItem {
        entity_slot: None,
        kind: ammo_kind,
        origin: [0.0, 0.0, 0.0],
        yaw: 0.0,
        model_index: 0,
        respawn_timer: 0.0,
        despawn_timer: None,
        drop_to_floor: false,
        mins: [-10.0, -10.0, 0.0],
        maxs: [10.0, 10.0, 16.0],
    }];
    let cap = PickupKind::max_ammo_for_weapon(2);
    let mut full_ammo = [0; 9];
    full_ammo[2] = cap;
    assert!(
        map.step_pickups_with_ammo([0.0, 0.0, 0.0], 100, 0, &full_ammo, 0.1).is_empty(),
        "must not pick up ammo when already at max ammo"
    );
    assert_eq!(map.pickups[0].respawn_timer, 0.0);

    let mut below_cap = [0; 9];
    below_cap[2] = cap - 5;
    let picked = map.step_pickups_with_ammo([0.0, 0.0, 0.0], 100, 0, &below_cap, 0.1);
    assert_eq!(picked, vec![ammo_kind], "should pick up ammo when below max ammo");
    assert!(map.pickups[0].respawn_timer > 0.0);
}

#[test]
fn bot_aiming_while_running_and_og_locomotion_match_shineeng() {
    let make_action = |name: &[u8]| crate::renderer::formats::sma::Action {
        name: name.to_vec(),
        frame_time: Some(0.1),
        track_count: 1,
        tracks: vec![crate::renderer::formats::sma::BoneTrack {
            bone_name: b"Legs".to_vec(),
            keys: vec![crate::renderer::formats::sma::KeyFrame {
                frame: 5, flags: 0, rotation: [0.0; 3], translation: [0.0; 3],
            }],
        }],
    };
    let actions = vec![
        make_action(b"staying_legs"),
        make_action(b"running_legs"),
        make_action(b"walkback_legs"),
        make_action(b"jumping_legs"),
        make_action(b"swim_3_baked_45grade"),
        make_action(b"staying_shotgun2"),
        make_action(b"running_shotgun2"),
        make_action(b"firing_shotgun2"),
        make_action(b"switching_shotgun2"),
    ];
    let bones = vec![
        b"Waist".to_vec(),
        b"Neck".to_vec(),
        b"LeftHip".to_vec(),
        b"RightHip".to_vec(),
    ];

    // Running while aiming (between shots): must keep `firing_shotgun2` frame 0 and Waist 32.76 + pitch*0.75.
    let aiming_run = BotAnimParams {
        velocity: [220.0, 0.0, 0.0],
        yaw_deg: 0.0,
        aim_pitch_deg: -20.0,
        time_sec: 0.35,
        fire_age: None,
        aiming: true,
        active_weapon: 2,
        switch_remaining: 0.0,
        pain_remaining: 0.0,
        on_ground: true,
        crouching: false,
        water_level: 0,
    };
    let slots = bot_animation_slots_full(&actions, &aiming_run).unwrap();
    assert!(actions[slots[0].action_index].name.eq_ignore_ascii_case(b"running_legs"));
    assert!(actions[slots[1].action_index].name.eq_ignore_ascii_case(b"firing_shotgun2"));
    assert_eq!(slots[1].frame, 0);
    let rots = bot_bone_rotation_overrides(&bones, &aiming_run);
    assert!(rots.contains(&(0, [32.76, -15.0, 0.0])));
    assert!(rots.contains(&(1, [0.0, 0.0, -15.0])));

    // Running without aiming: drops to `running_shotgun2` and clears Waist fire tilt.
    let mut patrol_run = aiming_run;
    patrol_run.aiming = false;
    patrol_run.aim_pitch_deg = 0.0;
    let slots = bot_animation_slots_full(&actions, &patrol_run).unwrap();
    assert!(actions[slots[1].action_index].name.eq_ignore_ascii_case(b"running_shotgun2"));
    assert!(bot_bone_rotation_overrides(&bones, &patrol_run).is_empty());

    // Backward movement selects `walkback_legs`.
    let mut back = patrol_run;
    back.velocity = [-200.0, 0.0, 0.0];
    let slots = bot_animation_slots_full(&actions, &back).unwrap();
    assert!(actions[slots[0].action_index].name.eq_ignore_ascii_case(b"walkback_legs"));

    // Strafing left/right applies ±30° hip yaw overrides (OG 0x100112b0 / 0x100111f0).
    let mut strafe_left = patrol_run;
    strafe_left.velocity = [0.0, 200.0, 0.0];
    let rots = bot_bone_rotation_overrides(&bones, &strafe_left);
    assert!(rots.contains(&(2, [0.0, 30.0, 0.0])));
    assert!(rots.contains(&(3, [0.0, 30.0, 0.0])));
    let mut strafe_right = patrol_run;
    strafe_right.velocity = [0.0, -200.0, 0.0];
    let rots = bot_bone_rotation_overrides(&bones, &strafe_right);
    assert!(rots.contains(&(2, [0.0, -30.0, 0.0])));
    assert!(rots.contains(&(3, [0.0, -30.0, 0.0])));

    // Jumping selects `jumping_legs`; deep water selects `swim_3_baked_45grade`.
    let mut jumping = patrol_run;
    jumping.on_ground = false;
    jumping.velocity = [100.0, 0.0, 150.0];
    let slots = bot_animation_slots_full(&actions, &jumping).unwrap();
    assert!(actions[slots[0].action_index].name.eq_ignore_ascii_case(b"jumping_legs"));

    let mut swimming = patrol_run;
    swimming.water_level = 3;
    let slots = bot_animation_slots_full(&actions, &swimming).unwrap();
    assert!(actions[slots[0].action_index].name.eq_ignore_ascii_case(b"swim_3_baked_45grade"));

    // Weapon switch plays `switching_shotgun2`.
    let mut switching = aiming_run;
    switching.switch_remaining = 0.2;
    let slots = bot_animation_slots_full(&actions, &switching).unwrap();
    assert!(actions[slots[1].action_index].name.eq_ignore_ascii_case(b"switching_shotgun2"));
}

#[test]
fn shipped_models_walkback_and_strafe_animate_properly() {
    let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    for name in ["baster", "cat", "lr300", "ron", "soldier", "fatman", "kc_301f", "paul", "rd_600m", "rock_ray"] {
        let filename = format!("{name}.smd");
        let path = find_relative_file_ci(data, &["models", "players", &filename]).unwrap();
        let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&std::fs::read(path).unwrap()).unwrap();
        assert!(mesh.prepare_rigid_player_preview(), "{name}");
        let actions = player_animation_actions(data, name.as_bytes());
        let skeleton = mesh.skeleton.as_ref().unwrap();
        let source = mesh.rigid_source_vertices.as_deref().unwrap();

        let make_params = |vel: [f32; 3], time_sec: f32, aiming: bool, on_ground: bool, water_level: u8| BotAnimParams {
            velocity: vel,
            yaw_deg: 0.0,
            aim_pitch_deg: if aiming { -10.0 } else { 0.0 },
            time_sec,
            fire_age: None,
            aiming,
            active_weapon: 2,
            switch_remaining: 0.0,
            pain_remaining: 0.0,
            on_ground,
            crouching: false,
            water_level,
        };

        // Verify walkback_legs loads, binds, and animates across time with aiming=true.
        let p0 = make_params([-200.0, 0.0, 0.0], 0.1, true, true, 0);
        let p1 = make_params([-200.0, 0.0, 0.0], 0.4, true, true, 0);
        let s0 = bot_animation_slots_full(&actions, &p0).unwrap();
        let s1 = bot_animation_slots_full(&actions, &p1).unwrap();
        assert!(actions[s0[0].action_index].name.eq_ignore_ascii_case(b"walkback_legs"), "{name}");
        let r0 = bot_bone_rotation_overrides(&skeleton.bone_names, &p0);
        let r1 = bot_bone_rotation_overrides(&skeleton.bone_names, &p1);
        let v0 = skeleton.layered_rigid_vertices(source, &actions, &s0, true)
            .unwrap_or_else(|e| panic!("{name} walkback s0 failed: {e}"));
        let m0 = skeleton.layered_pose_matrices_with_rotations(&actions, &s0, true, &r0)
            .unwrap_or_else(|e| panic!("{name} walkback m0 failed: {e}"));
        let m1 = skeleton.layered_pose_matrices_with_rotations(&actions, &s1, true, &r1)
            .unwrap_or_else(|e| panic!("{name} walkback m1 failed: {e}"));
        assert_ne!(m0, m1, "{name} walkback_legs must animate over time");
        assert!(!v0.is_empty());

        // Verify strafe hip overrides actually resolve to L_hip / R_hip.
        let strafe = make_params([0.0, 200.0, 0.0], 0.2, false, true, 0);
        let srots = bot_bone_rotation_overrides(&skeleton.bone_names, &strafe);
        assert_eq!(srots.len(), 2, "{name} should resolve both L_hip and R_hip, got {srots:?}");
    }
}

#[test]
fn demo_animation_tracks_each_actor_and_resets_on_respawn() {
    use crate::engine::demo::object_state::ObjectState;
    let mut actor = ObjectState { number: 17, fields: [0; 54] };
    actor.fields[0] = 2;
    actor.fields[44] = 2;
    let mut other = actor.clone();
    other.number = 18;
    let mut previous = Vec::new();
    for frame in 0..=8 {
        let time = frame as f32 * 0.05;
        let moving = DemoRenderEntity::from_snapshot(
            &actor, "players/ron.smd", [time * 200.0, 0.0, 0.0], 0.0, time, None, None, &mut previous,
        );
        let idle = DemoRenderEntity::from_snapshot(
            &other, "players/ron.smd", [0.0; 3], 0.0, time, None, None, &mut previous,
        );
        previous = vec![moving, idle];
    }
    assert_eq!(previous[0].animation.as_ref().unwrap().leg_state(), LegAnimState::Running);
    assert_eq!(previous[1].animation.as_ref().unwrap().leg_state(), LegAnimState::Staying);
    actor.fields[51] = 1;
    let respawn = DemoRenderEntity::from_snapshot(
        &actor, "players/ron.smd", [90.0, 0.0, 0.0], 0.0, 0.45, None, None, &mut previous,
    );
    assert_eq!(respawn.animation.unwrap().leg_frame(), 0.0);
    other.fields[0] = 0;
    let rigid = DemoRenderEntity::from_snapshot(
        &other, "players/ron.smd", [0.0; 3], 0.0, 0.45, None, None, &mut previous,
    );
    assert!(rigid.animation.is_none());
}

#[test]
fn player_anim_state_resists_knockback_flicker_and_crossfades_smoothly() {
    let mut anim = PlayerAnimState::new(2, 0.0);
    let dt = 1.0 / 30.0;
    let base_in = |vel: [f32; 3], on_ground: bool, jumped: bool, aiming: bool, fired: bool| PlayerAnimInput {
        velocity: vel,
        yaw_deg: 0.0,
        aim_pitch_deg: -12.0,
        active_weapon: 2,
        aiming,
        fired,
        switching: false,
        switch_progress: None,
        on_ground,
        jumped,
        crouching: false,
        water_level: 0,
    };

    // Accelerate forward -> transitions smoothly from Staying to Running.
    for _ in 0..6 {
        anim.step(base_in([240.0, 0.0, 0.0], true, false, true, false), dt);
    }
    assert_eq!(anim.leg_state(), LegAnimState::Running);
    assert!(anim.is_leg_crossfading(), "transition into Running should crossfade");
    for _ in 0..10 {
        anim.step(base_in([240.0, 0.0, 0.0], true, false, true, false), dt);
    }
    let bones = vec![b"Waist".to_vec(), b"Neck".to_vec(), b"L_hip".to_vec(), b"R_hip".to_vec()];
    let rots_run = anim.bone_rotations(&bones);
    let waist_run = rots_run.iter().find(|&&(i, _)| i == 0).unwrap().1;
    assert!((waist_run[0] - 32.76).abs() < 2.0, "running+aiming should apply Waist +32.76°, got {waist_run:?}");

    // 2-tick bullet knockback (upward bump + brief velocity reversal) must NOT blink to Jumping or WalkBack.
    for _ in 0..2 {
        anim.step(base_in([-90.0, 0.0, 75.0], false, false, true, false), dt);
    }
    assert_eq!(anim.leg_state(), LegAnimState::Running, "brief knockback must not snap to Jumping/WalkBack");

    // Sustained backward retreat transitions smoothly to WalkBack, animates continuously,
    // and clears Waist +32.76° (since walkback_legs already rotates _pelvis by +32.76°).
    for _ in 0..8 {
        anim.step(base_in([-220.0, 0.0, 0.0], true, false, true, false), dt);
    }
    assert_eq!(anim.leg_state(), LegAnimState::WalkBack);
    let f0 = anim.leg_frame();
    for _ in 0..12 {
        anim.step(base_in([-220.0, 0.0, 0.0], true, false, true, false), dt);
    }
    let f1 = anim.leg_frame();
    assert!((f1 - f0).abs() > 1.0, "walkback animation must keep advancing (f0={f0}, f1={f1})");
    let rots_back = anim.bone_rotations(&bones);
    let waist_back = rots_back.iter().find(|&&(i, _)| i == 0).map_or([0.0; 3], |&(_, r)| r);
    assert!(waist_back[0].abs() < 2.0, "walkback must not double-twist Waist +32.76°, got {waist_back:?}");

    // Genuine jump enters Jumping and returns on landing.
    anim.step(base_in([120.0, 0.0, 260.0], false, true, false, false), dt);
    assert_eq!(anim.leg_state(), LegAnimState::Jumping);
    for _ in 0..5 {
        anim.step(base_in([120.0, 0.0, -50.0], false, false, false, false), dt);
    }
    anim.step(base_in([200.0, 0.0, 0.0], true, false, false, false), dt);
    assert_eq!(anim.leg_state(), LegAnimState::Running);

    // Firing plays full weapon fire cycle then returns smoothly.
    anim.step(base_in([200.0, 0.0, 0.0], true, false, true, true), dt);
    assert_eq!(anim.upper_state(), UpperAnimState::Firing);
    for _ in 0..15 {
        anim.step(base_in([200.0, 0.0, 0.0], true, false, false, false), dt);
    }
    assert_eq!(anim.upper_state(), UpperAnimState::Running);

    // Verify shipped models evaluate crossfaded poses cleanly without NaN or exploded bounds.
    let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    for name in ["ron", "fatman", "lr300", "cat"] {
        let filename = format!("{name}.smd");
        let path = find_relative_file_ci(data, &["models", "players", &filename]).unwrap();
        let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&std::fs::read(path).unwrap()).unwrap();
        assert!(mesh.prepare_rigid_player_preview(), "{name}");
        let actions = player_animation_actions(data, name.as_bytes());
        let bot_model = LoadedBotModel {
            model: LoadedPickupModel { mesh, texture_id: 0, lighting_diffuse: true, cull_mode: 2 },
            actions,
            weapon_bone: None,
            vertex_group: Vec::new(),
            is_robotic: name == "lr300",
        };
        let mut a = PlayerAnimState::new(2, 0.0);
        for _ in 0..5 {
            a.step(base_in([240.0, 0.0, 0.0], true, false, true, true), dt);
        }
        let (verts, mats) = pose_bot_model_stateful(&bot_model, &a).expect("stateful pose");
        assert!(!verts.is_empty() && !mats.is_empty());
        let max_abs = verts.iter().flatten().fold(0.0f32, |acc, &v| {
            assert!(v.is_finite(), "{name} nonfinite vertex");
            acc.max(v.abs())
        });
        assert!(max_abs < 85.0, "{name} exploded bounds: {max_abs}");
    }
}

#[test]
fn stencil_shadow_edges_weld_seams_and_orient_quads_outward() {
    // Clamping keeps horizontal/upward lights projecting downward onto the floor.
    let horiz = clamp_shadow_light_dir([1.0, 0.0, 0.0]);
    assert!(horiz[2] >= 0.45 && (len3(horiz) - 1.0).abs() < 1e-4);
    let upward = clamp_shadow_light_dir([0.0, 0.0, -1.0]);
    assert!(upward[2] >= 0.99);

    // Closed unit cube centered at origin with CCW outward faces, lit from +Z:
    // top face (+Z) is front-facing, 4 sides and bottom are back-facing -> 4 silhouette edges.
    let verts = [
        [-1.0, -1.0, -1.0], [1.0, -1.0, -1.0], [1.0, 1.0, -1.0], [-1.0, 1.0, -1.0],
        [-1.0, -1.0,  1.0], [1.0, -1.0,  1.0], [1.0, 1.0,  1.0], [-1.0, 1.0,  1.0],
    ];
    let faces: Vec<([u16; 3], [u16; 3])> = vec![
        ([4, 5, 6], [0; 3]), ([4, 6, 7], [0; 3]), // +Z
        ([0, 2, 1], [0; 3]), ([0, 3, 2], [0; 3]), // -Z
        ([0, 1, 5], [0; 3]), ([0, 5, 4], [0; 3]), // -Y
        ([2, 3, 7], [0; 3]), ([2, 7, 6], [0; 3]), // +Y
        ([1, 2, 6], [0; 3]), ([1, 6, 5], [0; 3]), // +X
        ([3, 0, 4], [0; 3]), ([3, 4, 7], [0; 3]), // -X
    ];
    let ldir = [0.0, 0.0, 1.0];
    let edges = collect_stencil_silhouette_edges(&verts, &faces, ldir);
    assert_eq!(edges.len(), 4);
    let e = [-ldir[0] * 10.0, -ldir[1] * 10.0, -ldir[2] * 10.0];
    for (a, b) in edges {
        // Quad rendered as (a, a+e, b+e, b) has outward normal e x (b - a).
        let ba = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let n = cross3(e, ba);
        let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, 0.0];
        assert!(dot3(n, mid) > 0.0, "shadow quad normal {n:?} must point outward from cube at {mid:?}");
    }

    // Shipped player model silhouette edges must be strictly bounded (welded across bone seams).
    let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let path = find_relative_file_ci(Path::new(&data), &["models", "players", "ron.smd"]).unwrap();
    let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&std::fs::read(path).unwrap()).unwrap();
    assert!(mesh.prepare_rigid_player_preview());
    let edges = collect_stencil_silhouette_edges(&mesh.vertices, &mesh.faces, [0.3, 0.2, 0.93]);
    assert!(!edges.is_empty() && edges.len() < mesh.faces.len(), "unexpected edge count {}", edges.len());
}

#[test]
fn mode_pickup_rules_filter_health_and_medipacks_like_og() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mk = |kind| PickupItem {
        entity_slot: None,
        kind,
        origin: [0.0; 3],
        yaw: 0.0,
        model_index: 0,
        respawn_timer: 0.0,
        despawn_timer: None,
        drop_to_floor: false,
        mins: [-10.0, -10.0, 0.0],
        maxs: [10.0, 10.0, 16.0],
    };
    let mut map = load_slv_map("Enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    map.pickups = vec![
        mk(PickupKind::Health { amount: 25, overheal: false }),
        mk(PickupKind::Medipack),
        mk(PickupKind::Ammo { weapon_idx: 2, amount: 10 }),
    ];
    let arcade = WeaponRulesOverrides { tactical_mode: false, ..Default::default() };
    map.apply_mode_pickup_rules(&arcade);
    assert_eq!(map.pickups.len(), 2);
    assert!(map.pickups.iter().any(|p| matches!(p.kind, PickupKind::Health { .. })));
    assert!(!map.pickups.iter().any(|p| matches!(p.kind, PickupKind::Medipack)));

    map.pickups = vec![
        mk(PickupKind::Health { amount: 25, overheal: false }),
        mk(PickupKind::Medipack),
        mk(PickupKind::Ammo { weapon_idx: 2, amount: 10 }),
    ];
    let tactical = WeaponRulesOverrides {
        tactical_mode: true,
        tct_healthitem_in_tactical: false,
        ..Default::default()
    };
    map.apply_mode_pickup_rules(&tactical);
    assert_eq!(map.pickups.len(), 2);
    assert!(!map.pickups.iter().any(|p| matches!(p.kind, PickupKind::Health { .. })));
    assert!(map.pickups.iter().any(|p| matches!(p.kind, PickupKind::Medipack)));
}







#[test]
fn requiem_lift1_applies_entity_origin_offset() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let map = load_slv_map("Requiem", &data.join("Maps"), Some(data), |_| None).unwrap();
    let lift1 = map.lifts.iter().find(|l| l.targetname.as_deref() == Some("lift1")).unwrap();
    assert!((lift1.bounds_min[0] - 223.0).abs() < 1.0 && (lift1.bounds_max[0] - 353.0).abs() < 1.0, "got x={:?}..{:?}", lift1.bounds_min[0], lift1.bounds_max[0]);
    assert!((lift1.bounds_min[1] - 335.0).abs() < 1.0 && (lift1.bounds_max[1] - 449.0).abs() < 1.0, "got y={:?}..{:?}", lift1.bounds_min[1], lift1.bounds_max[1]);
    assert!((lift1.bounds_min[2] - (-9.0)).abs() < 1.0 && (lift1.bounds_max[2] - 5.0).abs() < 1.0, "got z={:?}..{:?}", lift1.bounds_min[2], lift1.bounds_max[2]);
}

#[test]
fn requiem_morph_n04_fixture_loads_wave_deform() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let map = load_slv_map("Requiem", &data.join("Maps"), Some(data), |_| None).unwrap();
    let morph_surfs: Vec<_> = map.surfaces.iter().filter(|s| {
        s.wave_deform.is_some_and(|w| {
            w.kind == crate::renderer::formats::resource::DeformKind::Wave
                && (w.div - 150.0).abs() < 1e-4
                && (w.amp - 1.2).abs() < 1e-4
                && (w.freq - 0.6).abs() < 1e-4
        }) && s.vertices.iter().any(|v| {
            let [x, y, z] = v.position;
            (1110.0..=1260.0).contains(&x)
                && (660.0..=815.0).contains(&y)
                && (500.0..=690.0).contains(&z)
        })
    }).collect();
    assert!(
        !morph_surfs.is_empty(),
        "expected Requiem MorphN04 ceiling fixture surfaces near (1184, 736, 592) to have WaveDeformSpec"
    );
}

#[test]
fn requiem_cremation_doors_start_open_and_conveyor_is_opaque() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let map = load_slv_map("Requiem", &data.join("Maps"), Some(data), |_| None).unwrap();

    // Doors *18 and *19 (spawnflags=1, angle=270/90) start at their open position (pos2)
    // and close back toward the doorway around y=1152..1248.
    let start_open_doors: Vec<_> = map.lifts.iter().filter(|l| {
        (l.spawnflags & 1 != 0) && l.waypoints.is_empty() && l.trigger_min[0] >= 800.0 && l.trigger_max[0] <= 1000.0
    }).collect();
    assert_eq!(start_open_doors.len(), 2, "expected Requiem cremation doors *18 and *19");
    for door in start_open_doors {
        assert!(door.portal_open);
        let t = door.translation();
        let moved_y = t[1].abs();
        assert!(moved_y > 20.0, "expected START_OPEN door to start shifted open, got translation={t:?}");
        // Travel direction points back toward the original doorway (opposite initial shift).
        assert!(t[1] * door.direction[1] < 0.0, "expected START_OPEN direction to close toward doorway");
    }

    // Conveyor ScrollN01 near (1491, 1200, -512) must render in the opaque pass (writes depth)
    // so LavaRed01 below it at z=-544 cannot overwrite it.
    let conveyor_surfs: Vec<_> = map.surfaces.iter().filter(|s| {
        s.tc_mods.iter().any(|m| matches!(m, crate::renderer::formats::resource::TexCoordMod::Scroll(uv) if (uv[1] - 0.6).abs() < 1e-4))
            && s.vertices.iter().any(|v| (v.position[2] - (-512.0)).abs() < 1.0 && v.position[1] >= 1160.0)
    }).collect();
    assert!(!conveyor_surfs.is_empty(), "expected Requiem ScrollN01 conveyor surfaces");
    for surf in conveyor_surfs {
        assert_eq!(surf.blend, SurfaceBlend::Opaque, "ScrollN01 conveyor must be Opaque to write depth over LavaRed01");
    }
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let scroll_tokens = scripts.get("ScrollN01").expect("ScrollN01 effector");
    // The opaque conveyor replaces the lightmap color while retaining depth.
    assert_eq!(recognized_wall_uses_lightmap(scroll_tokens), Some(false));
}

#[test]
fn requiem_casket_train_pushes_or_crushes_player_at_952_1202_neg465() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Requiem", &data.join("Maps"), Some(data), |_| None).unwrap();

    // Find func_train entities in Requiem and print their properties for diagnostics.
    let trains: Vec<_> = map.lifts.iter().enumerate()
        .filter(|(_, l)| !l.waypoints.is_empty())
        .map(|(i, l)| (i, l.bounds_min, l.bounds_max, l.speed, l.damage, l.spawnflags, l.waypoints.len()))
        .collect();
    assert!(!trains.is_empty(), "expected at least one func_train in Requiem");
    // Player eye at (952, 1202, -465) => feet around z = -512 on the Requiem conveyor track.
    let mut feet = [952.0f32, 1202.0, -465.0];
    let mut vel = [0.0f32; 3];
    let mut on_ground = false;
    let mut total_crush = 0i32;
    let mut max_disp = 0.0f32;
    let mut crush_tick = None;
    let dt = 1.0 / 60.0;
    for tick in 0..2400 {
        let s = map.step_lifts(&mut feet, &mut vel, dt);
        map.step_player(&mut feet, &mut vel, &mut on_ground, [0.0, 0.0], false, false, 0.0, dt);
        total_crush += s.crush_damage;
        let dx = feet[0] - 952.0;
        let dy = feet[1] - 1202.0;
        let disp = (dx * dx + dy * dy).sqrt();
        if disp > max_disp { max_disp = disp; }
        if total_crush > 0 && crush_tick.is_none() {
            crush_tick = Some(tick);
        }
        if total_crush >= 100 {
            break;
        }
    }
    let t16 = &map.lifts[16];
    let t15 = &map.lifts[15];
    assert!(
        total_crush > 0 || max_disp > 1.0,
        "expected Requiem casket train to push or crush player standing at (952,1202,-465); t16=(min={:?}, max={:?}, off={}, wp={}), t15=(min={:?}, max={:?}, off={}, wp={}), final_feet={feet:?}, total_crush={total_crush}, max_disp={max_disp}, crush_tick={crush_tick:?}",
        t16.bounds_min, t16.bounds_max, t16.offset, t16.waypoint_idx,
        t15.bounds_min, t15.bounds_max, t15.offset, t15.waypoint_idx
    );
    assert!(
        total_crush >= 100,
        "expected Requiem casket train to crush player for >= 100 dmg (default func_train dmg=100), got total_crush={total_crush}, max_disp={max_disp}, final_feet={feet:?}"
    );
}

#[test]
fn guards_d1_elevator_blocked_damages_and_reverses_up() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("Guards", &data.join("Maps"), Some(data), |_| None).unwrap();

    let d1_idx = map.lifts.iter().position(|l| l.targetname.as_deref() == Some("d1"))
        .expect("expected func_door 'd1' in Guards");
    assert_eq!(map.lifts[d1_idx].damage, 2.0, "OG func_door default dmg is 2.0");

    // Put d1 at its raised endpoint about to descend, with player standing at (2928, 624, -273).
    map.lifts[d1_idx].offset = map.lifts[d1_idx].distance;
    map.lifts[d1_idx].phase = LiftPhase::Waiting(0.05);

    let mut feet = [2928.0f32, 624.0, -273.0];
    let mut vel = [0.0f32; 3];
    let mut on_ground = false;
    let mut total_crush = 0i32;
    let mut hit_count = 0usize;
    let mut min_offset = map.lifts[d1_idx].distance;
    let mut continuous_run_frames = 0usize;
    let mut max_continuous_run_frames = 0usize;
    let dt = 1.0 / 60.0;

    // Simulate ~10 seconds (enough for two full wait/descend/block/reverse cycles).
    for tick in 0..600 {
        let prev_phase = map.lifts[d1_idx].phase;
        let prev_off = map.lifts[d1_idx].offset;
        let s = map.step_lifts(&mut feet, &mut vel, dt);
        map.step_player(&mut feet, &mut vel, &mut on_ground, [0.0, 0.0], false, false, 0.0, dt);
        if s.crush_damage > 0 {
            eprintln!(
                "tick={tick} t={:.2}s prev=({prev_phase:?}, {prev_off:.1}) -> ({:?}, {:.1}) dmg={} moving={} feet={feet:?}",
                tick as f32 * dt, map.lifts[d1_idx].phase, map.lifts[d1_idx].offset, s.crush_damage, s.moving
            );
            total_crush += s.crush_damage;
            hit_count += 1;
        }
        if s.moving {
            continuous_run_frames += 1;
            max_continuous_run_frames = max_continuous_run_frames.max(continuous_run_frames);
        } else {
            continuous_run_frames = 0;
        }
        min_offset = min_offset.min(map.lifts[d1_idx].offset);
    }

    assert!(
        hit_count >= 2,
        "expected repeated block hits at (2928, 624, -273), got hit_count={hit_count}, total_crush={total_crush}, min_offset={min_offset}, final_offset={}, final_phase={:?}, final_feet={feet:?}",
        map.lifts[d1_idx].offset, map.lifts[d1_idx].phase
    );
    assert_eq!(total_crush, (hit_count as i32) * 2, "each d1 block hit should deal 2 damage");
    assert!(
        min_offset > 0.0,
        "d1 should reverse back up on hitting player instead of closing all the way, min_offset={min_offset}"
    );
    assert!(
        max_continuous_run_frames < 400,
        "d1 should pause at top between cycles instead of running continuously, max_continuous_run_frames={max_continuous_run_frames}"
    );
}

#[test]
fn bump_normal_map_builder_and_effector_resolution_match_og() {
    // Constant heightmap yields flat tangent-space normal (0, 0, 1) -> (128, 128, 255, 255).
    let flat = vec![120u8; 4 * 4 * 4];
    let normal_flat = build_heightmap_normal_rgba(4, 4, &flat).unwrap();
    assert_eq!(normal_flat.len(), 4 * 4 * 4);
    assert_eq!(&normal_flat[0..4], &[128, 128, 255, 255]);

    // Step edge increasing in +X yields negative nx (matching -2.0 * dx in 0x2006cd80).
    let mut step = vec![0u8; 4 * 4 * 4];
    for y in 0..4 {
        for x in 2..4 {
            let i = (y * 4 + x) * 4;
            step[i] = 255;
            step[i + 1] = 255;
            step[i + 2] = 255;
            step[i + 3] = 255;
        }
    }
    let normal_step = build_heightmap_normal_rgba(4, 4, &step).unwrap();
    let idx = (1 * 4 + 1) * 4;
    assert!(normal_step[idx] < 120, "expected nx < 0 at +X step edge, got r={}", normal_step[idx]);
    assert_eq!(normal_step[idx + 1], 128, "expected ny == 0 at pure X step edge");
    assert!(normal_step[idx + 2] > 200, "expected positive nz, got b={}", normal_step[idx + 2]);

    // Power-of-two heightmap produces full renormalized mip chain down to 1x1.
    let mips = build_heightmap_normal_mip_chain(4, 4, &step).unwrap();
    assert_eq!(mips.len(), 3);
    assert_eq!((mips[0].0, mips[0].1), (4, 4));
    assert_eq!((mips[1].0, mips[1].1), (2, 2));
    assert_eq!((mips[2].0, mips[2].1), (1, 1));
    assert!(mips[2].2[2] > 200, "1x1 mip normal must remain unit-length positive Z");

    // Shipped _bump effector resolution when test data is available.
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    assert_eq!(
        bump_layer_texture_name("T08/DANG01EK", &scripts).as_deref(),
        Some(b"t08/dang01ek_bump".as_slice())
    );
    assert_eq!(
        bump_layer_texture_name("T10/WATR02C0", &scripts).as_deref(),
        Some(b"t10/watr02c0".as_slice())
    );
    // $AutoPic in EnvN01_bump must resolve to Layer 0's Map (t22/gold01y1), not the effector name.
    assert_eq!(
        bump_layer_texture_name("EnvN01", &scripts).as_deref(),
        Some(b"t22/gold01y1".as_slice())
    );
}

#[test]
fn all_shipped_alphafunc_materials_classify_as_cutout() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let scripts = EffectorScriptIndex::scan_directory(data).unwrap();
    let mut checked = 0usize;
    for (name, tokens) in scripts.definitions() {
        if !tokens.iter().any(|t| t == "alphafunc") {
            continue;
        }
        let classified = classify_material(name.as_bytes(), 0, Some(&scripts));
        if name.eq_ignore_ascii_case("t00/portal") {
            // Editor utility texture is intentionally omitted from world rendering.
            assert_eq!(classified, None);
        } else {
            assert_eq!(
                classified.map(|(_, b)| b),
                Some(SurfaceBlend::Cutout),
                "AlphaFunc material '{name}' should classify as SurfaceBlend::Cutout"
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 84, "expected all 84 shipped AlphaFunc definitions");
}

#[test]
fn bot_progressive_body_blood_thresholds_and_reset() {
    let mut bot = BotActor {
        roster: crate::engine::bot_logic::BotRosterEntry::parse(b"Test m=baster s=3").unwrap(),
        logic: Vec::new(),
        ideal_profile: Default::default(),
        feet: [0.0; 3],
        yaw: 0.0,
        health: 100,
        armor: 0,
        owned_weapons: [true, false, false, false, false, false, false, false, false],
        ammo: [999, 0, 0, 0, 0, 0, 0, 0, 0],
        frags: 0,
        deaths: 0,
        respawn_timer: 0.0,
        velocity: [0.0; 3],
        on_ground: true,
        partial_ground: false,
        knockback_time: 0.,
        landing_time: 0.,
        fire_cooldown: 0.0,
        fire_burst_elapsed: 0.0,
        fire_pause_remaining: 0.0,
        fire_animation_remaining: 0.0,
        aiming: false,
        aim_pitch: 0.0,
        switch_animation_remaining: 0.0,
        reload_sound_timer: None,
        hyperblaster_stop_timer: None,
        active_weapon: 0,
        crouching: false,
        pain_animation_remaining: 0.0,
        anim: PlayerAnimState::default(),
        death_variant: 0,
        death_raw_health: 0,
        pending_voice: None,
        gibbed_now: false,
        gibbed: false,
        drop_weapon_pending: false,
        water_level: 0,
        air_timer: 20.0,
        drown_tick_timer: 0.0,
        underwater_sound_timer: 0.0,
        step_sound_cooldown: 0.0,
        bob_cycle: 0.0,
        pain_voice_cooldown: 0.0,
        patrol_index: 0,
        stuck_time: 0.0,
        patrol_target: None,
        patrol_previous: None,
        strafe_side: false,
        deviation: Default::default(),
        teleport_cooldown: 0.0,
        jumppad_cooldown: 0.0,
        hurt_cooldown: 0.0,
        respawn_button_state: 0,
        hit_location_damage: [0; 4],
        hit_location_bleed: [0; 4],
        bleed_drop_timer: 0.0,
        bleed_accum: 0.0,
        body_group_damage: [0.0; 8],
        body_group_levels: [0; 8],
        patrol_turn: 0,
        dom_recent_points: [None; 3],
        dom_recent_cursor: 0,
        dom_active_point: None,
        dom_last_failed_point: None,
        last_enemy_pos: None,
        last_enemy_lost_time: 0.0,
        ctf_defend_returning: false,
        ctf_defend_timer: 0.0,
        ctf_carrier_defend_target: None,
        item_states: std::collections::HashMap::new(),
        visible_wp_cache: crate::engine::bot_logic::VisibleWaypointsCache::default(),
        active_pickup_target: None,
        find_item_think_timer: 0.0,
        active_nav_path: Vec::new(),
        nav_path_cursor: 0,
        nav_path_target: None,
        walk_recent_clusters: Vec::new(),
        walk_timeout: 0.0,
        combat_target: None,
        combat_target_elapsed: 2.0,
        fighting_pros_target: None,
        ai: Default::default(),
        boomer_timer: 0.0,
        protector_timer: 0.0,
        protector_regen_timer: 0.0,
        fatality_timer: 0.0,
        medipacks: 0,
    };
    // Localized hit to Chest (group 3): below 30 stays level 0.
    bot.add_body_damage(29.0, Some(3));
    assert_eq!(bot.body_group_levels, [0; 8]);
    // Crossing 30 advances only group 3 to level 1 (Blood/bloodlevel1).
    bot.add_body_damage(1.0, Some(3));
    assert_eq!(bot.body_group_levels[3], 1);
    assert_eq!(bot.body_group_levels[0], 0);
    // Crossing 50 advances group 3 to level 2 (Blood/bloodlevel2) and clamps at 100.
    bot.add_body_damage(95.0, Some(3));
    assert_eq!(bot.body_group_levels[3], 2);
    assert!((bot.body_group_damage[3] - 100.0).abs() < 1e-4);
    // Non-localized hit (None, OG hitgroup == -2) updates all groups.
    bot.add_body_damage(35.0, None);
    assert_eq!(bot.body_group_levels, [1, 1, 1, 2, 1, 1, 1, 1]);
    // Respawn reset clears both accumulators and levels.
    bot.reset_body_damage();
    assert_eq!(bot.body_group_damage, [0.0; 8]);
    assert_eq!(bot.body_group_levels, [0; 8]);
}

#[test]
fn shipped_player_model_parses_alias_groups() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    for name in ["baster", "cat", "fatman", "kc_301f", "lr300", "paul", "RD_600M", "Rock_Ray", "ron", "soldier"] {
        let filename = format!("{name}.smd");
        let smd_path = find_relative_file_ci(data, &["models", "players", &filename]).unwrap();
        let bytes = std::fs::read(smd_path).unwrap();
        let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&bytes).unwrap();
        mesh.prepare_rigid_player_preview();
        let skel = mesh.skeleton.as_ref().unwrap();
        let groups = player_alias_groups(data, name.as_bytes(), &skel.bone_names);
        assert!(groups.iter().any(|g| *g == Some(0)), "{name}: expected RLeg group 0");
        assert!(groups.iter().any(|g| *g == Some(3)), "{name}: expected Chest group 3");
        assert!(groups.iter().any(|g| *g == Some(4)), "{name}: expected Head group 4");
    }
    // Straight-ahead shot at ShineNative's PLAYER_EYE_HEIGHT (48.0) must hit Chest (3), not Head (4).
    assert_eq!(hit_group_for_bot_hit([0.0, 0.0, 48.0], [0.0; 3], 0.0, PLAYER_EYE_HEIGHT), 3);
    assert_eq!(hit_group_for_bot_hit([0.0, 0.0, 56.0], [0.0; 3], 0.0, PLAYER_EYE_HEIGHT), 4);
    assert_eq!(hit_group_for_bot_hit([0.0, 0.0, 32.0], [0.0; 3], 0.0, PLAYER_EYE_HEIGHT), 2);
    assert!(matches!(hit_group_for_bot_hit([0.0, 0.0, 15.0], [0.0; 3], 0.0, PLAYER_EYE_HEIGHT), 0 | 1));
}

#[test]
fn weapon_effect_debris_smoke_growth_and_grenade_speed_match_og() {
    assert_eq!(WEAPONS[3].projectile_speed, 700.0);
    let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
    let maps_dir = data_dir.join("Maps");
    let Ok(map) = super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };
    assert!(map.cartridge_model.is_some(), "Cartridge.smd should load");
    assert!(map.debris_model.is_some(), "grenadeDebris.smd should load");

    // Grenade (0x22) spawns 5 debris fragments; Rocket (0x23) spawns 8 along the normal.
    map.spawn_explosion_debris([10.0, 20.0, 30.0], [1.0, 0.0, 0.0], 3);
    assert_eq!(map.debris_fragments.borrow().len(), 5);
    assert!(map.debris_fragments.borrow().iter().all(|f| {
        f.kind == DebrisKind::Debris
            && (f.restitution - 0.3).abs() < 1e-6
            && f.pos[1] == 20.0
            && f.pos[2] == 30.0
            && f.pos[0] >= 11.0
            && f.pos[0] <= 15.0
    }));
    map.spawn_explosion_debris([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 5);
    assert_eq!(map.debris_fragments.borrow().len(), 13);
    map.spawn_explosion_debris([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 6);
    assert_eq!(map.debris_fragments.borrow().len(), 13);

    // Smoke puff growth nibble matches 0x212 (1.0) for projectile smoke and 0xa00 (0.0) for bubbles.
    map.spawn_smoke_puff([0.0; 3], 50.0, 0.0, 1.5);
    map.spawn_bubble_puff([0.0; 3], 0.0);
    let puffs = map.smoke_puffs.borrow();
    assert_eq!(puffs.len(), 2);
    assert!(!puffs[0].is_bubble && (puffs[0].grow_per_frame - 1.0).abs() < 1e-6);
    assert!(puffs[1].is_bubble && (puffs[1].grow_per_frame - 0.0).abs() < 1e-6);
    drop(puffs);

    // Shell casing bounce restitution: 0.4 for bullets (0x10016810), 0.6 for shotgun (0x100163d0).
    map.debris_fragments.borrow_mut().clear();
    map.spawn_shell_casing([0.0; 3], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], false);
    map.spawn_shell_casing([0.0; 3], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], true);
    let frags = map.debris_fragments.borrow();
    assert_eq!(frags.len(), 2);
    assert!((frags[0].restitution - 0.4).abs() < 1e-6);
    assert!((frags[1].restitution - 0.6).abs() < 1e-6);
}

#[test]
fn breakable_object_damage_matches_hitscan_falloff_and_splash() {
    let mut rules = WeaponRulesOverrides::default();
    rules.max_lead_dist = 1800.0;
    rules.lead_dist_factor = 2;

    // Max distances match ServerFireHitscanAndSpawnImpact (0x1011b060).
    assert_eq!(hitscan_max_distance(0, &rules), 1800.0);
    assert_eq!(hitscan_max_distance(2, &rules), 1800.0);
    assert_eq!(hitscan_max_distance(1, &rules), 8192.0);
    assert_eq!(hitscan_max_distance(4, &rules), 8192.0);
    assert_eq!(hitscan_max_distance(7, &rules), 8192.0);

    // Falloff curves for w_lead_dist_factor = 1, 2, 3, 4 at half range (f = 0.5).
    assert!((hitscan_lead_falloff_factor(900.0, 1800.0, 1) - 0.5).abs() < 1e-6);
    assert!((hitscan_lead_falloff_factor(900.0, 1800.0, 2) - 0.75).abs() < 1e-6);
    assert!((hitscan_lead_falloff_factor(900.0, 1800.0, 3) - 0.875).abs() < 1e-6);
    assert!((hitscan_lead_falloff_factor(900.0, 1800.0, 4) - 0.9375).abs() < 1e-6);

    // Truncation matches MSVC _ftol: at dist > 0, Pistol reduces 10 -> 9 and 30 -> 29.
    assert_eq!(hitscan_damage_and_knockback(0, 100.0, 10, 8, &rules), (9, 7));
    assert_eq!(hitscan_damage_and_knockback(0, 100.0, 30, 8, &rules), (29, 7));
    assert_eq!(hitscan_damage_and_knockback(2, 900.0, 14, 8, &rules), (10, 6));
    assert_eq!(hitscan_damage_and_knockback(1, 900.0, 14, 8, &rules), (14, 8));
    assert_eq!(hitscan_damage_and_knockback(4, 3000.0, 120, 12, &rules), (120, 12));

    // Parse w_max_lead_dist and w_lead_dist_factor from script overrides.
    let scr = b".ModGame 'Arcade'\n(\n w_max_lead_dist = 1500\n w_lead_dist_factor = 3\n)\n";
    let parsed = parse_weapon_rules_from_script(scr, "Arcade");
    assert_eq!(parsed.max_lead_dist, 1500.0);
    assert_eq!(parsed.lead_dist_factor, 3);

    let Some(data_dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").map(std::path::PathBuf::from) else { return; };
    let maps_dir = data_dir.join("Maps");
    let Ok(mut map) = super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)) else { return; };

    // Replace breakables with isolated, unoccluded synthetic panels.
    let make_panel = |min: [f32; 3], max: [f32; 3], hp: f32| BreakableBrush {
        model: 99,
        first_node: -1,
        origin: [0.0; 3],
        bounds_min: min,
        bounds_max: max,
        health: hp,
        max_health: hp,
        respawn_time: 0.0,
        respawn_timer: 0.0,
        debris_count: 0,
        target: None,
        sound_start: None,
        broken: false,
    };

    // 1. Arcade Pistol (10 dmg) vs 10-HP screen at dist = 100: survives shot 1 at 1 HP, breaks on shot 2.
    map.surfaces.clear();
    map.collision = CollisionData {
        planes: Vec::new(),
        brush_sides: Vec::new(),
        brushes: Vec::new(),
        leaf_brushes: Vec::new(),
        leaves: Vec::new(),
        nodes: Vec::new(),
    };
    map.patch_collision.clear();
    map.breakables = vec![make_panel([100.0, -32.0, -32.0], [108.0, 32.0, 32.0], 10.0)];
    let (_, broke1) = map.damage_breakable_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1800.0, 10, 0, &rules).unwrap();
    assert!(!broke1);
    assert!((map.breakables[0].health - 1.0).abs() < 1e-6);
    let (_, broke2) = map.damage_breakable_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1800.0, 10, 0, &rules).unwrap();
    assert!(broke2);

    // 2. Tactical Pistol (30 dmg) vs default 30-HP screen at dist = 100: survives shot 1 at 1 HP, breaks on shot 2.
    map.breakables = vec![make_panel([100.0, -32.0, -32.0], [108.0, 32.0, 32.0], 30.0)];
    let (_, broke1) = map.damage_breakable_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1800.0, 30, 0, &rules).unwrap();
    assert!(!broke1);
    assert!((map.breakables[0].health - 1.0).abs() < 1e-6);
    let (_, broke2) = map.damage_breakable_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1800.0, 30, 0, &rules).unwrap();
    assert!(broke2);

    // 3. MachineGun (14 dmg, no falloff) breaks 10-HP screen in 1 hit; Rifle reaches 3000u while Pistol misses past 1800u.
    map.breakables = vec![make_panel([100.0, -32.0, -32.0], [108.0, 32.0, 32.0], 10.0)];
    assert!(map.damage_breakable_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 8192.0, 14, 1, &rules).unwrap().1);
    map.breakables = vec![make_panel([3000.0, -32.0, -32.0], [3008.0, 32.0, 32.0], 50.0)];
    assert!(map.damage_breakable_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], hitscan_max_distance(0, &rules), 10, 0, &rules).is_none());
    assert!(map.damage_breakable_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], hitscan_max_distance(4, &rules), 120, 4, &rules).unwrap().1);

    // 4. Zero damage becomes 0.1 and (0.0, 1.0) HP snaps to 0.0 (ApplyEntityDamageAndKnockback 0x101131e0).
    map.breakables = vec![make_panel([100.0, -32.0, -32.0], [108.0, 32.0, 32.0], 1.0)];
    assert!(map.damage_breakable_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1800.0, 0, 0, &rules).unwrap().1);

    // 5. Splash damage uses true AABB closest-point quadratic falloff (ApplyRadiusDamageToEntities 0x10113e50).
    // Origin at x=50 is 50u from the nearest face (x=100) of [100..108, -32..32, -32..32];
    // radius=100, dmg=40 -> ((100^2 - 50^2) / 100^2) * 40 = 0.75 * 40 = 30.
    map.breakables = vec![
        make_panel([100.0, -32.0, -32.0], [108.0, 32.0, 32.0], 50.0),
        make_panel([200.0, -32.0, -32.0], [208.0, 32.0, 32.0], 10.0),
    ];
    let broken = map.damage_breakables_splash([50.0, 0.0, 0.0], 100.0, 40);
    assert!(broken.is_empty());
    assert!((map.breakables[0].health - 20.0).abs() < 1e-6);
    assert!((map.breakables[1].health - 10.0).abs() < 1e-6);
    let broken2 = map.damage_breakables_splash([50.0, 0.0, 0.0], 100.0, 40);
    assert_eq!(broken2.len(), 1);
    assert!(map.breakables[0].broken);

    // 6. Tactical movement spread (0x1011b0ca..0x1011b19d): non-lead weapons only, Tactical mode only.
    let mut tac_rules = rules.clone();
    tac_rules.tactical_mode = true;
    tac_rules.run_spread = 400.0;
    tac_rules.max_speed = 320.0;
    assert_eq!(hitscan_tactical_spread(1, 350, 350, [160.0, 0.0, 0.0], 320.0, &rules), (350, 350));
    assert_eq!(hitscan_tactical_spread(0, 600, 600, [320.0, 0.0, 0.0], 320.0, &tac_rules), (600, 600));
    assert_eq!(hitscan_tactical_spread(2, 500, 500, [320.0, 0.0, 0.0], 320.0, &tac_rules), (500, 500));
    assert_eq!(hitscan_tactical_spread(1, 350, 350, [160.0, 0.0, 0.0], 320.0, &tac_rules), (550, 550));
    assert_eq!(hitscan_tactical_spread(7, 100, 100, [999.0, 0.0, 0.0], 320.0, &tac_rules), (500, 500));

    // 7. Closest-hit priority: intact glass blocks hitscan from reaching a bot behind it;
    //    lead falloff also applies to bots once the glass is broken.
    let bot_template = BotActor {
        roster: crate::engine::bot_logic::BotRosterEntry::parse(b"Mario m=baster s=5").unwrap(),
        logic: Vec::new(),
        ideal_profile: Default::default(),
        feet: [200.0, 0.0, -24.0],
        yaw: 180.0,
        health: 100,
        armor: 0,
        owned_weapons: [true; 9],
        ammo: [999; 9],
        frags: 0,
        deaths: 0,
        respawn_timer: 0.0,
        velocity: [0.0; 3],
        on_ground: true,
        partial_ground: false,
        knockback_time: 0.,
        landing_time: 0.,
        fire_cooldown: 0.0,
        fire_burst_elapsed: 0.0,
        fire_pause_remaining: 0.0,
        fire_animation_remaining: 0.0,
        aiming: false,
        aim_pitch: 0.0,
        switch_animation_remaining: 0.0,
        reload_sound_timer: None,
        hyperblaster_stop_timer: None,
        active_weapon: 0,
        crouching: false,
        pain_animation_remaining: 0.0,
        anim: PlayerAnimState::default(),
        death_variant: 0,
        death_raw_health: 0,
        pending_voice: None,
        gibbed_now: false,
        gibbed: false,
        drop_weapon_pending: false,
        water_level: 0,
        air_timer: 20.0,
        drown_tick_timer: 0.0,
        underwater_sound_timer: 0.0,
        step_sound_cooldown: 0.0,
        bob_cycle: 0.0,
        pain_voice_cooldown: 0.0,
        patrol_index: 0,
        stuck_time: 0.0,
        patrol_target: None,
        patrol_previous: None,
        strafe_side: false,
        deviation: Default::default(),
        teleport_cooldown: 0.0,
        jumppad_cooldown: 0.0,
        hurt_cooldown: 0.0,
        respawn_button_state: 0,
        hit_location_damage: [0; 4],
        hit_location_bleed: [0; 4],
        bleed_drop_timer: 0.0,
        bleed_accum: 0.0,
        body_group_damage: [0.0; 8],
        body_group_levels: [0; 8],
        patrol_turn: 0,
        dom_recent_points: [None; 3],
        dom_recent_cursor: 0,
        dom_active_point: None,
        dom_last_failed_point: None,
        last_enemy_pos: None,
        last_enemy_lost_time: 0.0,
        ctf_defend_returning: false,
        ctf_defend_timer: 0.0,
        ctf_carrier_defend_target: None,
        item_states: std::collections::HashMap::new(),
        visible_wp_cache: crate::engine::bot_logic::VisibleWaypointsCache::default(),
        active_pickup_target: None,
        find_item_think_timer: 0.0,
        active_nav_path: Vec::new(),
        nav_path_cursor: 0,
        nav_path_target: None,
        walk_recent_clusters: Vec::new(),
        walk_timeout: 0.0,
        combat_target: None,
        combat_target_elapsed: 2.0,
        fighting_pros_target: None,
        ai: Default::default(),
        boomer_timer: 0.0,
        protector_timer: 0.0,
        protector_regen_timer: 0.0,
        fatality_timer: 0.0,
        medipacks: 0,
    };
    map.bots = vec![bot_template];
    map.breakables = vec![make_panel([100.0, -32.0, -32.0], [108.0, 32.0, 32.0], 10.0)];
    let hit1 = map.apply_hitscan_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1800.0, 10, 8, 0, &rules).unwrap();
    assert!(!hit1.hit_actor && hit1.hit_unbroken_breakable && !hit1.broke_now);
    assert_eq!(map.bots[0].health, 100);
    let hit2 = map.apply_hitscan_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1800.0, 10, 8, 0, &rules).unwrap();
    assert!(hit2.broke_now);
    assert_eq!(map.bots[0].health, 100);
    let hit3 = map.apply_hitscan_ray_weapon([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 1800.0, 10, 8, 0, &rules).unwrap();
    assert!(hit3.hit_actor);
    assert_eq!(map.bots[0].health, 91, "Pistol at ~184u must deal 9 dmg after _ftol falloff");

    // 8. Direct SOLID_BSP follow-up damage after splash (Rocket 0x1005f5f0 / HyperBlaster 0x1005e680).
    map.breakables = vec![make_panel([100.0, -32.0, -32.0], [108.0, 32.0, 32.0], 150.0)];
    let broken_after_splash = map.damage_breakables_splash([90.0, 0.0, 0.0], 150.0, 90);
    assert!(broken_after_splash.is_empty());
    assert!(map.damage_breakable_direct_if_alive(0, [90.0, 0.0, 0.0], 90).is_some());
    assert!(map.breakables[0].broken);

    // 9. Sonic shockwave (VolumeBuhhApplyDamageToObjects 0x10061ee0) damages unbroken func_breakable.
    let mut sonic_map = super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)).unwrap();
    let mut sonic_rules = rules.clone();
    sonic_rules.sonic_damage = 200.0;
    let sp = sonic_map.spawn_pos;
    let p_origin = [sp[0], sp[1], sp[2] + 32.0];
    sonic_map.breakables = vec![make_panel(
        [p_origin[0] + 40.0, p_origin[1] - 32.0, p_origin[2] - 32.0],
        [p_origin[0] + 48.0, p_origin[1] + 32.0, p_origin[2] + 32.0],
        5.0,
    )];
    let mut cloud = SonicCloud::new(p_origin, None, &sonic_rules);
    cloud.trace(&sonic_map);
    let sonic_broken = cloud.objects(&mut sonic_map, SonicStage::Damage, &sonic_rules);
    assert_eq!(sonic_broken.len(), 1);
    assert!(sonic_map.breakables[0].broken);

    // 10. Player splash uses ApplyRadiusDamageToEntities (0x10113e50): enemy vs self scaling,
    //     AABB closest-point quadratic falloff, Boomer 2x incoming (not on self), and _ftol.
    let mut self_rules = rules.clone();
    self_rules.tct_self_radius_damage_factor = 0.5;
    let feet = [100.0, 0.0, 0.0];
    // Explosion at x=34 is 50u from player AABB min face (x=84); r=100, dmg=100 -> 0.75 * 100 = 75.
    let (enemy_dmg, enemy_vel, duration) = map.player_splash_damage_and_knockback([34.0, 0.0, 28.0], 100.0, 100, feet, false, false, &self_rules).unwrap();
    assert!((0.05..=0.2).contains(&duration));
    assert_eq!(enemy_dmg, 75);
    assert!(enemy_vel[0] > 0.0);
    let (self_dmg, self_vel, _) = map.player_splash_damage_and_knockback([34.0, 0.0, 28.0], 100.0, 100, feet, true, true, &self_rules).unwrap();
    assert_eq!(self_dmg, 37, "self splash applies 0.5x factor and _ftol (37.5 -> 37), ignoring own Boomer");
    assert!(self_vel[0] > enemy_vel[0], "Arcade self rocket-jump push uses 1600/200 scale");
    let (boomer_enemy_dmg, _, _) = map.player_splash_damage_and_knockback([34.0, 0.0, 28.0], 100.0, 100, feet, false, true, &self_rules).unwrap();
    assert_eq!(boomer_enemy_dmg, 150, "enemy splash doubles incoming damage when player has Boomer");

    // 11. Thick func_breakable does not self-occlude splash when LOS stops before closest face.
    // Find enter.SLV's thick *15 panel (~30u thick) or place a thick breakable directly in front of spawn.
    let mut thick_map = super::load_slv_map("enter.SLV", &maps_dir, Some(&data_dir), |_| Some(1)).unwrap();
    let idx15 = thick_map.breakables.iter().position(|b| b.model == 15).unwrap();
    let b15 = &thick_map.breakables[idx15];
    let face_origin = [b15.bounds_min[0] - 8.0, (b15.bounds_min[1] + b15.bounds_max[1]) * 0.5, (b15.bounds_min[2] + b15.bounds_max[2]) * 0.5];
    let hp_before = b15.health;
    let _ = thick_map.damage_breakables_splash(face_origin, 150.0, 90);
    assert!(thick_map.breakables[idx15].health < hp_before, "thick enter.SLV *15 must not self-occlude splash");
}

#[test]
fn custom_maps_archive_loads_isolated_layers_and_overrides() {
    let Some(base_data_os) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let custom_root = std::path::Path::new("../Shine-archive/custom-maps");
    if !custom_root.is_dir() {
        return;
    }
    let base_data = std::path::Path::new(&base_data_os);
    let packs = crate::engine::custom_maps::discover_custom_maps(&[custom_root.to_path_buf()]);
    assert_eq!(packs.len(), 29, "expected 29 playable custom maps (skipping ht_dm1-source-only)");
    assert!(!packs.iter().any(|p| p.id.eq_ignore_ascii_case("ht_dm1-source-only")));

    // Verify all 29 custom maps load cleanly through DataLayers without error.
    for pack in &packs {
        let layers = pack.data_layers(base_data);
        let map = super::load_slv_map_with_layers(
            &pack.slv_path,
            Some(&layers),
            |_| Some(1),
            None::<fn(&[u8]) -> Option<u32>>,
            0,
            0,
        )
        .unwrap_or_else(|e| panic!("failed to load custom map '{}': {e}", pack.id));
        assert!(map.surface_count > 0, "custom map '{}' has no surfaces", pack.id);
        assert!(map.triangle_count > 0, "custom map '{}' has no triangles", pack.id);
    }

    // Verify per-pack Material overrides (celtic Snow/Dirty, objectx Pol).
    let find = |id: &str| packs.iter().find(|p| p.id.eq_ignore_ascii_case(id)).unwrap();
    let celtic_scripts = EffectorScriptIndex::scan_directories(&find("celtic").data_layers(base_data).roots).unwrap();
    let celtic_mats = super::types::parse_declared_material_sounds(&celtic_scripts);
    assert_eq!(celtic_mats.get("snow").unwrap().footsteps[0], "player/addsteps/footstep_snow_l.wav");
    assert_eq!(celtic_mats.get("dirty").unwrap().footsteps[0], "player/addsteps/footstep_ice_l.wav");
    assert!(!celtic_mats.contains_key("pol"), "objectx material leaked into celtic");

    let objectx_scripts = EffectorScriptIndex::scan_directories(&find("objectx").data_layers(base_data).roots).unwrap();
    let objectx_mats = super::types::parse_declared_material_sounds(&objectx_scripts);
    assert_eq!(objectx_mats.get("pol").unwrap().footsteps[0], "alxsnd/pol_run_1_l.wav");
    assert!(!objectx_mats.contains_key("snow"), "celtic material leaked into objectx");

    // Verify conflicting Nazar/nazar.ses stays strictly isolated per pack.
    let maxroom_scripts = EffectorScriptIndex::scan_directories(&find("maxroom").data_layers(base_data).roots).unwrap();
    let univ_scripts = EffectorScriptIndex::scan_directories(&find("university_dm").data_layers(base_data).roots).unwrap();
    assert!(maxroom_scripts.get("Nazar/WindowMax").is_some(), "maxroom missing Nazar/WindowMax");
    assert!(univ_scripts.get("Nazar/WindowMax").is_none(), "maxroom effector leaked into university_dm");

    // Verify botmap loading works through DataLayers for packs shipping *_rmp.map.
    for id in ["catacombs_ctf", "celtic", "hangar", "objectx", "university_dm"] {
        let pack = find(id);
        assert!(pack.has_botmap, "{id} should detect botmap");
        let layers = pack.data_layers(base_data);
        let nav = super::loader_materials::read_map_or_7z_ci_layered(
            &layers,
            "BotMaps",
            &format!("{}_rmp", pack.map_name),
        );
        assert!(nav.is_some_and(|b| !b.is_empty()), "{id} botmap failed to load via DataLayers");
    }
}

#[test]
fn discover_custom_map_roots_respects_empty_env_override() {
    crate::engine::custom_maps::set_cli_custom_maps_dirs(Vec::new());
    let roots = crate::engine::custom_maps::discover_custom_map_roots_with_env(
        None,
        Some("/CustomMaps"),
        Some(std::ffi::OsStr::new("")),
    );
    assert!(roots.is_empty(), "empty SHINE_CUSTOM_MAPS_DIR should disable auto-discovery");
}

#[test]
fn patrol_graph_parses_breakaway_ledge_drop_points_on_enter() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let rmp_path = data.join("BotMaps").join("enter_rmp.map");
    if !rmp_path.exists() {
        return;
    }
    let bytes = std::fs::read(&rmp_path).expect("read enter_rmp.map");
    let graph = crate::engine::bot_logic::patrol_graph(&bytes).expect("parse enter_rmp.map");
    let by_id = |id: u32| graph.iter().find(|p| p.source_id == id).expect("missing refpoint");
    let rp45 = by_id(45);
    assert!(rp45.has_breakaway);
    assert_eq!(rp45.ledge_points.len(), 16);
    assert!(rp45.ledge_points.iter().all(|lp| lp.facing_bits == 0x40));
    let rp47 = by_id(47);
    assert!(rp47.has_breakaway);
    assert_eq!(rp47.ledge_points.len(), 26);
    assert!(rp47.ledge_points.iter().all(|lp| lp.facing_bits == 0x40));
    assert_eq!(by_id(84).ledge_points.len(), 0);
    assert_eq!(by_id(87).ledge_points.len(), 0);
}

#[test]
fn og_ledge_drop_path_escapes_isolated_breakaway_platform() {
    use crate::engine::bot_logic::{LedgeDropPoint, PatrolPoint};
    let graph = vec![
        // 0: isolated upper platform with a -X (0x40) breakaway ledge drop sample.
        PatrolPoint {
            origin: [200.0, 0.0, 294.0],
            neighbors: vec![1],
            radius: 64.0,
            has_breakaway: true,
            env_point_count: 10,
            ledge_points: vec![LedgeDropPoint {
                origin: [117.0, 0.0, 294.0],
                facing_bits: 0x40,
            }],
            ..Default::default()
        },
        // 1: another isolated upper-platform node (no edge down to lower floor).
        PatrolPoint {
            origin: [240.0, 0.0, 294.0],
            neighbors: vec![0],
            radius: 48.0,
            env_point_count: 10,
            ..Default::default()
        },
        // 2: safe lower landing node.
        PatrolPoint {
            origin: [-90.0, 0.0, 34.0],
            neighbors: vec![3],
            radius: 100.0,
            env_point_count: 50,
            ..Default::default()
        },
        // 3: lower goal node.
        PatrolPoint {
            origin: [-320.0, 0.0, 34.0],
            neighbors: vec![2],
            radius: 80.0,
            env_point_count: 50,
            ..Default::default()
        },
    ];
    let vis = std::collections::HashMap::new();
    let mut seed = 1u32;
    let path = super::sim::find_og_ledge_drop_path(
        &graph,
        &vis,
        [200.0, 0.0, 264.0],
        [-320.0, 0.0, 34.0],
        100,
        800.0,
        320.0,
        320.0,
        2.0,
        &mut seed,
        |_, _| true,
    );
    assert!(path.len() >= 4, "expected [approach, drop_pt, landing, ..., target], got {path:?}");
    let drop_pt = path[1];
    assert!(drop_pt[0] < 117.0 && (drop_pt[2] - 278.0).abs() < 1e-3, "unexpected drop_pt: {drop_pt:?}");
    assert_eq!(path[2], graph[2].origin);
    assert_eq!(*path.last().unwrap(), [-320.0, 0.0, 34.0]);

    // Lethal drop check: with very low HP (20 -> max_fall_dmg = 0), steep fall > 600 u/s is rejected.
    let mut lethal_graph = graph;
    lethal_graph[2].origin[2] = -300.0;
    lethal_graph[3].origin[2] = -300.0;
    let mut seed2 = 1u32;
    let low_hp_path = super::sim::find_og_ledge_drop_path(
        &lethal_graph,
        &vis,
        [200.0, 0.0, 264.0],
        [-320.0, 0.0, -300.0],
        20,
        800.0,
        320.0,
        320.0,
        2.0,
        &mut seed2,
        |_, _| true,
    );
    assert!(low_hp_path.is_empty(), "expected lethal drop rejected at 20 HP, got {low_hp_path:?}");
}

#[test]
fn og_ledge_drop_path_escapes_enter_megahealth_platform() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=1 s=0 n=Baster").unwrap()];
    map.spawn_bots_og_rules(data, &roster, false, false, |_| None);
    assert_eq!(map.bot_patrol_graph.len(), 551);
    let vis = std::collections::HashMap::new();
    let mut fr = 0u8;
    let (path, _) = map.compute_bot_nav_path(
        0,
        [184.4, -422.5, 264.0],
        200,
        1,
        &vis,
        [-320.0, 64.0, 34.0],
        &mut fr,
    );
    assert!(!path.is_empty(), "expected non-empty ledge drop path from enter Megahealth platform");
    assert!(
        path.iter().any(|p| p[0] < 117.0 && p[2] > 200.0),
        "expected drop point west of ledge edge (x < 117, z > 200), got {path:?}"
    );
    assert!(
        path.iter().any(|p| p[2] < 100.0),
        "expected path to transition to lower floor (z < 100), got {path:?}"
    );
}

#[test]
fn og_jump_path_bridges_gap_via_neighbor_and_tmm_dom_cpoint() {
    use crate::engine::bot_logic::PatrolPoint;

    // 1. Synthetic gap: margin to goal node #1 directly is <= -30, while margin to goal's
    //    neighbor #2 is > -30. Verify `find_og_jump_path_to_target` returns
    //    [start, launch_pos, neighbor, goal, target].
    let graph = vec![
        PatrolPoint {
            origin: [0.0, 0.0, 0.0],
            neighbors: vec![],
            has_breakaway: true,
            jump_edge_points: vec![[40.0, 0.0, 0.0]],
            ..Default::default()
        },
        PatrolPoint {
            origin: [340.0, 0.0, -20.0],
            neighbors: vec![2],
            ..Default::default()
        },
        PatrolPoint {
            origin: [260.0, 0.0, -20.0],
            neighbors: vec![1],
            ..Default::default()
        },
    ];
    let target = [340.0, 0.0, -20.0];
    let m_goal = super::sim::calculate_og_jump_height_margin(
        [40.0, 0.0, 0.0],
        graph[1].origin,
        300.0,
        320.0,
        800.0,
    );
    let m_nb = super::sim::calculate_og_jump_height_margin(
        [40.0, 0.0, 0.0],
        graph[2].origin,
        300.0,
        320.0,
        800.0,
    );
    assert!(m_goal <= -30.0, "expected direct goal margin <= -30, got {m_goal}");
    assert!(m_nb > -30.0, "expected neighbor margin > -30, got {m_nb}");
    let vis = std::collections::HashMap::new();
    let mut seed = 1u32;
    let (path, jump_pt) = super::sim::find_og_jump_path_to_target(
        &graph,
        &vis,
        [0.0, 0.0, -30.0],
        target,
        300.0,
        320.0,
        800.0,
        &mut seed,
        |_, _| (false, 1.0),
    );
    assert_eq!(jump_pt, Some([40.0, 0.0, 0.0]));
    assert_eq!(
        path,
        vec![
            [0.0, 0.0, 0.0],
            [40.0, 0.0, 0.0],
            [260.0, 0.0, -20.0],
            [340.0, 0.0, -20.0],
        ]
    );

    // 2. Real tmm_dom map: #57 (-1009.3, 185.3, -177.6) -> control point (-200, 560, -64)
    //    must jump from #344 toward #340 -> #336.
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("tmm_dom", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 n=LR300").unwrap()];
    map.spawn_bots_og_rules(data, &roster, false, false, |_| None);
    let p344 = map.bot_patrol_graph[344].origin;
    let p340 = map.bot_patrol_graph[340].origin;
    let p336 = map.bot_patrol_graph[336].origin;
    let mut seed2 = 1u32;
    let (tmm_path, tmm_jump) = super::sim::find_og_jump_path_to_target(
        &map.bot_patrol_graph,
        &vis,
        [-1009.3, 185.3, -207.6],
        [-200.0, 560.0, -64.0],
        map.movement.jump_speed,
        map.movement.max_speed,
        map.gravity,
        &mut seed2,
        |a, b| {
            map.trace_world_box(a, b, [-16.0, -16.0, -30.0], [16.0, 16.0, 30.0])
                .map_or((true, 0.0), |h| (h.start_solid, h.fraction))
        },
    );
    assert!(
        !tmm_path.is_empty() && tmm_jump.is_some(),
        "expected non-empty jump path on tmm_dom from #57 to (-200,560,-64), got path={tmm_path:?} jump={tmm_jump:?}"
    );
    assert!(
        tmm_path.iter().any(|&p| (p[0] - p344[0]).hypot(p[1] - p344[1]) < 4.0),
        "expected path to pass through #344 {p344:?}, got {tmm_path:?}"
    );
    assert!(
        tmm_path.iter().any(|&p| (p[0] - p340[0]).hypot(p[1] - p340[1]) < 4.0),
        "expected path to land at #340 {p340:?}, got {tmm_path:?}"
    );
    assert!(
        tmm_path.iter().any(|&p| (p[0] - p336[0]).hypot(p[1] - p336[1]) < 4.0),
        "expected path to reach #336 {p336:?}, got {tmm_path:?}"
    );
}

#[test]
fn find_item_cooldown_does_not_fall_through_and_clamps_on_take_item_completion() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=1 s=0 n=Baster").unwrap()];
    map.spawn_bots_og_rules(data, &roster, false, false, |_| None);
    let player = [9000.0, 9000.0, 500.0];

    // Case 1a: active OB_Walk (patrol_target far away) with active_pickup_target == None and
    // find_item_think_timer > 0 must NOT re-run OB_FindItem (must keep timer decaying instead of
    // resetting to 4.0, clamping to 0.2, or selecting an item).
    let bot_feet = map.bots[0].feet;
    let far_wp = map
        .bot_patrol_graph
        .iter()
        .position(|pt| {
            let dx = pt.origin[0] - bot_feet[0];
            let dy = pt.origin[1] - bot_feet[1];
            let dz = pt.origin[2] - bot_feet[2];
            (dx * dx + dy * dy + dz * dz).sqrt() > 200.0
        })
        .expect("enter should have a waypoint > 200u from bot[0]");
    map.bots[0].active_pickup_target = None;
    map.bots[0].patrol_target = Some(far_wp);
    map.bots[0].walk_timeout = 10.0;
    map.bots[0].ctf_defend_returning = false;
    map.bots[0].find_item_think_timer = 3.5;
    map.step_bots(player, true, false, 0.05, None);
    assert!(
        map.bots[0].active_pickup_target.is_none(),
        "OB_FindItem must not fall through while find_item_think_timer > 0"
    );
    assert!(
        map.bots[0].find_item_think_timer < 3.5 && map.bots[0].find_item_think_timer > 3.0,
        "expected timer to decay from 3.5 while OB_Walk is active, got {}",
        map.bots[0].find_item_think_timer
    );

    // Case 1b: idle non-movement objective (no active pickup, no OB_Walk target) must still NOT
    // fall through on the same tick, and must clamp timer to <= 0.2s per GoKuda_Nito_Autorun
    // (0x100bef70) + AICallback_FindItem_event_entry (0x100b86b0).
    map.bots[0].active_pickup_target = None;
    map.bots[0].patrol_target = None;
    map.bots[0].ctf_defend_returning = false;
    map.bots[0].find_item_think_timer = 3.5;
    map.step_bots(player, true, false, 0.05, None);
    assert!(
        map.bots[0].active_pickup_target.is_none(),
        "OB_FindItem must not fall through while find_item_think_timer > 0"
    );
    assert!(
        (map.bots[0].find_item_think_timer - 0.2).abs() < 1e-4,
        "expected GoKuda_Nito_Autorun 0.2s clamp when idle, got {}",
        map.bots[0].find_item_think_timer
    );

    // Case 2: active_pickup_target just disappeared (respawn_timer > 0) while cooldown is 3.5s
    // must clamp timer to <= 0.2s per AICallback_FindItem_CheckChild (0x100b85c0).
    let pickup_origin = map.pickups[0].origin;
    map.pickups[0].respawn_timer = 30.0;
    map.bots[0].active_pickup_target = Some(pickup_origin);
    map.bots[0].find_item_think_timer = 3.5;
    map.step_bots(player, true, false, 0.05, None);
    assert!(
        map.bots[0].active_pickup_target.is_none(),
        "completed pickup target should clear immediately"
    );
    assert!(
        (map.bots[0].find_item_think_timer - 0.2).abs() < 1e-4,
        "expected FindItem_CheckChild 0.2s clamp, got {}",
        map.bots[0].find_item_think_timer
    );
}

#[test]
fn ee_mode_activates_pairs_plays_and_restores_normal_gameplay() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("enter", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Mario t=1 s=0 m=cat n=Cat").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 m=LR300 n=LR300").unwrap(),
    ];
    map.spawn_bots_og_rules(data, &roster, false, false, |_| None);
    assert!(map.bots[0].ideal_profile.has_ee_main);
    assert!(map.bots[1].ideal_profile.has_ee_main);
    assert!(!map.ee_mode_active());

    // Place both bots near each other so they pair/go/wait/play rapidly.
    let spawn0 = map.bots[0].feet;
    map.bots[1].feet = [spawn0[0] + 40.0, spawn0[1], spawn0[2]];

    // Enable exact OG Easter Egg gate: sv_GameType == "sex" && |Developer - PI| < 0.0001.
    map.sv_game_type = "sex".to_string();
    map.developer_cvar = std::f32::consts::PI;
    assert!(map.ee_mode_active());

    let player = [9000.0, 9000.0, 500.0];
    let mut saw_woman_man_roles = false;
    let mut saw_full_weapons = false;
    let mut saw_playing = false;
    let mut t = 1.0f32;
    for _ in 0..800 {
        t += 0.05;
        map.set_sim_time(t);
        let _ = map.step_bots(player, false, false, 0.05, None);
        if map.bots[0].ai.ee.role == crate::engine::ee_logic::EeRole::Woman
            && map.bots[1].ai.ee.role == crate::engine::ee_logic::EeRole::Man
        {
            saw_woman_man_roles = true;
        }
        if map.bots[0].owned_weapons.iter().all(|&w| w) && map.bots[0].ammo[1] >= 200 {
            saw_full_weapons = true;
        }
        if map.bots[0].ai.ee.woman_phase == crate::engine::ee_logic::EeWomanPhase::Playing
            && map.bots[1].ai.ee.man_playing
        {
            saw_playing = true;
            break;
        }
    }
    assert!(saw_woman_man_roles, "expected Cat=Woman and LR300=Man roles");
    assert!(saw_full_weapons, "expected GrantPlayerFullWeaponsAndAmmo");
    assert!(saw_playing, "expected bots to pair, navigate, and enter Playing phase (woman={:?}, man_state={:?})", map.bots[0].ai.ee.woman_phase, map.bots[1].ai.ee.man_state);

    // Disable gate: both bots must cleanly return to Inactive and restore normal AI.
    map.developer_cvar = 0.0;
    assert!(!map.ee_mode_active());
    for _ in 0..10 {
        t += 0.05;
        map.set_sim_time(t);
        let _ = map.step_bots(player, false, false, 0.05, None);
    }
    assert_eq!(map.bots[0].ai.ee.role, crate::engine::ee_logic::EeRole::Inactive);
    assert_eq!(map.bots[1].ai.ee.role, crate::engine::ee_logic::EeRole::Inactive);
    assert_eq!(map.bots[0].ai.ee_hull_radius_override, None);
    assert!(!map.bots[0].ai.ee_no_knockback);
}

#[test]
fn nav_cursor_respects_og_waypoint_center_z_and_tmm_dom_lr300_does_not_stall() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("tmm_dom", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=1 s=0 n=Baster").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 n=LR300").unwrap(),
    ];
    map.spawn_bots_og_rules(data, &roster, false, false, |_| None);

    // 1. Direct cursor check: waypoint at floor_z + 30.0 = -50.0 (floor -80.0) must NOT
    //    be marked reached from feet_z = -112.0 (dz = +32.0 > +20.0).
    let saved_on_ground = map.bots[1].on_ground;
    let mut bot = map.bots.remove(1);
    bot.on_ground = true;
    bot.velocity = [0.0; 3];
    bot.feet = [-239.1, 1008.0, -111.8];
    bot.active_nav_path = vec![[-264.3, 972.8, -50.0], [-207.0, 949.0, -50.0], [-200.0, 560.0, -64.0]];
    bot.nav_path_cursor = 0;
    bot.ai.nav_jump_point = Some([-207.0, 949.0, -50.0]);
    map.advance_nav_path_cursor(&mut bot);
    assert_eq!(bot.nav_path_cursor, 0, "must not advance past +32u ledge node #344 from floor z=-112");

    // Stationary d_xy = 43.3u on the same floor must NOT advance under OG's 32.0u reach radius.
    bot.feet = [-239.1, 1008.0, -80.0];
    map.advance_nav_path_cursor(&mut bot);
    assert_eq!(bot.nav_path_cursor, 0, "must not advance when stationary at d_xy=43.3u > 32.0u");

    // Velocity back-projection advances at d_xy = 43.3u when moving past the waypoint.
    bot.velocity = [200.0, 280.0, 0.0];
    map.advance_nav_path_cursor(&mut bot);
    assert_eq!(bot.nav_path_cursor, 1, "must advance via 0.067s velocity back-projection");

    // Same-floor (+0u) and step-up (+18u) within 32.0u XY (d_xy = 22.3u) must advance.
    bot.velocity = [0.0; 3];
    bot.nav_path_cursor = 0;
    bot.feet = [-250.0, 990.0, -80.0];
    map.advance_nav_path_cursor(&mut bot);
    assert_eq!(bot.nav_path_cursor, 1, "must advance when on same floor within 32.0u of node #344");

    bot.nav_path_cursor = 0;
    bot.feet = [-250.0, 990.0, -98.0]; // dz = +18.0 < +20.0
    map.advance_nav_path_cursor(&mut bot);
    assert_eq!(bot.nav_path_cursor, 1, "must advance on +18u step-up within 32.0u");

    // nav_jump_point must be held while grounded (even at d_xy = 30u) and advance once airborne.
    bot.feet = [-207.0, 979.0, -80.0]; // d_xy = 30u from jp (-207, 949, -50)
    bot.on_ground = true;
    map.advance_nav_path_cursor(&mut bot);
    assert_eq!(bot.nav_path_cursor, 1, "must hold nav_jump_point while grounded so jump trigger fires");
    bot.on_ground = false;
    map.advance_nav_path_cursor(&mut bot);
    assert_eq!(bot.nav_path_cursor, 2, "must advance past nav_jump_point once airborne");

    // Restore LR300 at pinned OG spawn (-1024, 192, -208) for real map stepping check.
    bot.on_ground = saved_on_ground;
    bot.feet = [-1024.0, 192.0, -208.0];
    bot.active_nav_path.clear();
    bot.nav_path_cursor = 0;
    bot.ai.nav_jump_point = None;
    map.bots.push(bot);

    // 2. Real tmm_dom stepping: LR300 must not stall against the ledge at (-207/-264, 1008, -112).
    map.sv_game_type = "DOM".to_string();
    let mut t = 0.0f32;
    let mut max_ledge_stuck = 0.0f32;
    for _ in 0..240 {
        t += 0.05;
        map.set_sim_time(t);
        let _ = map.step_bots([9999.0, 9999.0, 9999.0], false, false, 0.05, None);
        let lr = &map.bots[1];
        if (lr.feet[0] - (-235.0)).abs() < 60.0
            && (lr.feet[1] - 1008.0).abs() < 24.0
            && (lr.feet[2] - (-112.0)).abs() < 12.0
        {
            max_ledge_stuck = max_ledge_stuck.max(lr.stuck_time);
        }
    }
    assert!(
        max_ledge_stuck < 0.5,
        "LR300 stalled at tmm_dom ledge (-207/-264, 1008, -112), max stuck={max_ledge_stuck:.2}s"
    );
}

#[test]
fn dem_dom_bots_climb_ladders_without_detaching() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("dem_dom", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=1 s=0 n=Baster").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 n=LR300").unwrap(),
    ];
    map.spawn_bots_og_rules(data, &roster, true, true, |_| None);

    // 1. Direct cursor guards matching OG `HasBotReachedPathDescriptor` (`0x100d6fd0:50-59`):
    //    - Airborne on a ladder must NOT mark a higher non-ladder exit (#183) reached.
    //    - Airborne off a ladder must NOT mark a ladder node (#913) reached.
    let saved_on_ground = map.bots[1].on_ground;
    let mut test_bot = map.bots.remove(1);
    test_bot.on_ground = false;
    test_bot.feet = [-628.0, -706.5, -310.0];
    assert!(map.player_on_ladder(test_bot.feet), "expected test position to lie on dem_dom ladder");
    test_bot.active_nav_path = vec![[-582.1, -661.4, -268.7], [-628.0, -711.1, -154.0]];
    test_bot.nav_path_cursor = 0;
    map.advance_nav_path_cursor(&mut test_bot);
    assert_eq!(
        test_bot.nav_path_cursor, 0,
        "must not mark higher non-ladder exit #183 reached while climbing airborne on ladder"
    );

    test_bot.feet = [-608.2, -691.3, -215.6];
    assert!(!map.player_on_ladder(test_bot.feet), "expected overshoot position to be off ladder");
    test_bot.active_nav_path = vec![[-628.0, -711.1, -154.0], [-607.1, -763.5, -207.4]];
    test_bot.nav_path_cursor = 0;
    map.advance_nav_path_cursor(&mut test_bot);
    assert_eq!(
        test_bot.nav_path_cursor, 0,
        "must not mark ladder node #913 reached while airborne off ladder"
    );
    test_bot.on_ground = saved_on_ground;
    map.bots.push(test_bot);

    // 2. Real deterministic dem_dom stepping with OG mover frame order and pinned spawns:
    //    both bots must climb their twin ladders onto the upper walkway (z >= -250), and
    //    LR300 must reach the upper DOM control point (0, -712, -224).
    let _rng = super::types::ScopedDeterministicRng::constant(16383);
    let pins = [
        ([1184.0f32, 256.0, -624.0], 190.6f32),
        ([-720.0f32, -1184.0, -624.0], 40.0f32),
    ];
    for (bot, (pos, yaw)) in map.bots.iter_mut().zip(pins) {
        bot.feet = pos;
        bot.yaw = yaw;
        bot.velocity = [0.0; 3];
        bot.on_ground = false;
        bot.active_nav_path.clear();
        bot.nav_path_cursor = 0;
        bot.nav_path_target = None;
        bot.ai.nav_jump_point = None;
    }
    map.sv_game_type = "dom".to_string();
    let mut dummy_feet = [99999.0f32, 99999.0, 99999.0];
    let mut dummy_vel = [0.0f32; 3];
    let rules = WeaponRulesOverrides::default();
    let dt = 0.05f32;
    let mut sim_time = 1.0f32;
    map.set_sim_time(sim_time);
    map.set_lift_time(sim_time);

    let upper_cp = [0.0f32, -712.0, -224.0];
    let mut baster_max_z = f32::NEG_INFINITY;
    let mut lr300_max_z = f32::NEG_INFINITY;
    let mut lr300_min_dist_upper_cp = f32::INFINITY;
    for _ in 0..240 {
        sim_time += dt;
        map.set_sim_time(sim_time);
        map.step_lifts_og_motion(&mut dummy_feet, &mut dummy_vel, dt);
        map.step_rotators_og_motion(&mut dummy_feet, dt);
        let _ = map.step_bots_with_rules_and_projectiles(
            dummy_feet,
            0.0,
            true,
            false,
            dt,
            None,
            &rules,
            &[],
        );
        map.step_lifts_og_triggers(dummy_feet);
        map.step_rotators_og_triggers(dummy_feet);
        map.step_pickups(dummy_feet, 0, 0, dt);
        if !map.dom_points.is_empty() {
            map.step_domination(dummy_feet, false, dt);
        }
        baster_max_z = baster_max_z.max(map.bots[0].feet[2]);
        lr300_max_z = lr300_max_z.max(map.bots[1].feet[2]);
        let d_cp = (0..3)
            .map(|i| (map.bots[1].feet[i] - upper_cp[i]).powi(2))
            .sum::<f32>()
            .sqrt();
        lr300_min_dist_upper_cp = lr300_min_dist_upper_cp.min(d_cp);
    }
    assert!(
        baster_max_z >= -250.0,
        "dem_dom Baster failed to climb ladder onto upper walkway, max_z={baster_max_z:.1}"
    );
    assert!(
        lr300_max_z >= -250.0,
        "dem_dom LR300 failed to climb ladder onto upper walkway, max_z={lr300_max_z:.1}"
    );
    assert!(
        lr300_min_dist_upper_cp <= 64.0,
        "dem_dom LR300 failed to reach upper CP (0,-712,-224), min_dist={lr300_min_dist_upper_cp:.1}"
    );
}

#[test]
fn af_ctf_baster_does_not_backpedal_via_deviation() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=1 s=0 n=Baster").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=2 s=0 n=LR300").unwrap(),
    ];
    let mut ctf = map
        .ctf_bases
        .map(|[b, r]| crate::engine::ctf::CtfMatch::new(b, r))
        .expect("af has CTF bases");
    map.sv_game_type = "ctf".to_string();
    map.spawn_bot_previews(data, &roster, true, |_| None);

    let _rng = super::types::ScopedDeterministicRng::constant(16383);
    let pins = [
        ([-1776.0f32, -320.0, 0.0], 82.0f32),
        ([2128.0f32, 8.0, 256.0], 180.0f32),
    ];
    for (bot, (pos, yaw)) in map.bots.iter_mut().zip(pins) {
        bot.feet = pos;
        bot.yaw = yaw;
        bot.velocity = [0.0; 3];
        bot.on_ground = false;
    }

    let mut dummy_feet = [99999.0f32, 99999.0, 99999.0];
    let mut dummy_vel = [0.0f32; 3];
    let rules = WeaponRulesOverrides::default();
    let dt = 0.05f32;
    let mut sim_time = 1.1f32;
    map.set_sim_time(sim_time);
    map.set_lift_time(sim_time);

    for _ in 0..240 {
        sim_time += dt;
        map.set_sim_time(sim_time);
        map.step_lifts_og_motion(&mut dummy_feet, &mut dummy_vel, dt);
        map.step_rotators_og_motion(&mut dummy_feet, dt);
        let _ = map.step_bots_with_rules_and_projectiles(
            dummy_feet,
            0.0,
            true,
            false,
            dt,
            Some(&ctf),
            &rules,
            &[],
        );
        map.step_lifts_og_triggers(dummy_feet);
        map.step_rotators_og_triggers(dummy_feet);
        map.step_pickups(dummy_feet, 0, 0, dt);
        let actors: Vec<crate::engine::ctf::Actor> = map
            .bots
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let team = match b.roster.option(b"t") {
                    Some(b"1") => crate::engine::ctf::Team::Blue,
                    Some(b"2") => crate::engine::ctf::Team::Red,
                    _ => return None,
                };
                Some(crate::engine::ctf::Actor {
                    id: i + 1,
                    team,
                    position: b.feet,
                    alive: b.health > 0,
                    deaths: b.deaths,
                })
            })
            .collect();
        let _ = ctf.step(&actors, dt);
    }

    assert!(
        map.bots[0].feet[0] > 100.0,
        "af_ctf Baster backpedaled instead of crossing bridge: feet={:?}",
        map.bots[0].feet
    );
}

#[test]
fn requiem_lift1_live_waypoint_does_not_double_add_origin() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut req = load_slv_map("Requiem", &data.join("Maps"), Some(data), |_| None).unwrap();
    req.spawn_bot_previews(data, &[], false, |_| None);
    let wp779 = req
        .bot_patrol_graph
        .iter()
        .find(|p| p.source_id == 779)
        .expect("Requiem #779 on lift1");
    assert_eq!(wp779.cargo_origin, Some([25.5, 19.8, 33.9]));
    let orig = wp779.origin;
    let rest = req.live_waypoint_position(orig);
    assert!(
        (rest[0] - 313.5).abs() < 0.2
            && (rest[1] - 411.8).abs() < 0.2
            && (rest[2] - 29.9).abs() < 0.2,
        "lift1 #779 at rest must be ~[313.5, 411.8, 29.9], got {rest:?}"
    );
    assert!(req.waypoint_on_lift(rest), "lift1 #779 at bottom must be inside lift shaft");

    let lift = req
        .lifts
        .iter_mut()
        .find(|l| l.targetname.as_deref() == Some("lift1"))
        .expect("Requiem lift1");
    lift.offset = 382.0;
    let top = req.live_waypoint_position(orig);
    assert!(
        (top[0] - 313.5).abs() < 0.2
            && (top[1] - 411.8).abs() < 0.2
            && (top[2] - 411.9).abs() < 0.2,
        "lift1 #779 at offset=382 must be ~[313.5, 411.8, 411.9], got {top:?}"
    );
    assert!(req.waypoint_on_lift(top), "lift1 #779 at top must be inside lift shaft");

    // Cross #697 (go1) has stale baked origin.z = 286.5 while cargo_origin.z = 34.5.
    let mut cross = load_slv_map("Cross", &data.join("Maps"), Some(data), |_| None).unwrap();
    cross.spawn_bot_previews(data, &[], false, |_| None);
    let wp697 = cross
        .bot_patrol_graph
        .iter()
        .find(|p| p.source_id == 697)
        .expect("Cross #697 on go1");
    let go1_rest = cross.live_waypoint_position(wp697.origin);
    assert!(
        (go1_rest[2] - 34.5).abs() < 1.0,
        "Cross go1 #697 at rest must use cargo_origin z~34.5 instead of stale baked z=286.5, got {go1_rest:?}"
    );
}

#[test]
fn guards_ctf_base_defender_does_not_stall_idle_after_return() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=kc_301f n=KC").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=LR300 n=LR300").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Ron n=Ron").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"Baster t=2 s=0 m=Paul n=Paul").unwrap(),
    ];
    let dummy_player = [9000.0, 9000.0, 500.0];

    // Part A: direct CTF_BaseDefender_Return release inside 250u must clamp
    // find_item_think_timer to <= 0.2s (CTF_BaseDefender_Check 0x10094ef0 ->
    // SetIdealMainObjective 0x100d1b20 -> GoKuda_Nito_Autorun 0x100bef70 ->
    // FindItem_event_entry 0x100b86b0).
    let mut map = load_slv_map("Guards", &data.join("Maps"), Some(data), |_| None).unwrap();
    let [blue_base, red_base] = map.ctf_bases.unwrap();
    map.sv_game_type = "ctf".to_string();
    map.spawn_bots_og_rules(data, &roster, true, true, |_| None);
    let ctf = crate::engine::ctf::CtfMatch::new(blue_base, red_base);
    map.bots[2].feet = [red_base[0], red_base[1] + 40.0, red_base[2]];
    map.bots[2].ai.ctf_base_defender_active = true;
    map.bots[2].ctf_defend_returning = true;
    map.bots[2].active_pickup_target = None;
    map.bots[2].patrol_target = None;
    map.bots[2].find_item_think_timer = 3.5;
    map.step_bots(dummy_player, true, false, 0.05, Some(&ctf));
    assert!(
        !map.bots[2].ctf_defend_returning,
        "Ron should release CTF_BaseDefender_Return inside 250u of red base"
    );
    assert!(
        map.bots[2].find_item_think_timer <= 0.2 + 1e-4,
        "expected find_item_think_timer <= 0.2 after CTF_BaseDefender_Return release, got {}",
        map.bots[2].find_item_think_timer
    );

    // Part B: 12s deterministic Guards 2v2 simulation (dt = 0.05) matching benchmark loop.
    let mut map = load_slv_map("Guards", &data.join("Maps"), Some(data), |_| None).unwrap();
    let [blue_base, red_base] = map.ctf_bases.unwrap();
    let mut dummy_feet = [9000.0f32, 9000.0, 500.0];
    let mut dummy_vel = [0.0f32; 3];
    let _rng = super::types::ScopedDeterministicRng::constant(16383);
    let dt = 0.05;
    let mut sim_time = 1.0f32;
    map.set_sim_time(sim_time);
    map.set_lift_time(sim_time);
    map.sv_game_type = "ctf".to_string();
    map.spawn_bots_og_rules(data, &roster, true, true, |_| None);
    let mut ctf = crate::engine::ctf::CtfMatch::new(blue_base, red_base);
    let mut idle_ticks = 0usize;
    let mut max_idle_ticks = 0usize;
    let mut speed_sum = 0.0f32;
    let mut speed_samples = 0usize;
    for _ in 0..240 {
        sim_time += dt;
        map.set_sim_time(sim_time);
        map.step_lifts_og_motion(&mut dummy_feet, &mut dummy_vel, dt);
        map.step_rotators_og_motion(&mut dummy_feet, dt);
        map.step_bots(dummy_feet, true, false, dt, Some(&ctf));
        map.step_lifts_og_triggers(dummy_feet);
        map.step_rotators_og_triggers(dummy_feet);
        map.step_pickups(dummy_feet, 0, 0, dt);
        let actors: Vec<crate::engine::ctf::Actor> = map
            .bots
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let team = match b.roster.option(b"t") {
                    Some(b"1") => crate::engine::ctf::Team::Blue,
                    Some(b"2") => crate::engine::ctf::Team::Red,
                    _ => return None,
                };
                Some(crate::engine::ctf::Actor {
                    id: i + 1,
                    team,
                    position: b.feet,
                    alive: b.health > 0,
                    deaths: b.deaths,
                })
            })
            .collect();
        let _ = ctf.step(&actors, dt);
        if sim_time >= 1.5 {
            let ron = &map.bots[2];
            let spd = ron.velocity[0].hypot(ron.velocity[1]);
            speed_sum += spd;
            speed_samples += 1;
            let is_idle = ron.active_pickup_target.is_none()
                && ron.patrol_target.is_none()
                && !ron.ctf_defend_returning
                && spd < 5.0;
            if is_idle {
                idle_ticks += 1;
                max_idle_ticks = max_idle_ticks.max(idle_ticks);
            } else {
                idle_ticks = 0;
            }
        }
    }
    let avg_speed = speed_sum / speed_samples.max(1) as f32;
    assert!(
        max_idle_ticks <= 12,
        "Guards_ctf_2v2 Ron stalled idle for {max_idle_ticks} consecutive ticks ({:.2}s), avg_speed={avg_speed:.1}",
        max_idle_ticks as f32 * dt
    );
    assert!(
        avg_speed >= 180.0,
        "Guards_ctf_2v2 Ron avg_speed too low: {avg_speed:.1} u/s (max_idle_ticks={max_idle_ticks})"
    );
}

#[test]
fn af_staircase_step_probe_prevents_corner_falloff() {
    let Ok(dir) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&dir);
    let mut map = load_slv_map("af", &data.join("Maps"), Some(data), |_| None).unwrap();
    let [blue_base, red_base] = map.ctf_bases.unwrap();
    map.sv_game_type = "ctf".to_string();
    let roster = [
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=kc_301f n=KC").unwrap(),
        crate::engine::bot_logic::BotRosterEntry::parse(b"LR300 t=1 s=0 m=LR300 n=LR300").unwrap(),
    ];
    map.spawn_bots_og_rules(data, &roster, true, true, |_| None);
    let ctf = crate::engine::ctf::CtfMatch::new(blue_base, red_base);
    // Place Blue BaseDefender (KC) at the base of the #69 -> #53 -> #24 staircase.
    map.bots[0].feet = [-1612.1, -291.2, 128.2];
    map.bots[0].yaw = 120.0;
    map.bots[0].velocity = [0.0; 3];
    map.bots[0].on_ground = true;
    map.bots[0].ai.ctf_base_defender_active = true;
    map.bots[0].ctf_defend_returning = true;
    map.bots[0].active_pickup_target = None;
    map.bots[0].patrol_target = None;
    map.bots[0].find_item_think_timer = 4.0;
    map.bots[1].feet = [1000.0, 0.0, 50.0];

    let mut min_z = map.bots[0].feet[2];
    let mut max_z = map.bots[0].feet[2];
    let dt = 1.0 / 30.0;
    let dummy_player = [9000.0, 9000.0, 500.0];
    for _ in 0..180 {
        map.step_bots(dummy_player, true, false, dt, Some(&ctf));
        let z = map.bots[0].feet[2];
        min_z = min_z.min(z);
        max_z = max_z.max(z);
    }
    assert!(
        max_z >= 240.0,
        "KC should climb the #69 -> #53 -> #24 staircase to the Blue flag deck (max_z={max_z:.1}, min_z={min_z:.1}, end={:?})",
        map.bots[0].feet
    );
    assert!(
        min_z >= 100.0,
        "KC fell off the staircase corner (min_z={min_z:.1}, max_z={max_z:.1}, end={:?})",
        map.bots[0].feet
    );
}

#[test]
fn door_target_trigger_spawnflags_match_og_endpoints() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
    if !data.is_dir() { return; }

    for (sf, expected_phase_label) in [
        (0x4000u32, "open_start"),
        (0x1000u32, "open_end"),
        (0x8000u32, "close_start"),
        (0x2000u32, "close_end"),
        (0x0000u32, "open_start"),
    ] {
        let mut map = load_slv_map("Enter", &data, None, |_| None).unwrap();
        let door = &mut map.lifts[0];
        door.automatic = true;
        door.spawnflags = sf;
        door.wait = 0.2;
        door.speed = 200.0;
        door.distance = 100.0;
        door.offset = 0.0;
        door.phase = LiftPhase::Bottom;
        door.target = Some("og_probe_target".to_string());
        door.trigger_min = [-50.0, -50.0, -50.0];
        door.trigger_max = [50.0, 50.0, 50.0];
        door.extra_triggers.clear();

        // Use lift[1] as a toggle/latch observer triggered by "og_probe_target".
        let probe = &mut map.lifts[1];
        probe.automatic = false;
        probe.targetname = Some("og_probe_target".to_string());
        probe.target = None;
        probe.phase = LiftPhase::Bottom;
        probe.offset = 0.0;
        probe.distance = 100.0;
        probe.speed = 1.0;
        probe.wait = 999.0;

        let mut fired_at = Vec::new();
        let mut vel = [0.0f32; 3];
        let mut check_probe = |label: &'static str, m: &mut LoadedMap| {
            if m.lifts[1].phase != LiftPhase::Bottom {
                fired_at.push(label);
                m.lifts[1].phase = LiftPhase::Bottom;
                m.lifts[1].offset = 0.0;
            }
        };

        // 1) Bottom -> Up (open_start)
        let mut feet = [0.0f32, 0.0, 0.0];
        map.step_lifts(&mut feet, &mut vel, 0.1);
        assert_eq!(map.lifts[0].phase, LiftPhase::Up, "sf=0x{sf:x}");
        check_probe("open_start", &mut map);

        // Move player clear, advance Up -> Waiting (open_end)
        feet = [9000.0, 9000.0, 9000.0];
        map.step_lifts(&mut feet, &mut vel, 0.6);
        assert!(matches!(map.lifts[0].phase, LiftPhase::Waiting(_)), "sf=0x{sf:x}");
        check_probe("open_end", &mut map);

        // Advance Waiting -> Down (close_start)
        map.step_lifts(&mut feet, &mut vel, 0.25);
        assert_eq!(map.lifts[0].phase, LiftPhase::Down, "sf=0x{sf:x}");
        check_probe("close_start", &mut map);

        // Advance Down -> Bottom (close_end)
        map.step_lifts(&mut feet, &mut vel, 0.6);
        assert_eq!(map.lifts[0].phase, LiftPhase::Bottom, "sf=0x{sf:x}");
        check_probe("close_end", &mut map);

        assert_eq!(fired_at, vec![expected_phase_label], "sf=0x{sf:x}");
    }
}
