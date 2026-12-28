#[test]
fn submitted_bone_rotation_records_are_bounded_and_additive() {
    let mut bytes = vec![0u8; 60];
    bytes[4..8].copy_from_slice(&2i32.to_le_bytes());
    bytes[8..12].copy_from_slice(&15f32.to_le_bytes());
    bytes[24..28].copy_from_slice(&2i32.to_le_bytes());
    bytes[28..32].copy_from_slice(&(-5f32).to_le_bytes());
    bytes[44..48].copy_from_slice(&(-1i32).to_le_bytes());
    let rotations = super::parse_bone_rotations(&bytes, 3, 3).unwrap();
    assert_eq!(rotations, vec![(2, [15., 0., 0.]), (2, [-5., 0., 0.])]);
    assert!(super::parse_bone_rotations(&bytes, 4, 3).is_err());
    assert!(super::parse_bone_rotations(&bytes, 12, 3).is_err());
    assert!(super::parse_bone_rotations(&bytes, 3, 2).is_err());
    bytes[8..12].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(super::parse_bone_rotations(&bytes, 3, 3).is_err());
}

#[test]
fn layered_running_transition_blends_only_nonzero_tracks() {
    use super::super::sma::{Action, BoneTrack, KeyFrame, PoseSlot};
    let bone = || super::PoseBone { parent: None, flags: 8, base_translation: [0.; 3], base_rotation: [0.; 3] };
    let skeleton = super::Skeleton { positions: vec![], edges: vec![], matrices: vec![],
        vertex_ranges: vec![(0, 1), (1, 1)], bone_bounds: vec![], bone_names: vec![b"root".to_vec(), b"leg".to_vec()],
        first_material: None, common_materials: vec![], bone_materials: vec![], scale: 1., pose_bones: Some(vec![bone(), bone()]),
        bone_joint_influences: vec![], bone_depend_groups: vec![] };
    let track = |name: &[u8], x: f32| BoneTrack { bone_name: name.to_vec(), keys: vec![
        KeyFrame { frame: 0, flags: 0, rotation: [0.; 3], translation: [0., 0., -x] }] };
    let action = |tracks: Vec<BoneTrack>| Action { name: vec![], track_count: tracks.len(), frame_time: None, tracks };
    let actions = vec![action(vec![track(b"root", 2.), track(b"leg", 1.)]),
        action(vec![track(b"root", 0.), track(b"leg", 5.)])];
    let slot = |action_index, frame, blend_mode| PoseSlot { action_index, frame, next_frame: frame,
        flags: 8, blend_mode, fraction: 0., first: 0, last: 10, mode6_progress: None };
    let mut slots = [slot(0, 0, 0), slot(1, 5, 7)];
    let vertices = [[0.; 3]; 2];
    slots[1].blend_mode = 1;
    assert_eq!(skeleton.layered_rigid_vertices(&vertices, &actions, &slots, false).unwrap(),
        vec![[2., 0., 0.], [6., 0., 0.]]);
    let mut root_layer = actions.clone();
    root_layer[1].tracks[0].keys[0].translation = [0., 0., -9.];
    assert_eq!(skeleton.layered_rigid_vertices(&vertices, &root_layer, &slots, false).unwrap()[0], [2., 0., 0.]);
    slots[1].blend_mode = 7;
    assert_eq!(skeleton.layered_rigid_vertices(&vertices, &actions, &slots, false).unwrap(),
        vec![[2., 0., 0.], [3., 0., 0.]]);
    assert_eq!(skeleton.layered_rigid_vertices(&vertices, &actions, &slots, true).unwrap()[0], [0.; 3]);
    slots[1].frame = 10;
    assert_eq!(skeleton.layered_rigid_vertices(&vertices, &actions, &slots, false).unwrap()[1], [5., 0., 0.]);
    slots[1].blend_mode = 6;
    assert_eq!(skeleton.layered_rigid_vertices(&vertices, &actions, &slots, false), Err("invalid mode 6 timing"));
    slots[1].mode6_progress = Some(0.5);
    assert_eq!(skeleton.layered_rigid_vertices(&vertices, &actions, &slots, false).unwrap(), vec![[2., 0., 0.], [3., 0., 0.]]);
    slots[1].mode6_progress = Some(1.0);
    assert_eq!(skeleton.layered_rigid_vertices(&vertices, &actions, &slots, false).unwrap(), vec![[0., 0., 0.], [5., 0., 0.]]);
    slots[1].blend_mode = 7;
    slots[1].last = 0;
    assert_eq!(skeleton.layered_rigid_vertices(&vertices, &actions, &slots, false), Err("zero transition range"));
}

