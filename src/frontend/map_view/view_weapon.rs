//! First-person viewmodel and held-weapon animation, posing, bob, and sphere-map helpers.

#[cfg(test)]
use std::path::Path;
#[cfg(test)]
use crate::renderer::formats::effector::EffectorScriptIndex;
use super::weapon_rules::WEAPONS;

pub(super) struct HeldWeaponModel {
    pub(super) triangles: Vec<([f32; 3], [f32; 2])>,
    pub(super) flash_triangles: Vec<([f32; 3], [f32; 2])>,
    pub(super) flash_texture_id: u32,
    pub(super) flash_blend: (u32, u32),
    pub(super) view: Option<ViewWeaponModel>,
    pub(super) attachment: Option<crate::renderer::formats::smd::SmdModelData>,
    pub(super) attachment_cull: u8,
    pub(super) texture_id: u32,
    pub(super) lighting_diffuse: bool,
}

pub(super) struct ViewWeaponFlash {
    pub(super) bone: usize,
    pub(super) spec: crate::renderer::formats::resource::PolyBlendSpec,
    pub(super) texture: u32,
}

pub(super) struct ViewWeaponModel {
    pub(super) mesh: crate::renderer::formats::smd::SmdModelData,
    pub(super) action: Option<crate::renderer::formats::sma::Action>,
    pub(super) groups: Vec<ViewWeaponGroup>,
    pub(super) flash: Option<ViewWeaponFlash>,
    pub(super) batch_normals: std::sync::OnceLock<Vec<[f32; 3]>>,
}

impl ViewWeaponModel {
    // RendOGL 20017d00 keeps each bone's original vertices first, then
    // appends duplicates for UV seams. 20019bb0 writes normals in that order.
    pub(super) fn fan_normals(&self) -> &[[f32; 3]] {
        self.batch_normals.get_or_init(|| self.build_batch_normals(None).unwrap_or_default())
    }

    pub(super) fn build_batch_normals(&self, visible: Option<&[usize]>) -> Option<Vec<[f32; 3]>> {
        let skeleton = self.mesh.skeleton.as_ref()?;
        let normals = self.mesh.rigid_source_normals.as_ref()?;
        let mut batch = Vec::new();
        for group in &self.groups {
            if visible.is_some_and(|bones| !bones.contains(&group.bone)) { continue; }
            let &(start, count) = skeleton.vertex_ranges.get(group.bone)?;
            let mut bone = normals.get(start..start.checked_add(count)?)?.to_vec();
            let mut used = vec![false; count];
            let mut seen = std::collections::HashSet::new();
            for &(v, uv) in &group.corners {
                let i = (v as usize).checked_sub(start)?;
                if seen.insert((v, uv)) && std::mem::replace(used.get_mut(i)?, true) {
                    bone.push(bone[i]);
                }
            }
            batch.resize(batch.len().max(bone.len()), [0.; 3]);
            batch[..bone.len()].copy_from_slice(&bone);
        }
        Some(batch)
    }
}

pub(super) struct ViewWeaponGroup {
    pub bone: usize,
    pub cull: u8,
    pub(super) texture: u32,
    pub(super) chrome_texture: u32,
    pub(super) lighting_diffuse: bool,
    pub(super) corners: Vec<(u16, u16)>,
}

// Recognize only the shipped chrome pass; unsupported effectors remain
// base-texture-only rather than being treated as arbitrary environment maps.
pub(super) fn view_weapon_chrome_layer(tokens: &[String]) -> bool {
    let expected = ["layer", "1", "(", "map", "=", "env/chrome", "texgen", "=",
        "spheremapenvironment", "blend", "src_alpha one_minus_src_alpha",
        "alphagen", "fixed", "(", "0.2", ")", ")"];
    tokens.windows(expected.len()).any(|window|
        window.iter().map(String::as_str).eq(expected))
}

#[cfg(test)]
#[test]
pub(super) fn shipped_weapon_chrome_layers_are_recognized_without_false_base_matches() {
    let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
    let scripts = EffectorScriptIndex::scan_directory(Path::new(&data)).unwrap();
    for name in ["pistolCover", "shotgunEnv", "RLauncherEnv", "HyperblasterEnv"] {
        assert!(view_weapon_chrome_layer(scripts.get(name).unwrap()), "{name}");
    }
    for name in ["Hand", "shotgun", "RLauncher"] {
        assert!(!view_weapon_chrome_layer(scripts.get(name).unwrap()), "{name}");
    }
    assert!(!view_weapon_chrome_layer(&[]));
}

// Standing and firing ranges from the selected ShineEng weapon descriptors.
// The native firing clock is approximate; transitions and looping weapons are
// not yet driven by the original action state machine.
pub(super) const VIEW_WEAPON_FRAMES: [(u16, u16, u16); 9] = [
    (50, 50, 60), (20, 20, 23), (150, 20, 35), (100, 20, 30),
    (60, 20, 25), (75, 20, 75), (20, 34, 46), (101, 30, 50), (101, 20, 60),
];

pub(super) fn weapon_axes(right: [f32; 3], up: [f32; 3], roll: f32) -> ([f32; 3], [f32; 3]) {
    let (s, c) = roll.to_radians().sin_cos();
    (
        std::array::from_fn(|i| right[i] * c - up[i] * s),
        std::array::from_fn(|i| right[i] * s + up[i] * c),
    )
}

// ClientQueueFirstPersonWeaponModel adds this to the configured vertical gun
// offset when the (horizontal) v_fov is above 90 degrees. Native's FOV is
// currently vertical, so convert it to the equivalent horizontal angle.
pub(super) fn view_weapon_fov_drop(vertical_fov: f32, aspect: f32) -> f32 {
    if !vertical_fov.is_finite() || !aspect.is_finite() || aspect <= 0.0 { return 0.0; }
    let vertical = vertical_fov.clamp(0.01, 179.0).to_radians();
    let horizontal = (2.0 * ((vertical * 0.5).tan() * aspect).atan()).to_degrees();
    -(horizontal - 90.0).max(0.0) * 0.2
}

pub(crate) fn shotgun_cycle_times(frame_time: f32) -> (f32, f32) {
    let frame_time = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    let fire_end = 15.0 * frame_time;
    // The timing field is changed after dispatch, so the first already
    // scheduled frame retains its original duration.
    (fire_end, fire_end + frame_time + 44.0 * frame_time * 0.8)
}

pub(crate) fn grenade_cycle_times(frame_time: f32) -> (f32, f32) {
    let frame_time = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    (10.0 * frame_time, 27.0 * frame_time)
}

pub(crate) fn hyperblaster_startup_duration(frame_time: f32) -> f32 {
    let frame_time = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    10.0 * frame_time
}

