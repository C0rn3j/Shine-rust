//! Pickup/flag/bot models, alias groups, hit groups, locomotion clips, and weapon animation specs.

use std::path::Path;
#[cfg(all(test, feature = "frontend"))]
use super::super::loader::find_relative_file_ci;

pub(in crate::frontend::map_view) struct LoadedPickupModel {
    pub(in crate::frontend::map_view) cull_mode: u8,
    pub(in crate::frontend::map_view) mesh: crate::renderer::formats::smd::SmdModelData,
    pub(in crate::frontend::map_view) texture_id: u32,
    pub(in crate::frontend::map_view) lighting_diffuse: bool,
}

pub(in crate::frontend::map_view) struct LoadedFlagModel {
    pub(in crate::frontend::map_view) mesh: crate::renderer::formats::smd::SmdModelData,
    pub(in crate::frontend::map_view) color: [f32; 4],
    pub(in crate::frontend::map_view) chrome_texture_id: u32,
    pub(in crate::frontend::map_view) chrome_alpha: f32,
}

pub(in crate::frontend::map_view) struct LoadedBotModel {
    pub(in crate::frontend::map_view) lods: Vec<(LoadedBotModel, crate::renderer::formats::skeleton::Skeleton)>,
    pub(in crate::frontend::map_view) model: LoadedPickupModel,
    pub(in crate::frontend::map_view) actions: Vec<crate::renderer::formats::sma::Action>,
    /// Override scale for shared `FileAnim` SMS keyframe translations.
    /// Mirrors `RendOGL`'s `OGLSmdAnimationResource::flOwnerScale`
    /// (`LoadSmdAnimationScript` `0x20015d30` / `ParseSmdBoneKeyFrame` `0x2001d000`),
    /// which caches translations scaled by the first model loading the script
    /// (for shipped player models sharing `PlayerAnim`, `baster.smd` = `1.2`).
    pub(in crate::frontend::map_view) anim_scale: Option<f32>,
    pub(in crate::frontend::map_view) weapon_bone: Option<usize>,
    /// Per-vertex alias group index (`0..8`) from the model's `FileAlias` SMS `Group`/`Bone` declarations.
    pub(in crate::frontend::map_view) vertex_group: Vec<Option<usize>>,
    /// True for robotic models (`lr300`), which use electric damage overlays instead of blood.
    pub(in crate::frontend::map_view) is_robotic: bool,
}

pub(in crate::frontend::map_view) fn player_alias_groups(data: &Path, model: &[u8], bones: &[Vec<u8>]) -> Vec<Option<usize>> {
    player_alias_groups_layered(&crate::engine::custom_maps::DataLayers::single(data.to_path_buf()), model, bones)
}

pub(in crate::frontend::map_view) fn player_alias_groups_layered(
    layers: &crate::engine::custom_maps::DataLayers,
    model: &[u8],
    bones: &[Vec<u8>],
) -> Vec<Option<usize>> {
    use crate::renderer::formats::sms_animation::{alias_basename, parse_bone_groups};
    let Some(model_str) = std::str::from_utf8(model).ok() else { return vec![None; bones.len()]; };
    let descriptor = format!("{model_str}.txt");
    let Some(text) = layers.find_relative_file_ci(&["models", "players", &descriptor])
        .and_then(|p| std::fs::read_to_string(p).ok())
    else {
        return vec![None; bones.len()];
    };
    let Some(alias_name) = alias_basename(&text).map(|a| format!("{a}.sms")) else {
        return vec![None; bones.len()];
    };
    let Some(alias_text) = layers.find_relative_file_ci(&["models", "players", &alias_name])
        .and_then(|p| std::fs::read_to_string(p).ok())
    else {
        return vec![None; bones.len()];
    };
    parse_bone_groups(&alias_text, bones)
        .map(|(_, mapping)| mapping)
        .unwrap_or_else(|_| vec![None; bones.len()])
}

/// Map a hit position on a player/bot bounding box to the OG bone alias group index
/// (`0`=RLeg, `1`=LLeg, `2`=Pelvis, `3`=Chest, `4`=Head, `5`=RHand, `6`=LHand).
/// Uses OG `RespawnClientEntity` (`0x10117a80`) `PLAYER_HEIGHT = 64.0` / `nViewheight = 55`
/// thresholds (`< 30.0` legs, `30.0..=51.0` torso/pelvis/arms, `> 51.0` head) so that
/// straight-ahead shots at `ShineNative`'s `PLAYER_EYE_HEIGHT` (`48.0`) hit Chest, not Head.
pub fn hit_group_for_bot_hit(
    hit_pos: [f32; 3],
    feet: [f32; 3],
    yaw_deg: f32,
    view_height: f32,
) -> usize {
    let dz = hit_pos[2] - feet[2];
    let yaw_rad = yaw_deg.to_radians();
    let (sy, cy) = yaw_rad.sin_cos();
    // Local lateral axis (right = forward x up = [sy, -cy, 0] for entity yaw facing [cy, sy, 0]).
    let dx = hit_pos[0] - feet[0];
    let dy = hit_pos[1] - feet[1];
    let right = dx * sy - dy * cy;
    let og_view_height = view_height.max(55.0);
    let leg_top = 30.0 * (og_view_height / 55.0);
    let pelvis_top = 36.0 * (og_view_height / 55.0);
    let chest_top = og_view_height - 4.0;
    if dz < leg_top {
        if right >= 0.0 { 0 } else { 1 } // RLeg / LLeg
    } else if dz < pelvis_top {
        2 // Pelvis
    } else if dz > chest_top {
        4 // Head
    } else if right > 8.0 {
        5 // RHand
    } else if right < -8.0 {
        6 // LHand
    } else {
        3 // Chest
    }
}

pub(in crate::frontend::map_view) fn player_weapon_bone(data: &Path, model: &[u8], bones: &[Vec<u8>]) -> Option<usize> {
    player_weapon_bone_layered(&crate::engine::custom_maps::DataLayers::single(data.to_path_buf()), model, bones)
}

pub(in crate::frontend::map_view) fn player_weapon_bone_layered(
    layers: &crate::engine::custom_maps::DataLayers,
    model: &[u8],
    bones: &[Vec<u8>],
) -> Option<usize> {
    use crate::renderer::formats::sms_animation::{alias_basename, parse_named_bone_aliases, resolve_bone_alias};
    let descriptor = format!("{}.txt", std::str::from_utf8(model).ok()?);
    let text = std::fs::read_to_string(layers.find_relative_file_ci(&["models", "players", &descriptor])?).ok()?;
    let alias = format!("{}.sms", alias_basename(&text)?);
    let text = std::fs::read_to_string(layers.find_relative_file_ci(&["models", "players", &alias])?).ok()?;
    resolve_bone_alias(&parse_named_bone_aliases(&text).ok()?, bones, b"Weapon")
}

