//! Bounded, approximate static SMD hierarchy for debug visualization.
//! This is not the original animation evaluator.
use super::resource::ResourceArchive;

#[path = "../../../shared/smd_pose.rs"]
pub(crate) mod smd_pose;
pub use smd_pose::PoseBone;

// RendOGL 20002230, affine branch. The x87 code spills selected minors
// and the scaled first row to floats while retaining the other intermediates.
fn inverse_weapon_affine(m: &[f32; 16]) -> Option<[f32; 16]> {
    let [a, b, c, _, d, e, f, _, g, h, i, _, x, y, z, _] = m.map(f64::from);
    let spill = |v: f64| f64::from(v as f32);
    let u = e * i - h * f;
    let v = spill(h * c - b * i);
    let w = b * f - c * e;
    let det = g * w + d * v + a * u;
    if det == 0.0 || !det.is_finite() { return None; }
    let r = det.recip();
    let (a, d, g, x) = (spill(a * r), spill(d * r), spill(g * r), x * r);
    let p = spill(d * h - g * e);
    let q = spill(a * h - g * b);
    let s = spill(a * e - d * b);
    let l = spill(d * y - x * e);
    let t = spill(g * y - x * h);
    let n = x * b - a * y;
    Some([
        u * r, v * r, spill(w) * r, 0.,
        g * f - d * i, a * i - g * c, d * c - a * f, 0.,
        p, -q, s, 0.,
        -(t * f - l * i + p * z), t * c + q * z + n * i, -(l * c + s * z + n * f), 1.,
    ].map(|v| v as f32))
}

fn rigid_bind_components(m: &[f32; 16], offset: [f32; 3], scale: f32) -> Option<([f32; 3], [f32; 3])> {
    let (pos, _) = smd_pose::rigid_bind_components(m, offset, scale)?;
    // DecomposeMatrixTransform (20001130) normalizes the first column
    // and removes its projection from each remaining column independently.
    let column = |j: usize| {
        let dot = if j == 0 { 0.0 } else {
            (0..3).map(|i| f64::from(m[i]) * f64::from(m[j + i])).sum::<f64>()
        };
        // FST leaves the projection and length on the x87 stack for
        // component zero; the other two components reload the f32 spills.
        let v: [f32; 3] = std::array::from_fn(|i| {
            let projection = if i == 0 { dot } else { f64::from(dot as f32) };
            (f64::from(m[j + i]) - projection * f64::from(m[i])) as f32
        });
        let length = v.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>().sqrt();
        [(f64::from(v[0]) / length) as f32, v[1] / length as f32, v[2] / length as f32]
    };
    let (a, b, c) = (column(0), column(4), column(8));
    let sy = (-a[2]).clamp(-1., 1.);
    let cy = (1. - f64::from(sy).powi(2)).sqrt() as f32;
    let degrees = |y: f32, x: f32| {
        let radians = f64::from(y).atan2(f64::from(x)) as f32;
        (f64::from(radians) * 180. * std::f64::consts::FRAC_1_PI) as f32
    };
    let rot = if cy < 0.001 {
        [-degrees(-c[1], b[1]), 90.0f32.copysign(sy), 0.]
    } else {
        [-degrees(b[2], c[2]), degrees(sy, cy), -degrees(a[1], a[0])]
    };
    Some((pos, rot))
}

pub fn pose_matrices(bones: &[PoseBone], animated: &[([f32; 3], [f32; 3])])
    -> Result<Vec<[f32; 16]>, &'static str>
{
    smd_pose::pose_matrices::<false>(bones, animated)
}

/// Select an attachment only when the submitted entity requests one and both
/// registry and pose indices are valid. Index zero is the null model.
pub fn attachment_matrix(flags: u32, bone: u8, model: u8,
    model_count: usize, matrices: &[[f32; 16]]) -> Option<(usize, [f32; 16])>
{
    if flags & 0x1000 == 0 || model == 0 || model as usize >= model_count { return None; }
    let matrix = *matrices.get(bone as usize)?;
    if matrix.iter().any(|v| !v.is_finite()) { return None; }
    Some((model as usize, matrix))
}

/// Parse the model-group-count records beginning at entity +0x2b0.
/// The first word is unused by this renderer path; the second is a signed
/// bone index and the last three are renderer-order Euler offsets.
pub fn parse_bone_rotations(bytes: &[u8], count: usize, bone_count: usize)
    -> Result<Vec<(usize, [f32; 3])>, &'static str>
{
    if count > 11 || bytes.len() < count * 20 { return Err("invalid bone rotation records"); }
    let mut result = Vec::new();
    for record in bytes[..count * 20].chunks_exact(20) {
        let bone = i32::from_le_bytes(record[4..8].try_into().unwrap());
        if bone <= 0 { continue; }
        let bone = bone as usize;
        if bone >= bone_count { return Err("invalid rotation bone"); }
        let mut angles = [0.; 3];
        for (i, angle) in angles.iter_mut().enumerate() {
            *angle = f32::from_le_bytes(record[8+i*4..12+i*4].try_into().unwrap());
            if !angle.is_finite() { return Err("invalid bone rotation"); }
        }
        result.push((bone, angles));
    }
    Ok(result)
}

#[cfg(test)]
#[test]
fn pose_hierarchy_inherits_rotation_and_translation_and_rejects_cycles() {
    let mut bones = vec![
        PoseBone { parent: None, flags: 9, base_translation: [1.,0.,0.], base_rotation: [0.,90.,0.] },
        PoseBone { parent: Some(0), flags: 8, base_translation: [2.,0.,0.], base_rotation: [0.;3] },
    ];
    let pose = [([0.;3], [0.;3]), ([0.;3], [1.,0.,0.])];
    let matrices = pose_matrices(&bones, &pose).unwrap();
    assert!((matrices[1][12] - 1.).abs() < 0.0001);
    assert!((matrices[1][13] - 3.).abs() < 0.0001);
    bones[0].parent = Some(1);
    assert!(pose_matrices(&bones, &pose).is_err());
}

/// Joint-weight blend record matching `OGLSmdBone::aAux_buffers` (`20017820`).
#[derive(Debug, Clone)]
pub struct JointInfluence {
    /// True when this bone is the child end of the joint (`flags & 1 != 0`).
    pub is_child: bool,
    pub other_bone: usize,
    /// `(weight, bone-local vertex index)` pairs from `MWeights`.
    pub weights: Vec<(f32, usize)>,
}

/// Dependent seam-vertex averaging group matching `OGLSmdBone::aAux_items` (`20017820`).
#[derive(Debug, Clone)]
pub struct DependGroup {
    pub self_local_vertex: usize,
    /// `(other_bone, other_bone-local vertex index)` pairs.
    pub others: Vec<(usize, usize)>,
}

