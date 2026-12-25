//! Initial, offline SLV BSP archive reader.
//!
//! Based on RendOGL LoadSlvBspModel (0x20012d40) and LoadBspSubmodels
//! (0x200123b0). This does not construct an engine-compatible BSP model:
//! collision, visibility, surfaces, inline models and rendering are missing.

use super::resource::{ResourceArchive, ResourceError, decode_lzss};

const ENTRY_LIMIT: usize = 32 * 1024 * 1024;
const MODEL_SIZE: usize = 0x38;

#[derive(Debug, PartialEq)]
pub struct Submodel {
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub origin: [f32; 3],
    pub radius: f32,
    /// Converted disk words at offsets 0x24, 0x28 and 0x2c.
    pub source_words: [i32; 3],
}

#[derive(Debug, PartialEq)]
pub struct SlvMetadata {
    pub version: u32,
    pub submodels: Vec<Submodel>,
    /// Exact SObjects bytes; the engine expects a NUL-terminated string.
    pub objects: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SlvError {
    Archive(ResourceError),
    MissingEntry(&'static str),
    InvalidHeader,
    UnsupportedVersion(u32),
    InvalidSubmodels,
    InvalidObjects,
    InvalidLump(&'static str),
    InvalidReference(&'static str),
}

impl From<ResourceError> for SlvError {
    fn from(error: ResourceError) -> Self { Self::Archive(error) }
}

fn word(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}

fn parse_submodels(bytes: &[u8]) -> Result<Vec<Submodel>, SlvError> {
    if bytes.is_empty() || bytes.len() % MODEL_SIZE != 0 {
        return Err(SlvError::InvalidSubmodels);
    }
    let mut models = Vec::with_capacity(bytes.len() / MODEL_SIZE);
    for data in bytes.chunks_exact(MODEL_SIZE) {
        let value = |offset| f32::from_bits(word(&data[offset..]));
        let mut min = [0.0; 3];
        let mut max = [0.0; 3];
        let mut origin = [0.0; 3];
        let mut squared = 0.0;
        for axis in 0..3 {
            min[axis] = value(axis * 4) - 1.0;
            max[axis] = value(12 + axis * 4) + 1.0;
            origin[axis] = value(24 + axis * 4);
            if !min[axis].is_finite() || !max[axis].is_finite() || !origin[axis].is_finite()
                || min[axis] > max[axis] {
                return Err(SlvError::InvalidSubmodels);
            }
            let extent = min[axis].abs().max(max[axis].abs());
            squared += extent * extent;
        }
        let radius = f32::sqrt(squared);
        if !radius.is_finite() { return Err(SlvError::InvalidSubmodels); }
        models.push(Submodel {
            bounds_min: min, bounds_max: max, origin, radius,
            source_words: [word(&data[36..]) as i32, word(&data[40..]) as i32, word(&data[44..]) as i32],
        });
    }
    Ok(models)
}

impl SlvMetadata {
    pub fn parse(bytes: &[u8]) -> Result<Self, SlvError> {
        let archive = ResourceArchive::parse(bytes)?;
        let read = |name: &'static str| -> Result<Vec<u8>, SlvError> {
            archive.read(name.as_bytes(), ENTRY_LIMIT)?.ok_or(SlvError::MissingEntry(name))
        };
        let header = read("SHeader")?;
        if header.len() != 8 || word(&header) != 0x5053_4253 {
            return Err(SlvError::InvalidHeader);
        }
        let version = word(&header[4..]);
        if version != 50 && version != 51 { return Err(SlvError::UnsupportedVersion(version)); }
        let submodels = parse_submodels(&read("SModels")?)?;
        let objects = read("SObjects")?;
        if objects.last() != Some(&0) { return Err(SlvError::InvalidObjects); }
        Ok(Self { version, submodels, objects })
    }
}

/// Fast peek of the `SObjects` lump from an `.slv` file on disk by seeking
/// only the 20-byte SPCK header, 88-byte directory records, and the `SObjects`
/// payload (capped at 2 MiB) instead of loading the entire level archive.
pub fn read_slv_objects_from_file(path: &std::path::Path) -> Result<Vec<u8>, SlvError> {
    use std::collections::HashSet;
    use std::io::{Read, Seek, SeekFrom};

    const OBJECTS_LIMIT: usize = 2 * 1024 * 1024;

    let mut file = std::fs::File::open(path).map_err(|_| SlvError::InvalidHeader)?;
    let file_len = file.metadata().map_err(|_| SlvError::InvalidHeader)?.len();
    if file_len < 20 {
        return Err(SlvError::Archive(ResourceError::InvalidHeader));
    }
    let mut hdr = [0u8; 20];
    file.read_exact(&mut hdr).map_err(|_| SlvError::Archive(ResourceError::InvalidHeader))?;
    if &hdr[..4] != b"SPCK" || word(&hdr[4..]) != 1 {
        return Err(SlvError::Archive(ResourceError::InvalidHeader));
    }
    let count = word(&hdr[12..]) as i32;
    if count <= 0 || (count as u64) > file_len / 88 {
        return Err(SlvError::Archive(ResourceError::InvalidDirectory));
    }
    let mut offset = word(&hdr[16..]) as i32;
    let mut visited = HashSet::new();
    let mut found: Option<(u32, u32, u32)> = None;
    let mut rec = [0u8; 88];
    for _ in 0..count {
        if offset < 0 || !visited.insert(offset) {
            return Err(SlvError::Archive(ResourceError::InvalidDirectory));
        }
        let start = offset as u64;
        if start.checked_add(88).is_none_or(|end| end > file_len) {
            return Err(SlvError::Archive(ResourceError::InvalidDirectory));
        }
        file.seek(SeekFrom::Start(start))
            .map_err(|_| SlvError::Archive(ResourceError::InvalidDirectory))?;
        file.read_exact(&mut rec)
            .map_err(|_| SlvError::Archive(ResourceError::InvalidDirectory))?;
        let name_end = rec[..64]
            .iter()
            .position(|&b| b == 0)
            .ok_or(SlvError::Archive(ResourceError::InvalidName))?;
        let size = word(&rec[64..]);
        let payload = word(&rec[68..]) as i32;
        if payload < 0 || (payload as u64).checked_add(size as u64).is_none_or(|end| end > file_len) {
            return Err(SlvError::Archive(ResourceError::InvalidPayload));
        }
        if rec[..name_end].eq_ignore_ascii_case(b"SObjects") {
            found = Some((payload as u32, size, word(&rec[84..])));
            break;
        }
        offset = word(&rec[72..]) as i32;
    }
    let (payload, size, compression) = found.ok_or(SlvError::MissingEntry("SObjects"))?;
    if size as usize > OBJECTS_LIMIT {
        return Err(SlvError::Archive(ResourceError::OutputLimit));
    }
    file.seek(SeekFrom::Start(payload as u64))
        .map_err(|_| SlvError::Archive(ResourceError::InvalidPayload))?;
    let mut stored = vec![0u8; size as usize];
    file.read_exact(&mut stored)
        .map_err(|_| SlvError::Archive(ResourceError::InvalidPayload))?;
    let objects = match compression {
        0 => stored,
        2 => {
            if stored.len() < 4 {
                return Err(SlvError::Archive(ResourceError::InvalidCompressedData));
            }
            let decoded = word(&stored[..4]) as usize;
            decode_lzss(&stored[4..], decoded, OBJECTS_LIMIT)?
        }
        other => return Err(SlvError::Archive(ResourceError::UnsupportedCompression(other))),
    };
    if objects.last() != Some(&0) {
        return Err(SlvError::InvalidObjects);
    }
    Ok(objects)
}

/// Decompressed Quake-style BSP cluster PVS (`SVisibility`, `LoadBspVisibility` `0x20011af0`).
#[derive(Clone, Debug)]
pub struct BspVisibility {
    pub num_clusters: usize,
    pub pvs_rows: Vec<Vec<u8>>,
}

impl BspVisibility {
    pub fn parse_from_slv(bytes: &[u8]) -> Result<Option<Self>, SlvError> {
        let archive = ResourceArchive::parse(bytes)?;
        let Some(vis) = archive.read(b"SVisibility", ENTRY_LIMIT)? else {
            return Ok(None);
        };
        if vis.len() < 4 {
            return Ok(None);
        }
        let num_clusters = i32::from_le_bytes(vis[0..4].try_into().unwrap());
        if num_clusters <= 0 {
            return Ok(None);
        }
        let num_clusters = num_clusters as usize;
        let header_bytes = 4usize.saturating_add(num_clusters.saturating_mul(8));
        if vis.len() < header_bytes {
            return Ok(None);
        }
        let row_bytes = (num_clusters + 7) >> 3;
        let mut pvs_rows = Vec::with_capacity(num_clusters);
        for c in 0..num_clusters {
            let ofs_pos = 4 + c * 8;
            let pvs_ofs = i32::from_le_bytes(vis[ofs_pos..ofs_pos + 4].try_into().unwrap());
            let mut row = vec![0u8; row_bytes];
            if pvs_ofs >= 0 && (pvs_ofs as usize) < vis.len() {
                let mut src = pvs_ofs as usize;
                let mut dst = 0usize;
                while dst < row_bytes && src < vis.len() {
                    let b = vis[src];
                    src += 1;
                    if b != 0 {
                        row[dst] = b;
                        dst += 1;
                    } else if src < vis.len() {
                        let count = vis[src] as usize;
                        src += 1;
                        if count == 0 {
                            break;
                        }
                        dst = (dst + count).min(row_bytes);
                    } else {
                        break;
                    }
                }
            }
            pvs_rows.push(row);
        }
        Ok(Some(Self { num_clusters, pvs_rows }))
    }

    pub fn is_visible(&self, from_cluster: i32, to_cluster: i32) -> bool {
        if from_cluster < 0 || to_cluster < 0 {
            return true;
        }
        let (c1, c2) = (from_cluster as usize, to_cluster as usize);
        let Some(row) = self.pvs_rows.get(c1) else {
            return true;
        };
        let byte_idx = c2 >> 3;
        let Some(&b) = row.get(byte_idx) else {
            return true;
        };
        (b & (1 << (c2 & 7))) != 0
    }
}

/// BSP world light grid (`SGridPoints`, `LoadBspLightGrid` `0x2000fca0`).
#[derive(Clone, Debug)]
pub struct BspLightGrid {
    pub origin: [f32; 3],
    pub inv_size: [f32; 3],
    pub dims: [usize; 3],
    pub points: Vec<[u8; 8]>,
}

impl BspLightGrid {
    pub fn parse_from_slv(bytes: &[u8]) -> Result<Option<Self>, SlvError> {
        let archive = ResourceArchive::parse(bytes)?;
        let Some(raw) = archive.read(b"SGridPoints", ENTRY_LIMIT)? else {
            return Ok(None);
        };
        let Some(smodels) = archive.read(b"SModels", ENTRY_LIMIT)? else {
            return Ok(None);
        };
        let submodels = parse_submodels(&smodels)?;
        let Some(world) = submodels.first() else {
            return Ok(None);
        };
        Self::from_world(world, &raw)
    }

    fn from_world(world: &Submodel, raw: &[u8]) -> Result<Option<Self>, SlvError> {
        const SPACING: [f32; 3] = [64.0, 64.0, 128.0];
        let mut origin = [0.0f32; 3];
        let mut dims = [0usize; 3];
        for i in 0..3 {
            // LoadBspLightGrid snaps the already expanded runtime bounds.
            let wmin = world.bounds_min[i];
            let wmax = world.bounds_max[i];
            let min_g = (wmin / SPACING[i]).ceil() * SPACING[i];
            let max_g = (wmax / SPACING[i]).floor() * SPACING[i];
            origin[i] = min_g;
            if max_g < min_g {
                return Ok(None);
            }
            dims[i] = (((max_g - min_g) / SPACING[i]).round() as usize).saturating_add(1);
        }
        let expected = dims[0].saturating_mul(dims[1]).saturating_mul(dims[2]);
        if raw.len() != expected.saturating_mul(8) {
            return Ok(None);
        }
        let points = raw
            .chunks_exact(8)
            .map(|c| c.try_into().unwrap())
            .collect();
        Ok(Some(Self {
            origin,
            inv_size: [1.0 / 64.0, 1.0 / 64.0, 1.0 / 128.0],
            dims,
            points,
        }))
    }

    /// Apply `r_MapOverbrightBits - overbright_bits` color-preserving shift to ambient and direct grid RGBs
    /// (matching `LoadBspLightGrid` at `0x2000fca0`).
    pub fn apply_overbright_shift(&mut self, shift: u32) {
        if shift == 0 || shift > 15 {
            return;
        }
        for p in &mut self.points {
            for base in [0usize, 3] {
                let mut c = [
                    u32::from(p[base]) << shift,
                    u32::from(p[base + 1]) << shift,
                    u32::from(p[base + 2]) << shift,
                ];
                let max = c[0].max(c[1]).max(c[2]);
                if max > 255 {
                    for v in &mut c {
                        *v = (*v * 255) / max;
                    }
                }
                p[base] = c[0] as u8;
                p[base + 1] = c[1] as u8;
                p[base + 2] = c[2] as u8;
            }
        }
    }
}

/// Decoded disk records only, not the original pointer-linked runtime layout.
#[derive(Debug)]
pub struct CollisionData {
    pub planes: Vec<Plane>,
    pub brush_sides: Vec<BrushSide>,
    /// First side, side count and contents mask.
    pub brushes: Vec<[i32; 3]>,
    pub leaf_brushes: Vec<i32>,
    pub leaves: Vec<Leaf>,
    pub nodes: Vec<Node>,
}

#[derive(Debug, Clone, Copy)]
pub struct Plane {
    pub normal: [f32; 3],
    pub distance: f32,
    pub source_type: i32,
    pub sign_bits: u8,
}

#[derive(Debug)]
pub struct BrushSide { pub plane: usize, pub texture_info: i32, pub surface_flags: u32 }

pub const PLAYER_MOVE_MASK: u32 = 0x0201_0103;
const SURF_SKIP_NON_PLAYER_TRACE: u32 = 0x0200_0000;

#[derive(Debug)]
pub struct Leaf {
    pub cluster: i32,
    pub area: i32,
    pub bounds_min: [i32; 3],
    pub bounds_max: [i32; 3],
    pub first_leaf_face: i32,
    pub leaf_face_count: i32,
    pub source_28: i16,
    pub source_2a: i16,
    pub source_2c: i32,
}

#[derive(Debug)]
pub struct Node {
    pub plane: usize,
    /// Nonnegative = node index; negative = leaf index encoded as -1-index.
    pub children: [i32; 2],
    pub bounds_min: [i32; 3],
    pub bounds_max: [i32; 3],
}

/// Result of clipping a moving box against one convex brush. A start-solid
/// result does not itself block leaving the brush.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrushTrace {
    pub fraction: f32,
    pub normal: [f32; 3],
    pub start_solid: bool,
    pub all_solid: bool,
}

/// Static convex-brush portion of ShineEng 0x10129c00. `min` and `max`
/// are box offsets relative to the moving origin. This excludes the original
/// material-dependent filtering and does not traverse the BSP or trace patches.
pub fn trace_convex_brush(
    planes: &[Plane], start: [f32; 3], end: [f32; 3], min: [f32; 3], max: [f32; 3],
) -> Option<BrushTrace> {
    trace_convex_brush_with_plane_index(planes, start, end, min, max).map(|(hit, _)| hit)
}

fn trace_convex_brush_with_plane_index(
    planes: &[Plane], start: [f32; 3], end: [f32; 3], min: [f32; 3], max: [f32; 3],
) -> Option<(BrushTrace, Option<usize>)> {
    if planes.is_empty() || (0..3).any(|i| !start[i].is_finite() || !end[i].is_finite()
        || !min[i].is_finite() || !max[i].is_finite() || min[i] > max[i]) {
        return None;
    }
    let mut enter = -1.0f64;
    let mut exit = 1.0f64;
    let mut start_out = false;
    let mut end_out = false;
    let mut normal = [0.0; 3];
    let mut hit_plane = None;
    for (plane_idx, plane) in planes.iter().enumerate() {
        let n = plane.normal;
        if !n.iter().all(|v| v.is_finite()) || !plane.distance.is_finite() { return None; }
        let offset: f64 = (0..3).map(|i|
            f64::from(n[i]) * f64::from(if n[i] < 0.0 { max[i] } else { min[i] })).sum();
        let distance = f64::from(plane.distance) - offset;
        let d1 = (0..3).map(|i| f64::from(n[i]) * f64::from(start[i])).sum::<f64>() - distance;
        let d2 = (0..3).map(|i| f64::from(n[i]) * f64::from(end[i])).sum::<f64>() - distance;
        start_out |= d1 > 0.0;
        end_out |= d2 > 0.0;
        if d1 > 0.0 && d1 <= d2 { return None; }
        if d1 > d2 {
            let fraction = (d1 - 0.0125) / (d1 - d2);
            if d1 > 0.0 && fraction > enter {
                enter = fraction;
                normal = n;
                hit_plane = Some(plane_idx);
            }
        } else if d1 <= 0.0 && d2 > 0.0 {
            exit = exit.min((d1 + 0.0125) / (d1 - d2));
        }
    }
    if !start_out {
        return Some((BrushTrace { fraction: 1.0, normal, start_solid: true, all_solid: !end_out }, None));
    }
    if exit <= enter || enter <= -1.0 || enter >= 1.0 { return None; }
    Some((BrushTrace {
        fraction: if enter < 0.0 { 0.00093 } else { enter as f32 },
        normal,
        start_solid: false,
        all_solid: false,
    }, hit_plane))
}

fn signed(data: &[u8], offset: usize) -> i32 { word(&data[offset..]) as i32 }
fn three(data: &[u8], offset: usize) -> [i32; 3] {
    [signed(data, offset), signed(data, offset + 4), signed(data, offset + 8)]
}
fn records<'a>(data: &'a [u8], size: usize, name: &'static str)
    -> Result<std::slice::ChunksExact<'a, u8>, SlvError>
{
    if data.len() % size != 0 { return Err(SlvError::InvalidLump(name)); }
    Ok(data.chunks_exact(size))
}
fn index(value: i32, count: usize, name: &'static str) -> Result<usize, SlvError> {
    usize::try_from(value).ok().filter(|&v| v < count).ok_or(SlvError::InvalidReference(name))
}

impl CollisionData {
    /// Conservative swept-AABB BSP traversal and convex-brush trace. This
    /// intentionally excludes patch collision, inline entities and per-surface
    /// flags; it is not a replacement for the complete engine trace.
    pub fn trace_world_brushes(
        &self, start: [f32; 3], end: [f32; 3], min: [f32; 3], max: [f32; 3],
        first_node: i32, mask: u32,
    ) -> Result<BrushTrace, SlvError> {
        self.trace_world_brushes_with_texinfo(start, end, min, max, first_node, mask).map(|(hit, _)| hit)
    }

    pub fn trace_world_brush_texture_info(
        &self, start: [f32; 3], end: [f32; 3], min: [f32; 3], max: [f32; 3],
        first_node: i32, mask: u32,
    ) -> Result<(BrushTrace, Option<i32>), SlvError> {
        self.trace_world_brushes_with_texinfo(start, end, min, max, first_node, mask)
    }

    fn trace_world_brushes_with_texinfo(
        &self, start: [f32; 3], end: [f32; 3], min: [f32; 3], max: [f32; 3],
        first_node: i32, mask: u32,
    ) -> Result<(BrushTrace, Option<i32>), SlvError> {
        if (0..3).any(|i| !start[i].is_finite() || !end[i].is_finite()
            || !min[i].is_finite() || !max[i].is_finite() || min[i] > max[i]) {
            return Err(SlvError::InvalidReference("trace box"));
        }
        let mut pending = vec![first_node];
        let mut nodes_seen = vec![false; self.nodes.len()];
        let mut brushes_seen = vec![false; self.brushes.len()];
        let mut result = BrushTrace { fraction: 1.0, normal: [0.0; 3], start_solid: false, all_solid: false };
        let mut best_texinfo = None;
        while let Some(current) = pending.pop() {
            if current >= 0 {
                let i = index(current, self.nodes.len(), "node")?;
                if nodes_seen[i] { continue; }
                nodes_seen[i] = true;
                let node = &self.nodes[i];
                let plane = self.planes.get(node.plane).ok_or(SlvError::InvalidReference("node plane"))?;
                // TraceBspNodeRecursive (1012a5e0) tests the two endpoint
                // projections against the hull extent. Padding the BSP walk
                // visits brushes early enough for their entry epsilon to
                // cause a bounce while the entire hull is still outside.
                let (lo, hi) = box_plane_range(min, max, plane.normal);
                let project = |p: [f32; 3]| (0..3).map(|i| p[i] * plane.normal[i]).sum::<f32>();
                let a = project(start);
                let b = project(end);
                if a.max(b) + hi >= plane.distance { pending.push(node.children[0]); }
                if a.min(b) + lo < plane.distance { pending.push(node.children[1]); }
                continue;
            }
            let leaf = self.leaves.get(index(!current, self.leaves.len(), "node leaf")?)
                .ok_or(SlvError::InvalidReference("leaf"))?;
            let count = usize::try_from(leaf.source_2a).map_err(|_| SlvError::InvalidReference("leaf brush count"))?;
            if count == 0 { continue; }
            let first = usize::try_from(leaf.source_28).map_err(|_| SlvError::InvalidReference("leaf brush start"))?;
            let end_index = first.checked_add(count).filter(|&n| n <= self.leaf_brushes.len())
                .ok_or(SlvError::InvalidReference("leaf brush range"))?;
            for &brush_index in &self.leaf_brushes[first..end_index] {
                let i = index(brush_index, self.brushes.len(), "leaf brush")?;
                if brushes_seen[i] { continue; }
                brushes_seen[i] = true;
                let brush = self.brushes[i];
                if brush[2] as u32 & mask == 0 { continue; }
                let first = usize::try_from(brush[0]).map_err(|_| SlvError::InvalidReference("brush side start"))?;
                let end_index = first.checked_add(brush[1] as u8 as usize)
                    .filter(|&n| n <= self.brush_sides.len()).ok_or(SlvError::InvalidReference("brush sides"))?;
                let sides = &self.brush_sides[first..end_index];
                let planes = sides.iter()
                    .map(|side| self.planes.get(side.plane).copied().ok_or(SlvError::InvalidReference("brush side plane")))
                    .collect::<Result<Vec<_>, _>>()?;
                if let Some((hit, plane_idx)) = trace_convex_brush_with_plane_index(&planes, start, end, min, max) {
                    // ShineEng 10129e2e filters the selected entry side only.
                    let side = plane_idx.map(|pi| &sides[pi]);
                    if mask != PLAYER_MOVE_MASK && side.is_some_and(|s| s.surface_flags & SURF_SKIP_NON_PLAYER_TRACE != 0) {
                        continue;
                    }
                    result.start_solid |= hit.start_solid;
                    result.all_solid |= hit.all_solid;
                    if hit.fraction < result.fraction {
                        result.fraction = hit.fraction;
                        result.normal = hit.normal;
                        best_texinfo = side.map(|s| s.texture_info);
                    }
                }
            }
        }
        Ok((result, best_texinfo))
    }

    /// Conservative AABB/brush overlap through the BSP. Unlike a grid of point
    /// samples, this cannot miss a thin brush between the sample locations.
    /// Plane-only brush rejection can overestimate overlap at bevelled corners.
    pub fn box_contents(&self, min: [f32; 3], max: [f32; 3], first_node: i32)
        -> Result<u32, SlvError>
    {
        if (0..3).any(|i| !min[i].is_finite() || !max[i].is_finite() || min[i] > max[i]) {
            return Err(SlvError::InvalidReference("box"));
        }
        let mut pending = vec![first_node];
        let mut visited = vec![false; self.nodes.len()];
        let mut contents = 0;
        while let Some(current) = pending.pop() {
            if current >= 0 {
                let i = index(current, self.nodes.len(), "node")?;
                if visited[i] { continue; }
                visited[i] = true;
                let node = &self.nodes[i];
                let plane = self.planes.get(node.plane).ok_or(SlvError::InvalidReference("node plane"))?;
                let (lo, hi) = box_plane_range(min, max, plane.normal);
                if hi >= plane.distance { pending.push(node.children[0]); }
                if lo < plane.distance { pending.push(node.children[1]); }
                continue;
            }
            let leaf = self.leaves.get(index(!current, self.leaves.len(), "node leaf")?)
                .ok_or(SlvError::InvalidReference("leaf"))?;
            if leaf.cluster == -1 {
                contents |= leaf.source_2c as u32;
                continue;
            }
            let first = usize::try_from(leaf.source_28).map_err(|_| SlvError::InvalidReference("leaf brush start"))?;
            let count = usize::try_from(leaf.source_2a).map_err(|_| SlvError::InvalidReference("leaf brush count"))?;
            let end = first.checked_add(count).filter(|&n| n <= self.leaf_brushes.len())
                .ok_or(SlvError::InvalidReference("leaf brush range"))?;
            for &brush_index in &self.leaf_brushes[first..end] {
                let brush = &self.brushes[index(brush_index, self.brushes.len(), "leaf brush")?];
                let first = usize::try_from(brush[0]).map_err(|_| SlvError::InvalidReference("brush side start"))?;
                let end = first.checked_add(brush[1] as u8 as usize)
                    .filter(|&n| n <= self.brush_sides.len()).ok_or(SlvError::InvalidReference("brush sides"))?;
                if self.brush_sides[first..end].iter().all(|side| {
                    let plane = &self.planes[side.plane];
                    box_plane_range(min, max, plane.normal).0 < plane.distance
                }) {
                    contents |= brush[2] as u32;
                }
            }
        }
        Ok(contents)
    }

    /// ShineEng WorldFindPointLeafFromNode (0x10128660): axial planes use
    /// the selected coordinate directly and points on a plane go to child 0.
    pub fn find_point_leaf(&self, point: [f32; 3], first_node: i32) -> Result<usize, SlvError> {
        if point.iter().any(|v| !v.is_finite()) { return Err(SlvError::InvalidReference("point")); }
        let mut current = first_node;
        // A valid tree cannot visit more nodes than it contains.
        for _ in 0..=self.nodes.len() {
            if current < 0 {
                return index(!current, self.leaves.len(), "node leaf");
            }
            let node = self.nodes.get(current as usize).ok_or(SlvError::InvalidReference("node"))?;
            let plane = self.planes.get(node.plane).ok_or(SlvError::InvalidReference("node plane"))?;
            let axis = plane.source_type as u8;
            let distance = if axis < 3 { point[axis as usize] } else {
                plane.normal[0] * point[0] + plane.normal[1] * point[1] + plane.normal[2] * point[2]
            } - plane.distance;
            current = node.children[if distance >= 0.0 { 0 } else { 1 }];
        }
        Err(SlvError::InvalidReference("node cycle"))
    }

    /// Model of ShineEng's leaf point-contents path at 0x101298c0.
    /// This does not include moving entities or curve-patch collision.
    pub fn point_contents_in_leaf(&self, leaf_index: usize, point: [f32; 3]) -> Result<u32, SlvError> {
        let leaf = self.leaves.get(leaf_index).ok_or(SlvError::InvalidReference("leaf"))?;
        if leaf.cluster == -1 { return Ok(leaf.source_2c as u32); }
        let count = usize::try_from(leaf.source_2a).map_err(|_| SlvError::InvalidReference("leaf brush count"))?;
        if count == 0 { return Ok(0); }
        let first = usize::try_from(leaf.source_28).map_err(|_| SlvError::InvalidReference("leaf brush start"))?;
        let end = first.checked_add(count).filter(|&v| v <= self.leaf_brushes.len())
            .ok_or(SlvError::InvalidReference("leaf brush range"))?;
        let mut contents = 0u32;
        for &idx in &self.leaf_brushes[first..end] {
            let brush = self.brushes.get(index(idx, self.brushes.len(), "leaf brush")?)
                .ok_or(SlvError::InvalidReference("leaf brush"))?;
            let side_count = brush[1] as u8 as usize;
            let first_side = usize::try_from(brush[0]).map_err(|_| SlvError::InvalidReference("brush side start"))?;
            let end_side = first_side.checked_add(side_count).filter(|&n| n <= self.brush_sides.len())
                .ok_or(SlvError::InvalidReference("brush sides"))?;
            let inside = self.brush_sides[first_side..end_side].iter().all(|side| {
                let plane = &self.planes[side.plane];
                point[0] * plane.normal[0] + point[1] * plane.normal[1] + point[2] * plane.normal[2] <= plane.distance
            });
            if inside { contents |= brush[2] as u32; }
        }
        Ok(contents)
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, SlvError> {
        let archive = ResourceArchive::parse(bytes)?;
        let read = |name: &'static str| -> Result<Vec<u8>, SlvError> {
            archive.read(name.as_bytes(), ENTRY_LIMIT)?.ok_or(SlvError::MissingEntry(name))
        };
        let header = read("SHeader")?;
        if header.len() != 8 || word(&header) != 0x5053_4253 { return Err(SlvError::InvalidHeader); }
        let version = word(&header[4..]);
        if version != 50 && version != 51 { return Err(SlvError::UnsupportedVersion(version)); }
        let tex = read("STexInfo")?;
        let stride = if version == 50 { 76 } else { 104 };
        let tex_count = records(&tex, stride, "STexInfo")?.len();

        let raw = read("SPlanes")?;
        let mut planes = Vec::new();
        for r in records(&raw, 20, "SPlanes")? {
            let normal = [f32::from_bits(word(r)), f32::from_bits(word(&r[4..])),
                f32::from_bits(word(&r[8..]))];
            let distance = f32::from_bits(word(&r[12..]));
            if !normal.iter().all(|v| v.is_finite()) || !distance.is_finite() {
                return Err(SlvError::InvalidLump("SPlanes"));
            }
            let sign_bits = normal.iter().enumerate().fold(0, |bits, (i, v)| bits | (u8::from(*v < 0.0) << i));
            planes.push(Plane { normal, distance, source_type: signed(r, 16), sign_bits });
        }
        let raw = read("SBrushSides")?;
        let mut brush_sides = Vec::new();
        for r in records(&raw, 8, "SBrushSides")? {
            let plane = index(signed(r, 0), planes.len(), "brush side plane")?;
            let texture_info = signed(r, 4);
            let surface_flags = if texture_info < 0 { 0 } else {
                let i = index(texture_info, tex_count, "brush side texture")?;
                word(&tex[i * stride + 32..])
            };
            brush_sides.push(BrushSide { plane, texture_info, surface_flags });
        }
        let raw = read("SBrushes")?;
        let brushes = records(&raw, 12, "SBrushes")?.map(|r| three(r, 0)).collect::<Vec<_>>();
        let raw = read("SLeafBrushes")?;
        let mut leaf_brushes = Vec::new();
        for r in records(&raw, 4, "SLeafBrushes")? {
            let v = signed(r, 0);
            index(v, brushes.len(), "leaf brush")?;
            leaf_brushes.push(v);
        }
        let raw = read("SLeafs")?;
        let mut leaves = Vec::new();
        for r in records(&raw, 48, "SLeafs")? {
            leaves.push(Leaf {
                cluster: signed(r, 0), area: signed(r, 4),
                bounds_min: three(r, 8), bounds_max: three(r, 20),
                first_leaf_face: signed(r, 32), leaf_face_count: signed(r, 36),
                source_28: i16::from_le_bytes(r[40..42].try_into().unwrap()),
                source_2a: i16::from_le_bytes(r[42..44].try_into().unwrap()),
                source_2c: signed(r, 44),
            });
        }
        let raw = read("SNodes")?;
        let count = records(&raw, 36, "SNodes")?.len();
        if count == 0 { return Err(SlvError::InvalidLump("SNodes")); }
        let mut nodes = Vec::new();
        for r in records(&raw, 36, "SNodes")? {
            let plane = index(signed(r, 0), planes.len(), "node plane")?;
            let children = [signed(r, 4), signed(r, 8)];
            for child in children {
                if child >= 0 { index(child, count, "node child")?; }
                else {
                    let leaf = !child;
                    index(leaf, leaves.len(), "node leaf")?;
                }
            }
            nodes.push(Node { plane, children, bounds_min: three(r, 12), bounds_max: three(r, 24) });
        }
        Ok(Self { planes, brush_sides, brushes, leaf_brushes, leaves, nodes })
    }
}

fn box_plane_range(min: [f32; 3], max: [f32; 3], normal: [f32; 3]) -> (f32, f32) {
    let mut lo = 0.0;
    let mut hi = 0.0;
    for i in 0..3 {
        if normal[i] >= 0.0 {
            lo += normal[i] * min[i];
            hi += normal[i] * max[i];
        } else {
            lo += normal[i] * max[i];
            hi += normal[i] * min[i];
        }
    }
    (lo, hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swept_box_brush_clips_entry_and_reports_inside() {
        let planes: Vec<_> = [
            ([1., 0., 0.], 10.), ([-1., 0., 0.], 0.),
            ([0., 1., 0.], 10.), ([0., -1., 0.], 0.),
            ([0., 0., 1.], 10.), ([0., 0., -1.], 0.),
        ].into_iter().map(|(normal, distance)| Plane {
            normal, distance, source_type: 0, sign_bits: 0,
        }).collect();
        let mins = [-1.; 3];
        let maxs = [1.; 3];
        let hit = trace_convex_brush(&planes, [-5., 5., 5.], [5., 5., 5.], mins, maxs).unwrap();
        assert!((hit.fraction - 0.39875).abs() < 0.00001);
        assert_eq!(hit.normal, [-1., 0., 0.]);
        assert!(!hit.start_solid);
        assert_eq!(trace_convex_brush(&planes, [-5., 20., 5.], [5., 20., 5.], mins, maxs), None);
        let leaving = trace_convex_brush(&planes, [5., 5., 5.], [20., 5., 5.], mins, maxs).unwrap();
        assert!(leaving.start_solid && !leaving.all_solid);
        let trapped = trace_convex_brush(&planes, [5., 5., 5.], [6., 5., 5.], mins, maxs).unwrap();
        assert!(trapped.start_solid && trapped.all_solid);
    }

    #[test]
    fn bsp_brush_trace_uses_mask_and_deduplicates() {
        let planes: Vec<_> = [
            ([1., 0., 0.], 10.), ([-1., 0., 0.], 0.),
            ([0., 1., 0.], 10.), ([0., -1., 0.], 0.),
            ([0., 0., 1.], 10.), ([0., 0., -1.], 0.),
        ].into_iter().map(|(normal, distance)| Plane {
            normal, distance, source_type: 0, sign_bits: 0,
        }).collect();
        let data = CollisionData {
            planes,
            brush_sides: (0..6).map(|plane| BrushSide { plane, texture_info: plane as i32,
                surface_flags: if plane == 1 { SURF_SKIP_NON_PLAYER_TRACE } else { 0 } }).collect(),
            brushes: vec![[0, 6, 1]], leaf_brushes: vec![0, 0],
            leaves: vec![Leaf { cluster: 0, area: 0, bounds_min: [0; 3], bounds_max: [0; 3],
                first_leaf_face: 0, leaf_face_count: 0, source_28: 0, source_2a: 2, source_2c: 0 }],
            nodes: vec![],
        };
        let trace = |mask| data.trace_world_brushes(
            [-5., 5., 5.], [5., 5., 5.], [-1.; 3], [1.; 3], -1, mask).unwrap();
        assert!((trace(PLAYER_MOVE_MASK).fraction - 0.39875).abs() < 0.00001);
        assert_eq!(trace(PLAYER_MOVE_MASK).normal, [-1., 0., 0.]);
        assert_eq!(trace(1).fraction, 1.0);
        assert_eq!(trace(PLAYER_MOVE_MASK | 4).fraction, 1.0);
        let opposite = data.trace_world_brush_texture_info(
            [15., 5., 5.], [5., 5., 5.], [-1.; 3], [1.; 3], -1, 1).unwrap();
        assert_eq!(opposite.1, Some(0));
        assert_eq!(trace(2).fraction, 1.0);
    }

    #[test]
    fn light_grid_snaps_expanded_bounds() {
        let mut disk = [0; MODEL_SIZE];
        for (i, v) in [-63.5f32, 0., 0., 63.5, 0., 127.5].into_iter().enumerate() {
            disk[i*4..i*4+4].copy_from_slice(&v.to_le_bytes());
        }
        let world = &parse_submodels(&disk).unwrap()[0];
        let grid = BspLightGrid::from_world(world, &[0; 48]).unwrap().unwrap();
        assert_eq!(grid.origin, [-64., 0., 0.]);
        assert_eq!(grid.dims, [3, 1, 2]);
        assert!(BspLightGrid::from_world(world, &[0; 8]).unwrap().is_none());
    }

    #[test]
    fn rejects_bad_submodels() {
        assert_eq!(parse_submodels(&[]), Err(SlvError::InvalidSubmodels));
        assert_eq!(parse_submodels(&[0; 55]), Err(SlvError::InvalidSubmodels));
        let mut bad = [0u8; MODEL_SIZE];
        bad[..4].copy_from_slice(&f32::NAN.to_bits().to_le_bytes());
        assert_eq!(parse_submodels(&bad), Err(SlvError::InvalidSubmodels));
    }

    #[test]
    fn converts_bounds_like_original() {
        let mut data = [0u8; MODEL_SIZE];
        for (i, v) in [-2f32, -3., -4., 5., 6., 7., 1., 2., 3.].iter().enumerate() {
            data[i * 4..i * 4 + 4].copy_from_slice(&v.to_bits().to_le_bytes());
        }
        let model = parse_submodels(&data).unwrap().remove(0);
        assert_eq!(model.bounds_min, [-3., -4., -5.]);
        assert_eq!(model.bounds_max, [6., 7., 8.]);
        assert_eq!(model.origin, [1., 2., 3.]);
        assert_eq!(model.radius, (149f32).sqrt());
    }

    #[test]
    fn shipped_enter_when_available() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../NMG/HTT/Data/Maps/enter.SLV");
        if !path.is_file() { return; }
        let metadata = SlvMetadata::parse(&std::fs::read(path).unwrap()).unwrap();
        assert!(metadata.version == 50 || metadata.version == 51);
        assert!(!metadata.submodels.is_empty());
        assert!(metadata.objects.windows(10).any(|s| s.eq_ignore_ascii_case(b"worldspawn")));
    }

    #[test]
    fn shipped_collision_when_available() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../NMG/HTT/Data/Maps/enter.SLV");
        if !path.is_file() { return; }
        let collision = CollisionData::parse(&std::fs::read(path).unwrap()).unwrap();
        assert!(!collision.planes.is_empty());
        assert!(!collision.leaves.is_empty());
        assert!(!collision.nodes.is_empty());
    }

    #[test]
    fn shipped_maps_collision_compatibility() {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../NMG/HTT/Data/Maps");
        if !directory.is_dir() { return; }
        let mut errors = Vec::new();
        let mut count = 0;
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if !path.extension().is_some_and(|s| s.eq_ignore_ascii_case("slv")) { continue; }
            count += 1;
            match std::fs::read(&path).map_err(|e| format!("{e}"))
                .and_then(|bytes| CollisionData::parse(&bytes).and_then(|data| {
                    for i in 0..data.leaves.len() { data.point_contents_in_leaf(i, [0.; 3])?; }
                    Ok(())
                }).map_err(|e| format!("{e:?}"))) {
                Ok(()) => (),
                Err(error) => errors.push(format!("{}: {error}", path.display())),
            }
        }
        assert!(count > 0);
        assert!(errors.is_empty(), "{}", errors.join("\n"));
    }