// Prefer the model's compiled actions; some shipped players only have the
// FileAnim text script named by their descriptor.
pub(in crate::frontend::map_view) fn player_animation_actions(data: &Path, model: &[u8]) -> Vec<crate::renderer::formats::sma::Action> {
    player_animation_actions_layered(&crate::engine::custom_maps::DataLayers::single(data.to_path_buf()), model)
}

pub(in crate::frontend::map_view) fn player_animation_actions_layered(
    layers: &crate::engine::custom_maps::DataLayers,
    model: &[u8],
) -> Vec<crate::renderer::formats::sma::Action> {
    player_animation_actions_and_scale_layered(layers, model).0
}

pub(in crate::frontend::map_view) fn player_animation_actions_and_scale_layered(
    layers: &crate::engine::custom_maps::DataLayers,
    model: &[u8],
) -> (Vec<crate::renderer::formats::sma::Action>, Option<f32>) {
    use crate::renderer::formats::{sma::parse_actions, sms_animation::{animation_basename, parse_player_actions}};
    let Ok(name) = std::str::from_utf8(model) else { return (Vec::new(), None) };
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return (Vec::new(), None);
    }
    let compiled = format!("{name}.sma");
    if let Some(actions) = layers.find_relative_file_ci(&["models", "players", &compiled])
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| parse_actions(&bytes).ok())
        .filter(|actions| !actions.is_empty())
    {
        return (actions, None);
    }
    let descriptor = format!("{name}.txt");
    let Some(text) = layers.find_relative_file_ci(&["models", "players", &descriptor])
        .and_then(|path| std::fs::read_to_string(path).ok()) else { return (Vec::new(), None) };
    let Some(basename) = animation_basename(&text) else { return (Vec::new(), None) };
    let script = format!("{basename}.sms");
    let actions = layers.find_relative_file_ci(&["models", "players", &script])
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| parse_player_actions(&text).ok())
        .unwrap_or_default();
    // OG caches `PlayerAnim.sms` with `flOwnerScale` from the first player model
    // that references it (`baster.smd` = 1.2 in shipped DM / EffectLab).
    let shared_scale = if basename.eq_ignore_ascii_case("PlayerAnim") && !actions.is_empty() {
        layers.find_relative_file_ci(&["models", "players", "baster.smd"])
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| crate::renderer::formats::smd::SmdModelData::parse(&bytes).ok())
            .map(|mesh| mesh.scale)
            .filter(|s| s.is_finite() && *s > 0.0)
    } else {
        None
    };
    (actions, shared_scale)
}

#[cfg(test)]
#[test]
pub(in crate::frontend::map_view) fn bot_locomotion_samples_shipped_player_actions() {
    let root = std::path::Path::new("../NMG/HTT/Data/models/players");
    for name in ["ron", "baster", "cat", "lr300", "robo", "soldier"] {
        let smd = root.join(format!("{name}.smd"));
        let sma = root.join(format!("{name}.sma"));
        if !smd.exists() || !sma.exists() { continue; }
        let mesh = crate::renderer::formats::smd::SmdModelData::parse(&std::fs::read(smd).unwrap()).unwrap();
        let actions = crate::renderer::formats::sma::parse_actions(&std::fs::read(sma).unwrap()).unwrap();
        let skeleton = mesh.skeleton.as_ref().unwrap();
        for (speed, expected) in [(0.0, b"staying_legs".as_slice()),
            (100.0, b"walking_legs"), (250.0, b"running_legs")] {
            let (action, frame, next, fraction) = bot_animation_sample(&actions, [speed, 0.0, 0.0], 0.35).unwrap();
            assert!(action.name.eq_ignore_ascii_case(expected));
            let pose = skeleton.animated_world_rigid_vertices(&mesh.vertices, action, frame, next, fraction).unwrap();
            assert_eq!(pose.len(), mesh.vertices.len());
            assert!(pose.iter().flatten().all(|v| v.is_finite()));
            let slots = bot_animation_slots(&actions, [speed, 0.0, 0.0], 0.35, None, 0, 0.0).unwrap();
            assert_eq!(slots.len(), 2, "{name}");
            let layered = skeleton.layered_rigid_vertices(&mesh.vertices, &actions, &slots, true).unwrap();
            assert_eq!(layered.len(), pose.len());
            assert_ne!(layered, pose, "{name}");
            let firing = bot_animation_slots(&actions, [speed, 0.0, 0.0], 0.35, Some(0.06), 0, 0.0).unwrap();
            assert_eq!(firing.len(), 2);
            assert!(actions[firing[1].action_index].name.eq_ignore_ascii_case(b"firing_pistol"));
            let fired = skeleton.layered_rigid_vertices(&mesh.vertices, &actions, &firing, true).unwrap();
            assert_ne!(fired, layered, "{name}");
        }
        let start = bot_death_slot(&actions, 0.0, 2).expect("shipped death action");
        let end = bot_death_slot(&actions, 1000.0, 2).unwrap();
        assert_eq!((end.frame, end.next_frame, end.fraction), (41, 41, 0.0));
        let initial = skeleton.layered_rigid_vertices(&mesh.vertices, &actions, &[start], true).unwrap();
        let corpse = skeleton.layered_rigid_vertices(&mesh.vertices, &actions, &[end], true).unwrap();
        assert_ne!(initial, corpse, "{name}");
        assert!(corpse.iter().flatten().all(|v| v.is_finite()));
        assert!(bot_death_slot(&actions, f32::NAN, 2).is_none());
        assert!(bot_death_slot(&actions, -1.0, 2).is_none());
        assert!(bot_animation_sample(&actions, [0.0; 3], f32::NAN).is_none());
    }
}

#[cfg(test)]
#[test]
pub(in crate::frontend::map_view) fn bot_pistol_attachment_follows_shipped_weapon_alias() {
    let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    let player_dir = data.join("models/players");
    let mesh = crate::renderer::formats::smd::SmdModelData::parse(
        &std::fs::read(player_dir.join("ron.smd")).unwrap()).unwrap();
    let skeleton = mesh.skeleton.as_ref().unwrap();
    let bone = player_weapon_bone(data, b"ron", &skeleton.bone_names).unwrap();
    assert!(skeleton.bone_names[bone].eq_ignore_ascii_case(b"R_wrist"));
    let actions = crate::renderer::formats::sma::parse_actions(
        &std::fs::read(player_dir.join("ron.sma")).unwrap()).unwrap();
    let first = bot_animation_slots(&actions, [0.0; 3], 0.0, None, 0, 0.0).unwrap();
    let firing = bot_animation_slots(&actions, [0.0; 3], 0.0, Some(0.06), 0, 0.0).unwrap();
    let idle = skeleton.layered_pose_matrices(&actions, &first, true).unwrap()[bone];
    let firing = skeleton.layered_pose_matrices(&actions, &firing, true).unwrap()[bone];
    assert_ne!(idle, firing);
    assert!(firing.iter().all(|v| v.is_finite()));
    assert!(player_weapon_bone(data, b"missing", &skeleton.bone_names).is_none());
    let mut pistol = crate::renderer::formats::smd::SmdModelData::parse(
        &std::fs::read(data.join("models/hands/pistol.smd")).unwrap()).unwrap();
    assert!(pistol.prepare_rigid_player_preview());
    assert!(pistol.skeleton.as_ref().unwrap().shipped_hand_flash_range(b"hands/pistol.smd").is_some());
}