#[derive(Debug, Clone)]
pub struct Skeleton {
    pub positions: Vec<[f32; 3]>,
    pub edges: Vec<(usize, usize)>,
    /// Approximate hierarchy matrices in source coordinates.
    pub matrices: Vec<[f32; 16]>,
    pub vertex_ranges: Vec<(usize, usize)>,
    pub bone_bounds: Vec<[[f32; 3]; 2]>,
    pub bone_names: Vec<Vec<u8>>,
    pub first_material: Option<Vec<u8>>,
    /// Common material at each low-five-bit selection, if all populated bones agree.
    pub common_materials: Vec<Option<Vec<u8>>>,
    /// Selection-zero effector for each bone, when present in the archive.
    pub bone_materials: Vec<Option<Vec<u8>>>,
    pub scale: f32,
    /// Converted bind components when all disk matrices are supported rigid transforms.
    pub pose_bones: Option<Vec<PoseBone>>,
    /// Per-bone joint influences from `MJoints`/`MWeights` (`BuildSmdBoneJointInfluences`).
    pub bone_joint_influences: Vec<Vec<JointInfluence>>,
    /// Per-bone dependent vertex groups from `MDepends` (`BuildSmdBoneJointInfluences`).
    pub bone_depend_groups: Vec<Vec<DependGroup>>,
}

/// Restrict this debug view to the shipped player-model directory.
pub fn is_player_model(name: &[u8]) -> bool {
    let normalized: Vec<u8> = name.iter().map(|b| if *b == b'\\' { b'/' } else { b.to_ascii_lowercase() }).collect();
    let name = normalized.strip_prefix(b"models/").unwrap_or(&normalized);
    name.starts_with(b"players/") && name.ends_with(b".smd")
        && !name[b"players/".len()..].is_empty()
}

/// First-person hand/weapon assets are distinct from world pickups.
pub fn is_hand_model(name: &[u8]) -> bool {
    let normalized: Vec<u8> = name.iter().map(|b| if *b == b'\\' { b'/' } else { b.to_ascii_lowercase() }).collect();
    let name = normalized.strip_prefix(b"models/").unwrap_or(&normalized);
    name.starts_with(b"hands/") && name.ends_with(b".smd")
        && !name[b"hands/".len()..].is_empty()
}

/// Shipped first-person weapon/arm SMDs, distinct from level pickups and
/// the smaller models in `hands/` used for attachments.
pub fn is_first_person_weapon_model(name: &[u8]) -> bool {
    let normalized: Vec<u8> = name.iter().map(|b| if *b == b'\\' { b'/' } else { b.to_ascii_lowercase() }).collect();
    let name = normalized.strip_prefix(b"models/").unwrap_or(&normalized);
    [b"pistol/pistol.smd".as_slice(), b"machinegun/machinegun.smd",
        b"shotgun/shotgun.smd", b"glauncher/glauncher.smd", b"rifle/rifle.smd",
        b"rlauncher/rlauncher.smd", b"hyperblaster/hyperblaster.smd",
        b"supersonic/supersonic.smd", b"elektra/elektra.smd"].contains(&name)
}

/// Display-only correction for the launcher's lowered, unanimated bind pose.
/// Other models and world-space instances retain their original coordinates.
pub fn first_person_preview_offset(name: &[u8], bounds_max: [f32; 3]) -> [f32; 3] {
    let normalized: Vec<u8> = name.iter().map(|b| if *b == b'\\' { b'/' } else { b.to_ascii_lowercase() }).collect();
    let name = normalized.strip_prefix(b"models/").unwrap_or(&normalized);
    if name == b"rlauncher/rlauncher.smd" && bounds_max[2].is_finite() {
        [0.0, 0.0, (-bounds_max[2]).clamp(0.0, 12.0)]
    } else {
        [0.0; 3]
    }
}

#[cfg(test)]
#[test]
fn launcher_preview_offset_is_bounded_and_model_specific() {
    assert_eq!(first_person_preview_offset(b"Models\\RLauncher\\RLauncher.SMD", [0.0, 0.0, -8.5]), [0.0, 0.0, 8.5]);
    assert_eq!(first_person_preview_offset(b"level/rlauncher.smd", [0.0, 0.0, -8.5]), [0.0; 3]);
    assert_eq!(first_person_preview_offset(b"rlauncher/rlauncher.smd", [0.0, 0.0, -100.0]), [0.0, 0.0, 12.0]);
    assert_eq!(first_person_preview_offset(b"rlauncher/rlauncher.smd", [0.0, 0.0, f32::NAN]), [0.0; 3]);
}

/// Approximate normal-view entity selection; the original also checks
/// secondary-view and r_Hand state, neither of which is modeled here.
pub fn preview_entity_pass(flags: u32, draw_self: bool) -> Option<usize> {
    if flags & 0x8002000 != 0 && !draw_self { None }
    else if flags & 0x800 != 0 { Some(1) }
    else { Some(0) }
}

fn i16_at(b: &[u8], p: usize) -> i16 {
    i16::from_le_bytes([b[p], b[p + 1]])
}
fn f32_at(b: &[u8], p: usize) -> f32 {
    f32::from_le_bytes(b[p..p + 4].try_into().unwrap())
}
fn u32_at(b: &[u8], p: usize) -> u32 {
    u32::from_le_bytes(b[p..p + 4].try_into().unwrap())
}

impl Skeleton {
    /// Evaluate a single unblended action into rigid renderer-space vertices.
    /// Weighted joints and per-bone visibility remain unsupported.
    pub fn animated_rigid_vertices(&self, vertices: &[[f32; 3]],
        action: &super::sma::Action, frame: u16, next_frame: u16, fraction: f32)
        -> Result<Vec<[f32; 3]>, &'static str>
    {
        self.animated_rigid_vertices_impl(vertices, action, frame, next_frame, fraction, false)
    }

    /// World entities use the submitted entity origin for horizontal movement.
    /// Like UpdateAndQueueSmdModel, suppress bone 0's animated X/Y offset while
    /// retaining its base translation, vertical animation, and rotation.
    pub fn animated_world_rigid_vertices(&self, vertices: &[[f32; 3]],
        action: &super::sma::Action, frame: u16, next_frame: u16, fraction: f32)
        -> Result<Vec<[f32; 3]>, &'static str>
    {
        self.animated_rigid_vertices_impl(vertices, action, frame, next_frame, fraction, true)
    }

    fn animated_rigid_vertices_impl(&self, vertices: &[[f32; 3]],
        action: &super::sma::Action, frame: u16, next_frame: u16, fraction: f32, world: bool)
        -> Result<Vec<[f32; 3]>, &'static str>
    {
        let slot = super::sma::PoseSlot { action_index: 0, frame, next_frame, fraction,
            flags: 8, blend_mode: 0, first: 0, last: 0, mode6_progress: None };
        self.layered_rigid_vertices(vertices, std::slice::from_ref(action), &[slot], world)
    }

    /// Ordered action slots: base replacement, modes 1 and 5, and mode-7
    /// transitions. Other blend modes fail rather than guess.
    pub fn layered_rigid_vertices(&self, vertices: &[[f32; 3]],
        actions: &[super::sma::Action], slots: &[super::sma::PoseSlot], world: bool)
        -> Result<Vec<[f32; 3]>, &'static str>
    {
        let matrices = self.layered_pose_matrices(actions, slots, world)?;
        self.rigid_vertices_from_matrices(vertices, &matrices)
    }

    /// Evaluate the same bounded pose used for rigid vertices, retaining the
    /// per-bone transforms for attachment placement.
    pub fn layered_pose_matrices(&self, actions: &[super::sma::Action],
        slots: &[super::sma::PoseSlot], world: bool)
        -> Result<Vec<[f32; 16]>, &'static str>
    {
        self.layered_pose_matrices_with_rotations(actions, slots, world, &[])
    }

