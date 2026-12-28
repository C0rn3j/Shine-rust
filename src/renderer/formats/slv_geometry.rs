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

/// RendOGL ComputeEnvironmentMapTexcoords (20043bc0) followed by
/// ScaleVertexTexcoords (20043f90). The eye is in object space.
pub fn environment_texture_uv(position: [f32; 3], normal: [f32; 3],
    eye: [f32; 3], scale: [f32; 2]) -> Option<[f32; 2]>
{
    if position.iter().chain(normal.iter()).chain(eye.iter()).chain(scale.iter())
        .any(|v| !v.is_finite()) { return None; }
    // RendOGL 20043bc0 keeps X and the Newton result in x87 registers.
    // Y and Z are stored as floats before and after normalization.
    let x = f64::from(eye[0]) - f64::from(position[0]);
    let y = f64::from(eye[1] - position[1]);
    let z = f64::from(eye[2]) - f64::from(position[2]);
    let squared = (z * f64::from(z as f32) + y * y + x * x) as f32;
    if !squared.is_finite() { return None; }
    // The original uses this seed and exactly one Newton step. The difference
    // from sqrt is visible when detail textures reuse the scaled reflection.
    let seed = f64::from(f32::from_bits(0x5f37_59df - (squared.to_bits() >> 1)));
    let inv = (1.5 - f64::from(squared) * 0.5 * seed * seed) * seed;
    let inv = if inv == 0.0 { 1.0 } else { inv };
    let x = x * inv;
    let y = f64::from((y * inv) as f32);
    let z = f64::from((f64::from(z as f32) * inv) as f32);
    let [nx, ny, nz] = normal.map(f64::from);
    let dot = z * nz + y * ny + x * nx;
    let uv = [
        ((2.0 * dot * ny - y + 1.0) * 0.5) as f32 * scale[0],
        (0.5 - (2.0 * dot * nz - z) * 0.5) as f32 * scale[1],
    ];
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

#[derive(Debug, PartialEq)]
pub struct CompiledFlare {
    pub origin: [f32; 3],
    pub color: [f32; 3],
    pub normal: [f32; 3],
    pub style: i32,
}

impl Surface {
    pub fn uv_normalized(&self) -> bool { word(&self.disk_record, 120) != 0 }

    /// Face +0x80 links a kind-4 world effect. RendOGL 2002bab7 reads
    /// the compiled offset and color directly, including on split faces.
    pub fn flare_index(&self, surfaces: &[Surface]) -> Option<usize> {
        if self.kind != 1 { return None; }
        let index = word(&self.disk_record, 128) as usize;
        let effect = surfaces.get(index)?;
        if index == 0 || effect.kind != 4 || effect.texture_info != self.texture_info {
            return None;
        }
        Some(index)
    }

    pub fn compiled_flare(&self) -> Option<CompiledFlare> {
        if self.kind != 4 { return None; }
        let vec3 = |offset| std::array::from_fn(|i| f32::from_bits(word(&self.disk_record, offset + i * 4)));
        let flare = CompiledFlare {
            origin: vec3(64),
            color: vec3(76),
            normal: vec3(100),
            style: word(&self.disk_record, 132) as i32,
        };
        flare.origin.iter().chain(&flare.color).chain(&flare.normal)
            .all(|v| v.is_finite()).then_some(flare)
    }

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
    pub light_value: i32,
    /// v50 only. The compiler stores -1 for no successor.
    pub next_texture_info: Option<i32>,
    pub name: Vec<u8>,
}

#[derive(Debug)]
pub struct PatchMesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub grid_width: usize,
    pub grid_height: usize,
    pub row_lod_errors: Vec<f32>,
    pub col_lod_errors: Vec<f32>,
}

