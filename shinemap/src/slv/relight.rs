//! Reconstruct the lighting inputs from SBSP v50 and v51 disk records.
use super::{
    FILE_LIMIT, Format, ResourceArchive, TEX_SIZE, TEXT_LIMIT, compress, key, lump, model_bindings,
    open, records, span, word,
};
use crate::{
    brush::{Brush, Plane, Point, Side, dot},
    bsp::{Bounds, Leaf, Node, World, visible::RebuiltWorld},
    map::{Entity, Face, parse_map},
};
use std::{array::from_fn, collections::HashSet};

fn vector(r: &[u8], offset: usize) -> Point {
    from_fn(|i| f32::from_bits(word(r, offset + i * 4)) as f64)
}

#[test]
fn volume_preserves_asymmetric_brush_planes() {
    // ht_dm2 SPlanes 1114/1115. Wine snapped only the rendered side.
    let mut records = Vec::new();
    for plane in [
        [0f32, 0.7808688, 0.62469506, -5.],
        [-1.7453779e-8, -0.7808688, -0.62469506, 5.],
    ] {
        records.extend(plane.into_iter().flat_map(f32::to_le_bytes));
        records.extend(4u32.to_le_bytes());
    }
    let bytes = super::pack(&[("SPlanes", records.clone())], Default::default()).unwrap();
    let file = ResourceArchive::parse(&bytes).unwrap();
    let mut world = World::default();
    planes(&file, &mut world, true).unwrap();
    for i in 0..2 {
        assert_eq!(
            world.planes.stored_plane(i).normal,
            vector(&records, i * 20)
        );
    }
}

fn planes(file: &ResourceArchive<'_>, world: &mut World, volume: bool) -> Result<(), String> {
    let bytes = records::<20>(file, "SPlanes", 65536)?;
    if bytes.len() % 40 != 0 {
        return Err("unpaired SPlanes".into());
    }
    for (i, r) in bytes.as_chunks::<20>().0.iter().enumerate() {
        let normal = vector(r, 0);
        let distance = f32::from_bits(word(r, 12)) as f64;
        if !(0.999..=1.001).contains(&dot(normal, normal)) || !distance.is_finite() {
            return Err(format!("invalid SPlanes record {i}"));
        }
        let plane = Plane { normal, distance };
        // The baker indexes this table directly with disk plane numbers.
        // Refuse compaction or reordering, including near-duplicate pairs.
        if i % 2 == 0 && world.planes.intern(plane)?.0 as usize != i {
            return Err(format!("unsupported SPlanes order at {i}"));
        }
        // Shipped v50 pairs sometimes snap a near-zero component on
        // only one side (e.g. enter.SLV plane 2549).
        let expected = world.planes.planes()[i];
        if expected.distance != distance
            || (0..3).any(|k| (expected.normal[k] - normal[k]).abs() > 1e-6)
        {
            return Err(format!("unsupported SPlanes pair at {i}"));
        }
        if volume && i % 2 == 1 {
            world.planes.set_light_normal(i, normal);
        }
    }
    Ok(())
}

