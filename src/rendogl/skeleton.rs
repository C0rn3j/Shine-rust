//! Bounded, approximate static SMD hierarchy for debug visualization.
//! This is not the original animation evaluator.
use super::resource::ResourceArchive;

#[derive(Debug, Clone)]
pub struct Skeleton {
    pub positions: Vec<[f32; 3]>,
    pub edges: Vec<(usize, usize)>,
}

/// Restrict this debug view to the shipped player-model directory.
pub fn is_player_model(name: &[u8]) -> bool {
    let normalized: Vec<u8> = name.iter().map(|b| if *b == b'\\' { b'/' } else { b.to_ascii_lowercase() }).collect();
    let name = normalized.strip_prefix(b"models/").unwrap_or(&normalized);
    name.starts_with(b"players/") && name.ends_with(b".smd")
        && !name[b"players/".len()..].is_empty()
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
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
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
        for r in records.chunks_exact(stride) {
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
            let mut m = [0.0; 16];
            for (i, v) in m.iter_mut().enumerate() { *v = f32_at(r, mat_off + i * 4); }
            if m.iter().any(|v| !v.is_finite()) { return Err("invalid bone matrix".into()); }
            let flags = u32_at(r, flag_off);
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
            if let Some(parent_index) = parent_index { edges.push((parent_index, index)); }
            for &child in &links[index] { stack.push((child, world, Some(index))); }
        }
        if visited.iter().any(|v| !v) { return Err("unreachable bones".into()); }
        Ok(Self { positions, edges })
    }
}

#[cfg(test)]
mod tests {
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
    fn shipped_player_skeleton_has_vertical_extent() {
        let path = std::path::Path::new("../NMG/HTT/Data/models/players/ron.smd");
        if !path.exists() { return; }
        let skeleton = Skeleton::parse(&std::fs::read(path).unwrap()).unwrap();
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
    fn limits_debug_view_to_player_paths() {
        assert!(is_player_model(b"Players\\Ron.smd"));
        assert!(is_player_model(b"models/players/fatman.smd"));
        assert!(!is_player_model(b"DeskLogo.smd"));
        assert!(!is_player_model(b"level/health25.smd"));
        assert!(!is_player_model(b"hands/rifle.smd"));
    }
}
