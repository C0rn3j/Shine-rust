//! Inline brush models: one open leaf per model, outside the world BSP.
use super::{
    collision::words,
    draw::{self, Draw},
};
use crate::{
    brush::{Brush, Plane, PlaneTable, dot, is_origin},
    bsp::{Bounds, contents},
    map::{Entity, Face},
    objects::brush_origin,
};
use std::{array::from_fn, collections::HashMap, mem};

type Entry = (&'static str, Vec<u8>);

fn lump<'a>(entries: &'a mut [Entry], name: &str) -> &'a mut Vec<u8> {
    &mut entries.iter_mut().find(|e| e.0 == name).unwrap().1
}

// v50 translates only brush planes (00430050). v51 also subtracts
// the pivot from patch controls (00431c10), including in legacy mode.
pub(super) fn localize_patches(format: super::Format, legacy: bool) -> bool {
    !legacy || format == super::Format::V51
}

pub(super) fn origin(index: usize, entity: &Entity<'_>) -> Result<[f32; 3], String> {
    if let Some(p) = brush_origin(index, entity)? {
        return Ok(p.map(|v| v as f32));
    }
    let Some((_, raw)) = entity.properties.iter().rev().find(|p| p.0 == b"origin") else {
        return Ok([0.; 3]);
    };
    let mut fields = std::str::from_utf8(raw)
        .unwrap_or("")
        .split_ascii_whitespace();
    let point = from_fn(|_| {
        fields
            .next()
            .and_then(|s| s.parse().ok())
            .unwrap_or(f32::NAN)
    });
    if fields.next().is_some() || !point.iter().all(|v| v.is_finite()) {
        return Err(format!("entity {index}: invalid origin"));
    }
    Ok(point)
}

// 00430050 rebuilds windings relative to the pivot. Both texture offsets
// use the original unrotated, unscaled axes (confirmed with a 33° door).
pub(super) fn local_face<'a>(face: &Face<'a>, pivot: [f32; 3]) -> Result<Face<'a>, String> {
    let mut texture = face.texture;
    if pivot != [0.; 3] {
        let normal = Plane::from_points(face.points)?.normal;
        let axes = draw::projection(normal, [0., 0., 0., 1., 1.]);
        for (shift, [x, y, z, _]) in texture.iter_mut().zip(axes) {
            *shift += dot([x, y, z].map(f64::from), pivot.map(f64::from)) as f32;
        }
    }
    Ok(Face {
        points: face.points.map(|p| from_fn(|i| p[i] - pivot[i])),
        material: face.material,
        texture,
        overrides: face.overrides,
    })
}

// 00430050 translates the entity's linked brush list before the next
// entity is parsed. Its local planes and texture IDs therefore precede
// any later func_group that gets folded into the world model.
#[allow(clippy::too_many_arguments)]
pub(super) fn preload_pivot(
    index: usize,
    entity: &Entity<'_>,
    raw: &Entity<'_>,
    materials: &super::materials::Materials,
    planes: &mut PlaneTable,
    draw: &mut Draw,
    unique: &mut HashMap<Vec<u8>, i32>,
    brushes: &mut [Brush],
) -> Result<(), String> {
    if entity.brushes.is_empty() || entity.world_geometry() {
        return Ok(());
    }
    let pivot = origin(index, entity)?;
    if pivot == [0.; 3] {
        return Ok(());
    }
    let pairs = entity
        .brushes
        .iter()
        .zip(&raw.brushes)
        .filter(|(b, _)| !is_origin(b));
    for ((faces, original), brush) in pairs.rev().zip(brushes.iter_mut().rev()) {
        brush.translate(planes, pivot.map(f64::from))?;
        for side in &brush.sides {
            let Some(k) = side.source else { continue };
            let mut face = local_face(&faces[k], pivot)?;
            let fields = materials.defaults_for(&original[k]);
            face.overrides = Some(fields);
            // Translation can reuse an earlier plane on the opposite
            // side of an X/Y projection tie (rng's func_rotating).
            let axes = draw::projection(side.plane.normal, face.texture);
            draw.source_texture(unique, &face, axes, fields)?;
        }
    }
    Ok(())
}