#[test]
fn shared_player_running_layer_samples_when_available() {
    use super::super::{sma::PoseSlot, sms_animation::parse_player_actions, smd::SmdModelData};
    let root = std::path::Path::new("../NMG/HTT/Data/models/players");
    let (model_path, anim_path) = (root.join("kc_301f.smd"), root.join("PlayerAnim.sms"));
    if !model_path.exists() || !anim_path.exists() { return; }
    let model = SmdModelData::parse(&std::fs::read(model_path).unwrap()).unwrap();
    let actions = parse_player_actions(&std::fs::read_to_string(anim_path).unwrap()).unwrap();
    let find = |name: &[u8]| actions.iter().position(|a| a.name.eq_ignore_ascii_case(name)).unwrap();
    let slot = |action_index, frame, blend_mode| PoseSlot { action_index, frame, next_frame: frame + 1,
        flags: 8, blend_mode, fraction: 0.5, first: 0, last: 10, mode6_progress: None };
    let slots = [slot(find(b"staying_legs"), 5, 0), slot(find(b"running_legs"), 5, 7)];
    let vertices = model.skeleton.as_ref().unwrap()
        .layered_rigid_vertices(&model.vertices, &actions, &slots, true).unwrap();
    assert_eq!(vertices.len(), model.vertices.len());
    assert!(vertices.iter().flatten().all(|v| v.is_finite()));
    let standing = [slot(find(b"staying_legs"), 5, 0), slot(find(b"staying_pistol"), 2, 1)];
    let layered = model.skeleton.as_ref().unwrap()
        .layered_rigid_vertices(&model.vertices, &actions, &standing, true).unwrap();
    let skeleton = model.skeleton.as_ref().unwrap();
    let matrices = skeleton.layered_pose_matrices(&actions, &standing, true).unwrap();
    assert_eq!(layered, skeleton.rigid_vertices_from_matrices(&model.vertices, &matrices).unwrap());
    let wrist = skeleton.bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"R_wrist")).unwrap();
    let waist = skeleton.bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"Waist")).unwrap();
    let aimed = skeleton.layered_pose_matrices_with_rotations(&actions, &standing, true,
        &[(waist, [20., 0., 0.]), (waist, [10., 0., 0.])]).unwrap();
    let aimed_once = skeleton.layered_pose_matrices_with_rotations(&actions, &standing, true,
        &[(waist, [30., 0., 0.])]).unwrap();
    assert_ne!(aimed[wrist], matrices[wrist]);
    assert_eq!(aimed, aimed_once);
    let base_matrices = skeleton.layered_pose_matrices(&actions, &standing[..1], true).unwrap();
    assert_ne!(matrices[wrist], base_matrices[wrist]);
    assert_eq!(attachment_matrix(0x1000, wrist as u8, 2, 3, &matrices), Some((2, matrices[wrist])));
    let base = model.skeleton.as_ref().unwrap()
        .layered_rigid_vertices(&model.vertices, &actions, &standing[..1], true).unwrap();
    assert!(layered.iter().zip(&base).any(|(a, b)| a.iter().zip(b).any(|(x, y)| (x - y).abs() > 0.001)));
}

#[test]
fn shipped_running_weapon_layers_sample_on_player_when_available() {
    use super::super::{sma::PoseSlot, sms_animation::parse_player_actions, smd::SmdModelData};
    let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return; };
    let dir = std::path::Path::new(&data).join("models/players");
    let model = SmdModelData::parse(&std::fs::read(dir.join("ron.smd")).unwrap()).unwrap();
    let skeleton = model.skeleton.unwrap();
    let actions = parse_player_actions(&std::fs::read_to_string(dir.join("PlayerAnim.sms")).unwrap()).unwrap();
    let find = |name: &[u8]| actions.iter().position(|a| a.name.eq_ignore_ascii_case(name)).unwrap();
    let slot = |action_index, frame, last, blend_mode| PoseSlot { action_index, frame,
        next_frame: frame + 1, flags: 8, blend_mode, fraction: 0.5,
        first: 0, last, mode6_progress: None };
    let base = slot(find(b"running_legs"), 5, 20, 0);
    for name in [b"running_pistol2".as_slice(), b"running_machinegun", b"running_shotgun2",
                 b"running_glauncher", b"running_rifle", b"running_rlauncher", b"running_blaster", b"running_sonic"] {
        let action = find(name);
        let mut layer = slot(action, 5, 20, 1);
        let first = skeleton.layered_rigid_vertices(&model.vertices, &actions, &[base, layer], true).unwrap();
        layer.frame = 10;
        layer.next_frame = 11;
        let second = skeleton.layered_rigid_vertices(&model.vertices, &actions, &[base, layer], true).unwrap();
        assert!(first.iter().chain(&second).flatten().all(|v| v.is_finite()));
        assert_ne!(first, second, "{:?}", String::from_utf8_lossy(name));
        layer.blend_mode = 7;
        layer.first = if name.eq_ignore_ascii_case(b"running_pistol2") { 0 } else { 20 };
        layer.last = if layer.first == 0 { 20 } else { 30 };
        layer.frame = (layer.first + 1) as u16;
        layer.next_frame = layer.frame + 1;
        assert!(skeleton.layered_pose_matrices(&actions, &[base, layer], true).is_ok());
    }
}