#[cfg(all(test, feature = "frontend"))]
#[test]
pub(in crate::frontend::map_view) fn shipped_players_load_actions_and_animate_without_compiled_sma() {
    let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
    let data = Path::new(&data);
    for name in ["fatman", "kc_301f", "paul", "rd_600m", "rock_ray", "lr300"] {
        let filename = format!("{name}.smd");
        let path = find_relative_file_ci(data, &["models", "players", &filename]).unwrap();
        let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&std::fs::read(path).unwrap()).unwrap();
        assert!(mesh.prepare_rigid_player_preview(), "{name}");
        let actions = player_animation_actions(data, name.as_bytes());
        assert!(!actions.is_empty(), "{name}");
        let skeleton = mesh.skeleton.as_ref().unwrap();
        let source = mesh.rigid_source_vertices.as_deref().unwrap();
        let idle = bot_animation_slots(&actions, [0.0; 3], 0.35, None, 0, 0.0).unwrap();
        let running = bot_animation_slots(&actions, [250.0, 0.0, 0.0], 0.35, None, 0, 0.0).unwrap();
        let pose = |slots: &[crate::renderer::formats::sma::PoseSlot]| {
            skeleton.layered_rigid_vertices(source, &actions, slots, true).unwrap()
        };
        let idle = pose(&idle);
        let running = pose(&running);
        assert_ne!(idle, running, "{name}");
        assert!(running.iter().flatten().all(|v| v.is_finite()), "{name}");
        let death = bot_death_slot(&actions, 0.5, 2).unwrap();
        assert!(pose(&[death]).iter().flatten().all(|v| v.is_finite()), "{name}");
        assert!(player_weapon_bone(data, name.as_bytes(), &skeleton.bone_names).is_some(), "{name}");
    }
    assert!(player_animation_actions(data, b"../fatman").is_empty());
}

// Native preview: choose a leg action from horizontal velocity, looping over
// the keys actually present. This is not the original action state machine.
#[cfg(test)]
pub(in crate::frontend::map_view) fn bot_animation_sample(actions: &[crate::renderer::formats::sma::Action],
    velocity: [f32; 3], time: f32) -> Option<(&crate::renderer::formats::sma::Action, u16, u16, f32)>
{
    if !time.is_finite() || velocity.iter().any(|v| !v.is_finite()) { return None; }
    let speed = velocity[0].hypot(velocity[1]);
    let name: &[u8] = if speed < 10.0 { b"staying_legs" }
        else if speed < 160.0 { b"walking_legs" } else { b"running_legs" };
    let action = actions.iter().find(|action| action.name.eq_ignore_ascii_case(name))?;
    let frame_time = action.frame_time.filter(|v| v.is_finite() && *v > 0.0)?;
    let last = action.tracks.iter().flat_map(|track| track.keys.iter())
        .map(|key| key.frame).max()?;
    if last == 0 { return Some((action, 0, 0, 0.0)); }
    let frame = (f64::from(time.max(0.0)) / f64::from(frame_time)).rem_euclid(f64::from(last));
    let current = frame.floor() as u16;
    Some((action, current, current + 1, frame.fract() as f32))
}

#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(in crate::frontend::map_view) struct BotAnimParams {
    pub(in crate::frontend::map_view) velocity: [f32; 3],
    pub(in crate::frontend::map_view) yaw_deg: f32,
    pub(in crate::frontend::map_view) aim_pitch_deg: f32,
    pub(in crate::frontend::map_view) time_sec: f32,
    pub(in crate::frontend::map_view) fire_age: Option<f32>,
    pub(in crate::frontend::map_view) aiming: bool,
    pub(in crate::frontend::map_view) active_weapon: usize,
    pub(in crate::frontend::map_view) switch_remaining: f32,
    #[allow(dead_code)]
    pub(in crate::frontend::map_view) pain_remaining: f32,
    pub(in crate::frontend::map_view) on_ground: bool,
    pub(in crate::frontend::map_view) crouching: bool,
    pub(in crate::frontend::map_view) water_level: u8,
}

/// Returns the OG `ShineEng.dll` `ClientSelectLocomotionAnimation` (`0x10011370`)
/// direction octant (`0`=fwd, `1..=3`=strafe left, `4`=back, `5..=7`=strafe right)
/// and hip yaw override (`+30.0°` for `1..=3` via `ClientStartRunningWithPositiveHipOffset`
/// `0x100112b0`, `-30.0°` for `5..=7` via `ClientStartRunningWithNegativeHipOffset` `0x100111f0`).
pub(in crate::frontend::map_view) fn bot_move_direction_and_hip_yaw(velocity: [f32; 3], body_yaw_deg: f32) -> (i32, f32) {
    let vel_yaw = velocity[1].atan2(velocity[0]).to_degrees();
    let rel = (vel_yaw - body_yaw_deg + 22.5).rem_euclid(360.0);
    let octant = (rel / 45.0).floor() as i32;
    let hip_yaw = match octant {
        1..=3 => 30.0,
        5..=7 => -30.0,
        _ => 0.0,
    };
    (octant, hip_yaw)
}

/// OG `ShineEng.dll` per-weapon 3rd-person firing action name and loop end frame
/// (`g_sAnimDesc_CL3P_Firing_*_Loop` at `0x1016d3c8..0x1016d4e0`).
pub(in crate::frontend::map_view) fn weapon_fire_anim_spec(weapon: usize) -> (&'static [u8], u16) {
    match weapon {
        1 => (b"firing_machinegun", 25),
        2 => (b"firing_shotgun2", 10),
        3 => (b"firing_glauncher", 40),
        4 => (b"firing_rifle", 15),
        5 => (b"firing_rlauncher", 14),
        6 => (b"firing_blaster", 3),
        7 | 8 => (b"firing_sonic", 20),
        _ => (b"firing_pistol", 5),
    }
}

/// OG `ShineEng.dll` per-weapon 3rd-person running action name and loop end frame
/// (`g_sAnimDesc_CL3P_Running_*_Loop` at `0x1016d120..0x1016d238`).
pub(in crate::frontend::map_view) fn weapon_run_anim_spec(weapon: usize) -> (&'static [u8], u16) {
    match weapon {
        1 => (b"running_machinegun", 29),
        2 => (b"running_shotgun2", 29),
        3 => (b"running_glauncher", 29),
        4 => (b"running_rifle", 29),
        5 => (b"running_rlauncher", 29),
        6 => (b"running_blaster", 29),
        7 | 8 => (b"running_sonic", 29),
        _ => (b"running_pistol2", 20),
    }
}