    pub fn layered_pose_matrices_with_rotations(&self, actions: &[super::sma::Action],
        slots: &[super::sma::PoseSlot], world: bool, rotations: &[(usize, [f32; 3])])
        -> Result<Vec<[f32; 16]>, &'static str>
    {
        let bones = self.pose_bones.as_ref().ok_or("unsupported bind components")?;
        if slots.is_empty() { return Err("no action slots"); }
        let mut animated = vec![([0.;3], [0.;3]); bones.len()];
        for (ordinal, slot) in slots.iter().enumerate() {
            let action = actions.get(slot.action_index).ok_or("invalid action index")?;
            let mode = if ordinal == 0 { 0 } else { slot.blend_mode };
            if mode != 0 && mode != 1 && mode != 5 && mode != 6 && mode != 7 { return Err("unsupported player blend"); }
            let progress = if mode == 7 {
                let span = slot.last as i64 - slot.first as i64;
                if span == 0 { return Err("zero transition range"); }
                (slot.frame as i64 - slot.first as i64) as f32 / span as f32
            } else { 1. };
            for (track, index) in action.tracks.iter().zip(super::sma::bind_tracks(action, &self.bone_names)?) {
                if mode == 6 {
                    let first = u16::try_from(slot.first).map_err(|_| "invalid mode 6 first frame")?;
                    let progress = slot.mode6_progress.ok_or("invalid mode 6 timing")?;
                    let target = super::sma::sample_track(track, first, first, 0., self.scale)
                        .ok_or("unsupported animation track")?;
                    blend_mode_six(&mut animated[index], target, progress, index == 0);
                    continue;
                }
                let sample = super::sma::sample_track(track, slot.frame, slot.next_frame, slot.fraction, self.scale)
                    .ok_or("unsupported animation track")?;
                if mode == 5 {
                    blend_mode_five(&mut animated[index], sample, ordinal, index == 0);
                    continue;
                }
                if mode == 1 {
                    for axis in 0..3 {
                        animated[index].0[axis] += sample.0[axis];
                        if index != 0 { animated[index].1[axis] += sample.1[axis]; }
                    }
                    continue;
                }
                if mode == 7 {
                    let current = super::sma::sample_track(track, slot.frame, slot.frame, 0., 1.)
                        .ok_or("unsupported animation track")?;
                    if current == ([0.; 3], [0.; 3]) { continue; }
                    if progress < 1. {
                        for axis in 0..3 {
                            let old = animated[index].0[axis];
                            let mut target = sample.0[axis];
                            if target - old > 120. { target -= 360.; }
                            if target - old < -120. { target += 360.; }
                            animated[index].0[axis] = old + (target - old) * progress;
                            animated[index].1[axis] += (sample.1[axis] - animated[index].1[axis]) * progress;
                        }
                        continue;
                    }
                }
                animated[index] = sample;
            }
        }
        for &(index, rotation) in rotations {
            let target = animated.get_mut(index).filter(|_| index != 0).ok_or("invalid rotation bone")?;
            for axis in 0..3 {
                if !rotation[axis].is_finite() { return Err("invalid bone rotation"); }
                target.0[axis] += rotation[axis];
            }
        }
        if world {
            let root = animated.first_mut().ok_or("missing root bone")?;
            root.1[0] = 0.;
            root.1[1] = 0.;
        }
        smd_pose::pose_matrices::<true>(bones, &animated)
    }