// 004398e0 converts signed disk children into trace nodes. Append the leaves
// after the split nodes so the root stays at zero. Inline leaves are separate.
fn tree(
    file: &ResourceArchive<'_>,
    world: &mut World,
    models: &[u8],
    surfaces: &[u8],
    brushes: usize,
    stitch_volume: bool,
    v50: bool,
) -> Result<Vec<Vec<usize>>, String> {
    let nodes = records::<36>(file, "SNodes", 0x20000)?;
    let leaves = records::<48>(file, "SLeafs", 256000)?;
    let faces = records::<4>(file, "SLeafFaces", 0x20000)?;
    let refs = records::<4>(file, "SLeafBrushes", 65536)?;
    if faces
        .as_chunks::<4>()
        .0
        .iter()
        .any(|r| word(r, 0) as usize >= surfaces.len() / 136)
        || refs
            .as_chunks::<4>()
            .0
            .iter()
            .any(|r| word(r, 0) as usize >= brushes)
    {
        return Err("invalid leaf face or brush reference".into());
    }
    let splits = nodes.len() / 36;
    if let Some(root) = nodes.get(..36) {
        let point = |offset| std::array::from_fn(|i| f64::from(word(root, offset + 4 * i) as i32));
        world.restore_portal_bounds(Bounds {
            min: point(12),
            max: point(24),
        });
    }
    let leaf_count = leaves.len() / 48;
    let child = |id: i32| match id {
        n if n >= 0 && (n as usize) < splits => Ok(n as usize),
        n if n < 0 && (!n as usize) < leaf_count => Ok(splits + !n as usize),
        _ => Err("invalid BSP child"),
    };
    for r in nodes.as_chunks::<36>().0 {
        let plane = word(r, 0);
        if plane as usize >= world.planes.planes().len() || plane & 1 != 0 {
            return Err("invalid BSP split plane".into());
        }
        world.nodes.push(Node::Split {
            plane: plane as u16,
            children: [child(word(r, 4) as i32)?, child(word(r, 8) as i32)?],
        });
    }
    let mut brush_budget = 65536usize;
    let mut patch_leaves = vec![Vec::new(); if v50 { surfaces.len() / 136 } else { 0 }];
    let mut face_budget = 0x20000usize;
    for r in leaves.as_chunks::<48>().0 {
        let range = span(r, 32, faces.len() / 4, "leaf face")?;
        if v50 {
            face_budget = face_budget
                .checked_sub(range.len())
                .ok_or("too many leaf face references")?;
            for i in range {
                let surface = word(&faces, i * 4) as usize;
                if word(surfaces, surface * 136 + 8) == 2 {
                    patch_leaves[surface].push(world.nodes.len());
                }
            }
        }
        let first = i16::from_le_bytes([r[40], r[41]]) as usize;
        let count = i16::from_le_bytes([r[42], r[43]]) as usize;
        if first > refs.len() / 4 || count > refs.len() / 4 - first {
            return Err("invalid leaf brush span".into());
        }
        let cluster = word(r, 0) as i32;
        if cluster < -1 {
            return Err("invalid BSP cluster".into());
        }
        // 0045ce10 follows leaf brush references when measuring the
        // visible part of a texel. Bound repeated spans on disk as well.
        let brushes = if stitch_volume && cluster >= 0 {
            brush_budget = brush_budget
                .checked_sub(count)
                .ok_or("too many volume leaf brush references")?;
            (first..first + count)
                .map(|i| word(&refs, i * 4) as usize)
                .collect()
        } else {
            Vec::new()
        };
        world.nodes.push(Node::Leaf(Leaf {
            brushes,
            cluster: usize::try_from(cluster).ok(),
            opaque: cluster == -1,
            ..Leaf::default()
        }));
    }
    let mut seen = vec![false; world.nodes.len()];
    seen[splits] = true; // reserved leaf zero
    let mut stack = vec![0];
    for m in models.as_chunks::<56>().0.iter().skip(1) {
        let head = child(word(m, 36) as i32)?;
        if head < splits {
            return Err("unsupported inline BSP tree".into());
        }
        stack.push(head);
    }
    while let Some(i) = stack.pop() {
        if std::mem::replace(&mut seen[i], true) {
            return Err("cyclic or shared BSP child".into());
        }
        if let Node::Split { children, .. } = world.nodes[i] {
            stack.extend(children);
        }
    }
    if seen.contains(&false) {
        return Err("unreachable BSP record".into());
    }
    Ok(patch_leaves)
}