/// OG `ShineEng.dll` per-weapon 3rd-person standing action name (`0x1016cea0..0x1016cfb8`).
pub(in crate::frontend::map_view) fn weapon_stay_anim_name(weapon: usize) -> &'static [u8] {
    match weapon {
        1 => b"staying_machinegun3",
        2 => b"staying_shotgun2",
        3 => b"staying_glauncher",
        4 => b"staying_rifle",
        5 => b"staying_rlauncher",
        6 => b"staying_blaster",
        7 | 8 => b"staying_sonic",
        _ => b"staying_pistol",
    }
}

/// OG `ShineEng.dll` per-weapon 3rd-person switching action name and total end frame
/// (`g_sAnimDesc_CL3P_Switch_*_Holster`/`Draw` at `0x1016c878..0x1016cad0`).
pub(in crate::frontend::map_view) fn weapon_switch_anim_spec(weapon: usize) -> (&'static [u8], u16) {
    match weapon {
        1 => (b"switching_machinegun", 60),
        2 => (b"switching_shotgun2", 35),
        3 => (b"switching_glauncher", 65),
        4 => (b"switching_rifle", 70),
        5 => (b"switching_rlauncher", 39),
        6 => (b"switching_blaster", 80),
        7 | 8 => (b"switching_sonic", 60),
        _ => (b"switching_pistol", 20),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::frontend::map_view) enum LegAnimState {
    Staying,
    Running,
    WalkBack,
    Jumping,
    Swimming,
    StepLeft,
    StepRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::frontend::map_view) enum UpperAnimState {
    Staying,
    Running,
    Aiming,
    Firing,
    Switching,
}

#[derive(Clone, Copy, Debug)]
struct LiveClip {
    action_name: &'static [u8],
    fallback_name: &'static [u8],
    start_frame: u16,
    end_frame: u16,
    frame_time_scale: f32,
    looping: bool,
    frame: f32,
}

impl LiveClip {
    fn new(
        action_name: &'static [u8],
        fallback_name: &'static [u8],
        start_frame: u16,
        end_frame: u16,
        frame_time_scale: f32,
        looping: bool,
    ) -> Self {
        Self {
            action_name,
            fallback_name,
            start_frame,
            end_frame,
            frame_time_scale,
            looping,
            frame: f32::from(start_frame),
        }
    }

    fn advance(&mut self, dt: f32) -> bool {
        if !dt.is_finite() || dt <= 0.0 || self.end_frame <= self.start_frame {
            return !self.looping;
        }
        // Shipped player actions use FrameTime = 0.033s (30.303 Hz).
        let step_time = 0.033 * self.frame_time_scale.max(0.05);
        self.frame += dt / step_time;
        let span = f32::from(self.end_frame - self.start_frame);
        if self.looping {
            self.frame = f32::from(self.start_frame) + (self.frame - f32::from(self.start_frame)).rem_euclid(span);
            false
        } else if self.frame >= f32::from(self.end_frame) {
            self.frame = f32::from(self.end_frame);
            true
        } else {
            false
        }
    }

    fn to_pose_slot(
        self,
        actions: &[crate::renderer::formats::sma::Action],
        blend_mode: u32,
    ) -> Option<crate::renderer::formats::sma::PoseSlot> {
        let (action_index, action) = actions.iter().enumerate()
            .find(|(_, a)| a.name.eq_ignore_ascii_case(self.action_name))
            .or_else(|| actions.iter().enumerate().find(|(_, a)| a.name.eq_ignore_ascii_case(self.fallback_name)))?;
        let max_key = action.tracks.iter().flat_map(|t| t.keys.iter()).map(|k| k.frame).max().unwrap_or(0);
        let max_end = self.end_frame.min(max_key);
        let clamped_start = self.start_frame.min(max_end);
        let f = self.frame.clamp(f32::from(clamped_start), f32::from(max_end));
        let cur = f.floor() as u16;
        let next = if cur >= max_end {
            if self.looping && max_end > clamped_start { clamped_start } else { max_end }
        } else {
            cur + 1
        };
        let frac = if cur >= max_end && !self.looping { 0.0 } else { f.fract() };
        Some(crate::renderer::formats::sma::PoseSlot {
            action_index,
            frame: cur,
            next_frame: next,
            flags: 8,
            blend_mode,
            fraction: f64::from(frac),
            first: i32::from(clamped_start),
            last: i32::from(max_end),
            mode6_progress: None,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(in crate::frontend::map_view) struct PlayerAnimInput {
    pub(in crate::frontend::map_view) velocity: [f32; 3],
    pub(in crate::frontend::map_view) yaw_deg: f32,
    pub(in crate::frontend::map_view) aim_pitch_deg: f32,
    pub(in crate::frontend::map_view) active_weapon: usize,
    pub(in crate::frontend::map_view) aiming: bool,
    pub(in crate::frontend::map_view) fired: bool,
    pub(in crate::frontend::map_view) switching: bool,
    pub(in crate::frontend::map_view) switch_progress: Option<f32>,
    pub(in crate::frontend::map_view) on_ground: bool,
    pub(in crate::frontend::map_view) jumped: bool,
    pub(in crate::frontend::map_view) crouching: bool,
    pub(in crate::frontend::map_view) water_level: u8,
}

/// Stateful per-actor third-person animation controller matching OG `ShineEng.dll`
/// (`0x100104f0..0x10011650`) with smooth crossfade transitions, hysteresis against
/// knockback/boundary flickers, and smoothed bone rotation overrides.
#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct PlayerAnimState {
    pub(in crate::frontend::map_view) replay_slots: Option<Vec<crate::renderer::formats::sma::PoseSlot>>,
    leg_state: LegAnimState,
    leg_clip: LiveClip,
    leg_prev: Option<(LiveClip, f32, f32)>,
    upper_state: UpperAnimState,
    upper_weapon: usize,
    upper_clip: LiveClip,
    upper_prev: Option<(LiveClip, f32, f32)>,
    legs_yaw: f32,
    initialized: bool,
    off_ground_time: f32,
    jump_elapsed: f32,
    pending_leg: Option<(LegAnimState, f32)>,
    smooth_waist_fire: f32,
    smooth_waist_pitch: f32,
    smooth_hip_yaw: f32,
}

impl Default for PlayerAnimState {
    fn default() -> Self {
        Self::new(0, 0.0)
    }
}

impl PlayerAnimState {
    pub(in crate::frontend::map_view) fn new(weapon: usize, yaw_deg: f32) -> Self {
        Self {
            replay_slots: None,
            leg_state: LegAnimState::Staying,
            leg_clip: Self::clip_for_leg(LegAnimState::Staying),
            leg_prev: None,
            upper_state: UpperAnimState::Staying,
            upper_weapon: weapon,
            upper_clip: Self::clip_for_upper(UpperAnimState::Staying, weapon),
            upper_prev: None,
            legs_yaw: yaw_deg,
            initialized: false,
            off_ground_time: 0.0,
            jump_elapsed: 0.0,
            pending_leg: None,
            smooth_waist_fire: 0.0,
            smooth_waist_pitch: 0.0,
            smooth_hip_yaw: 0.0,
        }
    }

    pub(in crate::frontend::map_view) fn reset(&mut self, weapon: usize, yaw_deg: f32) {
        *self = Self::new(weapon, yaw_deg);
        self.initialized = true;
    }

    #[cfg(test)]
    pub(in crate::frontend::map_view) fn leg_state(&self) -> LegAnimState {
        self.leg_state
    }

    #[cfg(test)]
    pub(in crate::frontend::map_view) fn upper_state(&self) -> UpperAnimState {
        self.upper_state
    }

    #[cfg(test)]
    pub(in crate::frontend::map_view) fn is_leg_crossfading(&self) -> bool {
        self.leg_prev.is_some()
    }

    #[cfg(test)]
    pub(in crate::frontend::map_view) fn leg_frame(&self) -> f32 {
        self.leg_clip.frame
    }

    fn clip_for_leg(state: LegAnimState) -> LiveClip {
        match state {
            LegAnimState::Staying => LiveClip::new(b"staying_legs", b"staying_legs", 0, 40, 2.0, true),
            LegAnimState::Running => LiveClip::new(b"running_legs", b"running_legs", 0, 29, 0.75, true),
            LegAnimState::WalkBack => LiveClip::new(b"walkback_legs", b"running_legs", 0, 40, 1.0, true),
            LegAnimState::Jumping => LiveClip::new(b"jumping_legs", b"staying_legs", 5, 34, 0.8, false),
            LegAnimState::Swimming => LiveClip::new(b"swim_3_baked_45grade", b"running_legs", 0, 30, 1.0, true),
            LegAnimState::StepLeft => LiveClip::new(b"steparoundleft3_legs", b"staying_legs", 0, 30, 0.5, false),
            LegAnimState::StepRight => LiveClip::new(b"steparoundright3_legs", b"staying_legs", 0, 30, 0.5, false),
        }
    }

    fn clip_for_upper(state: UpperAnimState, weapon: usize) -> LiveClip {
        match state {
            UpperAnimState::Staying => {
                let name = weapon_stay_anim_name(weapon);
                LiveClip::new(name, b"staying_pistol", 0, 5, 1.0, true)
            }
            UpperAnimState::Running => {
                let (name, end) = weapon_run_anim_spec(weapon);
                LiveClip::new(name, b"running_pistol2", 0, end, 0.75, true)
            }
            UpperAnimState::Aiming => {
                let (name, _) = weapon_fire_anim_spec(weapon);
                LiveClip::new(name, b"firing_pistol", 0, 0, 1.0, true)
            }
            UpperAnimState::Firing => {
                let (name, end) = weapon_fire_anim_spec(weapon);
                LiveClip::new(name, b"firing_pistol", 0, end, 0.8, false)
            }
            UpperAnimState::Switching => {
                let (name, end) = weapon_switch_anim_spec(weapon);
                LiveClip::new(name, b"switching_pistol", 0, end, 1.0, false)
            }
        }
    }

    fn transition_leg(&mut self, next: LegAnimState, blend_dur: f32) {
        if self.leg_state == next {
            return;
        }
        self.leg_prev = Some((self.leg_clip, 0.0, blend_dur.max(0.01)));
        self.leg_state = next;
        self.leg_clip = Self::clip_for_leg(next);
        if next == LegAnimState::Jumping {
            self.jump_elapsed = 0.0;
        }
        self.pending_leg = None;
    }

    fn transition_upper(&mut self, next: UpperAnimState, weapon: usize, blend_dur: f32, force_restart: bool) {
        if !force_restart && self.upper_state == next && self.upper_weapon == weapon {
            return;
        }
        if blend_dur > 0.0 {
            self.upper_prev = Some((self.upper_clip, 0.0, blend_dur));
        } else {
            self.upper_prev = None;
        }
        self.upper_state = next;
        self.upper_weapon = weapon;
        self.upper_clip = Self::clip_for_upper(next, weapon);
    }

    pub(in crate::frontend::map_view) fn step(&mut self, input: PlayerAnimInput, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.1);
        if !self.initialized {
            self.legs_yaw = input.yaw_deg;
            self.upper_weapon = input.active_weapon;
            self.upper_clip = Self::clip_for_upper(self.upper_state, input.active_weapon);
            self.initialized = true;
        }

        if input.on_ground {
            self.off_ground_time = 0.0;
        } else {
            self.off_ground_time += dt;
        }

        // Advance active leg clip and crossfade.
        let leg_done = self.leg_clip.advance(dt);
        if let Some((ref mut prev, ref mut elapsed, dur)) = self.leg_prev {
            prev.advance(dt);
            *elapsed += dt;
            if *elapsed >= dur {
                self.leg_prev = None;
            }
        }
        if self.leg_state == LegAnimState::Jumping {
            self.jump_elapsed += dt;
        }

        let horiz_speed = input.velocity[0].hypot(input.velocity[1]);
        let was_moving = matches!(self.leg_state, LegAnimState::Running | LegAnimState::WalkBack);
        let moving = if was_moving { horiz_speed > 10.0 } else { horiz_speed > 15.0 };

        // Compute desired locomotion state with angular hysteresis around octant 4 (180°).
        let desired_ground_leg = if moving {
            let vel_yaw = input.velocity[1].atan2(input.velocity[0]).to_degrees();
            let rel = (vel_yaw - input.yaw_deg).rem_euclid(360.0);
            let back_offset = (rel - 180.0).abs();
            let walk_back = if self.leg_state == LegAnimState::WalkBack {
                back_offset < 32.0
            } else {
                back_offset < 22.5
            };
            if walk_back { LegAnimState::WalkBack } else { LegAnimState::Running }
        } else {
            LegAnimState::Staying
        };

        // Determine target leg state (matching OG `ClientUpdatePlayerModelAnimation` 0x10011650):
        // - Swimming overrides everything when submerged.
        // - Jumping ONLY triggers on a genuine jump or sustained fall (> 0.22s off ground),
        //   never from brief bullet knockback bumps.
        // - Standing/Running/WalkBack changes are debounced (~0.09s) so 1-2 frame knockback
        //   spikes cannot make the animation blink.
        if input.water_level >= 3 {
            self.transition_leg(LegAnimState::Swimming, 0.16);
            self.legs_yaw = input.yaw_deg;
        } else if input.jumped
            || (!input.on_ground
                && self.leg_state != LegAnimState::Jumping
                && (input.velocity[2] > 140.0 || self.off_ground_time > 0.22))
        {
            self.transition_leg(LegAnimState::Jumping, 0.12);
            self.legs_yaw = input.yaw_deg;
        } else if self.leg_state == LegAnimState::Jumping {
            if (input.on_ground && self.jump_elapsed >= 0.08) || leg_done {
                self.transition_leg(desired_ground_leg, 0.14);
            }
            self.legs_yaw = input.yaw_deg;
        } else if matches!(self.leg_state, LegAnimState::StepLeft | LegAnimState::StepRight) {
            if moving {
                self.transition_leg(desired_ground_leg, 0.14);
                self.legs_yaw = input.yaw_deg;
            } else if leg_done {
                self.transition_leg(LegAnimState::Staying, 0.14);
            }
        } else if desired_ground_leg != self.leg_state {
            // Debounce sudden direction/speed reversals (e.g. bullet knockback).
            let debounce = if self.leg_state == LegAnimState::Swimming { 0.0 } else { 0.09 };
            if debounce == 0.0 {
                self.transition_leg(desired_ground_leg, 0.16);
            } else {
                match self.pending_leg {
                    Some((cand, elapsed)) if cand == desired_ground_leg => {
                        if elapsed + dt >= debounce {
                            self.transition_leg(desired_ground_leg, 0.16);
                        } else {
                            self.pending_leg = Some((cand, elapsed + dt));
                        }
                    }
                    _ => {
                        self.pending_leg = Some((desired_ground_leg, dt));
                    }
                }
            }
        } else {
            self.pending_leg = None;
            if self.leg_state == LegAnimState::Staying {
                let mut dyaw = (input.yaw_deg - self.legs_yaw).rem_euclid(360.0);
                if dyaw > 180.0 {
                    dyaw -= 360.0;
                }
                if dyaw >= 45.0 {
                    self.legs_yaw = input.yaw_deg;
                    self.transition_leg(LegAnimState::StepLeft, 0.12);
                } else if dyaw <= -45.0 {
                    self.legs_yaw = input.yaw_deg;
                    self.transition_leg(LegAnimState::StepRight, 0.12);
                }
            } else {
                self.legs_yaw = input.yaw_deg;
            }
        }

        // Advance upper-body clip and crossfade.
        let upper_done = self.upper_clip.advance(dt);
        if let Some((ref mut prev, ref mut elapsed, dur)) = self.upper_prev {
            prev.advance(dt);
            *elapsed += dt;
            if *elapsed >= dur {
                self.upper_prev = None;
            }
        }

        if input.switching {
            self.transition_upper(UpperAnimState::Switching, input.active_weapon, 0.10, false);
            if let Some(prog) = input.switch_progress {
                let span = f32::from(self.upper_clip.end_frame.saturating_sub(self.upper_clip.start_frame));
                self.upper_clip.frame = f32::from(self.upper_clip.start_frame) + prog.clamp(0.0, 1.0) * span;
            }
        } else if input.fired {
            let blend = if matches!(self.upper_state, UpperAnimState::Firing | UpperAnimState::Aiming)
                && self.upper_weapon == input.active_weapon
            {
                0.04
            } else {
                0.08
            };
            self.transition_upper(UpperAnimState::Firing, input.active_weapon, blend, true);
        } else if self.upper_state == UpperAnimState::Firing && self.upper_weapon == input.active_weapon && !upper_done {
            // Let the active weapon's full firing animation play out cleanly.
        } else if input.aiming {
            self.transition_upper(UpperAnimState::Aiming, input.active_weapon, 0.12, false);
        } else if self.leg_state == LegAnimState::Running {
            self.transition_upper(UpperAnimState::Running, input.active_weapon, 0.16, false);
        } else {
            self.transition_upper(UpperAnimState::Staying, input.active_weapon, 0.16, false);
        }

        // Smooth bone rotation overrides (`Waist`, `Neck`, `L_hip`, `R_hip`).
        // OG `ClientSelectWeaponAnimationForMovement` (0x100110f0): Waist +32.76° is ONLY
        // applied during `running_legs` (`AF_TAG_RUNNING`), because `staying_legs`,
        // `walkback_legs`, and `jumping_legs` already rotate `_pelvis` by +32.76°.
        let waist_fire_target = if self.leg_state == LegAnimState::Running
            && (matches!(self.upper_state, UpperAnimState::Firing | UpperAnimState::Aiming) || input.crouching)
        {
            32.76
        } else {
            0.0
        };
        let waist_pitch_target = if input.aim_pitch_deg.is_finite() && input.aim_pitch_deg.abs() > 0.01 {
            input.aim_pitch_deg.clamp(-75.0, 75.0) * 0.75
        } else {
            0.0
        };
        let hip_yaw_target = if self.leg_state == LegAnimState::Running
            && input.on_ground
            && input.water_level < 3
            && horiz_speed > 10.0
        {
            let (_, hy) = bot_move_direction_and_hip_yaw(input.velocity, input.yaw_deg);
            hy
        } else {
            0.0
        };
        let slew = 1.0 - (-dt * 14.0).exp();
        self.smooth_waist_fire += (waist_fire_target - self.smooth_waist_fire) * slew;
        self.smooth_waist_pitch += (waist_pitch_target - self.smooth_waist_pitch) * slew;
        self.smooth_hip_yaw += (hip_yaw_target - self.smooth_hip_yaw) * slew;
    }

    pub(in crate::frontend::map_view) fn bone_rotations(&self, bone_names: &[Vec<u8>]) -> Vec<(usize, [f32; 3])> {
        let mut rotations = Vec::new();
        if (self.smooth_waist_fire.abs() > 0.05 || self.smooth_waist_pitch.abs() > 0.05)
            && let Some(idx) = bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"Waist"))
        {
            rotations.push((idx, [self.smooth_waist_fire, self.smooth_waist_pitch, 0.0]));
        }
        if self.smooth_waist_pitch.abs() > 0.05
            && let Some(idx) = bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"Neck"))
        {
            rotations.push((idx, [0.0, 0.0, self.smooth_waist_pitch]));
        }
        if self.smooth_hip_yaw.abs() > 0.05 {
            for hip_aliases in [
                [b"LeftHip".as_slice(), b"L_hip".as_slice()],
                [b"RightHip".as_slice(), b"R_hip".as_slice()],
            ] {
                if let Some(idx) = bone_names.iter().position(|n| {
                    hip_aliases.iter().any(|alias| n.eq_ignore_ascii_case(alias))
                }) {
                    rotations.push((idx, [0.0, self.smooth_hip_yaw, 0.0]));
                }
            }
        }
        rotations
    }

    pub(in crate::frontend::map_view) fn pose_slots(
        &self,
        actions: &[crate::renderer::formats::sma::Action],
    ) -> Option<(
        crate::renderer::formats::sma::PoseSlot,
        Option<(crate::renderer::formats::sma::PoseSlot, f32)>,
        Option<crate::renderer::formats::sma::PoseSlot>,
        Option<(crate::renderer::formats::sma::PoseSlot, f32)>,
    )> {
        let legs_cur = self.leg_clip.to_pose_slot(actions, 0)?;
        let legs_prev = self.leg_prev.and_then(|(clip, elapsed, dur)| {
            let t = (elapsed / dur.max(0.001)).clamp(0.0, 1.0);
            clip.to_pose_slot(actions, 0).map(|slot| (slot, t))
        });
        let upper_cur = self.upper_clip.to_pose_slot(actions, 1);
        let upper_prev = self.upper_prev.and_then(|(clip, elapsed, dur)| {
            let t = (elapsed / dur.max(0.001)).clamp(0.0, 1.0);
            clip.to_pose_slot(actions, 1).map(|slot| (slot, t))
        });
        Some((legs_cur, legs_prev, upper_cur, upper_prev))
    }
}