#[test]
fn shipped_firing_transition_and_reset_layers_sample_when_available() {
    use super::super::{sma::PoseSlot, sms_animation::parse_player_actions, smd::SmdModelData};
    let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return; };
    let dir = std::path::Path::new(&data).join("models/players");
    let model = SmdModelData::parse(&std::fs::read(dir.join("ron.smd")).unwrap()).unwrap();
    let skeleton = model.skeleton.unwrap();
    let actions = parse_player_actions(&std::fs::read_to_string(dir.join("PlayerAnim.sms")).unwrap()).unwrap();
    let find = |name: &[u8]| actions.iter().position(|a| a.name.eq_ignore_ascii_case(name)).unwrap();
    let base = PoseSlot { action_index: find(b"staying_legs"), frame: 0, next_frame: 1,
        flags: 8, blend_mode: 0, fraction: 0.5, first: 0, last: 20, mode6_progress: None };
    for (name, transition, repeat) in [
        (b"firing_pistol".as_slice(), 1, 5), (b"firing_machinegun", 5, 26),
        (b"firing_shotgun2", 1, 10), (b"firing_glauncher", 5, 41),
        (b"firing_rifle", 5, 16), (b"firing_rlauncher", 4, 15),
        (b"firing_blaster", 5, 4), (b"firing_sonic", 5, 21)] {
        let action_index = find(name);
        for (last, blend_mode) in [(transition, 7), (repeat, 1)] {
            let layer = PoseSlot { action_index, frame: 0, next_frame: 1, flags: 8,
                blend_mode, fraction: 0.5, first: 0, last, mode6_progress: None };
            let matrices = skeleton.layered_pose_matrices(&actions, &[base, layer], true).unwrap();
            let vertices = skeleton.rigid_vertices_from_matrices(&model.vertices, &matrices).unwrap();
            assert!(vertices.iter().flatten().all(|v| v.is_finite()));
        }
    }
}

#[test]
fn shipped_death_actions_sample_motion_and_corpse_poses_when_available() {
    use super::super::{sma::PoseSlot, sms_animation::parse_player_actions, smd::SmdModelData};
    let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return; };
    let dir = std::path::Path::new(&data).join("models/players");
    let model = SmdModelData::parse(&std::fs::read(dir.join("ron.smd")).unwrap()).unwrap();
    let skeleton = model.skeleton.unwrap();
    let actions = parse_player_actions(&std::fs::read_to_string(dir.join("PlayerAnim.sms")).unwrap()).unwrap();
    for (name, end) in [(b"death_head_hit".as_slice(), 61), (b"death_abdomen_hit", 61),
        (b"back_death1", 41), (b"blow_jump_back", 41), (b"blow_jump_front2", 41), (b"twist_death4", 34)] {
        let index = actions.iter().position(|a| a.name.eq_ignore_ascii_case(name)).unwrap();
        let mut first_pose = None;
        for frame in [0, end / 2, end] {
            let slot = PoseSlot { action_index: index, frame, next_frame: (frame + 1).min(end),
                flags: 8, blend_mode: 0, fraction: 0.5, first: 0, last: end as i32, mode6_progress: None };
            let matrices = skeleton.layered_pose_matrices(&actions, &[slot], true).unwrap();
            let vertices = skeleton.rigid_vertices_from_matrices(&model.vertices, &matrices).unwrap();
            assert!(vertices.iter().flatten().all(|v| v.is_finite()));
            if frame == 0 { first_pose = Some(vertices); }
            else if frame == end {
                assert!(vertices.iter().zip(first_pose.as_ref().unwrap()).any(|(a, b)|
                    a.iter().zip(b).any(|(x, y)| (x - y).abs() > 0.001)));
            }
        }
    }
}

#[test]
fn attachment_selection_rejects_missing_or_invalid_inputs() {
    let identity = [1.,0.,0.,0., 0.,1.,0.,0., 0.,0.,1.,0., 0.,0.,0.,1.];
    assert_eq!(attachment_matrix(0, 0, 1, 2, &[identity]), None);
    assert_eq!(attachment_matrix(0x1000, 0, 0, 2, &[identity]), None);
    assert_eq!(attachment_matrix(0x1000, 0, 2, 2, &[identity]), None);
    assert_eq!(attachment_matrix(0x1000, 1, 1, 2, &[identity]), None);
    let mut bad = identity;
    bad[12] = f32::NAN;
    assert_eq!(attachment_matrix(0x1000, 0, 1, 2, &[bad]), None);
    assert_eq!(attachment_matrix(0x1000, 0, 1, 2, &[identity]), Some((1, identity)));
}