fn models(
    data: &[u8],
    entities: &mut [Entity<'_>],
    surfaces: usize,
    brushes: usize,
) -> Result<(), String> {
    if word(data, 36) != 0 {
        return Err("expected world head node 0".into());
    }
    let mut ends = (0, 0);
    let mut inline = entities
        .iter_mut()
        .skip(1)
        .filter(|e| key(e, b"model").starts_with(b"*"));
    for (i, m) in data.as_chunks::<56>().0.iter().enumerate() {
        let lo = vector(m, 0);
        let hi = vector(m, 12);
        if (0..3).any(|k| !lo[k].is_finite() || !hi[k].is_finite() || lo[k] > hi[k]) {
            return Err("invalid model bounds".into());
        }
        let s = span(m, 40, surfaces, "model surface")?;
        let b = span(m, 48, brushes, "model brush")?;
        if (s.start, b.start) != ends || (i == 0 && b.is_empty()) {
            return Err("unsupported model ranges".into());
        }
        ends = (s.end, b.end);
        if i > 0 {
            let e = inline.next().ok_or("missing inline model")?;
            if key(e, b"model") != format!("*{i}").as_bytes() {
                return Err("unsupported inline model order".into());
            }
            let origin = key(e, b"origin");
            if !origin.is_empty() {
                let mut fields = std::str::from_utf8(origin)
                    .map_err(|_| "invalid inline origin")?
                    .split_ascii_whitespace();
                if !(0..3).all(|_| {
                    fields
                        .next()
                        .and_then(|v| v.parse::<f32>().ok())
                        .is_some_and(f32::is_finite)
                }) || fields.next().is_some()
                {
                    return Err(format!("invalid inline origin for *{i}"));
                }
            }
            // bake selects inline entities by non-origin brush presence.
            // Their baked surfaces already contain model-local coordinates.
            e.brushes.push(Vec::new());
        }
    }
    if ends != (surfaces, brushes) {
        return Err("unowned model geometry".into());
    }
    Ok(())
}

fn brushes<'a>(
    file: &ResourceArchive<'_>,
    world: &mut World,
    entity: &mut Entity<'a>,
    brushes: &[u8],
    count: usize,
    textures: &'a [u8],
) -> Result<(), String> {
    let sides = records::<8>(file, "SBrushSides", 65536)?;
    let mut end = 0;
    for (i, r) in brushes.as_chunks::<12>().0.iter().enumerate() {
        let range = span(r, 0, sides.len() / 8, "brush side")?;
        let contents = word(r, 8) as i32;
        if range.start != end || !(6..=255).contains(&range.len()) || contents & 0x100 != 0 {
            return Err(format!("unsupported collision brush {i}"));
        }
        end = range.end;
        let mut brush = Brush {
            mins: [f64::NEG_INFINITY; 3],
            maxs: [f64::INFINITY; 3],
            sides: Vec::new(),
        };
        let mut faces = Vec::new();
        for (j, id) in range.enumerate() {
            let side = &sides[id * 8..];
            let p = word(side, 0);
            let plane = *world
                .planes
                .planes()
                .get(p as usize)
                .ok_or("invalid brush plane")?;
            let t = word(side, 4);
            let flags = if (t as i32) < 0 {
                0
            } else {
                if t as usize >= textures.len() / TEX_SIZE {
                    return Err("invalid brush texture".into());
                }
                word(textures, t as usize * TEX_SIZE + 32) as i32
            };
            if i >= count {
                continue;
            }
            for k in 0..3 {
                match plane.normal[k] {
                    -1. => brush.mins[k] = -plane.distance,
                    1. => brush.maxs[k] = plane.distance,
                    _ => {}
                }
            }
            brush.sides.push(Side {
                plane_index: p as u16,
                plane,
                source: Some(j),
                winding: Vec::new(),
            });
            // Sky bounds still need the original brush material.
            let material = if (t as i32) >= 0 {
                textures[t as usize * TEX_SIZE + 40..(t as usize + 1) * TEX_SIZE]
                    .split(|&b| b == 0)
                    .next()
                    .unwrap()
            } else {
                b""
            };
            faces.push(Face {
                points: [[0.; 3]; 3],
                material,
                texture: [0.; 5],
                overrides: Some([contents, flags, 0]),
            });
        }
        if i < count {
            if (0..3).any(|k| {
                !brush.mins[k].is_finite()
                    || !brush.maxs[k].is_finite()
                    || brush.mins[k] > brush.maxs[k]
            }) {
                return Err(format!("missing or inverted axial bounds on brush {i}"));
            }
            entity.brushes.push(faces);
            world.brushes.push(brush);
            world.contents.push(contents);
        }
    }
    if end != sides.len() / 8 {
        return Err("unowned brush sides".into());
    }
    Ok(())
}