// Approximate the original 59..61 post-fire action: the callback scales the
// frame duration after dispatch, leaving the first scheduled frame unchanged.
pub(crate) fn rifle_cycle_times_with_delay(frame_time: f32, rifle_delay: f32) -> (f32, f32, f32) {
    let frame_time = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    let delay = if rifle_delay.is_finite() && rifle_delay > 0.0 { rifle_delay } else { 2.12 };
    let fire_end = 5.0 * frame_time;
    let slow_frame_start = fire_end + frame_time;
    (fire_end, slow_frame_start, slow_frame_start + frame_time * 30.0 * delay)
}

pub(crate) fn rifle_cycle_times(frame_time: f32) -> (f32, f32, f32) {
    rifle_cycle_times_with_delay(frame_time, 2.12)
}

/// `(fire_event_time, fly_sound_time, cycle_end)` for `ThinkWeaponSupersonic` (`0x1011daa0`):
/// dispatches `20..60` (40 steps) then doubles `flFrame_time` after dispatch, so the first step
/// (`20 -> 21`) uses `1 * ft` and the remaining 39 steps (`21 -> 60`) use `2 * ft`.
pub(crate) fn sonic_cycle_times(frame_time: f32) -> (f32, f32, f32) {
    let ft = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    (23.0 * ft, 29.0 * ft, 79.0 * ft)
}

pub(super) fn view_weapon_frame(weapon: usize, fire_elapsed: Option<f32>, frame_time: f32, shotgun_reload: bool) -> Option<(u16, u16, f32)> {
    let &(idle, first, last) = VIEW_WEAPON_FRAMES.get(weapon)?;
    if let Some(elapsed) = fire_elapsed.filter(|v| v.is_finite() && *v >= 0.0) {
        if frame_time.is_finite() && frame_time > 0.0 && last > first {
            if weapon == 2 {
                let (fire_end, reload_end) = shotgun_cycle_times(frame_time);
                let frame = if elapsed < fire_end {
                    20.0 + elapsed / frame_time
                } else if shotgun_reload && elapsed < reload_end {
                    let reload_elapsed = elapsed - fire_end;
                    if reload_elapsed < frame_time {
                        70.0 + reload_elapsed / frame_time
                    } else {
                        71.0 + (reload_elapsed - frame_time) / (frame_time * 0.8)
                    }
                } else {
                    return Some((idle, idle, 0.0));
                };
                let current = frame.floor() as u16;
                return Some((current, current + 1, frame - current as f32));
            }
            if weapon == 3 {
                let (fire_end, reload_end) = grenade_cycle_times(frame_time);
                let frame = if elapsed < fire_end {
                    20.0 + elapsed / frame_time
                } else if elapsed < reload_end {
                    70.0 + (elapsed - fire_end) / frame_time
                } else {
                    return Some((idle, idle, 0.0));
                };
                let current = frame.floor() as u16;
                return Some((current, current + 1, frame - current as f32));
            }
            if weapon == 4 {
                let (fire_end, slow_start, cycle_end) = rifle_cycle_times(frame_time);
                let frame = if elapsed < fire_end {
                    20.0 + elapsed / frame_time
                } else if elapsed < slow_start {
                    59.0 + (elapsed - fire_end) / frame_time
                } else if elapsed < cycle_end {
                    60.0 + (elapsed - slow_start) / (cycle_end - slow_start)
                } else {
                    return Some((idle, idle, 0.0));
                };
                let current = frame.floor() as u16;
                return Some((current, current + 1, frame - current as f32));
            }
            if weapon == 1 {
                // The startup descriptor dispatches the held loop, whose
                // timing field is multiplied by 1.5 when dispatch succeeds.
                // Scheduling, inclusive wrap and transitions are approximate.
                let startup = 3.0 * frame_time;
                if elapsed < startup {
                    let frame = 20.0 + elapsed / frame_time;
                    let current = frame.floor() as u16;
                    return Some((current, current + 1, frame - current as f32));
                }
                let position = ((elapsed - startup) / (frame_time * 1.5)).rem_euclid(15.0);
                let current = 31 + position.floor() as u16;
                let next = if current == 45 { 31 } else { current + 1 };
                return Some((current, next, position.fract()));
            }
            if weapon == 6 {
                // 23..33 startup dispatches the 34..46 held-fire descriptor.
                // Scheduling, inclusive wrap and shot timing remain approximate.
                let startup = hyperblaster_startup_duration(frame_time);
                if elapsed < startup {
                    let frame = 23.0 + elapsed / frame_time;
                    let current = frame.floor() as u16;
                    return Some((current, current + 1, frame - current as f32));
                }
                let position = ((elapsed - startup) / frame_time).rem_euclid(13.0);
                let current = 34 + position.floor() as u16;
                let next = if current == 46 { 34 } else { current + 1 };
                return Some((current, next, position.fract()));
            }
            if weapon == 7 {
                // Descriptor 20..30 enters the 30..50 looping descriptor.
                // Wrap interpolation and wall-clock timing are approximations.
                let position = elapsed / frame_time;
                if position < 10.0 {
                    let frame = 20.0 + position;
                    let current = frame.floor() as u16;
                    return Some((current, current + 1, frame - current as f32));
                }
                let loop_pos = (position - 10.0).rem_euclid(21.0);
                let current = 30 + loop_pos.floor() as u16;
                let next = if current == 50 { 30 } else { current + 1 };
                return Some((current, next, loop_pos.fract()));
            }
            if weapon == 8 {
                // ThinkWeaponSupersonic (0x1011daa0) doubles flFrame_time after dispatch:
                // step 20->21 takes 1 * frame_time, steps 21..60 take 2 * frame_time each.
                let frame = if elapsed < frame_time {
                    20.0 + elapsed / frame_time
                } else {
                    21.0 + (elapsed - frame_time) / (frame_time * 2.0)
                };
                if frame < 60.0 {
                    let current = frame.floor() as u16;
                    return Some((current, current + 1, frame - current as f32));
                }
                return Some((idle, idle, 0.0));
            }
            if weapon == 5 {
                // Rocket Launcher plays 20..75 at normal frame_time (ready-again event at frame 40).
                let frame = 20.0 + elapsed / frame_time;
                if frame < 75.0 {
                    let current = frame.floor() as u16;
                    return Some((current, current + 1, frame - current as f32));
                }
                return Some((idle, idle, 0.0));
            }
            // Shots restart this clock. Fit tracks that are longer than the
            // native shot interval into that interval so automatic weapons can
            // progress through the whole track instead of freezing near its
            // beginning. This is a cadence approximation, not the original
            // engine's weapon-specific action state machine.
            let duration = (last - first) as f32 * frame_time;
            let cadence = WEAPONS[weapon].fire_interval;
            let effective_duration = if cadence.is_finite() && cadence > 0.0 {
                duration.min(cadence)
            } else {
                duration
            };
            let frame = first as f32 + elapsed * (last - first) as f32 / effective_duration;
            if frame < last as f32 {
                let current = frame.floor() as u16;
                return Some((current, current + 1, frame - current as f32));
            }
        }
    }
    Some((idle, idle, 0.0))
}