#[test]
fn shipped_attachment_meshes_prepare_when_available() {
    let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return; };
    let directory = std::path::Path::new(&data).join("models/hands");
    for name in ["pistol", "shotgun", "supersonic", "hyperblaster", "elektra",
                 "glauncher", "machinegun", "rifle", "rlauncher"] {
        let path = directory.join(format!("{name}.smd"));
        let mut model = super::super::smd::SmdModelData::parse(&std::fs::read(&path).unwrap()).unwrap();
        assert!(model.prepare_rigid_player_preview(), "{}", path.display());
        assert!(model.vertices.iter().flatten().all(|v| v.is_finite()));
        let skeleton = model.skeleton.as_ref().unwrap();
        let relative = format!("models/hands/{name}.smd");
        let range = skeleton.shipped_hand_flash_range(relative.as_bytes());
        assert!(range.is_some(), "missing shipped flash bone in {name}");
        assert_eq!(skeleton.hidden_attachment_flash_range(relative.as_bytes(), 0), range);
        assert_eq!(skeleton.hidden_attachment_flash_range(relative.as_bytes(), 0x4000), None);
    }
}

#[test]
fn static_attachment_matrices_match_shipped_player_bind_vertices() {
    let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return; };
    let directory = std::path::Path::new(&data).join("models/players");
    for name in ["ron", "kc_301f"] {
        let model = super::super::smd::SmdModelData::parse(
            &std::fs::read(directory.join(format!("{name}.smd"))).unwrap()).unwrap();
        let skeleton = model.skeleton.unwrap();
        let static_vertices = skeleton.rigid_vertices(&model.vertices).unwrap();
        let matrices = skeleton.static_preview_matrices().unwrap();
        let from_matrices = skeleton.rigid_vertices_from_matrices(&model.vertices, &matrices).unwrap();
        for (a, b) in static_vertices.iter().zip(&from_matrices) {
            for (x, y) in a.iter().zip(b) {
                assert!((x - y).abs() < 0.0001, "{name}: {a:?} != {b:?}");
            }
        }
        let wrist = skeleton.bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"R_wrist")).unwrap();
        assert!(attachment_matrix(0x1000, wrist as u8, 1, 2, &matrices).is_some());
        let waist = skeleton.bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"Waist")).unwrap();
        assert_eq!(skeleton.static_preview_matrices_with_rotations(&[]).unwrap(), matrices);
        let zero = skeleton.static_preview_matrices_with_rotations(&[(waist, [0.; 3])]).unwrap();
        for (a, b) in matrices.iter().zip(&zero) {
            for (x, y) in a.iter().zip(b) { assert!((x - y).abs() < 0.0001); }
        }
        let aimed = skeleton.static_preview_matrices_with_rotations(&[(waist, [30., 0., 0.])]).unwrap();
        let twice = skeleton.static_preview_matrices_with_rotations(&[(waist, [10., 0., 0.]), (waist, [20., 0., 0.])]).unwrap();
        assert_eq!(aimed, twice);
        assert_ne!(aimed[wrist], matrices[wrist]);
        assert_ne!(skeleton.rigid_vertices_from_matrices(&model.vertices, &aimed).unwrap(), from_matrices);
        assert!(skeleton.static_preview_matrices_with_rotations(&[(0, [1.; 3])]).is_err());
        assert!(skeleton.static_preview_matrices_with_rotations(&[(waist, [f32::NAN, 0., 0.])]).is_err());
        let mut invalid = skeleton.clone();
        invalid.matrices[wrist][0] = f32::NAN;
        assert!(invalid.static_preview_matrices().is_err());
    }
}

#[test]
fn bind_gimbal_lock_preserves_renderer_angle_in_both_directions() {
    for sign in [-1., 1.] {
        let m = [0.,0.,-sign,0., 0.,1.,0.,0., sign,0.,0.,0., 0.,0.,0.,1.];
        let (_, angles) = super::rigid_bind_components(&m, [0.; 3], 1.).unwrap();
        assert_eq!(angles[1], sign * 89.999_92);
    }
}

#[test]
fn rigid_bind_decomposition_rejects_unsupported_matrices() {
    let mut m = [1.,0.,0.,0., 0.,1.,0.,0., 0.,0.,1.,0., 3.,4.,5.,1.];
    let (pos, rot) = super::rigid_bind_components(&m, [1.,2.,3.], 2.).unwrap();
    assert_eq!(pos, [-16.,-8.,12.]);
    assert_eq!(rot, [0.,0.,0.]);
    m[0] = 2.;
    assert!(super::rigid_bind_components(&m, [0.;3], 1.).is_none());
}

