//! SBSP 50 kind-2 surfaces. Only the world leaf filter subdivides the grid;
//! the renderer and collision loader need the original quadratic controls.
pub(crate) mod grid;

use super::{collision::words, draw};
use crate::{
    brush::Point,
    bsp::{Bounds, Node, visible::RebuiltWorld},
    map::{Face, Patch},
};
use std::collections::HashMap;

// 0042acd0 / 00429e80: visit both children within 0.1 of the split.
pub(super) fn link(
    level: &RebuiltWorld,
    links: &mut [Vec<i32>],
    surface: i32,
    points: impl Iterator<Item = Point>,
    total: &mut usize,
) -> Result<(), String> {
    let mut stack = Vec::new();
    for point in points {
        stack.push(0);
        while let Some(id) = stack.pop() {
            match &level.world.nodes[id] {
                Node::Split { plane, children } => {
                    let d = level.world.planes.planes()[*plane as usize].signed(point);
                    if d >= -0.1 {
                        stack.push(children[0]);
                    }
                    if d <= 0.1 {
                        stack.push(children[1]);
                    }
                }
                Node::Leaf(leaf) if !leaf.opaque && links[id].last() != Some(&surface) => {
                    *total += 1;
                    if *total > 128000 {
                        return Err("too many leaf face references".into());
                    }
                    links[id].push(surface);
                }
                _ => {}
            }
        }
    }
    Ok(())
}

#[derive(Clone)]
pub(super) struct Piece<'a> {
    pub patch: Patch<'a>,
    pub texture_id: Option<i32>,
    pub normals: Vec<Point>,
    pub bounds: Bounds,
    pub fog: i32,
}

pub(super) fn prepare<'a>(patches: &[Patch<'a>]) -> Result<Vec<Piece<'a>>, String> {
    if patches.len() > 1024 {
        return Err("too many patch surfaces".into());
    }
    let mut count = 0;
    for patch in patches {
        if ![patch.width, patch.height]
            .into_iter()
            .all(|n| (3..=65).contains(&n) && n % 2 == 1)
            || patch.width * patch.height != patch.points.len()
        {
            return Err("invalid patch dimensions: expected odd width and height in 3..=65".into());
        }
        if !patch.points.iter().flatten().all(|n| n.is_finite())
            || !patch.parameters.iter().all(|n| n.is_finite())
        {
            return Err("nonfinite patch component".into());
        }
        count += patch.points.len();
        if count > 0x80000 {
            return Err("patch vertices exceed v50 limit".into());
        }
    }
    let bounds = grid::group_bounds(patches);
    // ParseMapPatch prepends each grid to the object's list.
    Ok(patches
        .iter()
        .zip(bounds)
        .rev()
        .map(|(patch, bounds)| Piece {
            patch: patch.clone(),
            texture_id: None,
            normals: grid::normals(patch),
            bounds,
            fog: -1,
        })
        .collect())
}

// ParseMapPatch (0042f6a0) interns the material immediately. Surface
// emission happens later, in reverse order and possibly after fog splits.
fn texture(draw: &draw::Draw, patch: &Patch<'_>) -> Result<Vec<u8>, String> {
    let [mask, value, _] = patch.parameters.map(|v| v as i32);
    let face = Face {
        material: patch.material,
        overrides: Some([0, mask, value]),
        points: [[0.; 3]; 3],
        texture: [0., 0., 0., 1., 1.],
    };
    let axes = patch
        .projection
        .unwrap_or_else(|| draw::projection([1., 0., 0.], face.texture));
    draw.texture(&face, axes)
}

pub(super) fn prepared_with_ids<'a>(
    patches: &[Patch<'a>],
    ids: &[i32],
    curves: Option<&Vec<i32>>,
) -> Result<Vec<Piece<'a>>, String> {
    let mut pieces = prepare(patches)?;
    let mut explicit = ids.iter();
    let mut converted = curves.into_iter().flatten();
    for piece in pieces.iter_mut().rev() {
        piece.texture_id = if piece.patch.projection.is_some() {
            converted.next()
        } else {
            explicit.next()
        }
        .copied();
    }
    Ok(pieces)
}