#[test]
pub(super) fn machinegun_view_animation_starts_then_loops() {
    let frame_time = 0.1;
    assert_eq!(view_weapon_frame(1, None, frame_time, false), Some((20, 20, 0.0)));
    assert_eq!(view_weapon_frame(1, Some(0.0), frame_time, false), Some((20, 21, 0.0)));
    let (frame, next, _) = view_weapon_frame(1, Some(0.31), frame_time, false).unwrap();
    assert_eq!((frame, next), (31, 32));
    let (frame, next, fraction) = view_weapon_frame(1, Some(2.475), frame_time, false).unwrap();
    assert_eq!((frame, next), (45, 31));
    assert!((fraction - 0.5).abs() < 0.0001);
    let (frame, next, fraction) = view_weapon_frame(1, Some(2.775), frame_time, false).unwrap();
    assert_eq!((frame, next), (32, 33));
    assert!((fraction - 0.5).abs() < 0.0001);
}

#[test]
pub(super) fn hyperblaster_view_animation_loops_across_shots() {
    let frame_time = 0.05;
    assert_eq!(view_weapon_frame(6, None, frame_time, false), Some((20, 20, 0.0)));
    assert_eq!(view_weapon_frame(6, Some(0.0), frame_time, false), Some((23, 24, 0.0)));
    assert_eq!(view_weapon_frame(6, Some(0.5), frame_time, false), Some((34, 35, 0.0)));
    let (frame, next, fraction) = view_weapon_frame(6, Some(1.125), frame_time, false).unwrap();
    assert_eq!((frame, next), (46, 34));
    assert!((fraction - 0.5).abs() < 0.0001);
    let (frame, next, fraction) = view_weapon_frame(6, Some(1.225), frame_time, false).unwrap();
    assert_eq!((frame, next), (35, 36));
    assert!((fraction - 0.5).abs() < 0.0001);
}

#[cfg(test)]
#[test]
pub(super) fn elektra_view_animation_starts_then_loops_without_resetting() {
    let frame_time = 0.05;
    assert_eq!(view_weapon_frame(7, None, frame_time, false), Some((101, 101, 0.0)));
    assert_eq!(view_weapon_frame(7, Some(0.0), frame_time, false), Some((20, 21, 0.0)));
    assert_eq!(view_weapon_frame(7, Some(0.5), frame_time, false), Some((30, 31, 0.0)));
    let (frame, next, fraction) = view_weapon_frame(7, Some(1.525), frame_time, false).unwrap();
    assert_eq!((frame, next), (50, 30));
    assert!((fraction - 0.5).abs() < 0.0001);
    let (frame, next, fraction) = view_weapon_frame(7, Some(1.6), frame_time, false).unwrap();
    assert_eq!((frame, next), (31, 32));
    assert!(fraction.abs() < 0.0001);
}

#[cfg(test)]
#[test]
pub(super) fn rifle_fire_transitions_to_slow_post_fire_frames() {
    let (fire_end, slow_start, cycle_end) = rifle_cycle_times(0.033);
    assert_eq!(view_weapon_frame(4, Some(0.0), 0.033, false), Some((20, 21, 0.0)));
    assert_eq!(view_weapon_frame(4, Some(fire_end), 0.033, false), Some((59, 60, 0.0)));
    assert_eq!(view_weapon_frame(4, Some(slow_start), 0.033, false), Some((60, 61, 0.0)));
    let (frame, next, fraction) = view_weapon_frame(4, Some((slow_start + cycle_end) * 0.5), 0.033, false).unwrap();
    assert_eq!((frame, next), (60, 61));
    assert!((fraction - 0.5).abs() < 0.0001);
    assert_eq!(view_weapon_frame(4, Some(cycle_end + 0.001), 0.033, false), Some((60, 60, 0.0)));
    assert!((cycle_end - WEAPONS[4].fire_interval).abs() < 0.0001);
}

#[cfg(test)]
#[test]
pub(super) fn grenade_fire_transitions_to_post_fire_even_without_ammo() {
    let (fire_end, reload_end) = grenade_cycle_times(0.05);
    assert_eq!(view_weapon_frame(3, Some(0.25), 0.05, false), Some((25, 26, 0.0)));
    assert_eq!(view_weapon_frame(3, Some(fire_end), 0.05, false), Some((70, 71, 0.0)));
    let (frame, next, fraction) = view_weapon_frame(3, Some(fire_end + 0.125), 0.05, false).unwrap();
    assert_eq!((frame, next), (72, 73));
    assert!((fraction - 0.5).abs() < 0.0001);
    assert_eq!(view_weapon_frame(3, Some(reload_end + 0.001), 0.05, false), Some((100, 100, 0.0)));
}

#[cfg(test)]
#[test]
pub(super) fn view_weapon_animation_clock_uses_idle_and_bounded_fire_ranges() {
    assert_eq!(view_weapon_frame(2, None, 0.05, false), Some((150, 150, 0.0)));
    assert_eq!(view_weapon_frame(2, Some(0.0), 0.05, false), Some((20, 21, 0.0)));
    let (a, b, fraction) = view_weapon_frame(2, Some(0.125), 0.05, false).unwrap();
    assert_eq!((a, b), (22, 23));
    assert!((fraction - 0.5).abs() < 0.001);
    assert_eq!(view_weapon_frame(2, Some(1.0), 0.05, false), Some((150, 150, 0.0)));
    assert_eq!(view_weapon_frame(2, Some(f32::NAN), 0.05, false), Some((150, 150, 0.0)));
    assert_eq!(view_weapon_frame(2, Some(0.1), 0.0, false), Some((150, 150, 0.0)));
    assert_eq!(view_weapon_frame(9, None, 0.05, false), None);
}

#[cfg(test)]
#[test]
pub(super) fn shotgun_fire_track_uses_asset_frame_timing() {
    assert_eq!(view_weapon_frame(2, Some(0.125), 0.05, false), Some((22, 23, 0.5)));
}

#[cfg(test)]
#[test]
pub(super) fn shotgun_cycle_transitions_to_reload_only_with_ammo() {
    let (fire_end, reload_end) = shotgun_cycle_times(0.033);
    assert_eq!(view_weapon_frame(2, Some(fire_end), 0.033, true), Some((70, 71, 0.0)));
    let (frame, _, _) = view_weapon_frame(2, Some(fire_end + 0.033 + 9.5 * 0.033 * 0.8), 0.033, true).unwrap();
    assert_eq!(frame, 80);
    assert_eq!(view_weapon_frame(2, Some(fire_end), 0.033, false), Some((150, 150, 0.0)));
    assert_eq!(view_weapon_frame(2, Some(reload_end + 0.001), 0.033, true), Some((150, 150, 0.0)));
}