/// OG `ShineEng.dll` bone rotation overrides matching:
/// - `ClientSelectWeaponAnimationForMovement` (`0x100110f0`) / `UpdatePlayerUpperBodyWeaponAnim` (`0x101162b0`):
///   `Waist` `aAngles[0] = 32.76` ONLY during `running_legs` (`AF_TAG_RUNNING`) when firing/aiming/crouching.
/// - `ClientUpdateWaistAndTorsoAim` (`0x10010270`) / `UpdatePlayerTorsoAndWaistAim` (`0x101151f0`):
///   `Waist` `aAngles[1]` and `Neck` `aAngles[2]` pitch tracking (`* 0.75`).
/// - `ClientStartRunningWithPositiveHipOffset` (`0x100112b0`) / `Negative` (`0x100111f0`):
///   `LeftHip` / `RightHip` `aAngles[1] = ±30.0` when strafing.
#[cfg(test)]
pub(in crate::frontend::map_view) fn bot_bone_rotation_overrides(
    bone_names: &[Vec<u8>],
    params: &BotAnimParams,
) -> Vec<(usize, [f32; 3])> {
    let mut rotations = Vec::new();
    let speed = params.velocity[0].hypot(params.velocity[1]);
    let moving = speed > 5.0;
    let (octant, hip_yaw) = if moving {
        bot_move_direction_and_hip_yaw(params.velocity, params.yaw_deg)
    } else {
        (0, 0.0)
    };
    let is_running_legs = params.water_level < 3
        && (params.on_ground || params.velocity[2].abs() <= 20.0)
        && moving
        && octant != 4;
    let firing_or_aiming = params.fire_age.is_some() || params.aiming;
    let waist_pitch = if params.aim_pitch_deg.is_finite() && params.aim_pitch_deg.abs() > 0.01 {
        params.aim_pitch_deg * 0.75
    } else {
        0.0
    };
    let waist_fire = if is_running_legs && (firing_or_aiming || params.crouching) {
        32.76
    } else {
        0.0
    };
    if (waist_fire != 0.0 || waist_pitch != 0.0)
        && let Some(idx) = bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"Waist"))
    {
        rotations.push((idx, [waist_fire, waist_pitch, 0.0]));
    }
    if waist_pitch != 0.0
        && let Some(idx) = bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"Neck"))
    {
        rotations.push((idx, [0.0, 0.0, waist_pitch]));
    }
    if is_running_legs && params.on_ground && hip_yaw != 0.0 {
        for hip_aliases in [
            [b"LeftHip".as_slice(), b"L_hip".as_slice()],
            [b"RightHip".as_slice(), b"R_hip".as_slice()],
        ] {
            if let Some(idx) = bone_names.iter().position(|n| {
                hip_aliases.iter().any(|alias| n.eq_ignore_ascii_case(alias))
            }) {
                rotations.push((idx, [0.0, hip_yaw, 0.0]));
            }
        }
    }
    rotations
}

