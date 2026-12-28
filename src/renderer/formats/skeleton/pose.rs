//! Pose matrices, attachment transforms, `Skeleton` structs, model classification, and readers.

use super::*;

// RendOGL 20002230, affine branch. The x87 code spills selected minors
// and the scaled first row to floats while retaining the other intermediates.
pub(super) fn inverse_weapon_affine(m: &[f32; 16]) -> Option<[f32; 16]> {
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

pub(super) fn rigid_bind_components(m: &[f32; 16], offset: [f32; 3], scale: f32) -> Option<([f32; 3], [f32; 3])> {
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
    let to_degrees = |radians: f32| {
        (f64::from(radians) * 180. * std::f64::consts::FRAC_1_PI) as f32
    };
    let degrees = |y: f32, x: f32| to_degrees(f64::from(y).atan2(f64::from(x)) as f32);
    let rot = if cy < 0.001 {
        // 2000145b/2000146e load +/-1.570795, then spill to float
        // before 200153ce converts the bind rotation to degrees.
        [-degrees(-c[1], b[1]), to_degrees(1.570795f32.copysign(sy)), 0.]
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

pub(super) fn i16_at(b: &[u8], p: usize) -> i16 {
    i16::from_le_bytes([b[p], b[p + 1]])
}
pub(super) fn f32_at(b: &[u8], p: usize) -> f32 {
    f32::from_le_bytes(b[p..p + 4].try_into().unwrap())
}
pub(super) fn u32_at(b: &[u8], p: usize) -> u32 {
    u32::from_le_bytes(b[p..p + 4].try_into().unwrap())
}