#[cfg(test)]
#[test]
pub(super) fn weapon_cadences_follow_descriptor_event_estimates() {
    let frame = 0.033_f32;
    let expected = [
        10.0 * frame, 3.0 * frame * 1.5, 15.0 * frame,
        (10.0 + 17.0) * frame, (5.0 + 1.0) * frame + frame * 30.0 * 2.12,
        20.0 * frame, 3.0 * frame, frame, 79.0 * frame,
    ];
    for (weapon, expected) in WEAPONS.iter().zip(expected) {
        assert!((weapon.fire_interval - expected).abs() < 0.0001, "{}: {}", weapon.name, weapon.fire_interval);
    }
}

#[cfg(test)]
#[test]
pub(super) fn weapon_cadence_events_match_selected_engine_when_available() {
    let Ok(dll) = std::fs::read("../Bin/ShineEng.dll") else { return };
    let word = |offset: usize| u32::from_le_bytes(dll[offset..offset + 4].try_into().unwrap());
    // MachineGun and HyperBlaster steady-state shot events.
    for (base, frames, callback) in [
        (0x1908a0, [31, 34, 37, 40, 43], 0x1011ae80),
        (0x190ed8, [34, 37, 40, 43, 46], 0x1011d460),
    ] {
        let stride = if base == 0x1908a0 { 32 } else { 16 };
        for (i, frame) in frames.into_iter().enumerate() {
            assert_eq!(word(base + i * stride), frame);
            assert_eq!(word(base + i * stride + 12), callback);
        }
    }
    assert_eq!((word(0x190a88 + 4), word(0x190a88 + 8)), (70, 87));
    assert_eq!((word(0x190c58 + 4), word(0x190c58 + 8)), (59, 61));
    assert_eq!((word(0x1910f8), word(0x1910fc), word(0x191104)), (30, 50, 0x1011dd10));
}

#[cfg(test)]
#[test]
pub(super) fn rocket_smd_aligns_along_x_after_rigid_pose() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
    if !data.is_dir() { return; }
    let bytes = std::fs::read(data.join("models/level/rocket.smd")).unwrap();
    let mut mesh = crate::renderer::formats::smd::SmdModelData::parse(&bytes).unwrap();
    assert!(mesh.prepare_rigid_player_preview());
    let sx = mesh.bounds_max[0] - mesh.bounds_min[0];
    let sy = mesh.bounds_max[1] - mesh.bounds_min[1];
    let sz = mesh.bounds_max[2] - mesh.bounds_min[2];
    assert!(sx > sy && sx > sz, "expected rocket nose along X, got extents ({sx}, {sy}, {sz})");
    let skel = mesh.skeleton.as_ref().expect("rocket skeleton");
    let mats = skel.static_preview_matrices().expect("rocket static preview matrices");
    let glow_idx = skel
        .bone_materials
        .iter()
        .position(|m| m.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(b"Rocket_Glow")))
        .or_else(|| skel.bone_names.iter().position(|n| n.eq_ignore_ascii_case(b"Joint2")))
        .expect("Rocket_Glow/Joint2 bone");
    let off = [mats[glow_idx][12], mats[glow_idx][13], mats[glow_idx][14]];
    assert!(
        off[0] < -45.0 && off[0] > -46.5 && off[1].abs() < 1e-3 && off[2].abs() < 1e-3,
        "unexpected Rocket_Glow bone offset: {off:?}"
    );
}

#[cfg(test)]
#[test]
pub(super) fn view_weapon_high_fov_adjustment_uses_horizontal_angle() {
    let vertical_4_3 = (2.0 * (0.75f32).atan()).to_degrees();
    assert!(view_weapon_fov_drop(vertical_4_3, 4.0 / 3.0).abs() < 0.001);
    assert!((view_weapon_fov_drop(90.0, 1.0) - 0.0).abs() < 0.001);
    assert!(view_weapon_fov_drop(90.0, 16.0 / 9.0) < -3.0);
    assert_eq!(view_weapon_fov_drop(f32::NAN, 1.0), 0.0);
}

#[cfg(test)]
#[test]
pub(super) fn view_weapon_ranges_match_selected_engine_descriptors_when_available() {
    let Ok(dll) = std::fs::read("../Bin/ShineEng.dll") else { return };
    // Baseline PE's .data section has matching RVA/file offsets.
    let descriptors = [
        (0x190da0, 0x190de8), (0x190858, 0x190950),
        (0x190b00, 0x190b48), (0x190a18, 0x190a60),
        (0x190be8, 0x190c30), (0x190cd0, 0x190d28),
        (0x190e60, 0x190f38), (0x191080, 0x191118),
        (0x190fb0, 0x191008),
    ];
    let word = |offset: usize| u32::from_le_bytes(dll[offset..offset + 4].try_into().unwrap());
    for (index, (idle, fire)) in descriptors.into_iter().enumerate() {
        let expected = VIEW_WEAPON_FRAMES[index];
        assert_eq!((word(idle + 4), word(fire + 4), word(fire + 8)),
            (expected.0.into(), expected.1.into(), expected.2.into()), "weapon {index}");
    }
}

pub(super) fn view_weapon_posed_matrices(
    model: &ViewWeaponModel,
    weapon: usize,
    fire_elapsed: Option<f32>,
    release_elapsed: Option<f32>,
    shotgun_reload: bool,
) -> Option<Vec<[f32; 16]>> {
    let action = model.action.as_ref()?;
    let frame_time = action.frame_time?;
    let (frame, next, fraction) = if matches!(weapon, 1 | 6 | 7) {
        release_elapsed
            .and_then(|elapsed| release_weapon_frame(weapon, elapsed, frame_time))
            .or_else(|| view_weapon_frame(weapon, fire_elapsed, frame_time, shotgun_reload))?
    } else {
        view_weapon_frame(weapon, fire_elapsed, frame_time, shotgun_reload)?
    };
    let slot = crate::renderer::formats::sma::PoseSlot {
        action_index: 0,
        frame,
        next_frame: next,
        fraction: f64::from(fraction),
        flags: 8,
        blend_mode: 0,
        first: 0,
        last: 0,
        mode6_progress: None,
    };
    model.mesh.skeleton.as_ref()?.layered_pose_matrices(std::slice::from_ref(action), &[slot], false).ok()
}

/// UpdateAndQueueSmdModel (2001ac40): translate, then yaw, pitch and roll.
/// The renderer and compiler use the same x87 matrix multiply and angle constants.
pub(super) fn weapon_entity_matrix(origin: [f32; 3], angles: [f32; 3]) -> Option<[f32; 16]> {
    use crate::renderer::formats::skeleton::smd_pose::{PoseBone, pose_matrices};
    let root = PoseBone {
        parent: None, flags: 8 | 6, base_translation: origin, base_rotation: angles,
    };
    pose_matrices::<true>(&[root], &[([0.; 3], [0.; 3])]).ok()?.pop()
}

pub(super) fn weapon_world_to_eye(
    mut world: [f32; 16], basis: [[f32; 3]; 3], camera: [f32; 3],
) -> [f32; 16] {
    for col in world.chunks_exact_mut(4) {
        let v: [f32; 3] = std::array::from_fn(|i| col[i] - camera[i] * col[3]);
        for k in 0..3 {
            col[k] = (0..3).map(|i| basis[k][i] * v[i]).sum();
        }
    }
    world
}