    #[test]
    fn rejects_bad_indices_and_record_sizes() {
        assert_eq!(index(-1, 3, "plane"), Err(SlvError::InvalidReference("plane")));
        assert_eq!(index(3, 3, "plane"), Err(SlvError::InvalidReference("plane")));
        assert!(matches!(records(&[0; 9], 8, "sides"), Err(SlvError::InvalidLump("sides"))));
    }

    #[test]
    fn point_contents_uses_brush_planes_and_solid_leaf() {
        let mut data = CollisionData {
            planes: vec![Plane { normal: [1., 0., 0.], distance: 1., source_type: 0, sign_bits: 0 }],
            brush_sides: vec![BrushSide { plane: 0, texture_info: -1, surface_flags: 0 }],
            brushes: vec![[0, 1, 0x20]], leaf_brushes: vec![0],
            leaves: vec![Leaf { cluster: 0, area: 0, bounds_min: [0;3], bounds_max: [0;3],
                first_leaf_face: 0, leaf_face_count: 0, source_28: 0, source_2a: 1, source_2c: 7 }],
            nodes: vec![],
        };
        assert_eq!(data.point_contents_in_leaf(0, [1., 0., 0.]).unwrap(), 0x20);
        assert_eq!(data.point_contents_in_leaf(0, [2., 0., 0.]).unwrap(), 0);
        data.leaves[0].cluster = -1;
        assert_eq!(data.point_contents_in_leaf(0, [2., 0., 0.]).unwrap(), 7);
    }

    #[test]
    fn point_leaf_uses_engine_plane_boundary() {
        let leaf = || Leaf { cluster: 0, area: 0, bounds_min: [0;3], bounds_max: [0;3],
            first_leaf_face: 0, leaf_face_count: 0, source_28: 0, source_2a: 0, source_2c: 0 };
        let mut data = CollisionData {
            planes: vec![Plane { normal: [1., 0., 0.], distance: 4., source_type: 0, sign_bits: 0 }],
            brush_sides: vec![], brushes: vec![], leaf_brushes: vec![],
            leaves: vec![leaf(), leaf()],
            nodes: vec![Node { plane: 0, children: [-1, -2], bounds_min: [0;3], bounds_max: [0;3] }],
        };
        assert_eq!(data.find_point_leaf([4., 0., 0.], 0).unwrap(), 0);
        assert_eq!(data.find_point_leaf([3., 0., 0.], 0).unwrap(), 1);
        data.nodes[0].children[0] = 0;
        assert!(data.find_point_leaf([4., 0., 0.], 0).is_err());
    }
}