#[test]
fn hand_assets_and_entity_passes_are_distinct() {
    assert!(super::is_hand_model(b"Models\\Hands\\Pistol.SMD"));
    assert!(!super::is_hand_model(b"models/level/pistol.smd"));
    assert!(!super::is_player_model(b"models/hands/pistol.smd"));
    assert!(super::is_first_person_weapon_model(b"Models\\Pistol\\Pistol.SMD"));
    assert!(!super::is_first_person_weapon_model(b"models/level/pistol.smd"));
    assert!(!super::is_first_person_weapon_model(b"models/hands/pistol.smd"));
    assert_eq!(super::preview_entity_pass(0, false), Some(0));
    assert_eq!(super::preview_entity_pass(0x800, false), Some(1));
    assert_eq!(super::preview_entity_pass(0x2000, false), None);
    assert_eq!(super::preview_entity_pass(0x2800, true), Some(1));
}
use super::*;
use super::pose::{inverse_weapon_affine, rigid_bind_components};

fn fixture(cycle: bool) -> Vec<u8> {
    let mut info = vec![0; 0xa8];
    info[0x40..0x44].copy_from_slice(&1u32.to_le_bytes());
    info[0x48..0x4a].copy_from_slice(&2i16.to_le_bytes());
    info[0x4c..0x4e].copy_from_slice(&3i16.to_le_bytes());
    let mut bones = vec![0; 2 * 0x124];
    for i in 0..2 {
        let r = &mut bones[i * 0x124..(i + 1) * 0x124];
        r[0xd8..0xdc].copy_from_slice(&8u32.to_le_bytes());
        for idx in [0, 5, 10, 15] {
            r[0xdc + idx * 4..0xe0 + idx * 4].copy_from_slice(&1f32.to_le_bytes());
        }
    }
    bones[0xc8..0xca].copy_from_slice(&1i16.to_le_bytes());
    bones[0xca..0xcc].copy_from_slice(&1i16.to_le_bytes());
    bones[0x124 + 0x40..0x124 + 0x44].copy_from_slice(&2f32.to_le_bytes());
    if cycle {
        bones[0x124 + 0xc8..0x124 + 0xca].copy_from_slice(&1i16.to_le_bytes());
        bones[0x124 + 0xca..0x124 + 0xcc].copy_from_slice(&2i16.to_le_bytes());
    }
    let children: Vec<u8> = [0i16, 1, 0].into_iter().flat_map(i16::to_le_bytes).collect();
    let sections = [("MModelInfo", info), ("MBones", bones), ("MChilds", children)];
    let mut out = vec![0u8; 20 + 88 * sections.len()];
    out[..4].copy_from_slice(b"SPCK");
    out[4..8].copy_from_slice(&1u32.to_le_bytes());
    out[12..16].copy_from_slice(&(sections.len() as u32).to_le_bytes());
    out[16..20].copy_from_slice(&20u32.to_le_bytes());
    for (i, (name, data)) in sections.into_iter().enumerate() {
        let off = 20 + i * 88;
        out[off..off + name.len()].copy_from_slice(name.as_bytes());
        out[off + 64..off + 68].copy_from_slice(&(data.len() as u32).to_le_bytes());
        let payload_offset = out.len() as u32;
        out[off + 68..off + 72].copy_from_slice(&payload_offset.to_le_bytes());
        let next = if i == 2 { -1 } else { (off + 88) as i32 };
        out[off + 72..off + 76].copy_from_slice(&next.to_le_bytes());
        out.extend_from_slice(&data);
    }
    out
}

#[test]
fn converts_hierarchy_and_rejects_cycles() {
    let skeleton = Skeleton::parse(&fixture(false)).unwrap();
    assert_eq!(skeleton.edges, vec![(0, 1)]);
    assert_eq!(skeleton.positions[1], [0., -2., 0.]);
    assert!(Skeleton::parse(&fixture(true)).is_err());
}

#[test]
fn shipped_skeletons_when_available() {
    let path = std::path::Path::new("../NMG/HTT/Data/models/monk.smd");
    if !path.exists() { return; }
    let skeleton = Skeleton::parse(&std::fs::read(path).unwrap()).unwrap();
    assert!(!skeleton.positions.is_empty());
    assert_eq!(skeleton.edges.len() + 1, skeleton.positions.len());
    assert!(skeleton.positions.iter().flatten().all(|v| v.is_finite()));
}

#[test]
fn weapon_affine_inverse_handles_translation_and_nonorthogonal_axes() {
    let m = [2., 1., 0., 0., 0., 1., 1., 0., 1., 0., 2., 0., -7., 4., 9., 1.];
    let inv = super::inverse_weapon_affine(&m).unwrap();
    for (i, value) in super::smd_pose::mul::<true>(&m, &inv).iter().enumerate() {
        let expected = if i % 5 == 0 { 1. } else { 0. };
        assert!((value - expected).abs() < 1e-6, "element {i}: {value}");
    }
    assert!(super::inverse_weapon_affine(&[0.; 16]).is_none());
}

