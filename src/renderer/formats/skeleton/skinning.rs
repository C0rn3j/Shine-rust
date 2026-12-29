//! Layered/crossfaded skeletal pose evaluation, vertex skinning, preview matrices, and blend modes.

use super::*;

impl Skeleton {
    /// Evaluate a single unblended action into rigid renderer-space vertices.
    /// Weighted joints and per-bone visibility remain unsupported.
    pub fn animated_rigid_vertices(&self, vertices: &[[f32; 3]],
        action: &super::super::sma::Action, frame: u16, next_frame: u16, fraction: f32)
        -> Result<Vec<[f32; 3]>, &'static str>
    {
        self.animated_rigid_vertices_impl(vertices, action, frame, next_frame, fraction, false)
    }

    /// World entities use the submitted entity origin for horizontal movement.
    /// Like UpdateAndQueueSmdModel, suppress bone 0's animated X/Y offset while
    /// retaining its base translation, vertical animation, and rotation.
    pub fn animated_world_rigid_vertices(&self, vertices: &[[f32; 3]],
        action: &super::super::sma::Action, frame: u16, next_frame: u16, fraction: f32)
        -> Result<Vec<[f32; 3]>, &'static str>
    {
        self.animated_rigid_vertices_impl(vertices, action, frame, next_frame, fraction, true)
    }

    fn animated_rigid_vertices_impl(&self, vertices: &[[f32; 3]],
        action: &super::super::sma::Action, frame: u16, next_frame: u16, fraction: f32, world: bool)
        -> Result<Vec<[f32; 3]>, &'static str>
    {
        let slot = super::super::sma::PoseSlot { action_index: 0, frame, next_frame, fraction: f64::from(fraction),
            flags: 8, blend_mode: 0, first: 0, last: 0, mode6_progress: None };
        self.layered_rigid_vertices(vertices, std::slice::from_ref(action), &[slot], world)
    }

    /// Ordered action slots: base replacement, modes 1 and 5, and mode-7
    /// transitions. Other blend modes fail rather than guess.
    pub fn layered_rigid_vertices(&self, vertices: &[[f32; 3]],
        actions: &[super::super::sma::Action], slots: &[super::super::sma::PoseSlot], world: bool)
        -> Result<Vec<[f32; 3]>, &'static str>
    {
        let matrices = self.layered_pose_matrices(actions, slots, world)?;
        self.rigid_vertices_from_matrices(vertices, &matrices)
    }

    /// Evaluate the same bounded pose used for rigid vertices, retaining the
    /// per-bone transforms for attachment placement.
    pub fn layered_pose_matrices(&self, actions: &[super::super::sma::Action],
        slots: &[super::super::sma::PoseSlot], world: bool)
        -> Result<Vec<[f32; 16]>, &'static str>
    {
        self.layered_pose_matrices_with_rotations(actions, slots, world, &[])
    }

    pub fn layered_pose_matrices_with_rotations(&self, actions: &[super::super::sma::Action],
        slots: &[super::super::sma::PoseSlot], world: bool, rotations: &[(usize, [f32; 3])])
        -> Result<Vec<[f32; 16]>, &'static str>
    {
        self.layered_pose_matrices_with_rotations_and_scale(actions, slots, world, rotations, self.scale)
    }

