//! SBSP 50 kind-2 surfaces. Only the world leaf filter subdivides the grid;
//! the renderer and collision loader need the original quadratic controls.
pub(crate) mod grid;

use super::{collision::words, draw};
use crate::{
    brush::Point,
    bsp::{Node, visible::RebuiltWorld},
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

pub(super) fn append(
    draw: &mut draw::Draw,
    unique: &mut HashMap<Vec<u8>, i32>,
    patches: &[Patch<'_>],
    level: Option<&RebuiltWorld>,
) -> Result<(), String> {
    if patches.is_empty() {
        return Ok(());
    }
    let mut vertices = draw.vertices.len() / 44;
    let mut surfaces = draw.surfaces.len() / 136;
    if patches.len() > 1024 || surfaces + patches.len() > 0x20000 {
        return Err("too many patch surfaces".into());
    }
    let mut count = vertices;
    for patch in patches {
        if ![patch.width, patch.height]
            .into_iter()
            .all(|n| (3..=65).contains(&n) && n % 2 == 1)
            || patch.width * patch.height != patch.points.len()
        {
            return Err("invalid patch dimensions: expected odd width and height in 3..=65".into());
        }
        if !patch
            .points
            .iter()
            .flatten()
            .chain(&patch.parameters)
            .all(|n| n.is_finite())
        {
            return Err("nonfinite patch component".into());
        }
        count += patch.points.len();
        if count > 0x80000 {
            return Err("patch vertices exceed v50 limit".into());
        }
    }
    let mut total = draw.links.iter().map(Vec::len).sum();
    let first_index = (draw.indices.len() / 4) as i32;
    let bounds = grid::group_bounds(patches);
    // ParseMapPatch prepends each grid to the object's list.
    for (patch, bounds) in patches.iter().zip(bounds).rev() {
        let [mask, value, _] = patch.parameters.map(|v| v as i32);
        let face = Face {
            material: patch.material,
            overrides: Some([0, mask, value]),
            points: [[0.; 3]; 3],
            texture: [0., 0., 0., 1., 1.],
        };
        let record = draw::texture(&face, draw::projection([1., 0., 0.], face.texture))?;
        let textures = &mut draw.textures;
        let texture = *unique.entry(record.clone()).or_insert_with(|| {
            let id = (textures.len() / 76) as i32;
            textures.extend(record);
            id
        });
        if texture >= 32768 {
            return Err("too many texture records".into());
        }
        if let Some(level) = level {
            link(
                level,
                &mut draw.links,
                surfaces as i32,
                grid::samples(patch),
                &mut total,
            )?;
        }
        // 00428860 computes normals on a smoothed copy. 00429f50 writes
        // original XYZ/ST, unlit lightmap coordinates, normals and white RGBA.
        let out = &mut draw.vertices;
        for (point, normal) in patch.points.iter().zip(grid::normals(patch)) {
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
            -1,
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
        surfaces += 1;
        vertices += patch.points.len();
    }
    Ok(())
}