#[test]
fn shipped_weapon_bind_components_when_available() {
    for name in ["pistol/pistol.smd", "rlauncher/rlauncher.smd", "machinegun/machinegun.smd"] {
        let path = std::path::Path::new("../NMG/HTT/Data/models").join(name);
        if !path.exists() { continue; }
        let skeleton = Skeleton::parse(&std::fs::read(&path).unwrap()).unwrap();
        assert!(skeleton.pose_bones.is_some(), "unsupported bind matrix in {name}");
        let pose = vec![([0.;3], [0.;3]); skeleton.bone_names.len()];
        assert!(pose_matrices(skeleton.pose_bones.as_ref().unwrap(), &pose).is_ok());
    }
}

#[test]
fn shipped_pistol_samples_rigid_action_when_available() {
    let root = std::path::Path::new("../NMG/HTT/Data/models/pistol");
    if !root.join("pistol.smd").exists() { return; }
    let model = super::super::smd::SmdModelData::parse(&std::fs::read(root.join("pistol.smd")).unwrap()).unwrap();
    let actions = super::super::sma::parse_actions(&std::fs::read(root.join("pistol.sma")).unwrap()).unwrap();
    assert_eq!(actions.len(), 1, "the current renderer path supports single-action models");
    let action = actions.iter().find(|a| a.name.eq_ignore_ascii_case(b"pistol")).unwrap();
    let skeleton = model.skeleton.as_ref().unwrap();
    let a = skeleton.animated_rigid_vertices(&model.vertices, action, 50, 51, 0.).unwrap();
    let b = skeleton.animated_rigid_vertices(&model.vertices, action, 51, 52, 0.).unwrap();
    assert_ne!(a, b);
    assert!(a.iter().chain(&b).flatten().all(|v| v.is_finite()));
}

#[test]
fn shipped_elektra_sms_samples_rigid_action_when_available() {
    let root = std::path::Path::new("../NMG/HTT/Data/models/elektra");
    if !root.join("elektra.smd").exists() { return; }
    let descriptor = std::fs::read_to_string(root.join("elektra.txt")).unwrap();
    let basename = super::super::sms_animation::animation_basename(&descriptor).unwrap();
    assert!(basename.eq_ignore_ascii_case("elektra"));
    let text = std::fs::read_to_string(root.join("elektra.sms")).unwrap();
    let actions = super::super::sms_animation::parse_player_actions(&text).unwrap();
    let action = actions.iter().find(|a| a.name.eq_ignore_ascii_case(b"elektra")).unwrap();
    let mut model = super::super::smd::SmdModelData::parse(&std::fs::read(root.join("elektra.smd")).unwrap()).unwrap();
    assert!(model.prepare_rigid_player_preview());
    let skeleton = model.skeleton.as_ref().unwrap();
    let source = model.rigid_source_vertices.as_deref().unwrap();
    let first = skeleton.animated_rigid_vertices(source, action, 0, 1, 0.0).unwrap();
    let later = skeleton.animated_rigid_vertices(source, action, 10, 11, 0.5).unwrap();
    assert_eq!(first.len(), source.len());
    assert_ne!(first, later);
    assert!(first.iter().chain(&later).flatten().all(|v| v.is_finite()));
}

