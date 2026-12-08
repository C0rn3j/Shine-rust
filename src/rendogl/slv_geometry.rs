//! SLV disk geometry, recovered from RendOGL LoadBspSurfaces (0x20010d30).
//! Curved patches and effect elements are retained but are not rendered here.

use super::resource::{ResourceArchive, ResourceError};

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

#[derive(Debug)]
pub struct Vertex {
    pub position: [f32; 3],
    pub texture_uv: [f32; 2],
    pub lightmap_uv: [f32; 2],
    pub normal: [f32; 3],
    pub color: [u8; 4],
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

#[derive(Debug)]
pub struct Geometry {
    pub texture_info: Vec<TextureInfo>,
    pub vertices: Vec<Vertex>,
    /// Relative indices within each surface's vertex range.
    pub indices: Vec<i32>,
    pub surfaces: Vec<Surface>,
    pub leaf_faces: Vec<usize>,
}

#[derive(Debug)]
pub struct TextureInfo {
    pub vectors: [[f32; 4]; 2],
    pub flags: u32,
    pub source_word_24: u32,
    pub name: Vec<u8>,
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
    fn validates_ranges() {
        assert!(range(-1, 1, 10, "x").is_err());
        assert!(range(9, 2, 10, "x").is_err());
        assert_eq!(range(3, 4, 10, "x").unwrap(), 3..7);
    }

    #[test]
    fn parses_shipped_maps() {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Maps");
        if !directory.is_dir() { return; }
        let mut count = 0;
        for item in std::fs::read_dir(directory).unwrap() {
            let path = item.unwrap().path();
            if !path.extension().is_some_and(|s| s.eq_ignore_ascii_case("slv")) { continue; }
            Geometry::parse(&std::fs::read(&path).unwrap())
                .unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
            count += 1;
        }
        assert!(count > 0);
    }
}