fn surfaces(
    world: &World,
    entries: &[u8],
    vertices: &[u8],
    indices: &[u8],
    textures: usize,
) -> Result<(), String> {
    let mut used = vec![false; vertices.len() / 44];
    for (i, r) in entries.as_chunks::<136>().0.iter().enumerate() {
        let t = word(r, 0);
        let v = span(r, 12, used.len(), "surface vertex")?;
        let ix = span(r, 20, indices.len() / 4, "surface index")?;
        if t as usize >= textures || used[v.clone()].contains(&true) {
            return Err(format!(
                "invalid texture or overlapping vertices at surface {i}"
            ));
        }
        used[v.clone()].fill(true);
        if word(r, 8) == 4 {
            if !v.is_empty() || !ix.is_empty() || word(r, 44) != u32::MAX || word(r, 112) != 0 {
                return Err(format!("invalid effect surface {i}"));
            }
            continue;
        }
        if word(r, 8) == 3 {
            if v.len() < 3
                || ix.is_empty()
                || !ix.len().is_multiple_of(3)
                || ix.clone().any(|j| word(indices, j * 4) as usize >= v.len())
                || word(r, 44) != u32::MAX
                || word(r, 112) != 0
                || word(r, 124) != 0
                || word(r, 104) != 0
                || word(r, 108) != 0
                || v.clone()
                    .any(|j| vector(vertices, 44 * j).iter().any(|x| !x.is_finite()))
            {
                return Err(format!("invalid triangle mesh {i}"));
            }
            continue;
        }
        if word(r, 8) == 2 {
            // Patches carry their own control grid, with no plane or triangle
            // list. Leave subdivision and lighting support to the baker.
            let [w, h] = [128, 132].map(|off| word(r, off) as usize);
            if ![w, h]
                .into_iter()
                .all(|n| (3..=65).contains(&n) && n % 2 == 1)
                || w * h != v.len()
                || !ix.is_empty()
                || v.clone().any(|j| {
                    vector(vertices, 44 * j)
                        .iter()
                        .any(|x| !x.is_finite() || x.abs() > 32768.)
                        || vector(vertices, 44 * j + 28).iter().any(|x| !x.is_finite())
                })
            {
                return Err(format!("invalid patch surface {i}"));
            }
            continue;
        }
        let p = word(r, 124);
        let plane = world
            .planes
            .planes()
            .get(p as usize)
            .ok_or("invalid surface plane")?;
        let normal = vector(r, 100);
        if !(0.999..=1.001).contains(&dot(normal, normal))
            || !(0.999..=1.001).contains(&dot(normal, plane.normal))
        {
            return Err("invalid surface normal".into());
        }
        if word(r, 40) != 0 {
            let alt = span(r, 28, used.len(), "alternate vertex")?;
            let triangles = span(r, 36, indices.len() / 4, "alternate index")?;
            if alt.len() < 3
                || used[alt.clone()].contains(&true)
                || !triangles.len().is_multiple_of(3)
                || triangles
                    .into_iter()
                    .any(|j| word(indices, 4 * j) as usize >= alt.len())
                || alt.clone().any(|j| {
                    vector(vertices, 44 * j)
                        .iter()
                        .any(|x| !x.is_finite() || x.abs() > 32768.)
                })
            {
                return Err(format!("invalid alternate geometry {i}"));
            }
            used[alt].fill(true);
        }
        if !(3..=257).contains(&v.len())
            || !(ix.len() == 3 * (v.len() - 2) || v.len() >= 4 && ix.len() == 3 * (v.len() - 1))
            || ix.clone().any(|j| word(indices, 4 * j) as usize >= v.len())
        {
            return Err(format!("invalid planar geometry at surface {i}"));
        }
        for j in v {
            let a = vector(vertices, 44 * j);
            let n = vector(vertices, 44 * j + 28);
            if a.iter().any(|x| !x.is_finite() || x.abs() > 32768.)
                // Shipped snapped faces deviate by up to 3/8 unit (Requiem).
                || plane.signed(a).abs() > 0.375
                || !(0.999..=1.001).contains(&dot(n, n))
            {
                return Err(format!("invalid planar vertex {j}"));
            }
        }
    }
    Ok(())
}