#[test]
fn shipped_gun_actions_sample_interpolated_rigid_vertices_when_available() {
    let root = std::path::Path::new("../NMG/HTT/Data/models");
    if !root.exists() { return; }
    for (weapon, expected_action) in [("pistol", "pistol"), ("machinegun", "machineGun"),
        ("shotgun", "shotgun"), ("glauncher", "GrenadeLauncher"), ("rifle", "Rifle"),
        ("rlauncher", "rlauncher"), ("hyperblaster", "hyperblaster"), ("supersonic", "supersonic")] {
        let dir = root.join(weapon);
        let smd = dir.join(format!("{weapon}.smd"));
        let sma = dir.join(format!("{weapon}.sma"));
        if !smd.exists() || !sma.exists() { continue; }
        let mut model = super::super::smd::SmdModelData::parse(&std::fs::read(&smd).unwrap())
            .unwrap_or_else(|e| panic!("{weapon}: {e}"));
        assert!(model.prepare_rigid_player_preview(), "{weapon}");
        let actions = super::super::sma::parse_actions(&std::fs::read(&sma).unwrap())
            .unwrap_or_else(|e| panic!("{weapon}: {e}"));
        assert_eq!(actions.len(), 1, "{weapon}: unexpected action inventory");
        let action = &actions[0];
        assert_eq!(action.name, expected_action.as_bytes(), "{weapon}");
        assert!(action.frame_time.is_some(), "{weapon}");
        let skeleton = model.skeleton.as_ref().unwrap();
        let source = model.rigid_source_vertices.as_deref().unwrap();
        let render = |frame, next, fraction| skeleton.animated_rigid_vertices(source, action, frame, next, fraction)
            .unwrap_or_else(|e| panic!("{weapon}: {e}"));
        let first = render(0, 1, 0.0);
        let middle = render(10, 11, 0.5);
        let mut state = [0u8; 0x114];
        for (offset, value) in [(0, 1u32), (4, 10), (8, 11), (12, 8),
            (0x28, 1.0f32.to_bits()), (0x2c, 2.0f32.to_bits())] {
            state[0x14 + offset..0x18 + offset].copy_from_slice(&value.to_le_bytes());
        }
        let slots = super::super::sma::parse_pose_slots_at(&state, actions.len(), Some(1.5)).unwrap();
        assert_eq!(slots.len(), 1, "{weapon}");
        let slot = slots[0];
        assert_eq!(slot.blend_mode, 0, "{weapon}");
        assert_eq!(render(slot.frame, slot.next_frame, slot.fraction), middle, "{weapon}");
        for mode in [1u32, 5, 6, 7] {
            state[0x50..0x54].copy_from_slice(&mode.to_le_bytes());
            let slots = super::super::sma::parse_pose_slots_at(&state, actions.len(), Some(1.5)).unwrap();
            let slot = super::super::sma::single_weapon_preview_slot(&slots).unwrap();
            assert_eq!(render(slot.frame, slot.next_frame, slot.fraction), middle, "{weapon}");
        }
        let base = slots[0];
        let layer = super::super::sma::PoseSlot { frame: 10, next_frame: 11,
            first: 0, last: 20, blend_mode: 1, ..base };
        let layered = skeleton.layered_rigid_vertices(source, &actions, &[base, layer], false)
            .unwrap_or_else(|e| panic!("{weapon}: layered mode 1: {e}"));
        assert_ne!(layered, middle, "{weapon}: additive layer made no difference");
        let transition = super::super::sma::PoseSlot { blend_mode: 7, ..layer };
        let blended = skeleton.layered_rigid_vertices(source, &actions, &[base, transition], false)
            .unwrap_or_else(|e| panic!("{weapon}: layered mode 7: {e}"));
        let mode5 = super::super::sma::PoseSlot { blend_mode: 5, ..layer };
        let averaged = skeleton.layered_rigid_vertices(source, &actions, &[base, layer, mode5], false)
            .unwrap_or_else(|e| panic!("{weapon}: layered mode 5: {e}"));
        assert!(layered.iter().chain(&blended).chain(&averaged).flatten().all(|v| v.is_finite()), "{weapon}");
        assert_eq!(first.len(), source.len(), "{weapon}");
        assert!(first.iter().chain(&middle).flatten().all(|v| v.is_finite()), "{weapon}");
        assert_ne!(first, middle, "{weapon}: unchanged sampled poses");
    }
}

#[test]
fn shipped_player_actions_bind_and_sample_when_available() {
    let root = std::path::Path::new("../NMG/HTT/Data/models/players");
    for name in ["ron", "baster", "cat", "lr300", "robo", "soldier"] {
        let smd = root.join(format!("{name}.smd"));
        let sma = root.join(format!("{name}.sma"));
        if !smd.exists() || !sma.exists() { continue; }
        let model = super::super::smd::SmdModelData::parse(&std::fs::read(smd).unwrap()).unwrap();
        let actions = super::super::sma::parse_actions(&std::fs::read(sma).unwrap()).unwrap();
        let skeleton = model.skeleton.as_ref().unwrap();
        for action_name in [b"staying_legs".as_slice(), b"walking_legs", b"running_legs"] {
            let action = actions.iter().find(|a| a.name.eq_ignore_ascii_case(action_name)).unwrap();
            let first = skeleton.animated_rigid_vertices(&model.vertices, action, 0, 1, 0.).unwrap();
            let later = skeleton.animated_rigid_vertices(&model.vertices, action, 10, 11, 0.5).unwrap();
            assert_eq!(first.len(), model.vertices.len(), "{name}");
            assert!(first.iter().chain(&later).flatten().all(|v| v.is_finite()), "{name}");
            assert_ne!(first, later, "{name} {}", String::from_utf8_lossy(action_name));
        }
    }
}