    /// Evaluate smoothly crossfaded lower-body base and additive upper-body pose
    /// layers with shortest-angle wrapping so animation transitions never pop or
    /// clobber root `_pelvis` rotation during upper-body blends.
    pub fn crossfaded_pose_matrices(
        &self,
        actions: &[super::sma::Action],
        legs_cur: super::sma::PoseSlot,
        legs_prev: Option<(super::sma::PoseSlot, f32)>,
        upper_cur: Option<super::sma::PoseSlot>,
        upper_prev: Option<(super::sma::PoseSlot, f32)>,
        world: bool,
        rotations: &[(usize, [f32; 3])],
    ) -> Result<Vec<[f32; 16]>, &'static str> {
        let bones = self.pose_bones.as_ref().ok_or("unsupported bind components")?;
        let bone_count = bones.len();
        let sample_slot = |slot: super::sma::PoseSlot| -> Result<Vec<([f32; 3], [f32; 3])>, &'static str> {
            let action = actions.get(slot.action_index).ok_or("invalid action index")?;
            let mut out = vec![([0.0f32; 3], [0.0f32; 3]); bone_count];
            for (track, index) in action.tracks.iter().zip(super::sma::bind_tracks(action, &self.bone_names)?) {
                out[index] = super::sma::sample_track(track, slot.frame, slot.next_frame, slot.fraction, self.scale)
                    .ok_or("unsupported animation track")?;
            }
            Ok(out)
        };
        #[inline]
        fn lerp_angle_shortest(a: f32, b: f32, t: f32) -> f32 {
            let mut diff = (b - a).rem_euclid(360.0);
            if diff > 180.0 {
                diff -= 360.0;
            }
            a + diff * t
        }

        let mut animated = sample_slot(legs_cur)?;
        if let Some((prev_slot, t)) = legs_prev {
            let t = t.clamp(0.0, 1.0);
            if t < 1.0 && let Ok(prev_bones) = sample_slot(prev_slot) {
                for i in 0..bone_count {
                    for axis in 0..3 {
                        animated[i].0[axis] = lerp_angle_shortest(prev_bones[i].0[axis], animated[i].0[axis], t);
                        animated[i].1[axis] = prev_bones[i].1[axis] + (animated[i].1[axis] - prev_bones[i].1[axis]) * t;
                    }
                }
            }
        }

        let cur_upper = upper_cur.and_then(|s| sample_slot(s).ok());
        let prev_upper = upper_prev.and_then(|(s, t)| {
            let t = t.clamp(0.0, 1.0);
            (t < 1.0).then(|| sample_slot(s).ok().map(|b| (b, t))).flatten()
        });
        match (cur_upper, prev_upper) {
            (Some(cur), Some((prev, t))) => {
                for i in 1..bone_count {
                    for axis in 0..3 {
                        animated[i].0[axis] += lerp_angle_shortest(prev[i].0[axis], cur[i].0[axis], t);
                        animated[i].1[axis] += prev[i].1[axis] + (cur[i].1[axis] - prev[i].1[axis]) * t;
                    }
                }
            }
            (Some(cur), None) => {
                for i in 1..bone_count {
                    for axis in 0..3 {
                        animated[i].0[axis] += cur[i].0[axis];
                        animated[i].1[axis] += cur[i].1[axis];
                    }
                }
            }
            (None, Some((prev, t))) => {
                let rem = 1.0 - t;
                for i in 1..bone_count {
                    for axis in 0..3 {
                        animated[i].0[axis] += prev[i].0[axis] * rem;
                        animated[i].1[axis] += prev[i].1[axis] * rem;
                    }
                }
            }
            (None, None) => {}
        }

        for &(index, rotation) in rotations {
            let target = animated.get_mut(index).filter(|_| index != 0).ok_or("invalid rotation bone")?;
            for axis in 0..3 {
                if !rotation[axis].is_finite() { return Err("invalid bone rotation"); }
                target.0[axis] += rotation[axis];
            }
        }
        if world {
            let root = animated.first_mut().ok_or("missing root bone")?;
            root.1[0] = 0.;
            root.1[1] = 0.;
        }
        pose_matrices(bones, &animated)
    }

    pub fn rigid_vertices_from_matrices(&self, vertices: &[[f32; 3]], matrices: &[[f32; 16]])
        -> Result<Vec<[f32; 3]>, &'static str>
    {
        if matrices.len() != self.vertex_ranges.len() { return Err("bone count mismatch"); }
        let mut output = vertices.to_vec();
        let mut assigned = vec![false; vertices.len()];
        for (m, &(first, count)) in matrices.iter().zip(&self.vertex_ranges) {
            let end = first.checked_add(count).filter(|&n| n <= vertices.len()).ok_or("vertex range out of bounds")?;
            for i in first..end {
                if assigned[i] { return Err("overlapping vertex ranges"); }
                assigned[i] = true;
                let p = vertices[i];
                let q = [
                    m[0]*p[0] + m[4]*p[1] + m[8]*p[2] + m[12],
                    m[1]*p[0] + m[5]*p[1] + m[9]*p[2] + m[13],
                    m[2]*p[0] + m[6]*p[1] + m[10]*p[2] + m[14],
                ];
                if q.iter().any(|v| !v.is_finite()) { return Err("nonfinite animated vertex"); }
                output[i] = q;
            }
        }
        if assigned.iter().any(|v| !v) { return Err("unassigned vertices"); }
        Ok(output)
    }

    /// Transform bone-local converted normals by each bone's model-space pose
    /// matrix (upper-left 3x3 rotation) and renormalize.
    pub fn rigid_normals_from_matrices(&self, normals: &[[f32; 3]], matrices: &[[f32; 16]])
        -> Result<Vec<[f32; 3]>, &'static str>
    {
        if matrices.len() != self.vertex_ranges.len() { return Err("bone count mismatch"); }
        let mut output = normals.to_vec();
        let mut assigned = vec![false; normals.len()];
        for (m, &(first, count)) in matrices.iter().zip(&self.vertex_ranges) {
            let end = first.checked_add(count).filter(|&n| n <= normals.len()).ok_or("vertex range out of bounds")?;
            for i in first..end {
                if assigned[i] { return Err("overlapping vertex ranges"); }
                assigned[i] = true;
                let n = normals[i];
                let q = [
                    m[0]*n[0] + m[4]*n[1] + m[8]*n[2],
                    m[1]*n[0] + m[5]*n[1] + m[9]*n[2],
                    m[2]*n[0] + m[6]*n[1] + m[10]*n[2],
                ];
                if q.iter().any(|v| !v.is_finite()) { return Err("nonfinite animated normal"); }
                let len = (q[0]*q[0] + q[1]*q[1] + q[2]*q[2]).sqrt();
                output[i] = if len > 1e-8 { [q[0]/len, q[1]/len, q[2]/len] } else { [0.0, 0.0, 1.0] };
            }
        }
        if assigned.iter().any(|v| !v) { return Err("unassigned normals"); }
        Ok(output)
    }

    /// Skin vertices using the exact `BuildSmdSkinnedBoneVertices` (RendOGL `0x200194f0`)
    /// joint-weight blend and dependent-vertex seam averaging, then transform each
    /// bone's vertices by its model-space pose matrix.
    pub fn skinned_vertices_from_matrices(&self, vertices: &[[f32; 3]], matrices: &[[f32; 16]])
        -> Result<Vec<[f32; 3]>, &'static str>
    {
        self.skin_vertices(vertices, matrices, false)
    }

    /// Bone-local output retains seam blending but leaves the final rigid
    /// transform for the GL modelview matrix, as in RendOGL's SMD batches.
    pub(crate) fn skin_vertices(&self, vertices: &[[f32; 3]], matrices: &[[f32; 16]], bone_local: bool)
        -> Result<Vec<[f32; 3]>, &'static str>
    {
        let bone_count = self.vertex_ranges.len();
        if matrices.len() != bone_count { return Err("bone count mismatch"); }
        let has_skinning = self.bone_joint_influences.iter().any(|v| !v.is_empty())
            || self.bone_depend_groups.iter().any(|v| !v.is_empty());
        let Some(pose_bones) = self.pose_bones.as_ref().filter(|_| has_skinning) else {
            return if bone_local { Ok(vertices.to_vec()) } else { self.rigid_vertices_from_matrices(vertices, matrices) };
        };
        if pose_bones.len() != bone_count { return Err("bone count mismatch"); }

        fn mul_mat4(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
            let mut out = [0.0f32; 16];
            for c in 0..4 { for r in 0..4 {
                out[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
            }}
            out
        }
        let invert_rigid = |m: &[f32; 16]| -> [f32; 16] {
            if bone_local && let Some(inv) = inverse_weapon_affine(m) { return inv; }
            let mut inv = [0.0f32; 16];
            for c in 0..3 { for r in 0..3 {
                inv[c * 4 + r] = m[r * 4 + c];
            }}
            for r in 0..3 {
                inv[12 + r] = -(0..3).map(|k| inv[k * 4 + r] * m[12 + k]).sum::<f32>();
            }
            inv[15] = 1.0;
            inv
        };
        fn weapon_point(m: &[f32; 16], p: [f64; 3]) -> [f32; 3] {
            std::array::from_fn(|r| {
                let dot = (0..3).map(|k| f64::from(m[k * 4 + r]) * p[k]).sum::<f64>();
                (dot + f64::from(m[12 + r])) as f32
            })
        }
        let joint_point = |m: &[f32; 16], p: [f32; 3]| -> [f32; 3] {
            if bone_local { weapon_point(m, p.map(f64::from)) } else { xform(m, p) }
        };
        fn xform(m: &[f32; 16], p: [f32; 3]) -> [f32; 3] {
            [
                m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12],
                m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13],
                m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14],
            ]
        }
        // Build each bone's local bind matrix `B[b]` matching `FinalizeSmdModelCoordinates`
        // (`0x200161f0`): T(base_translation) * Rx(base_rot[2]) * Rz(base_rot[1]) * Ry(base_rot[0]).
        let bind_local: Vec<[f32; 16]> = pose_bones.iter().map(|bone| {
            let mut m = [1.,0.,0.,0., 0.,1.,0.,0., 0.,0.,1.,0., 0.,0.,0.,1.];
            m[12] = bone.base_translation[0];
            m[13] = bone.base_translation[1];
            m[14] = bone.base_translation[2];
            for &(component, angle) in &[(2usize, bone.base_rotation[2]), (1, bone.base_rotation[1]), (0, bone.base_rotation[0])] {
                if angle == 0.0 { continue; }
                let (s, c) = angle.to_radians().sin_cos();
                let mut r = [1.,0.,0.,0., 0.,1.,0.,0., 0.,0.,1.,0., 0.,0.,0.,1.];
                match component {
                    0 => { r[0] = c; r[2] = -s; r[8] = s; r[10] = c; } // Y
                    1 => { r[0] = c; r[1] = s; r[4] = -s; r[5] = c; } // Z
                    2 => { r[5] = c; r[6] = s; r[9] = -s; r[10] = c; } // X
                    _ => unreachable!(),
                }
                m = mul_mat4(&m, &r);
            }
            m
        }).collect();

        let inv_matrices: Vec<[f32; 16]> = matrices.iter().map(invert_rigid).collect();
        let mut output = vertices.to_vec();
        let mut assigned = vec![false; vertices.len()];

        for bone_idx in 0..bone_count {
            let (first, count) = self.vertex_ranges[bone_idx];
            let end = first.checked_add(count).filter(|&n| n <= vertices.len()).ok_or("vertex range out of bounds")?;
            let mut local_verts = vertices[first..end].to_vec();
            let m_self = &matrices[bone_idx];
            let m_self_inv = &inv_matrices[bone_idx];

            // 1. Joint-weight influences (`aAux_buffers`).
            if let Some(influences) = self.bone_joint_influences.get(bone_idx) {
                for inf in influences {
                    let Some(m_other) = matrices.get(inf.other_bone) else { continue; };
                    if !inf.is_child {
                        // This bone is the parent; `inf.other_bone` is the child.
                        let parent_child_bind = mul_mat4(m_self, &bind_local[inf.other_bone]);
                        let parent_child_bind_inv = invert_rigid(&parent_child_bind);
                        for &(w, local_idx) in &inf.weights {
                            let Some(p_local) = local_verts.get(local_idx).copied() else { continue; };
                            let p_model = joint_point(m_self, p_local);
                            let p_other_local = joint_point(&parent_child_bind_inv, p_model);
                            let p_other_model = joint_point(m_other, p_other_local);
                            let p_blended = [
                                (p_other_model[0] - p_model[0]) * w + p_model[0],
                                (p_other_model[1] - p_model[1]) * w + p_model[1],
                                (p_other_model[2] - p_model[2]) * w + p_model[2],
                            ];
                            local_verts[local_idx] = joint_point(m_self_inv, p_blended);
                        }
                    } else {
                        // This bone is the child; `inf.other_bone` is the parent.
                        let parent_self_bind = mul_mat4(m_other, &bind_local[bone_idx]);
                        for &(w, local_idx) in &inf.weights {
                            let Some(p_local) = local_verts.get(local_idx).copied() else { continue; };
                            let p_parent_model = joint_point(&parent_self_bind, p_local);
                            let p_self_model = joint_point(m_self, p_local);
                            let p_blended = [
                                p_self_model[0] - (p_self_model[0] - p_parent_model[0]) * w,
                                p_self_model[1] - (p_self_model[1] - p_parent_model[1]) * w,
                                p_self_model[2] - (p_self_model[2] - p_parent_model[2]) * w,
                            ];
                            local_verts[local_idx] = joint_point(m_self_inv, p_blended);
                        }
                    }
                }
            }

            // 2. Dependent seam vertices (`aAux_items`).
            if let Some(groups) = self.bone_depend_groups.get(bone_idx) {
                for group in groups {
                    let Some(p_local) = local_verts.get(group.self_local_vertex).copied() else { continue; };
                    let mut sum = joint_point(m_self, p_local).map(f64::from);
                    let mut total = 1usize;
                    for &(other_bone, other_local) in &group.others {
                        let Some(&(other_first, other_count)) = self.vertex_ranges.get(other_bone) else { continue; };
                        if other_local >= other_count { continue; }
                        let Some(&other_src) = vertices.get(other_first + other_local) else { continue; };
                        let p_other = joint_point(&matrices[other_bone], other_src);
                        for k in 0..3 {
                            sum[k] += f64::from(p_other[k]);
                            if !bone_local { sum[k] = f64::from(sum[k] as f32); }
                        }
                        total += 1;
                    }
                    let inv_n = 1.0 / total as f64;
                    let rounded = f64::from(inv_n as f32);
                    local_verts[group.self_local_vertex] = if bone_local {
                        // 2001999c: X uses the register reciprocal, Y and Z reload
                        // its float copy. Only Z stays in x87 through the inverse.
                        let avg = [
                            f64::from((sum[0] * inv_n) as f32),
                            f64::from((sum[1] * rounded) as f32),
                            sum[2] * rounded,
                        ];
                        weapon_point(m_self_inv, avg)
                    } else {
                        xform(m_self_inv, sum.map(|v| (v * rounded) as f32))
                    };
                }
            }

            // 3. Transform skinned local vertices into model space.
            for (offset, p_local) in local_verts.into_iter().enumerate() {
                let i = first + offset;
                if assigned[i] { return Err("overlapping vertex ranges"); }
                assigned[i] = true;
                let q = if bone_local { p_local } else { xform(m_self, p_local) };
                if q.iter().any(|v| !v.is_finite()) { return Err("nonfinite animated vertex"); }
                output[i] = q;
            }
        }
        if assigned.iter().any(|v| !v) { return Err("unassigned vertices"); }
        Ok(output)
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        Self::parse_for_model(bytes, false)
    }

    pub(crate) fn parse_for_model(bytes: &[u8], view_weapon: bool) -> Result<Self, String> {
        let archive = ResourceArchive::parse(bytes).map_err(|e| format!("{e:?}"))?;
        let section = |name: &[u8]| -> Result<Vec<u8>, String> {
            archive.read(name, 1024 * 1024).map_err(|e| format!("{e:?}"))?
                .ok_or_else(|| format!("missing {}", String::from_utf8_lossy(name)))
        };
        let info = section(b"MModelInfo")?;
        if !matches!(info.len(), 0xa4 | 0xa8) || u32_at(&info, 0x40) != 1 {
            return Err("unsupported SMD model info".into());
        }
        let count = i16_at(&info, 0x48);
        if !(1..=64).contains(&count) { return Err("unsupported bone count".into()); }
        let count = count as usize;
        let records = section(b"MBones")?;
        let stride = if info.len() == 0xa4 { 0x11c }
            else if records.len() == count * 0x124 { 0x124 } else { 0x144 };
        if records.len() != count * stride { return Err("invalid MBones length".into()); }
        let children = section(b"MChilds")?;
        if children.len() % 2 != 0 || i16_at(&info, 0x4c) < 0
            || children.len() / 2 != i16_at(&info, 0x4c) as usize {
            return Err("invalid MChilds length".into());
        }
        let root_slot = i16_at(&info, 0x9c);
        if root_slot < 0 || root_slot as usize >= children.len() / 2 {
            return Err("invalid root slot".into());
        }
        let root = i16_at(&children, root_slot as usize * 2);
        if root < 0 || root as usize >= count { return Err("invalid root bone".into()); }
        let scale = f32_at(&info, 0xa0);
        let scale = if scale == 0.0 { 1.0 } else { scale };
        if !scale.is_finite() { return Err("invalid model scale".into()); }
        let mut locals = Vec::with_capacity(count);
        let mut links = Vec::with_capacity(count);
        let mut vertex_ranges = Vec::with_capacity(count);
        let mut bone_bounds = Vec::with_capacity(count);
        let mut bone_names = Vec::with_capacity(count);
        let mut bind_components = Vec::with_capacity(count);
        for r in records.chunks_exact(stride) {
            let end = r[..64].iter().position(|&b| b == 0).unwrap_or(64);
            bone_names.push(r[..end].to_vec());
            let (child_off, flag_off, mat_off) = if stride == 0x144 {
                (0xd8, 0xf8, 0xfc)
            } else { (0xc8, 0xd8, 0xdc) };
            let n = i16_at(r, child_off);
            let first = i16_at(r, child_off + 2);
            if n < 0 || (n > 0 && first < 0) { return Err("invalid child range".into()); }
            let first = if n == 0 { 0 } else { first as usize };
            let end = first.checked_add(n as usize).ok_or("child range overflow")?;
            if end > children.len() / 2 { return Err("child range out of bounds".into()); }
            let mut list = Vec::new();
            for index in first..end {
                let child = i16_at(&children, index * 2);
                if child < 0 || child as usize >= count { return Err("invalid child index".into()); }
                list.push(child as usize);
            }
            links.push(list);
            let vertex_off = if stride == 0x144 { 0xdc } else { 0xcc };
            let first_vertex = i16_at(r, vertex_off);
            let vertex_count = i16_at(r, vertex_off + 2);
            if first_vertex < 0 || vertex_count < 0 { return Err("invalid vertex range".into()); }
            vertex_ranges.push((first_vertex as usize, vertex_count as usize));
            // LoadSmdBones (20015150) reads the authored box before the
            // model scale is applied at 20016b80.
            // 200161f0 converts both corners and orders each axis.
            let corner = |off| [-f32_at(r, off + 8), -f32_at(r, off), f32_at(r, off + 4)]
                .map(|x| x * scale);
            let (a, b) = (corner(0x70), corner(0x7c));
            bone_bounds.push([std::array::from_fn(|i| a[i].min(b[i])),
                std::array::from_fn(|i| a[i].max(b[i]))]);
            let mut m = [0.0; 16];
            for (i, v) in m.iter_mut().enumerate() { *v = f32_at(r, mat_off + i * 4); }
            if m.iter().any(|v| !v.is_finite()) { return Err("invalid bone matrix".into()); }
            let flags = u32_at(r, flag_off);
            let decompose = if view_weapon { rigid_bind_components } else { smd_pose::rigid_bind_components };
            bind_components.push(decompose(&m,
                [f32_at(r, 0x40), f32_at(r, 0x44), f32_at(r, 0x48)], scale)
                .map(|(base_translation, base_rotation)| PoseBone {
                    parent: None, flags, base_translation, base_rotation
                }));
            let t = if flags & 8 != 0 {
                [m[12] + f32_at(r, 0x40), m[13] + f32_at(r, 0x44), m[14] + f32_at(r, 0x48)]
            } else { [0.0; 3] };
            if t.iter().any(|v| !v.is_finite()) { return Err("invalid bone translation".into()); }
            // Approximation: retain the source rotation instead of the DLL's
            // decomposition, coordinate conversion and Euler-order rebuild.
            if flags & 7 == 0 {
                m = [1.,0.,0.,0., 0.,1.,0.,0., 0.,0.,1.,0., 0.,0.,0.,1.];
            }
            m[12] = t[0]; m[13] = t[1]; m[14] = t[2];
            m[3] = 0.; m[7] = 0.; m[11] = 0.; m[15] = 1.;
            locals.push(m);
        }
        let identity = [1.,0.,0.,0., 0.,1.,0.,0., 0.,0.,1.,0., 0.,0.,0.,1.];
        let mut positions = vec![[0.; 3]; count];
        let mut matrices = vec![identity; count];
        let mut edges = Vec::new();
        let mut visited = vec![false; count];
        let mut stack = vec![(root as usize, identity, None)];
        while let Some((index, parent, parent_index)) = stack.pop() {
            if visited[index] { return Err("cyclic or multiply parented hierarchy".into()); }
            visited[index] = true;
            let local = locals[index];
            let mut world = [0.; 16];
            for c in 0..4 { for r in 0..4 {
                world[c * 4 + r] = (0..4).map(|k| parent[k * 4 + r] * local[c * 4 + k]).sum();
            }}
            let p = [world[12] * scale, world[13] * scale, world[14] * scale];
            if p.iter().any(|v| !v.is_finite()) { return Err("nonfinite hierarchy".into()); }
            positions[index] = [-p[2], -p[0], p[1]];
            matrices[index] = world;
            if let Some(parent_index) = parent_index { edges.push((parent_index, index)); }
            for &child in &links[index] { stack.push((child, world, Some(index))); }
        }
        if visited.iter().any(|v| !v) { return Err("unreachable bones".into()); }
        let pose_bones = bind_components.into_iter().collect::<Option<Vec<_>>>().map(|mut bones| {
            for &(parent, child) in &edges { bones[child].parent = Some(parent); }
            bones
        });
        let bone_materials = if stride != 0x11c {
            let selections = archive.read(b"MBoneEffectors", 1024 * 1024).ok().flatten();
            let names = archive.read(b"MNameEffectors", 1024 * 1024).ok().flatten();
            selections.zip(names).map(|(selections, names)| records.chunks_exact(stride).map(|record| {
                let count = u32_at(record, stride - 8) as usize;
                let first = u32_at(record, stride - 4) as usize;
                if count == 0 { return None; }
                let index = *selections.get(first)? as usize;
                let name = names.get(index.checked_mul(64)?..index.checked_mul(64)?.checked_add(64)?)?;
                let end = name.iter().position(|&b| b == 0)?;
                (end != 0).then(|| name[..end].to_vec())
            }).collect()).unwrap_or_default()
        } else { Vec::new() };
        let common_materials = if stride != 0x11c {
            let selections = archive.read(b"MBoneEffectors", 1024 * 1024).ok().flatten();
            let names = archive.read(b"MNameEffectors", 1024 * 1024).ok().flatten();
            selections.zip(names).map(|(selections, names)| {
                let mut common = Vec::with_capacity(32);
                for selection in 0..32usize {
                    let mut selected: Option<Vec<u8>> = None;
                    let mut valid = true;
                    for (record, &(_, vertex_count)) in records.chunks_exact(stride).zip(&vertex_ranges) {
                        if vertex_count == 0 { continue; }
                        let n = u32_at(record, stride - 8) as usize;
                        let first = u32_at(record, stride - 4) as usize;
                        if n <= selection || first.checked_add(n).is_none_or(|end| end > selections.len()) {
                            valid = false; break;
                        }
                        let offset = selections[first + selection] as usize * 64;
                        let Some(name) = names.get(offset..offset + 64) else { valid = false; break; };
                        let Some(end) = name.iter().position(|&b| b == 0) else { valid = false; break; };
                        if end == 0 || selected.as_ref().is_some_and(|s| !s.eq_ignore_ascii_case(&name[..end])) {
                            valid = false; break;
                        }
                        selected = Some(name[..end].to_vec());
                    }
                    common.push(if valid { selected } else { None });
                }
                common
            }).unwrap_or_default()
        } else { Vec::new() };
        let first_material = common_materials.first().cloned().flatten();

        // Parse MWeights, MJoints, and MDepends (`LoadSmdJointsAndWeights` 0x20015840
        // and `BuildSmdBoneJointInfluences` 0x20017820).
        let mut bone_joint_influences: Vec<Vec<JointInfluence>> = vec![Vec::new(); count];
        let mut bone_depend_groups: Vec<Vec<DependGroup>> = vec![Vec::new(); count];
        let weights_bytes = archive.read(b"MWeights", 1024 * 1024).ok().flatten().unwrap_or_default();
        let joints_bytes = archive.read(b"MJoints", 1024 * 1024).ok().flatten().unwrap_or_default();
        let depends_bytes = archive.read(b"MDepends", 1024 * 1024).ok().flatten().unwrap_or_default();
        let weight_count = weights_bytes.len() / 8;
        let read_weights = |first: i16, n: i16, bone_vert_count: usize| -> Vec<(f32, usize)> {
            if n <= 0 || first < 0 { return Vec::new(); }
            let start = first as usize;
            let end = start.saturating_add(n as usize).min(weight_count);
            let mut out = Vec::with_capacity(end.saturating_sub(start));
            for wi in start..end {
                let off = wi * 8;
                let v_idx = i16_at(&weights_bytes, off);
                let w = f32_at(&weights_bytes, off + 4);
                if v_idx >= 0 && (v_idx as usize) < bone_vert_count && w.is_finite() {
                    out.push((w, v_idx as usize));
                }
            }
            out
        };
        let joint_count = joints_bytes.len() / 0x20;
        for ji in 0..joint_count {
            let j = &joints_bytes[ji * 0x20..(ji + 1) * 0x20];
            let bone_a = j[0x0c] as usize;
            let bone_b = j[0x0d] as usize;
            if bone_a >= count || bone_b >= count || bone_a == bone_b { continue; }
            let weights_a_first = i16_at(j, 0x0e);
            let weights_b_first = i16_at(j, 0x10);
            let weights_a_count = i16_at(j, 0x12);
            let weights_b_count = i16_at(j, 0x14);
            let is_child_a = (u32_at(j, 0x18) & 1) != 0;
            let is_child_b = (u32_at(j, 0x1c) & 1) != 0;
            if is_child_a == is_child_b { continue; }
            let wa = read_weights(weights_a_first, weights_a_count, vertex_ranges[bone_a].1);
            if !wa.is_empty() {
                bone_joint_influences[bone_a].push(JointInfluence {
                    is_child: is_child_a,
                    other_bone: bone_b,
                    weights: wa,
                });
            }
            let wb = read_weights(weights_b_first, weights_b_count, vertex_ranges[bone_b].1);
            if !wb.is_empty() {
                bone_joint_influences[bone_b].push(JointInfluence {
                    is_child: is_child_b,
                    other_bone: bone_a,
                    weights: wb,
                });
            }
        }
        let depend_count = depends_bytes.len() / 0x0e;
        for di in 0..depend_count {
            let d = &depends_bytes[di * 0x0e..(di + 1) * 0x0e];
            let n = (i16_at(d, 0).max(0) as usize).min(4);
            let mut entries = Vec::with_capacity(n);
            for k in 0..n {
                let v_local = i16_at(d, 2 + k * 2);
                let b_idx = d[10 + k] as usize;
                if v_local >= 0 && b_idx < count && (v_local as usize) < vertex_ranges[b_idx].1 {
                    entries.push((b_idx, v_local as usize));
                }
            }
            if entries.len() < 2 { continue; }
            for i in 0..entries.len() {
                let (bone_idx, self_local_vertex) = entries[i];
                let others: Vec<(usize, usize)> = entries.iter().enumerate()
                    .filter(|&(j, &(other_b, _))| j != i && other_b != bone_idx)
                    .map(|(_, &e)| e)
                    .collect();
                if !others.is_empty() {
                    bone_depend_groups[bone_idx].push(DependGroup { self_local_vertex, others });
                }
            }
        }

        Ok(Self {
            positions, edges, matrices, vertex_ranges, bone_bounds, bone_names, first_material,
            common_materials, bone_materials, scale, pose_bones,
            bone_joint_influences, bone_depend_groups,
        })
    }

    /// The shipped hand scripts assign WeapFlash to Joint2, except the
    /// machinegun, which assigns Joint3. This is not a general SMS parser.
    pub fn shipped_hand_flash_range(&self, name: &[u8]) -> Option<(usize, usize)> {
        if !is_hand_model(name) { return None; }
        let normalized: Vec<u8> = name.iter().map(|b| if *b == b'\\' { b'/' } else { b.to_ascii_lowercase() }).collect();
        let filename = normalized.rsplit(|&b| b == b'/').next()?;
        if ![b"pistol.smd".as_slice(), b"rifle.smd", b"shotgun.smd", b"machinegun.smd",
            b"rlauncher.smd", b"glauncher.smd", b"elektra.smd", b"supersonic.smd",
            b"hyperblaster.smd"].contains(&filename) { return None; }
        let bone: &[u8] = if normalized.ends_with(b"/machinegun.smd") { b"Joint3" } else { b"Joint2" };
        let i = self.bone_names.iter().position(|n| n.eq_ignore_ascii_case(bone))?;
        self.vertex_ranges.get(i).copied()
    }

    /// Omit the known flash bone when the submitted attachment-flash bit is
    /// clear. The visible branch still uses the preview's whole-mesh material.
    pub fn hidden_attachment_flash_range(&self, name: &[u8], flags: u32) -> Option<(usize, usize)> {
        if flags & 0x4000 != 0 { None } else { self.shipped_hand_flash_range(name) }
    }

    /// Convert the static preview's source-space bone matrices to the same
    /// renderer-space coordinates as its rigid vertices.
    pub fn static_preview_matrices(&self) -> Result<Vec<[f32; 16]>, &'static str> {
        if self.matrices.len() != self.vertex_ranges.len() || !self.scale.is_finite() {
            return Err("invalid static pose");
        }
        self.matrices.iter().map(|m| {
            if m.iter().any(|v| !v.is_finite()) { return Err("invalid static matrix"); }
            let mut out = [0.; 16];
            // Source conversion: p = [-y, z, -x]; output = [-qz, -qx, qy].
            for (column, (source, sign)) in [(2, -1.), (0, -1.), (1, 1.)].into_iter().enumerate() {
                out[column * 4] = -sign * m[source * 4 + 2];
                out[column * 4 + 1] = -sign * m[source * 4];
                out[column * 4 + 2] = sign * m[source * 4 + 1];
            }
            out[12] = -m[14] * self.scale;
            out[13] = -m[12] * self.scale;
            out[14] = m[13] * self.scale;
            out[15] = 1.;
            if out.iter().any(|v| !v.is_finite()) { return Err("invalid static matrix"); }
            Ok(out)
        }).collect()
    }

    /// Apply renderer-order offsets to the fallback while retaining its bind
    /// matrices. This is a preview approximation, not the DLL's static path.
    pub fn static_preview_matrices_with_rotations(&self, rotations: &[(usize, [f32; 3])])
        -> Result<Vec<[f32; 16]>, &'static str>
    {
        let static_matrices = self.static_preview_matrices()?;
        if rotations.is_empty() { return Ok(static_matrices); }
        let bones = self.pose_bones.as_ref().ok_or("unsupported bind components")?;
        if bones.len() != static_matrices.len() { return Err("bone count mismatch"); }
        let zero = vec![([0.; 3], [0.; 3]); bones.len()];
        let mut offsets = zero.clone();
        for &(index, rotation) in rotations {
            let target = offsets.get_mut(index).filter(|_| index != 0).ok_or("invalid rotation bone")?;
            for axis in 0..3 {
                if !rotation[axis].is_finite() { return Err("invalid bone rotation"); }
                target.0[axis] += rotation[axis];
            }
        }
        if offsets.iter().all(|(rotation, _)| *rotation == [0.; 3]) { return Ok(static_matrices); }
        let bind = pose_matrices(bones, &zero)?;
        let aimed = pose_matrices(bones, &offsets)?;
        fn multiply(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
            let mut out = [0.; 16];
            for c in 0..4 { for r in 0..4 {
                out[c*4+r] = (0..4).map(|k| a[k*4+r] * b[c*4+k]).sum();
            }}
            out
        }
        bind.iter().zip(&aimed).zip(&static_matrices).map(|((base, rotated), static_m)| {
            // pose_matrices produces rigid orthonormal transforms, so its
            // inverse is the transposed rotation and negative translated origin.
            let mut inverse = [0.; 16];
            for c in 0..3 { for r in 0..3 { inverse[c*4+r] = base[r*4+c]; }}
            for r in 0..3 {
                inverse[12+r] = -(0..3).map(|k| inverse[k*4+r] * base[12+k]).sum::<f32>();
            }
            inverse[15] = 1.;
            let result = multiply(&multiply(rotated, &inverse), static_m);
            if result.iter().any(|v| !v.is_finite()) { return Err("invalid static matrix"); }
            Ok(result)
        }).collect()
    }

    /// Apply each bone's approximate static transform to its local vertices.
    /// Joint weights and dependencies are intentionally not applied.
    pub fn rigid_vertices(&self, vertices: &[[f32; 3]]) -> Result<Vec<[f32; 3]>, &'static str> {
        if self.matrices.len() != self.vertex_ranges.len() { return Err("bone count mismatch"); }
        let mut result = vertices.to_vec();
        let mut assigned = vec![false; vertices.len()];
        for (m, &(first, count)) in self.matrices.iter().zip(&self.vertex_ranges) {
            let end = first.checked_add(count).filter(|&n| n <= vertices.len()).ok_or("vertex range out of bounds")?;
            for index in first..end {
                if assigned[index] { return Err("overlapping vertex ranges"); }
                assigned[index] = true;
                let v = vertices[index];
                let p = [-v[1], v[2], -v[0]];
                let q = [
                    m[0]*p[0] + m[4]*p[1] + m[8]*p[2] + m[12]*self.scale,
                    m[1]*p[0] + m[5]*p[1] + m[9]*p[2] + m[13]*self.scale,
                    m[2]*p[0] + m[6]*p[1] + m[10]*p[2] + m[14]*self.scale,
                ];
                if q.iter().any(|v| !v.is_finite()) { return Err("invalid transformed vertex"); }
                result[index] = [-q[2], -q[0], q[1]];
            }
        }
        if assigned.iter().any(|v| !v) { return Err("unassigned vertices"); }
        Ok(result)
    }

    pub fn rigid_normals(&self, normals: &[[f32; 3]]) -> Result<Vec<[f32; 3]>, &'static str> {
        if self.matrices.len() != self.vertex_ranges.len() { return Err("bone count mismatch"); }
        let mut result = normals.to_vec();
        let mut assigned = vec![false; normals.len()];
        for (m, &(first, count)) in self.matrices.iter().zip(&self.vertex_ranges) {
            let end = first.checked_add(count).filter(|&n| n <= normals.len()).ok_or("vertex range out of bounds")?;
            for index in first..end {
                if assigned[index] { return Err("overlapping vertex ranges"); }
                assigned[index] = true;
                let n = normals[index];
                let p = [-n[1], n[2], -n[0]];
                let q = [
                    m[0]*p[0] + m[4]*p[1] + m[8]*p[2],
                    m[1]*p[0] + m[5]*p[1] + m[9]*p[2],
                    m[2]*p[0] + m[6]*p[1] + m[10]*p[2],
                ];
                if q.iter().any(|v| !v.is_finite()) { return Err("invalid transformed normal"); }
                let out = [-q[2], -q[0], q[1]];
                let len = (out[0]*out[0] + out[1]*out[1] + out[2]*out[2]).sqrt();
                result[index] = if len > 1e-8 { [out[0]/len, out[1]/len, out[2]/len] } else { [0.0, 0.0, 1.0] };
            }
        }
        if assigned.iter().any(|v| !v) { return Err("unassigned vertices"); }
        Ok(result)
    }
}