pub(super) fn stored_view_matrix(basis: [[f32; 3]; 3], eye: [f32; 3]) -> [f32; 16] {
    // RendOGL stores the view translation before multiplying by the model.
    // Subtracting the eye first loses this rounding for pitched views.
    let mut view = [0.; 16];
    for (row, axis) in basis.iter().enumerate() {
        for i in 0..3 { view[i * 4 + row] = axis[i]; }
        view[12 + row] = -(0..3).map(|i| f64::from(axis[i]) * f64::from(eye[i])).sum::<f64>() as f32;
    }
    view[15] = 1.;
    view
}

/// 20043de0 uses the original bone-local normal and stores only the final UV.
pub(super) fn weapon_chrome_uv(m: &[f32; 16], normal: [f32; 3]) -> [f32; 2] {
    std::array::from_fn(|i| {
        let value = (0..3).map(|k| f64::from(m[k * 4 + i]) * f64::from(normal[k])).sum::<f64>();
        ((value + 1.0) * 0.5) as f32
    })
}

/// RendOGL submits a separate entity for each bone. The entity origin
/// passes through world-space f32 storage before GL applies the view.
pub(super) fn weapon_bone_modelview(
    weapon: &[f32; 16], mut bone: [f32; 16], x_scale: f32,
    basis: [[f32; 3]; 3], camera: [f32; 3],
) -> [f32; 16] {
    for col in bone.chunks_exact_mut(4) {
        (col[0], col[1]) = (-col[1] * x_scale, col[0]);
    }
    let mut mv = crate::frontend::gl_backend::math::mul(weapon, &bone);
    let delta: [f32; 3] = std::array::from_fn(|i| {
        let d = (0..3).map(|k| basis[k][i] * mv[12 + k]).sum::<f32>();
        (camera[i] + d) - camera[i] - d
    });
    for k in 0..3 {
        mv[12 + k] += (0..3).map(|i| basis[k][i] * delta[i]).sum::<f32>();
    }
    mv
}

#[test]
fn weapon_bone_translation_rounds_at_world_origin_before_view_transform() {
    let identity = crate::frontend::gl_backend::math::IDENTITY;
    let basis = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    let mut bone = identity;
    bone[13] = -12.0003;
    let near = weapon_bone_modelview(&identity, bone, 1., basis, [0.; 3]);
    let far = weapon_bone_modelview(&identity, bone, 1., basis, [-14960., 0., 0.]);
    assert_eq!(near[12], 12.0003);
    assert_eq!(far[12], 12.);
    assert_eq!(&near[..12], &far[..12]);
}

#[cfg(test)]
fn pose_view_weapon_frame(
    model: &ViewWeaponModel,
    frame: u16,
    next: u16,
    fraction: f32,
) -> Option<(Vec<[f32; 3]>, Vec<[f32; 3]>)> {
    posed_weapon_geometry(model, frame, next, fraction, false).map(|(v, n, _)| (v, n))
}

pub(super) fn weapon_frame_matrices(
    model: &ViewWeaponModel, frame: u16, next: u16, fraction: f32,
) -> Option<Vec<[f32; 16]>> {
    let action = model.action.as_ref()?;
    let skeleton = model.mesh.skeleton.as_ref()?;
    let slot = crate::renderer::formats::sma::PoseSlot {
        action_index: 0,
        frame,
        next_frame: next,
        fraction: f64::from(fraction),
        flags: 8,
        blend_mode: 0,
        first: 0,
        last: 0,
        mode6_progress: None,
    };
    skeleton.layered_pose_matrices(std::slice::from_ref(action), &[slot], false).ok()
}

pub(super) fn posed_weapon_geometry(
    model: &ViewWeaponModel, frame: u16, next: u16, fraction: f32, bone_local: bool,
) -> Option<(Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 16]>)> {
    let skeleton = model.mesh.skeleton.as_ref()?;
    let source_verts = model.mesh.rigid_source_vertices.as_deref()?;
    let matrices = weapon_frame_matrices(model, frame, next, fraction)?;
    let vertices = skeleton
        .skin_vertices(source_verts, &matrices, bone_local)
        .or_else(|_| if bone_local { Ok(source_verts.to_vec()) } else { skeleton.rigid_vertices_from_matrices(source_verts, &matrices) })
        .ok()?;
    let normals = model.mesh.rigid_source_normals.as_deref()
        .and_then(|src| skeleton.rigid_normals_from_matrices(src, &matrices).ok())
        .unwrap_or_else(|| model.mesh.normals.clone());
    Some((vertices, normals, matrices))
}

#[cfg(test)]
pub(super) fn view_weapon_pose(
    model: &ViewWeaponModel,
    weapon: usize,
    fire_elapsed: Option<f32>,
    shotgun_reload: bool,
) -> Option<(Vec<[f32; 3]>, Vec<[f32; 3]>)> {
    let action = model.action.as_ref()?;
    let (frame, next, fraction) = view_weapon_frame(weapon, fire_elapsed, action.frame_time?, shotgun_reload)?;
    pose_view_weapon_frame(model, frame, next, fraction)
}

pub(super) fn release_weapon_frame(weapon: usize, elapsed: f32, frame_time: f32) -> Option<(u16, u16, f32)> {
    if !elapsed.is_finite() || elapsed < 0.0 || !frame_time.is_finite() || frame_time <= 0.0 {
        return None;
    }
    let (first, last, idle) = match weapon {
        1 => (24.0, 30.0, 20),
        6 => (170.0, 200.0, 20),
        7 => (50.0, 60.0, 101),
        _ => return None,
    };
    let frame = first + elapsed / frame_time;
    if frame >= last { return Some((idle, idle, 0.0)); }
    let current = frame.floor() as u16;
    Some((current, current + 1, frame - current as f32))
}

/// `(holster_first, holster_last, draw_first, draw_last)` from `ShineEng.dll` viewmodel
/// descriptors (`0x10190808..0x10191058`). Sparse tracks hold their last
/// key; the action clock still runs through the descriptor's final interval.
/// Note: MachineGun (`1`) plays both holster (`100..88`) and draw (`88..58`) in reverse
/// (`0x20000000` flag in `StartSmdAnimationActionWithFrameRanges`), and scales draw
/// `flFrame_time *= 1.5` after dispatch.
pub fn weapon_switch_frames(weapon: usize) -> (u16, u16, u16, u16) {
    match weapon {
        0 => (230, 255, 255, 340),
        1 => (100, 88, 88, 58),
        2 => (120, 130, 140, 150),
        3 => (30, 50, 50, 101),
        4 => (30, 40, 42, 60),
        5 => (75, 100, 100, 126),
        6 => (200, 230, 230, 261),
        7 => (60, 80, 80, 100),
        8 => (60, 80, 80, 101),
        _ => (50, 50, 50, 50),
    }
}

