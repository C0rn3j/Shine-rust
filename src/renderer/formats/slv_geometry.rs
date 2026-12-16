//! SLV disk geometry, recovered from RendOGL LoadBspSurfaces (0x20010d30).
//! Curved patches and effect elements are retained but are not rendered here.

use super::resource::{ResourceArchive, ResourceError};
use super::lightmap::{self, LightmapError, StyleAtlases};

const ENTRY_LIMIT: usize = 32 * 1024 * 1024;

#[derive(Debug)]
pub enum GeometryError {
    Resource(ResourceError),
    Missing(&'static str),
    BadHeader,
    BadLump(&'static str),
    BadRange(&'static str),
    BadIndex,
}

impl From<ResourceError> for GeometryError {
    fn from(e: ResourceError) -> Self { Self::Resource(e) }
}

#[derive(Clone, Debug)]
pub struct Vertex {
    pub position: [f32; 3],
    pub texture_uv: [f32; 2],
    pub lightmap_uv: [f32; 2],
    pub normal: [f32; 3],
    pub color: [u8; 4],
}

/// Environment coordinate candidate from the scalar dispatch at 0x20043bc0.
/// Uses exact normalization instead of the DLL's approximate inverse square
/// root. Caller must supply the camera and normal in the same coordinate
/// space; transform and batch-input provenance are not yet runtime verified.
pub fn environment_texture_uv(position: [f32; 3], normal: [f32; 3],
    eye: [f32; 3], scale: [f32; 2]) -> Option<[f32; 2]>
{
    if position.iter().chain(normal.iter()).chain(eye.iter()).chain(scale.iter())
        .any(|v| !v.is_finite()) { return None; }
    let view = [eye[0] - position[0], eye[1] - position[1], eye[2] - position[2]];
    let length = (view[0] * view[0] + view[1] * view[1] + view[2] * view[2]).sqrt();
    if !length.is_finite() || length == 0.0 { return None; }
    let view = [view[0] / length, view[1] / length, view[2] / length];
    let dot = view[0] * normal[0] + view[1] * normal[1] + view[2] * normal[2];
    let uv = [(2.0 * dot * normal[1] - view[1] + 1.0) * 0.5 * scale[0],
        (1.0 - (2.0 * dot * normal[2] - view[2])) * 0.5 * scale[1]];
    if uv.iter().all(|v| v.is_finite()) { Some(uv) } else { None }
}

/// Continuous approximation of the observed LightingN04 modifier at
/// 0x20043ec0. The DLL uses a quantized sine table and its own global clock.
pub fn lighting_n04_turbulence(uv: [f32; 2], position: [f32; 3], time: f32) -> Option<[f32; 2]> {
    if uv.iter().chain(position.iter()).any(|v| !v.is_finite()) || !time.is_finite() { return None; }
    let phase = time as f64 * 0.1;
    let u = (position[0] as f64 + position[2] as f64) / 1024.0 + phase;
    let v = position[1] as f64 / 1024.0 + phase;
    let result = [
        uv[0] + (u * std::f64::consts::TAU).sin() as f32 * 0.45,
        uv[1] + (v * std::f64::consts::TAU).sin() as f32 * 0.45,
    ];
    result.iter().all(|v| v.is_finite()).then_some(result)
}

/// Rotate texture coordinates around `(0.5, 0.5)` matching RendOGL
/// `RotateVertexTexcoords` (`0x200440f0`).
pub fn rotate_uv(uv: [f32; 2], angle_deg_per_sec: f32, time: f32) -> [f32; 2] {
    if angle_deg_per_sec == 0.0 || !time.is_finite() {
        return uv;
    }
    let rad = (-time as f64 * angle_deg_per_sec as f64).to_radians();
    let (s, c) = (rad.sin() as f32, rad.cos() as f32);
    let du = uv[0] - 0.5;
    let dv = uv[1] - 0.5;
    [du * c - dv * s + 0.5, du * s + dv * c + 0.5]
}

#[derive(Debug)]
pub struct Surface {
    pub texture_info: i32,
    pub fog: i32,
    pub kind: i32,
    pub vertex_range: std::ops::Range<usize>,
    pub index_range: std::ops::Range<usize>,
    pub lightmap: i32,
    /// Alternate geometry and remaining fields retained for future recovery.
    pub disk_record: [u8; 136],
}

impl Surface {
    /// Range into `SLStyles` (`style_count` at +0x70, `first_style` at +0x74)
    /// matching RendOGL `LoadBspSurfaces` (`0x20010d30`).
    pub fn style_range(&self, total_styles: usize) -> std::ops::Range<usize> {
        let count = i32::from_le_bytes(self.disk_record[112..116].try_into().unwrap());
        let first = i32::from_le_bytes(self.disk_record[116..120].try_into().unwrap());
        if count <= 0 || first < 0 {
            return 0..0;
        }
        let Ok(start) = usize::try_from(first) else { return 0..0 };
        let Ok(len) = usize::try_from(count) else { return 0..0 };
        let Some(end) = start.checked_add(len) else { return 0..0 };
        if end > total_styles { 0..0 } else { start..end }
    }
}

#[derive(Debug)]
pub struct Geometry {
    pub texture_info: Vec<TextureInfo>,
    pub vertices: Vec<Vertex>,
    /// Relative indices within each surface's vertex range.
    pub indices: Vec<i32>,
    pub surfaces: Vec<Surface>,
    pub leaf_faces: Vec<usize>,
}

/// Offline map data; no renderer handles, uploads, or dynamic style updates.
#[derive(Debug)]
pub struct LitGeometry {
    pub geometry: Geometry,
    pub static_lightmaps: Option<Vec<Vec<u8>>>,
    pub style_atlases: Option<StyleAtlases>,
}

#[derive(Debug)]
pub enum LitGeometryError {
    Geometry(GeometryError),
    Lightmap(LightmapError),
}

impl LitGeometry {
    /// Settings are supplied explicitly: discovering the renderer/map
    /// overbright difference and channel order remains a separate operation.
    pub fn parse(bytes: &[u8], shift: u32, swap_red_blue: bool) -> Result<Self, LitGeometryError> {
        let geometry = Geometry::parse(bytes).map_err(LitGeometryError::Geometry)?;
        let archive = ResourceArchive::parse(bytes)
            .map_err(|error| LitGeometryError::Lightmap(LightmapError::Resource(error)))?;
        let static_lightmaps = lightmap::load_static_lightmaps(&archive, shift, swap_red_blue, ENTRY_LIMIT)
            .map_err(LitGeometryError::Lightmap)?;
        let style_atlases = lightmap::load_style_atlases(&archive, swap_red_blue, ENTRY_LIMIT)
            .map_err(LitGeometryError::Lightmap)?;
        Ok(Self { geometry, static_lightmaps, style_atlases })
    }
}

#[derive(Debug)]
pub struct TextureInfo {
    pub vectors: [[f32; 4]; 2],
    pub flags: u32,
    pub source_word_24: u32,
    pub name: Vec<u8>,
}

#[derive(Debug)]
pub struct PatchMesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// One drawable surface with indices local to its vertex array.
#[derive(Debug)]
pub struct SurfaceMesh {
    pub texture_info: usize,
    pub kind: i32,
    pub lightmap: i32,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// Approximate lightflow batch maxima with connected surfaces sharing an
/// effector name. Win32 preview has no mover identity, so separate moving
/// brushes touching at identical positions may be grouped incorrectly.
pub fn lightflow_mesh_maxima(meshes: &[SurfaceMesh], infos: &[TextureInfo],
    decays: &[Option<super::resource::VertDecay>]) -> Vec<Option<f32>>
{
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i { parent[i] = parent[parent[i]]; i = parent[i]; }
        i
    }
    let mut parent: Vec<_> = (0..meshes.len()).collect();
    let mut positions = std::collections::HashMap::new();
    for (i, mesh) in meshes.iter().enumerate() {
        if decays.get(mesh.texture_info).copied().flatten().is_none() { continue; }
        let Some(info) = infos.get(mesh.texture_info) else { continue; };
        let name = info.name.to_ascii_lowercase();
        for vertex in &mesh.vertices {
            if !vertex.position.iter().all(|v| v.is_finite()) { continue; }
            let bits = vertex.position.map(|x| if x == 0.0 { 0 } else { x.to_bits() });
            if let Some(&other) = positions.get(&(name.clone(), bits)) {
                let a = root(&mut parent, i);
                let b = root(&mut parent, other);
                parent[a] = b;
            } else {
                positions.insert((name.clone(), bits), i);
            }
        }
    }
    let mut maxima = vec![None::<f32>; meshes.len()];
    for (i, mesh) in meshes.iter().enumerate() {
        if decays.get(mesh.texture_info).copied().flatten().is_none() || infos.get(mesh.texture_info).is_none() { continue; }
        let group = root(&mut parent, i);
        for vertex in &mesh.vertices {
            let z = vertex.position[2];
            if z.is_finite() {
                maxima[group] = Some(maxima[group].map_or(z, |old| old.max(z)));
            }
        }
    }
    (0..meshes.len()).map(|i| {
        if decays.get(meshes[i].texture_info).copied().flatten().is_none() { None }
        else { maxima[root(&mut parent, i)] }
    }).collect()
}

/// UV normalization in ResolveBspSurfaceMaterials for face and patch elements.
/// Triangle-soup elements are not adjusted by the recovered block.
pub fn base_texture_uv(kind: i32, uv: [f32; 2], width: u32, height: u32) -> Option<[f32; 2]> {
    if width == 0 || height == 0 || uv.iter().any(|v| !v.is_finite()) { return None; }
    if kind == 1 || kind == 2 {
        Some([uv[0] / width as f32, uv[1] / height as f32])
    } else {
        Some(uv)
    }
}

/// Accepted script layers use identity RGB/alpha, either explicitly or via
/// the zero-initialized layer defaults. Direct-image fallback is not a script
/// and retains its previous vertex-color approximation.
pub fn preview_wall_color(vertex_color: [u8; 4], scripted_identity: bool) -> [u8; 4] {
    if scripted_identity { [255; 4] } else { vertex_color }
}

/// Only move a material out of the static preview list when its animated
/// frames and drawable base material are both available.
pub fn use_animated_wall_pass(has_material: bool, has_frames: bool) -> bool {
    has_material && has_frames
}

fn word(b: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(b[offset..offset + 4].try_into().unwrap())
}
fn range(first: i32, count: i32, max: usize, name: &'static str)
    -> Result<std::ops::Range<usize>, GeometryError>
{
    let start = usize::try_from(first).map_err(|_| GeometryError::BadRange(name))?;
    let len = usize::try_from(count).map_err(|_| GeometryError::BadRange(name))?;
    let end = start.checked_add(len).filter(|&v| v <= max).ok_or(GeometryError::BadRange(name))?;
    Ok(start..end)
}

impl Geometry {
    /// Convert one planar, triangle-soup, or quadratic patch surface for a
    /// renderer. Other SLV surface kinds are returned as `None`, not silently
    /// interpreted as triangles.
    pub fn surface_mesh(&self, surface_index: usize, patch_steps: usize)
        -> Result<Option<SurfaceMesh>, GeometryError>
    {
        let surface = self.surfaces.get(surface_index).ok_or(GeometryError::BadRange("surface"))?;
        if !(1..=3).contains(&surface.kind) { return Ok(None); }
        let texture_info = usize::try_from(surface.texture_info).map_err(|_| GeometryError::BadIndex)?;
        if texture_info >= self.texture_info.len() { return Err(GeometryError::BadIndex); }
        let (vertices, indices) = if surface.kind == 2 {
            let mesh = self.tessellate_patch(surface_index, patch_steps)?;
            (mesh.vertices, mesh.indices)
        } else {
            let vertices = self.vertices.get(surface.vertex_range.clone())
                .ok_or(GeometryError::BadRange("vertices"))?.to_vec();
            let source_indices = self.indices.get(surface.index_range.clone())
                .ok_or(GeometryError::BadRange("indices"))?;
            if source_indices.len() % 3 != 0 { return Err(GeometryError::BadLump("triangle indices")); }
            let mut indices = Vec::with_capacity(source_indices.len());
            for &index in source_indices {
                let index = u32::try_from(index).map_err(|_| GeometryError::BadIndex)?;
                if index as usize >= vertices.len() { return Err(GeometryError::BadIndex); }
                indices.push(index);
            }
            (vertices, indices)
        };
        Ok(Some(SurfaceMesh { texture_info, kind: surface.kind, lightmap: surface.lightmap, vertices, indices }))
    }

    /// Uniform quadratic Bézier approximation. The original renderer uses
    /// adaptive subdivision, so this is not a pixel-identical implementation.
    pub fn tessellate_patch(&self, surface_index: usize, steps: usize) -> Result<PatchMesh, GeometryError> {
        let surface = self.surfaces.get(surface_index).ok_or(GeometryError::BadRange("surface"))?;
        if surface.kind != 2 || !(1..=16).contains(&steps) { return Err(GeometryError::BadLump("patch")); }
        let width = word(&surface.disk_record, 128) as usize;
        let height = word(&surface.disk_record, 132) as usize;
        if width < 3 || height < 3 || width > 65 || height > 65 || width % 2 == 0 || height % 2 == 0
            || width.checked_mul(height) != Some(surface.vertex_range.len()) {
            return Err(GeometryError::BadLump("patch dimensions"));
        }
        let columns = ((width - 1) / 2) * steps + 1;
        let rows = ((height - 1) / 2) * steps + 1;
        let count = columns.checked_mul(rows).filter(|&n| n <= 300_000)
            .ok_or(GeometryError::BadRange("patch output"))?;
        let control = self.vertices.get(surface.vertex_range.clone()).ok_or(GeometryError::BadRange("patch vertices"))?;
        let mut vertices = Vec::with_capacity(count);
        for y in 0..rows {
            let sy = (y / steps).min((height - 3) / 2);
            let v = (y - sy * steps) as f32 / steps as f32;
            let wy = [(1.0-v)*(1.0-v), 2.0*v*(1.0-v), v*v];
            for x in 0..columns {
                let sx = (x / steps).min((width - 3) / 2);
                let u = (x - sx * steps) as f32 / steps as f32;
                let wx = [(1.0-u)*(1.0-u), 2.0*u*(1.0-u), u*u];
                let mut out = Vertex { position: [0.;3], texture_uv: [0.;2], lightmap_uv: [0.;2],
                    normal: [0.;3], color: [0;4] };
                let mut color = [0.0f32; 4];
                for iy in 0..3 {
                    for ix in 0..3 {
                        let source = &control[(sy * 2 + iy) * width + sx * 2 + ix];
                        let weight = wy[iy] * wx[ix];
                        for k in 0..3 {
                            out.position[k] += source.position[k] * weight;
                            out.normal[k] += source.normal[k] * weight;
                        }
                        for k in 0..2 {
                            out.texture_uv[k] += source.texture_uv[k] * weight;
                            out.lightmap_uv[k] += source.lightmap_uv[k] * weight;
                        }
                        for k in 0..4 { color[k] += source.color[k] as f32 * weight; }
                    }
                }
                for k in 0..4 { out.color[k] = color[k].round().clamp(0.0, 255.0) as u8; }
                let length = out.normal.iter().map(|n| n*n).sum::<f32>().sqrt();
                if length > 0.0 { for n in &mut out.normal { *n /= length; } }
                vertices.push(out);
            }
        }
        let mut indices = Vec::with_capacity((rows - 1) * (columns - 1) * 6);
        for y in 0..rows-1 {
            for x in 0..columns-1 {
                let a = (y * columns + x) as u32;
                let b = a + columns as u32;
                indices.extend_from_slice(&[a, b, a+1, a+1, b, b+1]);
            }
        }
        Ok(PatchMesh { vertices, indices })
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, GeometryError> {
        let archive = ResourceArchive::parse(bytes)?;
        let read = |name: &'static str| -> Result<Vec<u8>, GeometryError> {
            archive.read(name.as_bytes(), ENTRY_LIMIT)?.ok_or(GeometryError::Missing(name))
        };
        let header = read("SHeader")?;
        if header.len() != 8 || word(&header, 0) != 0x5053_4253 || !matches!(word(&header, 4), 50 | 51) {
            return Err(GeometryError::BadHeader);
        }
        let raw = read("STexInfo")?;
        let stride = if word(&header, 4) == 50 { 76 } else { 104 };
        if raw.len() % stride != 0 { return Err(GeometryError::BadLump("STexInfo")); }
        let mut texture_info = Vec::with_capacity(raw.len() / stride);
        for r in raw.chunks_exact(stride) {
            let mut vectors = [[0.0; 4]; 2];
            for (i, value) in vectors.iter_mut().flatten().enumerate() {
                *value = f32::from_bits(word(r, i * 4));
                if !value.is_finite() { return Err(GeometryError::BadLump("STexInfo")); }
            }
            let name = &r[40..];
            let end = name.iter().position(|&b| b == 0).ok_or(GeometryError::BadLump("STexInfo name"))?;
            texture_info.push(TextureInfo { vectors, flags: word(r, 32),
                source_word_24: word(r, 36), name: name[..end].to_vec() });
        }
        let raw = read("SVertexes")?;
        if raw.len() % 44 != 0 { return Err(GeometryError::BadLump("SVertexes")); }
        let mut vertices = Vec::with_capacity(raw.len() / 44);
        for r in raw.chunks_exact(44) {
            let f = |o| f32::from_bits(word(r, o));
            let vertex = Vertex {
                position: [f(0), f(4), f(8)], texture_uv: [f(12), f(16)],
                lightmap_uv: [f(20), f(24)], normal: [f(28), f(32), f(36)],
                color: r[40..44].try_into().unwrap(),
            };
            if vertex.position.iter().chain(vertex.texture_uv.iter()).chain(vertex.lightmap_uv.iter())
                .chain(vertex.normal.iter()).any(|x| !x.is_finite()) {
                return Err(GeometryError::BadLump("SVertexes"));
            }
            vertices.push(vertex);
        }
        let raw = read("SIndexes")?;
        if raw.len() % 4 != 0 { return Err(GeometryError::BadLump("SIndexes")); }
        let indices: Vec<i32> = raw.chunks_exact(4).map(|r| word(r, 0) as i32).collect();
        let raw = read("SSurfaces")?;
        if raw.len() % 136 != 0 { return Err(GeometryError::BadLump("SSurfaces")); }
        let mut surfaces = Vec::with_capacity(raw.len() / 136);
        for r in raw.chunks_exact(136) {
            let w = |offset| word(r, offset) as i32;
            let kind = w(8);
            if w(0) < 0 || w(0) as usize >= texture_info.len() {
                return Err(GeometryError::BadRange("texture info"));
            }
            // Effect records may repurpose geometry fields; do not infer them.
            let (vertex_range, index_range) = if (1..=3).contains(&kind) {
                (range(w(12), w(16), vertices.len(), "vertices")?,
                 range(w(20), w(24), indices.len(), "indices")?)
            } else { (0..0, 0..0) };
            if kind == 1 || kind == 3 {
                for &i in &indices[index_range.clone()] {
                    if i < 0 || i as usize >= vertex_range.len() { return Err(GeometryError::BadIndex); }
                }
            }
            surfaces.push(Surface {
                texture_info: w(0), fog: w(4), kind, vertex_range, index_range,
                lightmap: w(44), disk_record: r.try_into().unwrap(),
            });
        }
        let raw = read("SLeafFaces")?;
        if raw.len() % 4 != 0 { return Err(GeometryError::BadLump("SLeafFaces")); }
        let mut leaf_faces = Vec::with_capacity(raw.len() / 4);
        for r in raw.chunks_exact(4) {
            let idx = word(r, 0) as usize;
            if idx >= surfaces.len() { return Err(GeometryError::BadIndex); }
            leaf_faces.push(idx);
        }
        Ok(Self { texture_info, vertices, indices, surfaces, leaf_faces })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn environment_uv_reflects_view_and_applies_scale() {
        assert_eq!(environment_texture_uv([0.; 3], [0., 1., 0.], [0., 1., 0.], [0.5, 0.7]),
            Some([0.5, 0.35]));
        assert_eq!(environment_texture_uv([0.; 3], [0., 0., 1.], [0., 0., 1.], [1., 1.]),
            Some([0.5, 0.0]));
        assert_eq!(environment_texture_uv([0.; 3], [0., 1., 0.], [0.; 3], [1., 1.]), None);
        assert_eq!(environment_texture_uv([0.; 3], [f32::NAN, 1., 0.], [0., 1., 0.], [1., 1.]), None);
    }

    #[test]
    fn base_uvs_scale_only_faces_and_patches() {
        assert_eq!(base_texture_uv(1, [64.0, 96.0], 128, 64), Some([0.5, 1.5]));
        assert_eq!(base_texture_uv(2, [64.0, 96.0], 128, 64), Some([0.5, 1.5]));
        assert_eq!(base_texture_uv(3, [64.0, 96.0], 128, 64), Some([64.0, 96.0]));
        assert_eq!(base_texture_uv(1, [1.0, 2.0], 0, 64), None);
        assert_eq!(base_texture_uv(1, [f32::NAN, 2.0], 1, 1), None);
    }

    #[test]
    fn validates_ranges() {
        assert!(range(-1, 1, 10, "x").is_err());
        assert!(range(9, 2, 10, "x").is_err());
        assert_eq!(range(3, 4, 10, "x").unwrap(), 3..7);
    }

    #[test]
    fn quadratic_patch_interpolates_center_and_corners() {
        let vertices = (0..9).map(|i| Vertex {
            position: [(i % 3) as f32, (i / 3) as f32, if i == 4 { 4.0 } else { 0.0 }],
            texture_uv: [0.; 2], lightmap_uv: [0.; 2], normal: [0., 0., 1.],
            color: if i == 4 { [0, 0, 0, 0] } else { [255; 4] },
        }).collect();
        let mut disk = [0; 136];
        disk[128..132].copy_from_slice(&3u32.to_le_bytes());
        disk[132..136].copy_from_slice(&3u32.to_le_bytes());
        let geometry = Geometry { texture_info: vec![], vertices, indices: vec![],
            surfaces: vec![Surface { texture_info: 0, fog: 0, kind: 2, vertex_range: 0..9,
                index_range: 0..0, lightmap: 0, disk_record: disk }], leaf_faces: vec![] };
        let mesh = geometry.tessellate_patch(0, 2).unwrap();
        assert_eq!(mesh.vertices.len(), 9);
        assert_eq!(mesh.indices.len(), 24);
        assert_eq!(mesh.vertices[0].position, [0., 0., 0.]);
        assert_eq!(mesh.vertices[4].position, [1., 1., 1.]);
        assert_eq!(mesh.vertices[4].color, [191; 4]);
        assert_eq!(mesh.vertices[8].position, [2., 2., 0.]);
    }

    #[test]
    fn parses_shipped_maps() {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
        if !directory.is_dir() { return; }
        let mut count = 0;
        for item in std::fs::read_dir(directory).unwrap() {
            let path = item.unwrap().path();
            if !path.extension().is_some_and(|s| s.eq_ignore_ascii_case("slv")) { continue; }
            let map = LitGeometry::parse(&std::fs::read(&path).unwrap(), 0, false)
                .unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
            let geometry = map.geometry;
            for (i, surface) in geometry.surfaces.iter().enumerate() {
                if (1..=3).contains(&surface.kind) {
                    geometry.surface_mesh(i, 2)
                        .unwrap_or_else(|e| panic!("{} surface {i}: {e:?}", path.display()));
                }
            }
            count += 1;
        }
        assert!(count > 0);
    }

    #[test]
    fn scripted_identity_color_does_not_tint_or_weaken_mask() {
        assert_eq!(preview_wall_color([17, 40, 80, 3], true), [255; 4]);
        assert_eq!(preview_wall_color([17, 40, 80, 3], false), [17, 40, 80, 3]);
    }

    #[test]
    fn lightflow_maxima_follow_connected_matching_effectors() {
        let info = |name: &[u8]| TextureInfo { vectors: [[0.0; 4]; 2], flags: 0, source_word_24: 0, name: name.to_vec() };
        let mesh = |texture_info, zs: &[f32]| SurfaceMesh {
            texture_info, kind: 1, lightmap: -1,
            vertices: zs.iter().map(|&z| Vertex { position: [0.0, 0.0, z], texture_uv: [0.0; 2],
                lightmap_uv: [0.0; 2], normal: [0.0; 3], color: [255; 4] }).collect(),
            indices: vec![],
        };
        let meshes = vec![mesh(0, &[0.0, 5.0]), mesh(1, &[5.0, 10.0]), mesh(0, &[20.0]),
            mesh(2, &[5.0, 30.0]), mesh(3, &[5.0, 40.0])];
        let infos = vec![info(b"Flow"), info(b"FLOW"), info(b"Other"), info(b"Flow")];
        let decay = Some(super::super::resource::VertDecay { top: 200, bottom: 0, height: 10 });
        assert_eq!(lightflow_mesh_maxima(&meshes, &infos, &[decay, decay, decay, None]),
            vec![Some(10.0), Some(10.0), Some(20.0), Some(30.0), None]);
    }

    #[test]
    fn enter_lightflow_meshes_have_connected_fade_maxima_when_available() {
        let Some(data) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let data = std::path::Path::new(&data);
        let geometry = Geometry::parse(&std::fs::read(data.join("Maps/enter.SLV")).unwrap()).unwrap();
        let scripts = super::super::effector::EffectorScriptIndex::scan_directory(data).unwrap();
        let decays: Vec<_> = geometry.texture_info.iter().map(|info| {
            std::str::from_utf8(&info.name).ok().and_then(|name| scripts.get(name))
                .and_then(super::super::resource::lightflow_wall_preview).map(|(_, decay)| decay)
        }).collect();
        let meshes: Vec<_> = (0..geometry.surfaces.len()).filter_map(|i| geometry.surface_mesh(i, 2).unwrap()).collect();
        let maxima = lightflow_mesh_maxima(&meshes, &geometry.texture_info, &decays);
        let faded = meshes.iter().zip(maxima).filter(|(mesh, max)| {
            let Some(decay) = decays.get(mesh.texture_info).copied().flatten() else { return false; };
            let Some(max) = *max else { return false; };
            mesh.vertices.iter().any(|v| super::super::resource::vert_decay_alpha(decay, max, v.position[2]) == Some(decay.bottom))
        }).count();
        assert!(faded > 0);
    }

    #[test]
    fn animated_wall_pass_requires_material_and_frames() {
        assert!(use_animated_wall_pass(true, true));
        assert!(!use_animated_wall_pass(false, true));
        assert!(!use_animated_wall_pass(true, false));
        assert!(!use_animated_wall_pass(false, false));
    }

    #[test]
    fn lighting_n04_turbulence_uses_position_and_time() {
        let close = |a: f32, b: f32| assert!((a - b).abs() < 0.00001, "{a} != {b}");
        let uv = [0.2, 0.3];
        assert_eq!(lighting_n04_turbulence(uv, [0.; 3], 0.0), Some(uv));
        let position = lighting_n04_turbulence(uv, [128., 256., 128.], 0.0).unwrap();
        close(position[0], 0.65);
        close(position[1], 0.75);
        let timed = lighting_n04_turbulence(uv, [0.; 3], 2.5).unwrap();
        close(timed[0], 0.65);
        close(timed[1], 0.75);
        assert!(lighting_n04_turbulence(uv, [0.; 3], f32::NAN).is_none());
        assert!(lighting_n04_turbulence(uv, [f32::INFINITY, 0., 0.], 0.0).is_none());
    }

    #[test]
    fn shipped_wall_material_coverage_when_available() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data");
        let path = data.join("Maps/enter.SLV");
        if !path.is_file() { return; }
        let geometry = Geometry::parse(&std::fs::read(path).unwrap()).unwrap();
        let scripts = super::super::effector::EffectorScriptIndex::scan_directory(&data).unwrap();
        let mut direct = 0;
        let mut simple = 0;
        let mut complex = 0;
        let mut unsupported = std::collections::BTreeMap::new();
        let mut flare_fallback = 0;
        let mut invisible = 0;
        let mut frozen_sequence = 0;
        for info in &geometry.texture_info {
            let script = std::str::from_utf8(&info.name).ok().and_then(|n| scripts.get(n));
            if let Some(script) = script {
                if info.flags & 4 == 0 && super::super::resource::invisible_clip_wall_script(script) { invisible += 1; }
                else if super::super::resource::wall_script_texture(script).is_some()
                    || super::super::resource::environment_wall_script(script).is_some()
                    || super::super::resource::cutout_wall_script(script).is_some()
                    || super::super::resource::translucent_glass_wall_script(script).is_some() { simple += 1; }
                else if super::super::resource::flare_wall_script_base(script).is_some() { flare_fallback += 1; }
                else if super::super::resource::first_frame_wall_sequence(script).is_some()
                    || super::super::resource::first_frame_environment_wall_sequence(script).is_some()
                    || super::super::resource::additive_wall_sequence(script).is_some() { frozen_sequence += 1; }
                else {
                    complex += 1;
                    *unsupported.entry(String::from_utf8_lossy(&info.name).into_owned()).or_insert(0usize) += 1;
                }
            } else if super::super::resource::direct_wall_texture_name(&info.name, info.flags, false).is_some() {
                direct += 1;
            }
        }
        eprintln!("enter material records: {direct} direct, {simple} supported scripts, {invisible} invisible clips, {flare_fallback} flare-omitted fallbacks, {frozen_sequence} sequence scripts, {complex} unsupported scripts");
        if std::env::var_os("SHINE_TRACE_UNSUPPORTED_WALLS").is_some() {
            for (name, count) in &unsupported {
                eprintln!("{count} {name}: {:?}", scripts.get(name));
            }
        }
        assert!(direct > 0 && simple > 0);
    }
}