/// One drawable surface with indices local to its vertex array.
#[derive(Debug)]
pub struct SurfaceMesh {
    pub texture_info: usize,
    pub kind: i32,
    pub uv_normalized: bool,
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
pub fn base_texture_uv(kind: i32, normalized: bool, uv: [f32; 2], width: u32, height: u32) -> Option<[f32; 2]> {
    if width == 0 || height == 0 || uv.iter().any(|v| !v.is_finite()) { return None; }
    if !normalized && matches!(kind, 1 | 2) {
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

fn parse_texture_info(r: &[u8]) -> Result<TextureInfo, GeometryError> {
    let (name, next_texture_info) = match r.len() {
        76 => (&r[40..72], Some(word(r, 72) as i32)),
        104 => (&r[40..], None),
        _ => return Err(GeometryError::BadLump("STexInfo")),
    };
    let end = name.iter().position(|&b| b == 0).ok_or(GeometryError::BadLump("STexInfo name"))?;
    let mut vectors = [[0.0; 4]; 2];
    for (i, value) in vectors.iter_mut().flatten().enumerate() {
        *value = f32::from_bits(word(r, i * 4));
        if !value.is_finite() { return Err(GeometryError::BadLump("STexInfo")); }
    }
    Ok(TextureInfo { vectors, flags: word(r, 32), light_value: word(r, 36) as i32,
        name: name[..end].to_vec(), next_texture_info })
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
    /// LoadBspSurfaces (20010d30): the second planar mesh contains the
    /// TessSize grid. Its vertices carry interpolated UVs but no normals.
    pub(crate) fn use_deform_grid(&self, face: &Surface, mesh: &mut SurfaceMesh) -> Result<(), GeometryError> {
        let word = |i: usize| i32::from_le_bytes(face.disk_record[i*4..i*4+4].try_into().unwrap());
        if face.kind != 1 || word(8) <= 0 || word(10) <= 0 { return Ok(()); }
        let vr = range(word(7), word(8), self.vertices.len(), "grid vertices")?;
        let ir = range(word(9), word(10), self.indices.len(), "grid indices")?;
        if ir.len() % 3 != 0 || self.indices[ir.clone()].iter().any(|&i| i as usize >= vr.len()) {
            return Err(GeometryError::BadIndex);
        }
        let normal = std::array::from_fn(|i| f32::from_bits(word(25+i) as u32));
        mesh.vertices = self.vertices[vr].to_vec();
        for v in &mut mesh.vertices { v.normal = normal; }
        mesh.indices = self.indices[ir].iter().map(|&i| i as u32).collect();
        Ok(())
    }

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
        Ok(Some(SurfaceMesh { texture_info, kind: surface.kind, uv_normalized: surface.uv_normalized(),
            lightmap: surface.lightmap, vertices, indices }))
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
        Ok(PatchMesh {
            vertices,
            indices,
            grid_width: columns,
            grid_height: rows,
            row_lod_errors: vec![0.0; columns],
            col_lod_errors: vec![0.0; rows],
        })
    }

    /// Map `world_detail` (`3` = Ultra, `0` = High, `1` = Medium, `2` = Low) to `r_CurveLodBias`.
    /// Note: OG `VideoSettingsApplyGraphicsQualityPreset` (`0x10031eb0`) mistakenly inverted the
    /// `200`/`300`/`350` values against `RenderCurvePatchElement` (`0x2002b380`), which keeps
    /// vertices when `lod_error <= r_CurveLodBias / depth` (higher bias = MORE detail at distance).
    /// Keep them monotonically increasing with detail here so Ultra/High stay more detailed than Low.
    pub fn world_detail_curve_lod_bias(world_detail: u8) -> f32 {
        match world_detail {
            3 => 500.0,
            0 => 350.0,
            1 => 300.0,
            _ => 200.0,
        }
    }

    /// Filter curve patch triangle indices at render time matching OG `RenderCurvePatchElement`
    /// (`0x2002b380`): keeps endpoints and interior indices with `lod_error <= lod_bias / depth.max(1.0)`.
    /// Returns `None` when all columns and rows pass (caller can draw the full prebuilt index buffer).
    pub fn filter_patch_lod_indices(
        grid_width: usize,
        grid_height: usize,
        row_lod_errors: &[f32],
        col_lod_errors: &[f32],
        lod_bias: f32,
        depth: f32,
    ) -> Option<Vec<u32>> {
        if grid_width < 2 || grid_height < 2
            || row_lod_errors.len() != grid_width
            || col_lod_errors.len() != grid_height
        {
            return None;
        }
        let threshold = lod_bias / depth.max(1.0);
        let needs_filter = row_lod_errors[1..grid_width - 1].iter().any(|&e| e > threshold)
            || col_lod_errors[1..grid_height - 1].iter().any(|&e| e > threshold);
        if !needs_filter {
            return None;
        }
        let mut cols = Vec::with_capacity(grid_width);
        cols.push(0usize);
        for (i, &err) in row_lod_errors.iter().enumerate().take(grid_width - 1).skip(1) {
            if err <= threshold {
                cols.push(i);
            }
        }
        cols.push(grid_width - 1);

        let mut rows = Vec::with_capacity(grid_height);
        rows.push(0usize);
        for (j, &err) in col_lod_errors.iter().enumerate().take(grid_height - 1).skip(1) {
            if err <= threshold {
                rows.push(j);
            }
        }
        rows.push(grid_height - 1);

        let mut indices = Vec::with_capacity((rows.len() - 1) * (cols.len() - 1) * 6);
        for r in 0..rows.len() - 1 {
            let y0 = rows[r] * grid_width;
            let y1 = rows[r + 1] * grid_width;
            for c in 0..cols.len() - 1 {
                let x0 = cols[c];
                let x1 = cols[c + 1];
                let a = (y0 + x0) as u32;
                let b = (y1 + x0) as u32;
                let c_idx = (y0 + x1) as u32;
                let d = (y1 + x1) as u32;
                indices.extend_from_slice(&[a, b, c_idx, c_idx, b, d]);
            }
        }
        Some(indices)
    }

    /// Map `world_detail` (`0` = High, `1` = Medium, `2` = Low) to OG `r_CurveSubdivisions`.
    pub fn world_detail_curve_subdivisions(world_detail: u8) -> f32 {
        match world_detail {
            3 => 1.0,
            0 => 2.0,
            1 => 4.0,
            _ => 6.0,
        }
    }

    /// Adaptive quadratic Bezier patch tessellation matching OG `SubdivideCurvePatchToRenderElement`
    /// (`0x2004d330`), using `error_threshold` (`r_CurveSubdivisions`: High=2.0, Medium=4.0, Low=6.0).
    pub fn tessellate_patch_adaptive(&self, surface_index: usize, error_threshold: f32)
        -> Result<PatchMesh, GeometryError>
    {
        let surface = self.surfaces.get(surface_index).ok_or(GeometryError::BadRange("surface"))?;
        if surface.kind != 2 { return Err(GeometryError::BadLump("patch")); }
        let width = word(&surface.disk_record, 128) as usize;
        let height = word(&surface.disk_record, 132) as usize;
        let control = self.vertices.get(surface.vertex_range.clone())
            .ok_or(GeometryError::BadRange("patch vertices"))?;
        Self::tessellate_patch_grid_adaptive(width, height, control, error_threshold)
    }

    /// Adaptive quadratic Bezier patch tessellation from a raw control grid.
    pub fn tessellate_patch_grid_adaptive(
        width: usize,
        height: usize,
        control: &[Vertex],
        error_threshold: f32,
    ) -> Result<PatchMesh, GeometryError> {
        if width < 3 || height < 3 || width > 65 || height > 65 || width % 2 == 0 || height % 2 == 0
            || width.checked_mul(height) != Some(control.len())
        {
            return Err(GeometryError::BadLump("patch dimensions"));
        }
        fn avg_vertex(a: &Vertex, b: &Vertex) -> Vertex {
            Vertex {
                position: std::array::from_fn(|k| (a.position[k] + b.position[k]) * 0.5),
                texture_uv: std::array::from_fn(|k| (a.texture_uv[k] + b.texture_uv[k]) * 0.5),
                lightmap_uv: std::array::from_fn(|k| (a.lightmap_uv[k] + b.lightmap_uv[k]) * 0.5),
                normal: std::array::from_fn(|k| (a.normal[k] + b.normal[k]) * 0.5),
                color: std::array::from_fn(|k| ((u16::from(a.color[k]) + u16::from(b.color[k])) / 2) as u8),
            }
        }
        fn chord_error(p0: [f32; 3], p1: [f32; 3], p2: [f32; 3]) -> f32 {
            let mid: [f32; 3] = std::array::from_fn(|k| (p0[k] + 2.0 * p1[k] + p2[k]) * 0.25);
            let chord = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let len = (chord[0] * chord[0] + chord[1] * chord[1] + chord[2] * chord[2]).sqrt();
            let dir = if len != 0.0 { [chord[0] / len, chord[1] / len, chord[2] / len] } else { [0.0; 3] };
            let delta = [mid[0] - p0[0], mid[1] - p0[1], mid[2] - p0[2]];
            let proj = delta[0] * dir[0] + delta[1] * dir[1] + delta[2] * dir[2];
            let perp = [delta[0] - dir[0] * proj, delta[1] - dir[1] * proj, delta[2] - dir[2] * proj];
            (perp[0] * perp[0] + perp[1] * perp[1] + perp[2] * perp[2]).sqrt()
        }

        let mut grid: Vec<Vec<Vertex>> = (0..height)
            .map(|y| control[y * width..(y + 1) * width].to_vec())
            .collect();
        let mut row_lod_errors = vec![0.0f32; width];
        let mut col_lod_errors = vec![0.0f32; height];

        // Pass 1: subdivide along columns (X)
        let mut x = 2usize;
        while x < grid[0].len() {
            let max_err = grid.iter().fold(0.0f32, |acc, row| {
                acc.max(chord_error(row[x - 2].position, row[x - 1].position, row[x].position))
            });
            if max_err >= 0.1 && grid[0].len() + 2 <= 65 && max_err > error_threshold {
                let lod_val = 1.0 / max_err;
                for row in &mut grid {
                    let left = avg_vertex(&row[x - 2], &row[x - 1]);
                    let right = avg_vertex(&row[x - 1], &row[x]);
                    let mid = avg_vertex(&left, &right);
                    row[x - 1] = left;
                    row.splice(x..x, [mid, right]);
                }
                // The new center belongs to the parent span. Both child
                // spans get their own reciprocal chord errors below.
                row_lod_errors.splice(x..x, [lod_val, 0.0]);
            } else {
                row_lod_errors[x - 1] = if max_err < 0.1 { 999.0 } else { max_err.recip() };
                x += 2;
            }
        }

        // Pass 2: subdivide along rows (Y)
        let mut y = 2usize;
        let cur_w = grid[0].len();
        while y < grid.len() {
            let max_err = (0..cur_w).fold(0.0f32, |acc, col| {
                acc.max(chord_error(grid[y - 2][col].position, grid[y - 1][col].position, grid[y][col].position))
            });
            if max_err >= 0.1 && grid.len() + 2 <= 65 && max_err > error_threshold {
                let lod_val = 1.0 / max_err;
                let mut row_left = Vec::with_capacity(cur_w);
                let mut row_mid = Vec::with_capacity(cur_w);
                let mut row_right = Vec::with_capacity(cur_w);
                for col in 0..cur_w {
                    let left = avg_vertex(&grid[y - 2][col], &grid[y - 1][col]);
                    let right = avg_vertex(&grid[y - 1][col], &grid[y][col]);
                    let mid = avg_vertex(&left, &right);
                    row_left.push(left);
                    row_mid.push(mid);
                    row_right.push(right);
                }
                grid[y - 1] = row_left;
                grid.splice(y..y, [row_mid, row_right]);
                col_lod_errors.splice(y..y, [lod_val, 0.0]);
            } else {
                col_lod_errors[y - 1] = if max_err < 0.1 { 999.0 } else { max_err.recip() };
                y += 2;
            }
        }

        // Evaluate odd midpoint vertices onto the quadratic curve.
        let cur_h = grid.len();
        for col in 0..cur_w {
            let mut row = 1usize;
            while row + 1 < cur_h {
                let left = avg_vertex(&grid[row - 1][col], &grid[row][col]);
                let right = avg_vertex(&grid[row][col], &grid[row + 1][col]);
                grid[row][col] = avg_vertex(&left, &right);
                row += 2;
            }
        }
        for row in &mut grid {
            let mut col = 1usize;
            while col + 1 < cur_w {
                let left = avg_vertex(&row[col - 1], &row[col]);
                let right = avg_vertex(&row[col], &row[col + 1]);
                row[col] = avg_vertex(&left, &right);
                col += 2;
            }
        }

        let mut vertices = Vec::with_capacity(cur_w * cur_h);
        for mut row in grid {
            for v in &mut row {
                let len = (v.normal[0] * v.normal[0] + v.normal[1] * v.normal[1] + v.normal[2] * v.normal[2]).sqrt();
                if len > 0.0 {
                    v.normal[0] /= len;
                    v.normal[1] /= len;
                    v.normal[2] /= len;
                }
            }
            vertices.extend(row);
        }
        let mut indices = Vec::with_capacity((cur_h - 1) * (cur_w - 1) * 6);
        for ry in 0..cur_h - 1 {
            for rx in 0..cur_w - 1 {
                let a = (ry * cur_w + rx) as u32;
                let b = a + cur_w as u32;
                indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
            }
        }
        Ok(PatchMesh {
            vertices,
            indices,
            grid_width: cur_w,
            grid_height: cur_h,
            row_lod_errors,
            col_lod_errors,
        })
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
        let texture_info = raw.chunks_exact(stride).map(parse_texture_info).collect::<Result<Vec<_>, _>>()?;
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
            Some([0.4995768, 0.35]));
        assert_eq!(environment_texture_uv([0.; 3], [0., 0., 1.], [0., 0., 1.], [1., 1.]),
            Some([0.5, 0.00084641576]));
        assert_eq!(environment_texture_uv([0.; 3], [0., 1., 0.], [0.; 3], [1., 1.]), Some([0.5; 2]));
        assert_eq!(environment_texture_uv([0.; 3], [f32::NAN, 1., 0.], [0., 1., 0.], [1., 1.]), None);
    }

    #[test]
    fn texture_name_ends_before_v50_link_only() {
        let mut r = [0; 104];
        r[40..73].fill(b'x');
        let v51 = parse_texture_info(&r).unwrap();
        assert_eq!(v51.name.len(), 33);
        assert_eq!(v51.next_texture_info, None);
        r[72..76].copy_from_slice(&7i32.to_le_bytes());
        assert!(parse_texture_info(&r[..76]).is_err());
        r[71] = 0;
        assert_eq!(parse_texture_info(&r[..76]).unwrap().next_texture_info, Some(7));
    }

    #[test]
    fn base_uvs_scale_only_faces_and_patches() {
        for kind in [1, 2] {
            assert_eq!(base_texture_uv(kind, false, [64., 96.], 128, 64), Some([0.5, 1.5]));
            assert_eq!(base_texture_uv(kind, true, [0.5, 1.5], 128, 64), Some([0.5, 1.5]));
        }
        assert_eq!(base_texture_uv(3, false, [64., 96.], 128, 64), Some([64., 96.]));
        assert_eq!(base_texture_uv(1, false, [1., 2.], 0, 64), None);
        assert_eq!(base_texture_uv(1, true, [f32::NAN, 2.], 1, 1), None);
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
    fn adaptive_patch_subdivides_more_for_high_world_detail() {
        let vertices = (0..9).map(|i| Vertex {
            position: [(i % 3) as f32 * 32.0, (i / 3) as f32 * 32.0, if i == 4 { 32.0 } else { 0.0 }],
            texture_uv: [0.; 2], lightmap_uv: [0.; 2], normal: [0., 0., 1.],
            color: [255; 4],
        }).collect();
        let mut disk = [0; 136];
        disk[128..132].copy_from_slice(&3u32.to_le_bytes());
        disk[132..136].copy_from_slice(&3u32.to_le_bytes());
        let geometry = Geometry { texture_info: vec![], vertices, indices: vec![],
            surfaces: vec![Surface { texture_info: 0, fog: 0, kind: 2, vertex_range: 0..9,
                index_range: 0..0, lightmap: 0, disk_record: disk }], leaf_faces: vec![] };
        let high = geometry.tessellate_patch_adaptive(0, Geometry::world_detail_curve_subdivisions(0)).unwrap();
        let med = geometry.tessellate_patch_adaptive(0, Geometry::world_detail_curve_subdivisions(1)).unwrap();
        let low = geometry.tessellate_patch_adaptive(0, Geometry::world_detail_curve_subdivisions(2)).unwrap();
        assert!(high.vertices.len() > med.vertices.len());
        assert!(med.vertices.len() >= low.vertices.len());
    }

    #[test]
    fn distant_unsplit_curve_filters_its_control_midpoint() {
        let control: Vec<_> = (0..9).map(|i| Vertex {
            position: [[0., 0., 4.][i % 3], [4., 0., 0.][i % 3], (i / 3) as f32 * 20.],
            texture_uv: [0.; 2], lightmap_uv: [0.; 2], normal: [0., 0., 1.], color: [255; 4],
        }).collect();
        let mesh = Geometry::tessellate_patch_grid_adaptive(3, 3, &control, 2.).unwrap();
        assert_eq!(mesh.grid_width, 3);
        assert!((mesh.row_lod_errors[1] - 0.707107).abs() < 0.0001);
        let indices = Geometry::filter_patch_lod_indices(3, 3, &mesh.row_lod_errors,
            &mesh.col_lod_errors, 350., 600.).unwrap();
        assert_eq!(indices, [0, 6, 2, 2, 6, 8]);
    }

    #[test]
    fn patch_lod_filters_distant_subdivisions_and_keeps_corners() {
        let vertices = (0..9).map(|i| Vertex {
            position: [(i % 3) as f32 * 32.0, (i / 3) as f32 * 32.0, if i == 4 { 32.0 } else { 0.0 }],
            texture_uv: [0.; 2], lightmap_uv: [0.; 2], normal: [0., 0., 1.],
            color: [255; 4],
        }).collect();
        let mut disk = [0; 136];
        disk[128..132].copy_from_slice(&3u32.to_le_bytes());
        disk[132..136].copy_from_slice(&3u32.to_le_bytes());
        let geometry = Geometry { texture_info: vec![], vertices, indices: vec![],
            surfaces: vec![Surface { texture_info: 0, fog: 0, kind: 2, vertex_range: 0..9,
                index_range: 0..0, lightmap: 0, disk_record: disk }], leaf_faces: vec![] };
        let high = geometry.tessellate_patch_adaptive(0, Geometry::world_detail_curve_subdivisions(0)).unwrap();
        let lod_bias = Geometry::world_detail_curve_lod_bias(0);
        assert!(Geometry::filter_patch_lod_indices(
            high.grid_width, high.grid_height, &high.row_lod_errors, &high.col_lod_errors, lod_bias, 1.0,
        ).is_none());
        let far = Geometry::filter_patch_lod_indices(
            high.grid_width, high.grid_height, &high.row_lod_errors, &high.col_lod_errors, lod_bias, 5000.0,
        ).expect("distant patch should filter subdivided vertices");
        assert!(far.len() < high.indices.len());
        assert!(far.contains(&0));
        assert!(far.contains(&((high.grid_width * high.grid_height - 1) as u32)));
        let low = geometry.tessellate_patch_adaptive(0, Geometry::world_detail_curve_subdivisions(2)).unwrap();
        let low_far = Geometry::filter_patch_lod_indices(
            low.grid_width, low.grid_height, &low.row_lod_errors, &low.col_lod_errors,
            Geometry::world_detail_curve_lod_bias(2), 5000.0,
        );
        let low_count = low_far.as_ref().map_or(low.indices.len(), Vec::len);
        assert!(far.len() >= low_count, "High at distance ({}) must not be simpler than Low ({low_count})", far.len());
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
        let info = |name: &[u8]| TextureInfo { vectors: [[0.0; 4]; 2], flags: 0, light_value: 0, next_texture_info: None, name: name.to_vec() };
        let mesh = |texture_info, zs: &[f32]| SurfaceMesh {
            texture_info, kind: 1, uv_normalized: true, lightmap: -1,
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