/// Total duration in seconds for a weapon's holster (`is_draw = false`) or draw (`is_draw = true`)
/// animation, matching `ShineEng.dll` (`ThinkWeapon*`) + `RendOGL.dll` reverse/post-dispatch scaling.
pub fn weapon_switch_duration(weapon: usize, is_draw: bool, frame_time: f32) -> f32 {
    let ft = if frame_time.is_finite() && frame_time > 0.0 { frame_time } else { 0.033 };
    let (hf, hl, df, dl) = weapon_switch_frames(weapon);
    let (first, last) = if is_draw { (df, dl) } else { (hf, hl) };
    let steps = first.abs_diff(last) as f32;
    if steps <= 0.0 {
        return 0.0;
    }
    if weapon == 1 && is_draw {
        // ThinkWeaponMachineGun (0x1011c0e0) multiplies flFrame_time by 1.5 after dispatch.
        ft + (steps - 1.0) * (ft * 1.5)
    } else {
        steps * ft
    }
}

/// The pistol draw spans 85 updates. Its published frame boundaries are
/// successive f32 additions to the absolute start time (not elapsed / dt).
pub(super) fn switch_pose_at(weapon: usize, draw: bool, elapsed: f32, dt: f32, now: f32)
    -> Option<(u16, u16, f32)>
{
    use crate::renderer::formats::sma::{ForwardClock, pose_fraction};
    let fallback = switch_weapon_frame(weapon, draw, elapsed, dt)?;
    if weapon != 0 || !draw { return Some(fallback); }
    let (_, _, first, last) = weapon_switch_frames(weapon);
    let Ok(mut clock) = ForwardClock::new(first.into(), last.into(), now - elapsed, dt) else {
        return Some(fallback);
    };
    if clock.advance(now, usize::from(last - first) + 1).is_err() { return Some(fallback); }
    let (a, b, t, u, _) = clock.pose_state(now)?;
    Some((a as u16, b as u16, pose_fraction(t, u, now)))
}

#[test]
fn pistol_draw_uses_published_absolute_frame_boundaries() {
    // Recorded action slot at 50 ms steps, starting at 1.0500488.
    let now = 2.03833;
    let sample = switch_pose_at(0, true, now - 1.0500488, 0.033, now).unwrap();
    assert_eq!((sample.0, sample.1), (284, 285));
    assert_eq!(sample.2, crate::renderer::formats::sma::pose_fraction(2.0070486, 2.0400486, now));
}

#[test]
fn pistol_entity_uses_world_yaw_before_converting_to_radians() {
    let [pitch, yaw, roll] = viewmodel_bob_angles(2.03833, 0., 0., 0);
    let matrix = weapon_entity_matrix([-14960., 40., 55.345753], [pitch, 90. + yaw, roll]).unwrap();
    assert_eq!(&matrix[..3], &[-0.0062320246, 0.99996114, -0.0062320596]);
    assert_eq!(&matrix[12..], &[-14960., 40., 55.345753, 1.]);
}

pub(super) fn switch_weapon_frame(weapon: usize, is_draw: bool, elapsed: f32, frame_time: f32) -> Option<(u16, u16, f32)> {
    if !elapsed.is_finite() || elapsed < 0.0 || !frame_time.is_finite() || frame_time <= 0.0 {
        return None;
    }
    let (hf, hl, df, dl) = weapon_switch_frames(weapon);
    let (first, last) = if is_draw { (df, dl) } else { (hf, hl) };
    if first == last {
        return Some((first, first, 0.0));
    }
    let steps = first.abs_diff(last) as f32;
    let progress = if weapon == 1 && is_draw {
        if elapsed < frame_time {
            elapsed / frame_time
        } else {
            1.0 + (elapsed - frame_time) / (frame_time * 1.5)
        }
    } else {
        elapsed / frame_time
    };
    if progress >= steps {
        return Some((last, last, 0.0));
    }
    let whole = progress.floor() as u16;
    let frac = progress - whole as f32;
    if first < last {
        let current = first + whole;
        Some((current, (current + 1).min(last), frac))
    } else {
        let current = first.saturating_sub(whole);
        Some((current, current.saturating_sub(1).max(last), frac))
    }
}