/// Repack the directory with the original stored bytes and metadata for every
/// unrelated lump. Old styles/grid may disappear, or be added for the first time.
fn write(
    bytes: &[u8],
    file: &ResourceArchive<'_>,
    baked: &[(&str, Vec<u8>)],
) -> Result<Vec<u8>, String> {
    let mut out = bytes[..20].to_vec();
    let mut previous = u32::MAX;
    let mut count = 0u32;
    let mut append = |record: &[u8], payload: &[u8]| -> Result<(), String> {
        let pos = out.len();
        if pos + 88 + payload.len() > FILE_LIMIT || count == 1024 {
            return Err("SLV output limit exceeded".into());
        }
        let link = if count == 0 {
            16
        } else {
            previous as usize + 72
        };
        out[link..link + 4].copy_from_slice(&(pos as u32).to_le_bytes());
        out.extend(&record[..64]);
        for value in [payload.len() as u32, (pos + 88) as u32, u32::MAX, previous] {
            out.extend(value.to_le_bytes());
        }
        out.extend(&record[80..88]);
        out.extend(payload);
        previous = pos as u32;
        count += 1;
        Ok(())
    };
    // Keep an existing bake in place when its entry set is unchanged.
    // The original interleaves SLighting and SGridPoints with other lumps.
    let lighting = ["SLighting", "SGridPoints", "SLStyles", "SLStyleData"];
    let same_set = lighting.iter().all(|name| {
        file.entries()
            .iter()
            .any(|e| e.name.eq_ignore_ascii_case(name.as_bytes()))
            == baked.iter().any(|(key, _)| key == name)
    });
    let mut offset = word(bytes, 16) as usize;
    for e in file.entries() {
        let record = &bytes[offset..offset + 88];
        offset = word(record, 72) as usize;
        if !same_set
            && lighting
                .iter()
                .any(|s| e.name.eq_ignore_ascii_case(s.as_bytes()))
        {
            continue;
        }
        if let Some((_, data)) = baked
            .iter()
            .find(|(name, _)| e.name.eq_ignore_ascii_case(name.as_bytes()))
        {
            if e.compression == 2 {
                let start = e.file_offset as usize;
                let stored = &bytes[start..start + e.stored_size as usize];
                // A relight often leaves the entire surface table intact.
                // Reuse a stream only after a bounded decode and full byte
                // comparison. Obsolete or damaged lighting can be replaced.
                if stored.len() >= 4
                    && word(stored, 0) as usize == data.len()
                    && matches!(file.read(e.name, data.len()), Ok(Some(old)) if old == *data)
                {
                    append(record, stored)?;
                } else {
                    append(record, &compress(data))?;
                }
            } else {
                append(record, data)?;
            }
        } else {
            let start = e.file_offset as usize;
            append(record, &bytes[start..start + e.stored_size as usize])?;
        }
    }
    for &(name, ref data) in baked {
        if same_set || matches!(name, "SSurfaces" | "SVertexes" | "STexInfo") {
            continue;
        }
        let mut record = [0; 88];
        record[..name.len()].copy_from_slice(name.as_bytes());
        record[84] = 2;
        append(&record, &compress(data))?;
    }
    out[12..16].copy_from_slice(&count.to_le_bytes());
    let check = open(&out)?;
    for (name, data) in baked {
        if lump(&check, name, data.len())? != *data {
            return Err(format!("{name} readback mismatch"));
        }
    }
    Ok(out)
}