#[cfg(test)]
pub(in crate::frontend::map_view) fn bot_animation_slots_full(
    actions: &[crate::renderer::formats::sma::Action],
    params: &BotAnimParams,
) -> Option<Vec<crate::renderer::formats::sma::PoseSlot>> {
    use crate::renderer::formats::sma::PoseSlot;
    if !params.time_sec.is_finite() || params.velocity.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let speed = params.velocity[0].hypot(params.velocity[1]);
    let moving = speed > 5.0;
    let leg_name: &[u8] = if params.water_level >= 3 {
        b"swim_3_baked_45grade"
    } else if !params.on_ground && params.velocity[2].abs() > 20.0 {
        b"jumping_legs"
    } else if moving {
        let (octant, _) = bot_move_direction_and_hip_yaw(params.velocity, params.yaw_deg);
        if octant == 4 { b"walkback_legs" } else { b"running_legs" }
    } else {
        b"staying_legs"
    };
    let (base_index, base) = actions.iter().enumerate()
        .find(|(_, a)| a.name.eq_ignore_ascii_case(leg_name))
        .or_else(|| {
            let fb: &[u8] = if moving { b"running_legs" } else { b"staying_legs" };
            actions.iter().enumerate().find(|(_, a)| a.name.eq_ignore_ascii_case(fb))
        })?;
    let frame_time = base.frame_time.filter(|v| v.is_finite() && *v > 0.0)?;
    // OG `ShineEng.dll` slot frame-time multipliers:
    // - `running_legs` loop (`0x100105f0`): `* 0.75`
    // - `jumping_legs` main (`0x10010970`): `* 0.8`
    // - `staying_legs` loop (`0x10010540`): `* 2.0`
    let base_scale = match leg_name {
        b"running_legs" => 0.75,
        b"jumping_legs" => 0.8,
        b"staying_legs" => 2.0,
        _ => 1.0,
    };
    let last = base.tracks.iter().flat_map(|t| t.keys.iter()).map(|k| k.frame).max()?;
    let (frame, next_frame, fraction) = if last == 0 {
        (0u16, 0u16, 0.0f32)
    } else {
        let f = (f64::from(params.time_sec.max(0.0)) / (f64::from(frame_time) * base_scale))
            .rem_euclid(f64::from(last));
        let cur = f.floor() as u16;
        (cur, cur + 1, f.fract() as f32)
    };
    let mut slots = vec![PoseSlot {
        action_index: base_index, frame, next_frame, fraction: f64::from(fraction),
        flags: 8, blend_mode: 0, first: 0, last: 0, mode6_progress: None,
    }];
    let firing = params.fire_age.is_some_and(|age| age.is_finite() && age >= 0.0);
    let switching = params.switch_remaining.is_finite() && params.switch_remaining > 0.0;
    let (switch_name, switch_end) = weapon_switch_anim_spec(params.active_weapon);
    let (fire_name, fire_end) = weapon_fire_anim_spec(params.active_weapon);
    let (run_name, run_end) = weapon_run_anim_spec(params.active_weapon);
    let stay_name = weapon_stay_anim_name(params.active_weapon);
    let (name, fallback, spec_last): (&[u8], &[u8], u16) = if switching {
        (switch_name, stay_name, switch_end)
    } else if firing || params.aiming {
        (fire_name, b"firing_pistol", fire_end)
    } else if leg_name == b"running_legs" {
        (run_name, b"running_pistol2", run_end)
    } else {
        (stay_name, b"staying_pistol", 5)
    };
    if let Some((action_index, action)) = actions.iter().enumerate()
        .find(|(_, action)| action.name.eq_ignore_ascii_case(name))
        .or_else(|| actions.iter().enumerate().find(|(_, action)| action.name.eq_ignore_ascii_case(fallback)))
    {
        let max_key = action.tracks.iter().flat_map(|t| t.keys.iter()).map(|k| k.frame).max().unwrap_or(0);
        let last = spec_last.min(max_key).max(1);
        if let Some(ft) = action.frame_time.filter(|v| v.is_finite() && *v > 0.0) {
            let frame = if firing {
                (f64::from(params.fire_age.unwrap()) / (f64::from(ft) * 0.8))
                    .min(f64::from(last) - 0.000001)
            } else if switching {
                (f64::from((0.35 - params.switch_remaining).max(0.0)) / f64::from(ft))
                    .min(f64::from(last) - 0.000001)
            } else if params.aiming {
                0.0
            } else {
                let upper_scale = if leg_name == b"running_legs" { 0.75 } else { 1.0 };
                (f64::from(params.time_sec.max(0.0)) / (f64::from(ft) * upper_scale))
                    .rem_euclid(f64::from(last))
            };
            let current = frame.floor() as u16;
            slots.push(PoseSlot {
                action_index, frame: current, next_frame: (current + 1).min(max_key),
                fraction: frame.fract(), flags: 8, blend_mode: 1,
                first: 0, last: i32::from(last), mode6_progress: None,
            });
        }
    }
    Some(slots)
}