#[cfg(test)]
#[test]
#[ignore = "run python3 effectlab/weapon_switch.py to capture the original first"]
fn original_weapon_switch_trace() {
    let data = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").expect("shipped Data directory");
    let data = Path::new(&data);
    let map = super::load_slv_map("Enter", &data.join("Maps"), Some(data), |_| Some(1)).unwrap();
    let trace = std::fs::read_to_string("target/effectlab/weapon-switch/switch.txt").unwrap();
    let rows: Vec<_> = trace.lines().map(|line| {
        let fields: Vec<_> = line.split_whitespace().map(|s| s.parse::<f32>().unwrap()).collect();
        assert_eq!(fields.len(), 12);
        assert!(fields.iter().all(|v| v.is_finite()));
        fields
    }).collect();
    assert_eq!(rows.len(), 820);
    for (n, row) in rows.iter().enumerate() {
        assert_eq!(row[0], n as f32);
        if n > 0 { assert!((0.045..0.055).contains(&(row[1] - rows[n-1][1]))); }
    }
    let mut failures = Vec::new();
    for source in 0..9 {
        let mut n = 80 * (source + 1) + 1;
        for (weapon, draw) in [(source, false), ((source + 1) % 9, true)] {
            let view = map.hand_models[weapon].as_ref().unwrap().view.as_ref().unwrap();
            let ft = view.action.as_ref().unwrap().frame_time.unwrap();
            let start = rows[n][1];
            let first = n;
            let label = format!("{} {}", WEAPONS[weapon].name, if draw { "draw" } else { "holster" });
            let duration = weapon_switch_duration(weapon, draw, ft);
            let mut max_error = 0.0f32;
            let mut moving = false;
            let mut previous = None;
            // The original action slot stays on the same start time until
            // the next action. Do not derive its end from native ranges.
            while rows[n][8] == start {
                let r = &rows[n];
                assert_eq!(r[2], weapon as f32, "{label} sample {n}");
                let elapsed = r[1] - start;
                let (cur, next, fraction) = switch_weapon_frame(weapon, draw, elapsed, ft).unwrap();
                let og_fraction = (r[1] - r[9]) / (r[10] - r[9]);
                assert!((0.0..=1.0).contains(&og_fraction));
                let error = (fraction - og_fraction).abs();
                max_error = max_error.max(error);
                if elapsed >= duration || cur as f32 != r[5] || next as f32 != r[6] || error > 0.004 {
                    failures.push(format!("{label} sample {n}: {cur}->{next} {fraction:.4} vs OG {}->{} {og_fraction:.4}", r[5], r[6]));
                }
                let (vertices, _) = switch_weapon_pose(view, weapon, draw, elapsed).unwrap();
                assert_eq!(vertices.len(), view.mesh.vertices.len());
                assert!(vertices.iter().flatten().all(|v| v.is_finite()));
                if let Some(old) = previous.replace(vertices) {
                    moving |= old != *previous.as_ref().unwrap();
                }
                n += 1;
            }
            assert!(moving, "{label} produced a stationary mesh");
            let r = &rows[first];
            let steps = (r[4] - r[3]).abs();
            let og_duration = r[10] - start + (steps - 1.0) * r[7];
            if (duration - og_duration).abs() > 0.00001 || rows[n][1] - start < duration {
                failures.push(format!("{label}: duration {duration} vs OG {og_duration}"));
            }
            println!("{label}: {}->{} {:.1} ms, {} samples, max fraction error {max_error:.5}",
                r[3], r[4], duration * 1000.0, n-first);
        }
        let target = (source + 1) % 9;
        assert_eq!(rows[n][2], target as f32);
        assert_eq!(rows[n][5], VIEW_WEAPON_FRAMES[target].0 as f32, "idle after {source}");
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[cfg(test)]
#[test]
pub(super) fn weapon_switch_descriptors_match_selected_engine_when_available() {
    let Ok(dll) = std::fs::read("../Bin/ShineEng.dll") else { return };
    // (holster_rva, draw_rva)
    let descriptors = [
        (0x190d78usize, 0x190d50usize), // Pistol
        (0x190830, 0x190808), // MachineGun (reversed)
        (0x190ad8, 0x190ab0), // Shotgun
        (0x1909f0, 0x1909c8), // GrenadeLauncher
        (0x190bc0, 0x190b98), // Rifle
        (0x190ca8, 0x190c80), // RocketLauncher
        (0x190e38, 0x190e10), // HyperBlaster
        (0x191058, 0x191030), // Elektra
        (0x190f88, 0x190f60), // Sonic
    ];
    let word = |offset: usize| u32::from_le_bytes(dll[offset..offset + 4].try_into().unwrap()) as u16;
    for (idx, (h_off, d_off)) in descriptors.into_iter().enumerate() {
        let expected = (
            word(h_off + 4),
            word(h_off + 8),
            word(d_off + 4),
            word(d_off + 8),
        );
        assert_eq!(weapon_switch_frames(idx), expected, "weapon {idx}");
    }
}

#[cfg(test)]
#[test]
pub(super) fn switch_weapon_frame_handles_reversed_machinegun_and_draw_scaling() {
    let ft = 0.033;
    // MachineGun holster: 100 -> 88 reversed (12 * 0.033 = 0.396s)
    assert!((weapon_switch_duration(1, false, ft) - 12.0 * ft).abs() < 1e-5);
    assert_eq!(switch_weapon_frame(1, false, 0.0, ft), Some((100, 99, 0.0)));
    let (cur, next, frac) = switch_weapon_frame(1, false, 1.5 * ft, ft).unwrap();
    assert_eq!((cur, next), (99, 98));
    assert!((frac - 0.5).abs() < 1e-4);
    assert_eq!(switch_weapon_frame(1, false, 12.0 * ft + 0.001, ft), Some((88, 88, 0.0)));
    // MachineGun draw: 88 -> 58 reversed, first step at ft, remaining 29 at 1.5 * ft
    assert!((weapon_switch_duration(1, true, ft) - (ft + 29.0 * ft * 1.5)).abs() < 1e-5);
    assert_eq!(switch_weapon_frame(1, true, 0.0, ft), Some((88, 87, 0.0)));
    let (cur, next, frac) = switch_weapon_frame(1, true, ft + 0.5 * (ft * 1.5), ft).unwrap();
    assert_eq!((cur, next), (87, 86));
    assert!((frac - 0.5).abs() < 1e-4);
    assert_eq!(switch_weapon_frame(1, true, ft + 29.0 * ft * 1.5 + 0.001, ft), Some((58, 58, 0.0)));
    // Pistol holster/draw forward
    assert!((weapon_switch_duration(0, false, ft) - 25.0 * ft).abs() < 1e-5);
    assert!((weapon_switch_duration(0, true, ft) - 85.0 * ft).abs() < 1e-5);
    assert_eq!(switch_weapon_frame(0, false, 0.0, ft), Some((230, 231, 0.0)));
    assert_eq!(switch_weapon_frame(0, true, 0.0, ft), Some((255, 256, 0.0)));
}

#[cfg(test)]
#[test]
pub(super) fn sonic_fire_uses_first_frame_unscaled_then_doubled() {
    let ft = 0.033;
    let (fire_t, fly_t, end_t) = sonic_cycle_times(ft);
    assert!((fire_t - 23.0 * ft).abs() < 1e-5);
    assert!((fly_t - 29.0 * ft).abs() < 1e-5);
    assert!((end_t - 79.0 * ft).abs() < 1e-5);
    assert_eq!(view_weapon_frame(8, Some(0.0), ft, false), Some((20, 21, 0.0)));
    assert_eq!(view_weapon_frame(8, Some(ft), ft, false), Some((21, 22, 0.0)));
    assert_eq!(view_weapon_frame(8, Some(fire_t), ft, false), Some((32, 33, 0.0)));
    assert_eq!(view_weapon_frame(8, Some(end_t + 0.001), ft, false), Some((101, 101, 0.0)));
}

#[cfg(test)]
pub(super) fn switch_weapon_pose(
    model: &ViewWeaponModel,
    weapon: usize,
    is_draw: bool,
    elapsed: f32,
) -> Option<(Vec<[f32; 3]>, Vec<[f32; 3]>)> {
    let action = model.action.as_ref()?;
    let (frame, next, fraction) = switch_weapon_frame(weapon, is_draw, elapsed, action.frame_time?)?;
    pose_view_weapon_frame(model, frame, next, fraction)
}

#[cfg(test)]
pub(super) fn release_weapon_pose(
    model: &ViewWeaponModel,
    weapon: usize,
    elapsed: f32,
) -> Option<(Vec<[f32; 3]>, Vec<[f32; 3]>)> {
    let action = model.action.as_ref()?;
    let (frame, next, fraction) = release_weapon_frame(weapon, elapsed, action.frame_time?)?;
    pose_view_weapon_frame(model, frame, next, fraction)
}

/// Compute `SphereMapEnvironment` UVs (`ComputeSphereMapEntityAxisTexcoords` 0x20043de0)
/// for a first-person viewmodel vertex normal in model space.
/// `ClientQueueFirstPersonWeaponModel` (0x10014a80) sets entity `aRender_axis = [forward, -right, up]`,
/// so model-space `(nx, ny, nz)` maps to world normal:
/// `world_n = nx * cam_forward + (-ny * x_scale) * cam_right + nz * cam_up`,
/// and `(s, t) = ((world_n.x + 1) * 0.5, (world_n.y + 1) * 0.5)`.
pub(super) fn view_weapon_sphere_map_env_uv(
    model_normal: [f32; 3],
    cam_right: [f32; 3],
    cam_forward: [f32; 3],
    cam_up: [f32; 3],
    x_scale: f32,
) -> [f32; 2] {
    let wx = model_normal[0] * cam_forward[0]
        - model_normal[1] * x_scale * cam_right[0]
        + model_normal[2] * cam_up[0];
    let wy = model_normal[0] * cam_forward[1]
        - model_normal[1] * x_scale * cam_right[1]
        + model_normal[2] * cam_up[1];
    [(wx + 1.0) * 0.5, (wy + 1.0) * 0.5]
}

#[test]
pub(super) fn elektra_release_samples_post_fire_then_idle() {
    assert_eq!(release_weapon_frame(7, 0.0, 0.05), Some((50, 51, 0.0)));
    assert_eq!(release_weapon_frame(7, 0.125, 0.05), Some((52, 53, 0.5)));
    assert_eq!(release_weapon_frame(7, 0.5, 0.05), Some((101, 101, 0.0)));
    assert_eq!(release_weapon_frame(7, f32::NAN, 0.05), None);
}

#[test]
pub(super) fn machinegun_release_samples_post_fire_then_idle() {
    assert_eq!(release_weapon_frame(1, 0.0, 0.05), Some((24, 25, 0.0)));
    assert_eq!(release_weapon_frame(1, 0.125, 0.05), Some((26, 27, 0.5)));
    assert_eq!(release_weapon_frame(1, 0.31, 0.05), Some((20, 20, 0.0)));
    assert_eq!(release_weapon_frame(0, 0.0, 0.05), None);
}

#[test]
pub(super) fn hyperblaster_release_samples_post_fire_then_idle() {
    assert_eq!(release_weapon_frame(6, 0.0, 0.05), Some((170, 171, 0.0)));
    assert_eq!(release_weapon_frame(6, 0.125, 0.05), Some((172, 173, 0.5)));
    assert_eq!(release_weapon_frame(6, 1.51, 0.05), Some((20, 20, 0.0)));
}

#[test]
fn weapon_chrome_uses_entity_axes_and_mirrors_only_the_lateral_axis() {
    // Looking along +Y, then pitching straight up with the same right axis.
    let right = [1., 0., 0.];
    let forward = [0., 1., 0.];
    let up = [0., 0., 1.];
    for (scale, s) in [(1., 0.), (-1., 1.)] {
        let uv = |n| view_weapon_sphere_map_env_uv(n, right, forward, up, scale);
        assert_eq!(uv([1., 0., 0.]), [0.5, 1.]);
        assert_eq!(uv([0., 1., 0.]), [s, 0.5]);
        assert_eq!(uv([0., 0., 1.]), [0.5, 0.5]);
        let pitched = view_weapon_sphere_map_env_uv(up, right, up, [0., -1., 0.], scale);
        assert_eq!(pitched, [0.5, 0.]);
    }
}

/// Viewmodel bob angles matching `ClientCalculateViewWeaponTransform` (`0x10014650`).
// ClientCalculateViewWeaponTransform (10014650): the gait drives angles;
// only idle sway uses the clock. Translation already includes the weapon spring.
pub(super) fn viewmodel_bob_angles(time: f32, horizontal_speed: f32, stride: f32, active_weapon: usize) -> [f32; 3] {
    viewmodel_angles([0.; 3], time, horizontal_speed, stride, active_weapon)
}

pub(super) fn viewmodel_angles(base: [f32; 3], time: f32, horizontal_speed: f32, stride: f32, active_weapon: usize) -> [f32; 3] {
    if !time.is_finite() || !horizontal_speed.is_finite() || !stride.is_finite() {
        return base;
    }
    // 100146d9 stores the gait-adjusted angles. 1001497f keeps the sine
    // product on the x87 stack until it has been added to each angle.
    let speed = f64::from(horizontal_speed);
    let stride = f64::from(stride);
    let sway = f64::from(time).sin() * (speed + 40.0) * 0.01;
    let scale = if active_weapon == 5 { 0.25 } else { 1.0 };
    let fbob = speed * stride * scale;
    let gait = [stride.abs() * speed * 0.005, fbob * 0.01, fbob * 0.005];
    std::array::from_fn(|i| {
        let angle = (f64::from(base[i]) + gait[i]) as f32;
        (f64::from(angle) + sway) as f32
    })
}

#[cfg(test)]
#[test]
pub(super) fn viewmodel_bob_follows_camera_stride() {
    assert_eq!(viewmodel_angles([0., 90., 0.], 2.0396729, 0., 0., 0)[1], 90.356834);
    assert_eq!(viewmodel_bob_angles(0.0, 200.0, 0.0, 0), [0.0; 3]);
    assert_eq!(viewmodel_bob_angles(0.0, 200.0, 1.0, 0), [1.0, 2.0, 1.0]);
    assert_eq!(viewmodel_bob_angles(0.0, 200.0, -1.0, 0), [1.0, -2.0, -1.0]);
    assert_eq!(viewmodel_bob_angles(0.0, 200.0, -1.0, 5), [1.0, -0.5, -0.25]);
}

pub(super) fn held_weapon_triangles(
    mesh: &crate::renderer::formats::smd::SmdModelData,
    name: &str,
) -> Option<(Vec<([f32; 3], [f32; 2])>, Vec<([f32; 3], [f32; 2])>)> {
    let skeleton = mesh.skeleton.as_ref()?;
    let flash = skeleton.shipped_hand_flash_range(name.as_bytes())?;
    // The solid geometry of the shipped hands/ attachments belongs to
    // their first joint. Its local -Y is the barrel axis in parsed SMD space.
    let body = *skeleton.vertex_ranges.first()?;
    let matrix = skeleton.matrices.first()?;
    // Project bind-pose up onto the plane perpendicular to the barrel.
    // Disk Y is up; the parser maps disk XYZ to (-Z, -X, Y).
    let up_x = -matrix[9];
    let up_z = matrix[5];
    let length = up_x.hypot(up_z);
    if length < 1e-5 { return None; }
    let (up_x, up_z) = (up_x / length, up_z / length);
    let mut triangles = Vec::new();
    let mut flash_triangles = Vec::new();
    for &(vertices, uvs) in &mesh.faces {
        use crate::renderer::formats::smd::face_in_vertex_range;
        let target = if face_in_vertex_range(vertices, flash) {
            &mut flash_triangles
        } else if face_in_vertex_range(vertices, body) {
            &mut triangles
        } else {
            return None;
        };
        for (&vertex, &uv) in vertices.iter().zip(&uvs) {
            let &[x, y, z] = mesh.vertices.get(vertex as usize)?;
            // Camera-relative (right, forward, up); right = forward × up.
            let point = [-up_z * x + up_x * z, -y, up_x * x + up_z * z];
            target.push((point, *mesh.texcoords.get(uv as usize)?));
        }
    }
    Some((triangles, flash_triangles))
}


