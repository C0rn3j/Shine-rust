//! Binary skeleton (`.sms`) archive parser.

use super::super::resource::ResourceArchive;
use super::pose::{f32_at, i16_at, u32_at};
use super::*;

impl Skeleton {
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
}