/// Mode 5 uses the number of already-applied slots as its divisor. Root
/// translation is not modified; non-root translation divides the sum.
fn blend_mode_five(current: &mut ([f32; 3], [f32; 3]),
    sample: ([f32; 3], [f32; 3]), ordinal: usize, root: bool)
{
    debug_assert!(ordinal > 0);
    let factor = 1.0 / ordinal as f32;
    for axis in 0..3 {
        let old = current.0[axis];
        let mut target = sample.0[axis];
        if target - old > 120.0 { target -= 360.0; }
        if target - old < -120.0 { target += 360.0; }
        current.0[axis] = old + (target - old) * factor;
        if !root { current.1[axis] = (current.1[axis] + sample.1[axis]) * factor; }
    }
}

fn blend_mode_six(current: &mut ([f32; 3], [f32; 3]),
    target: ([f32; 3], [f32; 3]), progress: f32, root: bool)
{
    if progress >= 1.0 {
        *current = target;
        return;
    }
    for axis in 0..3 {
        let old = current.0[axis];
        let mut next = target.0[axis];
        if next - old > 120.0 { next -= 360.0; }
        if next - old < -120.0 { next += 360.0; }
        current.0[axis] = old + (next - old) * progress;
        if !root { current.1[axis] += (target.1[axis] - current.1[axis]) * progress; }
    }
}