#[cfg(test)]
pub(in crate::frontend::map_view) fn bot_animation_slots(actions: &[crate::renderer::formats::sma::Action],
    velocity: [f32; 3], time: f32, fire_age: Option<f32>, active_weapon: usize, pain_remaining: f32) -> Option<Vec<crate::renderer::formats::sma::PoseSlot>>
{
    use crate::renderer::formats::sma::PoseSlot;
    let (base, frame, next_frame, fraction) = bot_animation_sample(actions, velocity, time)?;
    let base_index = actions.iter().position(|a| std::ptr::eq(a, base))?;
    let mut slots = vec![PoseSlot { action_index: base_index, frame, next_frame, fraction: f64::from(fraction),
        flags: 8, blend_mode: 0, first: 0, last: 0, mode6_progress: None }];
    let moving = velocity[0].hypot(velocity[1]) >= 10.0;
    let firing = fire_age.is_some_and(|age| age.is_finite() && age >= 0.0);
    let fire_name: &[u8] = match active_weapon {
        1 => b"firing_machinegun",
        2 => b"firing_shotgun2",
        3 => b"firing_glauncher",
        4 => b"firing_rifle",
        5 => b"firing_rlauncher",
        6 => b"firing_blaster",
        7 | 8 => b"firing_sonic",
        _ => b"firing_pistol",
    };
    let run_name: &[u8] = match active_weapon {
        1 => b"running_machinegun",
        2 => b"running_shotgun2",
        3 => b"running_glauncher",
        4 => b"running_rifle",
        5 => b"running_rlauncher",
        6 => b"running_blaster",
        7 | 8 => b"running_sonic",
        _ => b"running_pistol2",
    };
    let stay_name: &[u8] = match active_weapon {
        1 => b"staying_machinegun3",
        2 => b"staying_shotgun2",
        3 => b"staying_glauncher",
        4 => b"staying_rifle",
        5 => b"staying_rlauncher",
        6 => b"staying_blaster",
        7 | 8 => b"staying_sonic",
        _ => b"staying_pistol",
    };
    let name: &[u8] = if firing { fire_name } else if moving { run_name } else { stay_name };
    let fallback: &[u8] = if firing { b"firing_pistol" } else if moving { b"running_pistol2" } else { b"staying_pistol" };
    if let Some((action_index, action)) = actions.iter().enumerate()
        .find(|(_, action)| action.name.eq_ignore_ascii_case(name))
        .or_else(|| actions.iter().enumerate().find(|(_, action)| action.name.eq_ignore_ascii_case(fallback)))
    {
        let last = if moving && !firing { 20u16 } else { 5u16 };
        if let Some(frame_time) = action.frame_time.filter(|v| v.is_finite() && *v > 0.0) {
            let frame = if firing {
                (f64::from(fire_age.unwrap()) / (f64::from(frame_time) * 0.8))
                    .min(f64::from(last) - 0.000001)
            } else {
                (f64::from(time.max(0.0)) / f64::from(frame_time)).rem_euclid(f64::from(last))
            };
            let current = frame.floor() as u16;
            slots.push(PoseSlot { action_index, frame: current, next_frame: current + 1,
                fraction: frame.fract(), flags: 8, blend_mode: 1,
                first: 0, last: i32::from(last), mode6_progress: None });
        }
    }
    if pain_remaining > 0.0 {
        let pain_age = (0.25 - pain_remaining).max(0.0);
        if let Some((action_index, action)) = [b"pain_chest".as_slice(), b"pain_abdomen", b"pain_head"]
            .into_iter()
            .find_map(|pname| actions.iter().enumerate().find(|(_, a)| a.name.eq_ignore_ascii_case(pname)))
            && let Some(frame_time) = action.frame_time.filter(|v| v.is_finite() && *v > 0.0)
        {
            let last = 5u16;
            let frame = (f64::from(pain_age) / f64::from(frame_time)).min(f64::from(last) - 0.000001);
            let current = frame.floor() as u16;
            slots.push(PoseSlot { action_index, frame: current, next_frame: current + 1,
                fraction: frame.fract(), flags: 8, blend_mode: 1,
                first: 0, last: i32::from(last), mode6_progress: None });
        }
    }
    Some(slots)
}