#[test]
fn shipped_player_skeleton_has_vertical_extent() {
    let path = std::path::Path::new("../NMG/HTT/Data/models/players/ron.smd");
    if !path.exists() { return; }
    let skeleton = Skeleton::parse(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(skeleton.first_material.as_deref(), Some(&b"ron_green0"[..]));
    let extent = |axis: usize| {
        let min = skeleton.positions.iter().map(|p| p[axis]).fold(f32::INFINITY, f32::min);
        let max = skeleton.positions.iter().map(|p| p[axis]).fold(f32::NEG_INFINITY, f32::max);
        max - min
    };
    assert!(extent(2) > extent(1), "expected Z-up player skeleton: {:?}", [extent(0), extent(1), extent(2)]);
}

#[test]
fn invalid_archive_is_rejected() {
    assert!(Skeleton::parse(b"not an SMD").is_err());
}

#[test]
fn rigid_vertex_ranges_are_checked_before_use() {
    let mut skeleton = Skeleton::parse(&fixture(false)).unwrap();
    skeleton.vertex_ranges = vec![(0, 1), (0, 1)];
    assert_eq!(skeleton.rigid_vertices(&[[0.; 3]]), Err("overlapping vertex ranges"));
    skeleton.vertex_ranges = vec![(0, 1), (1, 1)];
    assert_eq!(skeleton.rigid_vertices(&[[0.; 3]]), Err("vertex range out of bounds"));
    skeleton.vertex_ranges = vec![(0, 0), (0, 0)];
    assert_eq!(skeleton.rigid_vertices(&[[0.; 3]]), Err("unassigned vertices"));
}

#[test]
fn limits_debug_view_to_player_paths() {
    assert!(is_player_model(b"Players\\Ron.smd"));
    assert!(is_player_model(b"models/players/fatman.smd"));
    assert!(!is_player_model(b"DeskLogo.smd"));
    assert!(!is_player_model(b"level/health25.smd"));
    assert!(!is_player_model(b"hands/rifle.smd"));
}

#[test]
fn shipped_fatman_skinning_applies_joints_and_depends() {
    use super::super::{sma::PoseSlot, sms_animation::parse_player_actions, smd::SmdModelData};
    let root = std::path::Path::new("../NMG/HTT/Data/models/players");
    let model_path = root.join("fatman.smd");
    let anim_path = root.join("PlayerAnim.sms");
    if !model_path.exists() || !anim_path.exists() { return; }
    let model = SmdModelData::parse(&std::fs::read(model_path).unwrap()).unwrap();
    let skeleton = model.skeleton.as_ref().unwrap();
    let joint_count: usize = skeleton.bone_joint_influences.iter().map(Vec::len).sum();
    let depend_count: usize = skeleton.bone_depend_groups.iter().map(Vec::len).sum();
    assert!(joint_count > 0, "expected fatman MJoints/MWeights influences");
    assert!(depend_count > 0, "expected fatman MDepends seam groups");
    let actions = parse_player_actions(&std::fs::read_to_string(anim_path).unwrap()).unwrap();
    let find = |name: &[u8]| actions.iter().position(|a| a.name.eq_ignore_ascii_case(name)).unwrap();
    let slot = |action_index, frame, blend_mode| PoseSlot {
        action_index, frame, next_frame: frame + 1, flags: 8, blend_mode,
        fraction: 0.5, first: 0, last: 10, mode6_progress: None,
    };
    let slots = [slot(find(b"running_legs"), 5, 0), slot(find(b"staying_pistol"), 2, 1)];
    let matrices = skeleton.layered_pose_matrices(&actions, &slots, true).unwrap();
    let rigid = skeleton.rigid_vertices_from_matrices(&model.vertices, &matrices).unwrap();
    let skinned = skeleton.skinned_vertices_from_matrices(&model.vertices, &matrices).unwrap();
    assert_eq!(skinned.len(), rigid.len());
    assert!(skinned.iter().flatten().all(|v| v.is_finite()));
    let moved = rigid.iter().zip(&skinned)
        .filter(|(a, b)| (0..3).any(|k| (a[k] - b[k]).abs() > 1e-4))
        .count();
    assert!(moved > 0, "expected skinning to adjust joint/seam vertices");
    // Check that dependent seam vertices converge tightly in skinned pose.
    let mut max_rigid_gap = 0.0f32;
    let mut max_skinned_gap = 0.0f32;
    let dist = |a: [f32; 3], b: [f32; 3]| {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    };
    for (bone_idx, groups) in skeleton.bone_depend_groups.iter().enumerate() {
        let (first, _) = skeleton.vertex_ranges[bone_idx];
        for group in groups {
            let va_r = rigid[first + group.self_local_vertex];
            let va_s = skinned[first + group.self_local_vertex];
            for &(ob, ol) in &group.others {
                let (of, _) = skeleton.vertex_ranges[ob];
                max_rigid_gap = max_rigid_gap.max(dist(va_r, rigid[of + ol]));
                max_skinned_gap = max_skinned_gap.max(dist(va_s, skinned[of + ol]));
            }
        }
    }
    assert!(max_skinned_gap < max_rigid_gap,
        "expected smaller seam gap after skinning: skinned={max_skinned_gap} rigid={max_rigid_gap}");
}