#[test]
fn corrupt_control_uv_blocks_alternate_v51_grid_in_both_bakers() {
    let map = include_bytes!("../../trenchbroom/room.map");
    let bsp = super::compile_with_options(
        &parse_map(map).unwrap(),
        None,
        super::Stages::default(),
        super::BspOptions {
            format: Format::V51,
            legacy_bugs: true,
            lm_resolution: Some(8),
            ..Default::default()
        },
    )
    .unwrap();
    let file = open(&bsp).unwrap();
    let surfaces = lump(&file, "SSurfaces", FILE_LIMIT).unwrap();
    let patch = surfaces
        .as_chunks::<136>()
        .0
        .iter()
        .find(|s| word(*s, 8) == 2)
        .unwrap();
    let mut vertices = lump(&file, "SVertexes", FILE_LIMIT).unwrap();
    vertices[44 * word(patch, 12) as usize + 20] ^= 1;
    let damaged = write(&bsp, &file, &[("SVertexes", vertices)]).unwrap();
    for (volume, message) in [
        (None, "Patch lightmap miscount"),
        (Some(Default::default()), "Mesh lightmap miscount"),
    ] {
        let opts = crate::light::LightOptions {
            volume,
            ..Default::default()
        };
        relight_with_options(&bsp, opts, None).unwrap();
        let error = relight_with_options(&damaged, opts, None).unwrap_err();
        assert!(error.contains(message), "{error}");
    }
}

#[test]
fn reuse_only_matching_valid_lighting_streams() {
    let data = vec![b' '; 18];
    let mut bytes = super::pack(
        &[
            ("SHeader", Format::V51.header().to_vec()),
            ("SObjects", b"{}\n".to_vec()),
            ("SModels", vec![0; 56]),
            ("SLighting", data.clone()),
        ],
        crate::Workers::default(),
    )
    .unwrap();
    let file = open(&bytes).unwrap();
    let entry = file.find(b"SLighting").unwrap();
    let start = entry.file_offset as usize;
    assert_eq!(entry.stored_size, 7);
    // A different valid reference into the dictionary's leading spaces.
    let canonical = bytes.clone();
    bytes[start + 5..start + 7].copy_from_slice(&[0, 0x1f]);
    assert_ne!(bytes, canonical);
    let bake = |input: &[u8], pixels: Vec<u8>| {
        write(input, &open(input).unwrap(), &[("SLighting", pixels)]).unwrap()
    };
    assert_eq!(bake(&bytes, data.clone()), bytes);
    assert_ne!(bake(&bytes, vec![0; 18]), bytes);
    // A reference into the uninitialized tail must be replaced.
    bytes[start + 5..start + 7].fill(0xff);
    assert_eq!(bake(&bytes, data), canonical);
}

/// Bake planar faces, meshes and quadratic patches using only the BSP and SObjects.
pub fn relight(bytes: &[u8], extra_wide: bool, no_trace: bool) -> Result<Vec<u8>, String> {
    relight_with_textures(bytes, extra_wide, no_trace, None)
}

pub fn relight_with_textures(
    bytes: &[u8],
    extra_wide: bool,
    no_trace: bool,
    dir: Option<&std::path::Path>,
) -> Result<Vec<u8>, String> {
    relight_with_options(bytes, (extra_wide, no_trace).into(), dir)
}

pub fn relight_with_options(
    bytes: &[u8],
    options: crate::light::LightOptions,
    dir: Option<&std::path::Path>,
) -> Result<Vec<u8>, String> {
    relight_with_assets(bytes, options, dir.into())
}