    pub fn layered_pose_matrices_with_rotations_and_scale(&self, actions: &[super::super::sma::Action],
        slots: &[super::super::sma::PoseSlot], world: bool, rotations: &[(usize, [f32; 3])],
        anim_scale: f32)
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
                (slot.frame as i64 - slot.first as i64) as f64 / span as f64
            } else { 1. };
            for (track, index) in action.tracks.iter().zip(super::super::sma::bind_tracks(action, &self.bone_names)?) {
                if mode == 6 {
                    let first = u16::try_from(slot.first).map_err(|_| "invalid mode 6 first frame")?;
                    let progress = slot.mode6_progress.ok_or("invalid mode 6 timing")?;
                    let target = super::super::sma::sample_track(track, first, first, 0., anim_scale)
                        .ok_or("unsupported animation track")?;
                    blend_mode_six(&mut animated[index], target, progress, index == 0);
                    continue;
                }
                let sample = super::super::sma::sample_track_f64(track, slot.frame, slot.next_frame, slot.fraction, anim_scale)
                    .ok_or("unsupported animation track")?;
                if mode == 5 {
                    let factor = 1.0_f64 / ordinal as f64;
                    for axis in 0..3 {
                        let old = f64::from(animated[index].0[axis]);
                        let mut target = sample.0[axis];
                        if target - old > 120.0 { target -= 360.0; }
                        if target - old < -120.0 { target += 360.0; }
                        animated[index].0[axis] = (old + (target - old) * factor) as f32;
                        if index != 0 {
                            animated[index].1[axis] = ((f64::from(animated[index].1[axis]) + sample.1[axis]) * factor) as f32;
                        }
                    }
                    continue;
                }
                if mode == 1 {
                    for axis in 0..3 {
                        animated[index].0[axis] = (sample.0[axis] + f64::from(animated[index].0[axis])) as f32;
                        if index != 0 {
                            animated[index].1[axis] = (sample.1[axis] + f64::from(animated[index].1[axis])) as f32;
                        }
                    }
                    continue;
                }
                if mode == 7 {
                    let current = super::super::sma::sample_track(track, slot.frame, slot.frame, 0., 1.)
                        .ok_or("unsupported animation track")?;
                    if current == ([0.; 3], [0.; 3]) { continue; }
                    if progress < 1. {
                        let prog = progress;
                        for axis in 0..3 {
                            let old = f64::from(animated[index].0[axis]);
                            let mut target = sample.0[axis];
                            if target - old > 120. { target -= 360.; }
                            if target - old < -120. { target += 360.; }
                            animated[index].0[axis] = (old + (target - old) * prog) as f32;
                            let old_t = f64::from(animated[index].1[axis]);
                            animated[index].1[axis] = (old_t + (sample.1[axis] - old_t) * prog) as f32;
                        }
                        continue;
                    }
                }
                animated[index] = (sample.0.map(|v| v as f32), sample.1.map(|v| v as f32));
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
        actions: &[super::super::sma::Action],
        legs_cur: super::super::sma::PoseSlot,
        legs_prev: Option<(super::super::sma::PoseSlot, f32)>,
        upper_cur: Option<super::super::sma::PoseSlot>,
        upper_prev: Option<(super::super::sma::PoseSlot, f32)>,
        world: bool,
        rotations: &[(usize, [f32; 3])],
    ) -> Result<Vec<[f32; 16]>, &'static str> {
        self.crossfaded_pose_matrices_with_scale(
            actions, legs_cur, legs_prev, upper_cur, upper_prev, world, rotations, self.scale,
        )
    }

    pub fn crossfaded_pose_matrices_with_scale(
        &self,
        actions: &[super::super::sma::Action],
        legs_cur: super::super::sma::PoseSlot,
        legs_prev: Option<(super::super::sma::PoseSlot, f32)>,
        upper_cur: Option<super::super::sma::PoseSlot>,
        upper_prev: Option<(super::super::sma::PoseSlot, f32)>,
        world: bool,
        rotations: &[(usize, [f32; 3])],
        anim_scale: f32,
    ) -> Result<Vec<[f32; 16]>, &'static str> {
        let bones = self.pose_bones.as_ref().ok_or("unsupported bind components")?;
        let bone_count = bones.len();
        let sample_slot = |slot: super::super::sma::PoseSlot| -> Result<Vec<([f32; 3], [f32; 3])>, &'static str> {
            let action = actions.get(slot.action_index).ok_or("invalid action index")?;
            let mut out = vec![([0.0f32; 3], [0.0f32; 3]); bone_count];
            for (track, index) in action.tracks.iter().zip(super::super::sma::bind_tracks(action, &self.bone_names)?) {
                out[index] = super::super::sma::sample_track(track, slot.frame, slot.next_frame, slot.fraction as f32, anim_scale)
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
        smd_pose::pose_matrices::<true>(bones, &animated)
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

        let mul_mat4 = |a: &[f32; 16], b: &[f32; 16]| -> [f32; 16] {
            if bone_local { return smd_pose::mul::<true>(a, b); }
            let mut out = [0.0f32; 16];
            for c in 0..4 { for r in 0..4 {
                out[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
            }}
            out
        };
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
        let locals: Vec<_> = pose_bones.iter().map(|bone| PoseBone {
            parent: None, flags: 8 | 4, ..bone.clone()
        }).collect();
        let zero = vec![([0.; 3], [0.; 3]); bone_count];
        let bind_local = if bone_local {
            smd_pose::pose_matrices::<true>(&locals, &zero)?
        } else {
            smd_pose::pose_matrices::<false>(&locals, &zero)?
        };
        // 20019611 and 2001973c retain x87 precision through the weighted sum.
        let blend = |a: f32, b: f32, w: f32| {
            if bone_local {
                (f64::from(a) + (f64::from(b) - f64::from(a)) * f64::from(w)) as f32
            } else { a + (b - a) * w }
        };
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
                            let p_blended = std::array::from_fn(|i| blend(p_model[i], p_other_model[i], w));
                            local_verts[local_idx] = joint_point(m_self_inv, p_blended);
                        }
                    } else {
                        // This bone is the child; `inf.other_bone` is the parent.
                        let parent_self_bind = mul_mat4(m_other, &bind_local[bone_idx]);
                        for &(w, local_idx) in &inf.weights {
                            let Some(p_local) = local_verts.get(local_idx).copied() else { continue; };
                            let p_parent_model = joint_point(&parent_self_bind, p_local);
                            let p_self_model = joint_point(m_self, p_local);
                            let p_blended = std::array::from_fn(|i| blend(p_self_model[i], p_parent_model[i], w));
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

}

impl Skeleton {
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
#[cfg(test)]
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
#[test]
fn mode_seven_keeps_f64_interpolation_before_final_store() {
    use super::super::sma::{Action, BoneTrack, KeyFrame, PoseSlot};
    let identity = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
    let bones = vec![
        PoseBone {
            parent: None,
            flags: 0x0c,
            base_rotation: [0.0; 3],
            base_translation: [0.0; 3],
        },
        PoseBone {
            parent: Some(0),
            flags: 0x0c,
            base_rotation: [0.0; 3],
            base_translation: [0.0; 3],
        },
    ];
    let sk = Skeleton {
        positions: vec![[0.0; 3]; 2],
        edges: vec![],
        scale: 1.0,
        bone_names: vec![b"root".to_vec(), b"spine".to_vec()],
        matrices: vec![identity, identity],
        pose_bones: Some(bones.clone()),
        vertex_ranges: vec![(0, 0), (0, 0)],
        bone_bounds: vec![[[0.0; 3]; 2]; 2],
        first_material: None,
        common_materials: vec![],
        bone_materials: vec![None; 2],
        bone_joint_influences: vec![vec![], vec![]],
        bone_depend_groups: vec![vec![], vec![]],
    };
    let a0 = 1.1_f32;
    let a1 = 1.2_f32;
    let frac = 0.1_f32;
    let base_a = 0.0_f32;
    let prog = 0.75_f32;
    let base_action = Action {
        name: b"base".to_vec(),
        track_count: 1,
        frame_time: None,
        tracks: vec![BoneTrack {
            bone_name: b"spine".to_vec(),
            keys: vec![KeyFrame { frame: 0, flags: 0, rotation: [base_a, 0.0, 0.0], translation: [0.0; 3] }],
        }],
    };
    let trans_track = BoneTrack {
        bone_name: b"spine".to_vec(),
        keys: vec![
            KeyFrame { frame: 0, flags: 0, rotation: [a0, 0.0, 0.0], translation: [0.0; 3] },
            KeyFrame { frame: 3, flags: 0, rotation: [a0, 0.0, 0.0], translation: [0.0; 3] },
            KeyFrame { frame: 4, flags: 0, rotation: [a1, 0.0, 0.0], translation: [0.0; 3] },
        ],
    };
    let trans_action = Action {
        name: b"trans".to_vec(),
        track_count: 1,
        frame_time: None,
        tracks: vec![trans_track.clone()],
    };
    let slots = [
        PoseSlot { action_index: 0, frame: 0, next_frame: 0, flags: 8, blend_mode: 0, fraction: 0.0, first: 0, last: 0, mode6_progress: None },
        PoseSlot { action_index: 1, frame: 3, next_frame: 4, flags: 8, blend_mode: 7, fraction: f64::from(frac), first: 0, last: 4, mode6_progress: None },
    ];
    let mats = sk.layered_pose_matrices_with_rotations_and_scale(&[base_action, trans_action], &slots, false, &[], 1.0).unwrap();
    let sample_f64 = super::super::sma::sample_track_f64(&trans_track, 3, 4, f64::from(frac), 1.0).unwrap();
    let sample_f32 = super::super::sma::sample_track(&trans_track, 3, 4, frac, 1.0).unwrap();
    let exp_rot_f64: [f32; 3] = std::array::from_fn(|axis| (sample_f64.0[axis] * f64::from(prog)) as f32);
    let exp_rot_f32: [f32; 3] = std::array::from_fn(|axis| sample_f32.0[axis] * prog);
    assert_ne!(exp_rot_f64, exp_rot_f32, "witness should distinguish f64 vs f32 intermediate rounding");
    let expected_f64 = smd_pose::pose_matrices::<true>(&bones, &[([0.0; 3], [0.0; 3]), (exp_rot_f64, [0.0; 3])]).unwrap();
    let expected_f32 = smd_pose::pose_matrices::<true>(&bones, &[([0.0; 3], [0.0; 3]), (exp_rot_f32, [0.0; 3])]).unwrap();
    assert_ne!(mats[1], expected_f32[1]);
    assert_eq!(mats[1], expected_f64[1]);
}