pub(in crate::frontend::map_view) fn bot_death_slot(actions: &[crate::renderer::formats::sma::Action], age: f32, variant: usize)
    -> Option<crate::renderer::formats::sma::PoseSlot>
{
    use crate::renderer::formats::sma::PoseSlot;
    if !age.is_finite() || age < 0.0 { return None; }
    // Matches ShineEng.dll death descriptor tables at 0x10189798 / 0x1016d528 / 0x1016d600.
    const DEATH_ACTIONS: [(&[u8], u16); 6] = [
        (b"death_head_hit", 61),
        (b"death_abdomen_hit", 61),
        (b"back_death1", 41),
        (b"blow_jump_back", 41),
        (b"blow_jump_front2", 41),
        (b"twist_death4", 34),
    ];
    let (preferred, preferred_last) = DEATH_ACTIONS[variant % DEATH_ACTIONS.len()];
    let (action_index, action, last) = actions.iter().enumerate()
        .find(|(_, action)| action.name.eq_ignore_ascii_case(preferred))
        .map(|(idx, action)| (idx, action, preferred_last))
        .or_else(|| {
            actions.iter().enumerate()
                .find(|(_, action)| action.name.eq_ignore_ascii_case(b"death_abdomen_hit"))
                .map(|(idx, action)| (idx, action, 61))
        })?;
    let frame_time = action.frame_time.filter(|v| v.is_finite() && *v > 0.0)?;
    let frame = (f64::from(age) / f64::from(frame_time)).min(f64::from(last));
    let current = frame.floor() as u16;
    Some(PoseSlot { action_index, frame: current, next_frame: (current + 1).min(last),
        fraction: frame.fract(), flags: 8, blend_mode: 0,
        first: 0, last: i32::from(last), mode6_progress: None })
}