pub fn relight_with_assets(
    bytes: &[u8],
    options: crate::light::LightOptions,
    assets: super::AssetPaths<'_>,
) -> Result<Vec<u8>, String> {
    let file = open(bytes)?;
    let mut names = HashSet::new();
    let mut regions = Vec::with_capacity(2 * file.entries().len() + 1);
    regions.push(0..20);
    let mut record = word(bytes, 16) as usize;
    for e in file.entries() {
        if !names.insert(e.name.to_ascii_lowercase()) {
            return Err("duplicate SLV entry".into());
        }
        regions.push(record..record + 88);
        record = word(bytes, record + 72) as usize;
        if e.stored_size > 0 {
            let start = e.file_offset as usize;
            regions.push(start..start + e.stored_size as usize);
        }
    }
    regions.sort_by_key(|r| r.start);
    if regions.windows(2).any(|w| w[0].end > w[1].start) {
        return Err("overlapping SPCK records or payloads".into());
    }
    // 0044c260 / 0044d090: disk records and compiled object text are the
    // entire input to the standalone pass. Restore source property precedence.
    let model = records::<56>(&file, "SModels", 1024)?;
    let text = lump(&file, "SObjects", TEXT_LIMIT)?;
    let format = Format::read(&file)?;
    model_bindings(&text, model.len() / 56, format)?;
    let mut entities = parse_map(&text[..text.len() - 1])?;
    for e in &entities {
        if !e.brushes.is_empty() || !e.patches.is_empty() {
            return Err("geometry in SObjects".into());
        }
    }
    let texture = format.expand(&lump(&file, "STexInfo", 32768 * TEX_SIZE)?, false)?;
    if texture.is_empty() {
        return Err("empty STexInfo".into());
    }
    let surface = records::<136>(&file, "SSurfaces", 0x20000)?;
    // Unknown kinds can repurpose planar geometry fields.
    for (i, r) in surface.as_chunks::<136>().0.iter().enumerate() {
        let kind = word(r, 8);
        if !matches!(kind, 1..=4) {
            return Err(format!("unsupported lighting surface {i} kind {kind}"));
        }
    }
    let vertex = records::<44>(&file, "SVertexes", 0x80000)?;
    let index = records::<4>(&file, "SIndexes", 0x80000)?;
    let brush = records::<12>(&file, "SBrushes", 8192)?;
    models(&model, &mut entities, surface.len() / 136, brush.len() / 12)?;
    for e in &mut entities {
        e.properties.reverse();
    }
    let mut world = World::default();
    planes(&file, &mut world, options.volume.is_some())?;
    let patch_leaves = tree(
        &file,
        &mut world,
        &model,
        &surface,
        brush.len() / 12,
        options
            .volume
            .is_some_and(|v| !v.trace_light && !v.no_stitching),
        format == Format::V50,
    )?;
    brushes(
        &file,
        &mut world,
        &mut entities[0],
        &brush,
        word(&model, 52) as usize,
        &texture,
    )?;
    surfaces(&world, &surface, &vertex, &index, texture.len() / TEX_SIZE)?;
    let level = RebuiltWorld {
        bounds: vec![Bounds::empty(); world.nodes.len()],
        world,
        faces: Vec::new(),
        portals: Vec::new(),
        clusters: 0,
        areas: 0,
        portal_areas: Default::default(),
    };
    let mut materials = (assets.textures.is_some() || assets.effectors.is_some())
        .then(|| super::materials::Materials::from_disk(assets, &texture, &surface, format))
        .transpose()?
        .unwrap_or_default();
    if format == Format::V51 && !options.no_trace_trees && !options.no_surface_trace {
        materials.generate_disk_trees(&texture, &surface)?;
    }
    let mut entries = vec![
        ("SModels", model),
        ("STexInfo", texture.clone()),
        ("SSurfaces", surface),
        ("SVertexes", vertex),
        ("SIndexes", index),
    ];
    // v51 volume LIGHT starts writing at the loaded style counts, even
    // with -tracelight. Portable and classic relights replace the tables.
    if options.legacy_bugs && options.volume.is_some() && file.find(b"SLStyles").is_some() {
        entries.push(("SLStyles", lump(&file, "SLStyles", 65_536 * 24)?));
        entries.push(("SLStyleData", lump(&file, "SLStyleData", 32 << 20)?));
    }
    if options.no_grid
        && let Some(data) = file
            .read(b"SGridPoints", 1 << 24)
            .map_err(|e| format!("SGridPoints: {e:?}"))?
    {
        entries.push(("SGridPoints", data));
    }
    crate::light::bake_with_materials(
        &mut entries,
        &entities,
        &level,
        options,
        &materials,
        format,
        crate::light::BakeSource::Archived(patch_leaves),
    )?;
    entries.retain(|(name, _)| *name != "SIndexes");
    if entries[1].1 != texture {
        let mut disk = lump(&file, "STexInfo", 32768 * TEX_SIZE)?;
        format.copy_baked_values(&mut disk, &entries[1].1);
        entries[1].1 = disk;
        write(bytes, &file, &entries[1..])
    } else {
        write(bytes, &file, &entries[2..])
    }
}