pub(super) fn register_through(
    draw: &mut draw::Draw,
    unique: &mut HashMap<Vec<u8>, i32>,
    entity: &crate::map::Entity<'_>,
    ids: &mut Vec<i32>,
    brush: usize,
    source: Option<(&[Patch<'_>], &super::materials::Materials)>,
) -> Result<(), String> {
    while let Some(&at) = entity.patch_brush_counts.get(ids.len())
        && at <= brush
        && let Some(patch) = entity.patches.get(ids.len())
    {
        let fields = source.map(|(raw, materials)| {
            let [mask, value, _] = raw[ids.len()].parameters.map(|v| v as i32);
            [materials.patch_flags(patch.material, mask), value]
        });
        ids.push(intern(draw, unique, patch, fields)?);
    }
    Ok(())
}

fn intern(
    draw: &mut draw::Draw,
    unique: &mut HashMap<Vec<u8>, i32>,
    patch: &Patch<'_>,
    source: Option<[i32; 2]>,
) -> Result<i32, String> {
    let mut record = texture(draw, patch)?;
    // Fractional SurfLight truncates to zero after setting SURF_LIGHT.
    // The fallback power of 200 applies only to a source light.
    if let Some([flags, _]) = source
        && flags & 1 == 0
    {
        record[36..40].copy_from_slice(&(patch.parameters[1] as i32).to_le_bytes());
    }
    let key = draw::texture_key(&record);
    // SES changes flags and power after lookup. Repeated raw patches can
    // therefore own distinct IDs even if their final records are equal.
    if let Some([flags, value]) = source
        && (flags.to_le_bytes() != key[32..36] || value.to_le_bytes() != key[36..40])
    {
        let mut raw = key.clone();
        raw[32..36].copy_from_slice(&flags.to_le_bytes());
        raw[36..40].copy_from_slice(&value.to_le_bytes());
        if let Some(&id) = unique.get(&raw) {
            draw.replace_fields(unique, id, &record[32..40]);
            return Ok(id);
        }
        if draw.format == super::Format::V50 {
            draw.link_fields.insert(
                draw.textures.len() / super::TEX_SIZE,
                raw[32..40].try_into().unwrap(),
            );
        }
    } else if let Some(&id) = unique.get(&key) {
        return Ok(id);
    }
    let texture = (draw.textures.len() / super::TEX_SIZE) as i32;
    if texture >= 32768 {
        return Err("too many texture records".into());
    }
    // v51 00431480 folds brush names, but 00431130 passes source
    // patch names unchanged. 00438530 compares without regard to case,
    // so keep the folded lookup key and store the first spelling.
    if draw.format == super::Format::V51 && patch.projection.is_none() {
        record[40..40 + patch.material.len()].copy_from_slice(patch.material);
    }
    draw.textures.extend(record);
    unique.entry(key).or_insert(texture);
    Ok(texture)
}

pub(super) fn emit(
    draw: &mut draw::Draw,
    unique: &mut HashMap<Vec<u8>, i32>,
    piece: &Piece<'_>,
    level: Option<&RebuiltWorld>,
    total: &mut usize,
) -> Result<(), String> {
    let Piece {
        patch,
        texture_id,
        normals,
        bounds,
        fog,
    } = piece;
    let vertices = draw.vertices.len() / 44;
    let surfaces = draw.surfaces.len() / 136;
    if surfaces >= 0x20000 || vertices + patch.points.len() > 0x80000 {
        return Err("patch geometry exceeds v50 limits".into());
    }
    let first_index = (draw.indices.len() / 4) as i32;
    let texture = match texture_id {
        Some(id) => *id,
        None => intern(draw, unique, patch, None)?,
    };
    if let Some(level) = level {
        let extended = draw.format == super::Format::V51;
        let columns = grid::columns(patch, extended, draw.legacy_bugs);
        if extended {
            // 0042b2b0 clips both triangles of each grid cell, then
            // checks every point. A leaf may intersect only the interior.
            for pair in columns.windows(2) {
                for (left, right) in pair[0].windows(2).zip(pair[1].windows(2)) {
                    for tri in [[left[0], right[0], left[1]], [right[0], right[1], left[1]]] {
                        level.world.visit_winding(None, tri.to_vec(), |id, _| {
                            if draw.links[id].last() != Some(&(surfaces as i32)) {
                                *total += 1;
                                if *total > 128000 {
                                    return Err("too many leaf face references".into());
                                }
                                draw.links[id].push(surfaces as i32);
                            }
                            Ok(())
                        })?;
                    }
                }
            }
        }
        link(
            level,
            &mut draw.links,
            surfaces as i32,
            columns.into_iter().flatten(),
            total,
        )?;
    }
    // 00428860 computes normals on a smoothed copy. 00429f50 writes
    // original XYZ/ST, unlit lightmap coordinates, normals and white RGBA.
    let out = &mut draw.vertices;
    for (point, normal) in patch.points.iter().zip(normals) {
        words(
            out,
            point
                .iter()
                .copied()
                .chain([0.; 2])
                .chain(normal.map(|n| n as f32))
                .map(|v| v.to_bits() as i32),
        );
        words(out, [-1]);
    }
    let mut surface = [0; 34];
    surface[..7].copy_from_slice(&[
        texture,
        *fog,
        2,
        vertices as i32,
        patch.points.len() as i32,
        first_index,
        0,
    ]);
    surface[11] = -1;
    for (field, v) in surface[19..25]
        .iter_mut()
        .zip(bounds.min.into_iter().chain(bounds.max))
    {
        *field = (v as f32).to_bits() as i32;
    }
    surface[30] = 1;
    surface[32] = patch.width as i32;
    surface[33] = patch.height as i32;
    words(&mut draw.surfaces, surface);
    Ok(())
}
