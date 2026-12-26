//! Recover a static, single-material compiler input from placed SLV geometry.
use super::{field, float, name, placement, word};
use crate::{
    map::parse_map,
    slv::{Format, TEX_SIZE, TEXT_LIMIT, lump, open, pack, records, span},
};

/// Recover a single drawable bone. SLVs do not retain bone boundaries by
/// entity, so only accept levels with one mesh per map_model in source order.
pub fn recover_model(bytes: &[u8], model: &[u8]) -> Result<Vec<u8>, String> {
    if model.is_empty() {
        return Err("expected a map_model name".into());
    }
    let file = open(bytes)?;
    let format = Format::read(&file)?;
    let objects = lump(&file, "SObjects", TEXT_LIMIT)?;
    let mut entities = parse_map(objects.strip_suffix(&[0]).unwrap_or(&objects))?;
    // Compiled properties are newest first; placement uses source ordering.
    for entity in &mut entities {
        entity.properties.reverse();
    }
    let instances: Vec<_> = entities
        .iter()
        .skip(1)
        .filter(|e| e.class_is(b"map_model"))
        .collect();
    let surfaces = records::<136>(&file, "SSurfaces", 0x20000)?;
    let meshes: Vec<_> = surfaces
        .as_chunks::<136>()
        .0
        .iter()
        .filter(|s| word(&s[..], 8) == 3)
        .collect();
    if meshes.len() != instances.len() {
        return Err("ambiguous SLV mesh ownership: need one mesh per map_model".into());
    }
    let i = instances
        .iter()
        .position(|e| field(e, b"model").eq_ignore_ascii_case(model))
        .ok_or("no matching map_model in SLV")?;
    let (matrix, _) = placement(instances[i])?;
    let surface = meshes[i];
    let textures = format.expand(&lump(&file, "STexInfo", TEX_SIZE * 32768)?, false)?;
    let tex = textures
        .as_chunks::<TEX_SIZE>()
        .0
        .get(word(surface, 0) as usize)
        .ok_or("invalid mesh texture")?;
    let material = name(&tex[40..]);
    if material.is_empty() || material.len() > 63 {
        return Err("invalid mesh material".into());
    }
    let vertices = records::<44>(&file, "SVertexes", 0x80000)?;
    let indices = records::<4>(&file, "SIndexes", 0x80000)?;
    let vertices = vertices.as_chunks::<44>().0;
    let indices = indices.as_chunks::<4>().0;
    let vertices = &vertices[span(surface, 12, vertices.len(), "mesh vertex")?];
    let indices = &indices[span(surface, 20, indices.len(), "mesh index")?];
    let count = vertices.len();
    let triangles = indices.len() / 3;
    if !(1..=32767).contains(&count)
        || !(1..=32767).contains(&triangles)
        || !indices.len().is_multiple_of(3)
    {
        return Err("invalid or oversized SMD mesh".into());
    }
    let mut faces = Vec::with_capacity(triangles * 16);
    let mut used = vec![false; count];
    for tri in indices.as_chunks::<3>().0 {
        let mut face = [0; 16];
        for (k, index) in tri.iter().enumerate() {
            let id = word(index, 0) as usize;
            *used.get_mut(id).ok_or("invalid local mesh index")? = true;
            let n = (id as u16).to_le_bytes();
            face[k * 2..k * 2 + 2].copy_from_slice(&n);
            face[6 + k * 2..8 + k * 2].copy_from_slice(&n);
        }
        faces.extend(face);
    }
    let mut points = Vec::with_capacity(count * 40);
    let mut uv = Vec::with_capacity(count * 8);
    for (v, used) in vertices.iter().zip(used) {
        if !used {
            points.extend([0; 40]);
            uv.extend([0; 8]);
            continue;
        }
        // Undo translation only for positions. The transpose of the rigid
        // rotation takes both vectors back to the model's local frame.
        for offset in [0, 28] {
            let local = [0, 1, 2].map(|axis| {
                (0..3)
                    .map(|k| {
                        let value = f64::from(float(v, offset + 4 * k));
                        let shift = if offset == 0 {
                            f64::from(matrix[12 + k])
                        } else {
                            0.
                        };
                        (value - shift) * f64::from(matrix[4 * axis + k])
                    })
                    .sum::<f64>() as f32
            });
            let [x, y, z] = local;
            super::draw::floats(&mut points, [-y, z, -x])?;
        }
        points.extend([0; 16]);
        super::draw::floats(&mut uv, [float(v, 12), 1. - float(v, 16)])?;
    }
    let mut info = vec![0; 164];
    info[64] = 1;
    for (offset, value) in [(68, count), (70, count), (72, 1), (74, triangles), (76, 1)] {
        info[offset..offset + 2].copy_from_slice(&(value as u16).to_le_bytes());
    }
    info[92..92 + material.len()].copy_from_slice(material);
    info[160..].copy_from_slice(&1f32.to_le_bytes());
    let mut bone = vec![0; 284];
    bone[192..194].copy_from_slice(&(triangles as u16).to_le_bytes());
    bone[206..208].copy_from_slice(&(count as u16).to_le_bytes());
    for i in [220, 240, 260, 280] {
        bone[i..i + 4].copy_from_slice(&1f32.to_le_bytes());
    }
    pack(
        &[
            ("MModelInfo", info),
            ("MBones", bone),
            ("MChilds", vec![0; 2]),
            ("MVertexes", points),
            ("MTexCoords", uv),
            ("MFaces", faces),
        ],
        crate::Workers::default(),
    )
}