// 004327d0 prepends copies of the output brushes. Surface references
// likewise form a reversed list. 0042c260 leaves cluster, area and bounds zero.
fn finish(
    entries: &mut [Entry],
    bounds: Bounds,
    brushes: std::ops::Range<i32>,
    surfaces: std::ops::Range<i32>,
    flags: i32,
) -> Result<(), String> {
    let leaf = lump(entries, "SLeafs").len() / 48;
    let first_face = lump(entries, "SLeafFaces").len() / 4;
    let first_brush = lump(entries, "SLeafBrushes").len() / 4;
    if leaf >= 256000 || first_face + surfaces.len() > 128000 || first_brush > i16::MAX as usize {
        return Err("inline leaf or reference limit exceeded".into());
    }
    let models = lump(entries, "SModels");
    for v in bounds.min.into_iter().chain(bounds.max) {
        models.extend((v as f32).to_le_bytes());
    }
    words(
        models,
        [
            0,
            0,
            0,
            !(leaf as i32),
            surfaces.start,
            surfaces.len() as i32,
            brushes.start,
            brushes.len() as i32,
        ],
    );
    let leaves = lump(entries, "SLeafs");
    words(leaves, [0; 8]);
    words(leaves, [first_face as i32, surfaces.len() as i32]);
    leaves.extend((first_brush as i16).to_le_bytes());
    leaves.extend((brushes.len() as i16).to_le_bytes());
    words(leaves, [flags]);
    words(lump(entries, "SLeafFaces"), surfaces.rev());
    words(lump(entries, "SLeafBrushes"), brushes.rev());
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn append(
    entries: &mut [Entry],
    entities: &[Entity<'_>],
    original: &[Entity<'_>],
    materials: &super::materials::Materials,
    render: bool,
    planes: &mut PlaneTable,
    options: super::BspOptions,
    preloaded: &[Vec<Vec<i32>>],
    mut preloaded_patches: Vec<Vec<i32>>,
    curve_ids: Vec<Vec<i32>>,
    mut inline: Vec<Vec<Brush>>,
    mut scratch_edges: Vec<f32>,
) -> Result<(), String> {
    let mut source = Vec::new();
    let mut models = Vec::new();
    for (i, entity) in entities.iter().enumerate().skip(1) {
        if entity.patches.is_empty() && !entity.brushes.iter().any(|b| !is_origin(b)) {
            continue;
        }
        let pivot = origin(i, entity)?;
        let start = source.len();
        for (faces, raw) in entity
            .brushes
            .iter()
            .zip(&original[i].brushes)
            .filter(|(b, _)| !is_origin(b))
        {
            if source.len() + lump(entries, "SBrushes").len() / 12 >= 8192 {
                return Err("more than 8192 brushes".into());
            }
            if contents(faces) & 0x100 != 0 {
                return Err(format!("entity {i}: curved brush collision is unsupported"));
            }
            source.push(
                faces
                    .iter()
                    .zip(raw)
                    .map(|(f, raw)| {
                        let mut local = local_face(f, pivot)?;
                        // Translation calls FindOrCreateSlvTextureInfo without
                        // reapplying SES. Keep resolved contents for collision.
                        if pivot != [0.; 3] {
                            let mut fields = materials.defaults_for(raw);
                            fields[0] = f.overrides.unwrap_or_default()[0];
                            local.overrides = Some(fields);
                        }
                        Ok(local)
                    })
                    .collect::<Result<Vec<_>, String>>()?,
            );
        }
        models.push((i, start..source.len(), pivot));
    }
    if models.is_empty() {
        return Ok(());
    }
    if models.len() >= 1024 {
        return Err("more than 1024 models".into());
    }
    let mut draw = Draw {
        format: options.format,
        legacy_bugs: options.legacy_bugs,
        vertices: mem::take(lump(entries, "SVertexes")),
        indices: mem::take(lump(entries, "SIndexes")),
        surfaces: mem::take(lump(entries, "SSurfaces")),
        textures: mem::take(lump(entries, "STexInfo")),
        ..Draw::default()
    };
    let mut unique = draw.texture_lookup();
    for (index, range, pivot) in models {
        // ParseMapBrush registers the source planes and textures before
        // 00430050 rebuilds sides about the pivot. Both sets remain on disk.
        let mut source_ids = Vec::new();
        let entity = &entities[index];
        let mut patch_ids = preloaded_patches
            .get_mut(index)
            .map(mem::take)
            .unwrap_or_default();
        for (i, (faces, raw)) in entity
            .brushes
            .iter()
            .zip(&original[index].brushes)
            .enumerate()
        {
            super::patch::register_through(
                &mut draw,
                &mut unique,
                entity,
                &mut patch_ids,
                i,
                None,
            )?;
            if !render || preloaded.is_empty() {
                // Register bevels before the next brush, in source order.
                Brush::build_indexed(faces, planes)?;
            }
            if let Some(brushes) = preloaded.get(index) {
                if !is_origin(faces) {
                    source_ids.push(brushes[i].clone());
                }
                continue;
            }
            let mut ids = Vec::new();
            for (face, raw) in faces.iter().zip(raw) {
                let plane = Plane::from_points(face.points)?;
                if render {
                    ids.push(draw.source_texture(
                        &mut unique,
                        face,
                        draw::projection(plane.normal, face.texture),
                        materials.defaults_for(raw),
                    )?);
                }
            }
            if !is_origin(faces) {
                source_ids.push(ids);
            }
        }
        super::patch::register_through(
            &mut draw,
            &mut unique,
            entity,
            &mut patch_ids,
            usize::MAX,
            None,
        )?;
        let first = (lump(entries, "SBrushes").len() / 12) as i32;
        let start = (draw.surfaces.len() / 136) as i32;
        let mut bounds = Bounds::empty();
        let mut flags = 0;
        let mut edges = super::junction::Edges::new(options);
        // The line table resets for each model, but inserted vertices
        // can still inherit a previous model's unlit lightmap U.
        edges.scratch_edges = scratch_edges;
        if !entities[index].patches.is_empty() {
            let mut local = entities[index].patches.clone();
            for grid in &mut local {
                for p in &mut grid.points {
                    if localize_patches(options.format, options.legacy_bugs) {
                        for k in 0..3 {
                            p[k] -= pivot[k];
                        }
                    }
                    bounds.include(std::array::from_fn(|k| f64::from(p[k])));
                }
            }
            // Share the world patch encoder; finish() links this entire span
            // to the synthetic model leaf instead of walking the world BSP.
            let mut total = 0;
            for piece in super::patch::prepared_with_ids(&local, &patch_ids, curve_ids.get(index))?
            {
                edges.emitting_patch(draw.vertices.len());
                super::patch::emit(&mut draw, &mut unique, &piece, None, &mut total)?;
                edges.register_patch(&piece.patch)?;
            }
        }
        // 004327d0 repairs edges across the model's drawable faces before
        // triangulation. Separate models can move apart at runtime.
        let mut drawable = Vec::new();
        let originals = entity.brushes.iter().filter(|b| !is_origin(b));
        for ((faces, ids), original) in source[range]
            .iter()
            .zip(source_ids)
            .rev()
            .zip(originals.rev())
        {
            // A later bevel can match an earlier candidate without matching
            // the plane it originally reused (dem, planes 4858 and 5588).
            let mut brush = if render && !inline.is_empty() {
                inline[index]
                    .pop()
                    .ok_or("missing preloaded inline brush")?
            } else {
                let mut brush = Brush::build_indexed(original, planes)
                    .map_err(|e| format!("entity {index}: {e}"))?;
                if pivot != [0.; 3] {
                    brush.translate(planes, pivot.map(f64::from))?;
                }
                brush
            };
            let (mins, maxs) = if options.legacy_bugs && pivot != [0.; 3] {
                brush.rebuild_windings(planes)?;
                crate::brush::bounds(&brush.sides)?
            } else if pivot == [0.; 3] && brush.sides.iter().any(|s| s.plane.kind() >= 3) {
                // Without translation, ClipBrushSidesIntoTree sees the
                // original float windings, clipped before axial reordering.
                // On kraft the two ends of one edge snap to different Zs.
                let mut stored = brush.stored_sides(planes)?;
                let bounds = crate::brush::bounds(&stored)?;
                for side in &mut brush.sides {
                    if let Some(k) = side.source {
                        side.winding = mem::take(&mut stored[k].winding);
                    }
                }
                bounds
            } else {
                brush.model_bounds(planes)?
            };
            bounds.include(mins);
            bounds.include(maxs);
            let mask = options.contents(faces);
            flags |= mask;
            let base = lump(entries, "SBrushSides").len() / 8;
            if base + brush.sides.len() > 65536 || brush.sides.len() > 255 {
                return Err(format!("entity {index}: collision side limit exceeded"));
            }
            words(
                lump(entries, "SBrushes"),
                [base as i32, brush.sides.len() as i32, mask],
            );
            let sides = lump(entries, "SBrushSides");
            let bevel_source = brush.bevel_source();
            // v51 AddBrushBevels copies surface flags from the reordered
            // first side onto edge bevels (00430f2b). Generated axial
            // sides only inherit contents and texture (004308ba).
            let hide_edges = brush.sides[0]
                .source
                .is_some_and(|k| original[k].overrides.unwrap_or_default()[1] & 0x80 != 0);
            for (side_index, mut side) in brush.sides.into_iter().enumerate() {
                let plane_index = side.plane_index;
                let mut tex = -1;
                if render && mask & 0x30000 == 0 {
                    let k = side.source.unwrap_or(bevel_source);
                    let face = &faces[k];
                    if pivot == [0.; 3] {
                        tex = *ids
                            .get(k)
                            .ok_or("missing source texture for inline brush")?;
                    } else if side.source.is_none() {
                        // The synthesized bevel has an empty texture
                        // definition. Re-interning it at the pivot returns 0.
                        tex = 0;
                    } else {
                        let axes = draw::projection(side.plane.normal, face.texture);
                        let record = draw.texture(face, axes)?;
                        tex = *unique.entry(draw::texture_key(&record)).or_insert_with(|| {
                            let id = (draw.textures.len() / super::TEX_SIZE) as i32;
                            draw.textures.extend(record);
                            id
                        });
                        if tex >= 32768 {
                            return Err("too many texture records".into());
                        }
                    }
                    let visible = if side.source.is_some() {
                        face.overrides.unwrap_or_default()[1] & 0x80 == 0
                    } else {
                        options.legacy_bugs && pivot != [0.; 3] && (side_index < 6 || !hide_edges)
                    };
                    if visible && side.winding.len() >= 3 {
                        for p in &mut side.winding {
                            *p = super::junction::snap(*p);
                        }
                        edges.register(&side.winding)?;
                        drawable.push((side, tex, super::fog::fog_side(face)));
                    }
                }
                words(sides, [i32::from(plane_index), tex]);
            }
        }
        edges.finish()?;
        edges.write_patch_edges(&mut draw.vertices);
        for (mut side, tex, two_sided) in drawable {
            let mut points = edges.split(&side.winding)?;
            if points.is_empty() {
                continue;
            }
            draw.emit(&side, tex, &points, materials, 0)?;
            if two_sided {
                side.plane_index ^= 1;
                side.plane = planes.planes()[side.plane_index as usize];
                points.reverse();
                draw.emit(&side, tex, &points, materials, 0)?;
            }
        }
        scratch_edges = edges.scratch_edges;
        super::effect::append_flares(&mut draw, materials, start as usize, None)?;
        let end = (lump(entries, "SBrushes").len() / 12) as i32;
        finish(
            entries,
            bounds,
            first..end,
            start..(draw.surfaces.len() / 136) as i32,
            flags,
        )?;
    }
    *lump(entries, "SVertexes") = draw.vertices;
    *lump(entries, "SIndexes") = draw.indices;
    *lump(entries, "SSurfaces") = draw.surfaces;
    *lump(entries, "STexInfo") = draw.textures;
    Ok(())
}