#[cfg(test)]
#[test]
fn mode_six_blends_toward_first_frame_and_copies_root_at_completion() {
    let target = ([80., -170., 40.], [8., 6., 4.]);
    let mut bone = ([20., 170., 0.], [2., 4., 6.]);
    blend_mode_six(&mut bone, target, 0.5, false);
    assert_eq!(bone, ([50., 180., 20.], [5., 5., 5.]));
    let mut root = ([20., 170., 0.], [2., 4., 6.]);
    blend_mode_six(&mut root, target, 0.5, true);
    assert_eq!(root.1, [2., 4., 6.]);
    blend_mode_six(&mut root, target, 1., true);
    assert_eq!(root, target);
}

#[cfg(test)]
#[test]
fn mode_five_uses_slot_ordinal_and_preserves_root_translation() {
    let sample = ([80.0, -170.0, 40.0], [8.0, 6.0, 4.0]);
    let mut bone = ([20.0, 170.0, 0.0], [2.0, 4.0, 6.0]);
    blend_mode_five(&mut bone, sample, 2, false);
    assert_eq!(bone, ([50.0, 180.0, 20.0], [5.0, 5.0, 5.0]));
    let mut root = ([20.0, 170.0, 0.0], [2.0, 4.0, 6.0]);
    blend_mode_five(&mut root, sample, 1, true);
    assert_eq!(root.0, [80.0, 190.0, 40.0]);
    assert_eq!(root.1, [2.0, 4.0, 6.0]);
}

#[cfg(test)]
mod tests {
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
}
