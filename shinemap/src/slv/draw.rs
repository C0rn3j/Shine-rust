//! Unlit planar world surfaces for SBSP 50 and 51.
use super::{collision::words, materials::Materials};
use crate::{
    brush::{Point, cross, dot, sub},
    bsp::visible::RebuiltWorld,
    map::Face,
};
use std::{array::from_fn, collections::{BTreeMap, HashMap}};

#[derive(Default)]
pub(super) struct Draw {
    pub format: super::Format,
    pub legacy_bugs: bool,
    pub textures: Vec<u8>,
    // v50 resolves linked frames before applying SES to the source side.
    pub link_fields: HashMap<usize, [u8; 8]>,
    pub vertices: Vec<u8>,
    pub indices: Vec<u8>,
    pub surfaces: Vec<u8>,
    pub leaf_faces: Vec<u8>,
    pub fog: Vec<u8>,
    pub links: Vec<Vec<i32>>,
    pub side_textures: Vec<Vec<i32>>,
    // Per entity, brush and original face, before sorting axial sides.
    pub source_ids: Vec<Vec<Vec<i32>>>,
    pub patch_ids: Vec<Vec<i32>>,
    pub curve_ids: Vec<Vec<i32>>,
    // Non-origin inline brushes, in source order, aligned with source_ids.
    pub inline_brushes: Vec<Vec<crate::brush::Brush>>,
    pub scratch_edges: Vec<f32>,
}

// Axis table at 00463874: strict greatest dot product, ties Z, X, Y.
pub(super) fn projection(normal: Point, [s, t, angle, sx, sy]: [f32; 5]) -> [[f32; 4]; 2] {
    // SelectTextureAxisFromNormal reads the stored plane. A tiny
    // difference in the construction normal may become a tie here.
    let [x, y, z] = normal.map(|v| (v as f32).abs());
    let (a, b) = if z >= x.max(y) {
        (0, 1)
    } else if x >= y {
        (1, 2)
    } else {
        (0, 2)
    };
    let (sin, cos) = match angle {
        0. => (0., 1.),
        90. => (1., 0.),
        180. => (0., -1.),
        270. => (-1., 0.),
        _ => {
            // 004348f0 / 00438530: fsin uses the live angle, fcos
            // reloads radians after a float store. 1/180 is a float.
            let radians = f64::from(angle) * f64::from(1f32 / 180.) * std::f64::consts::PI;
            (radians.sin() as f32, f64::from(radians as f32).cos() as f32)
        }
    };
    let mut axes = [[0., 0., 0., s], [0., 0., 0., t]];
    for (row, (u, v, scale)) in axes.iter_mut().zip([(1., 0., sx), (0., -1., sy)]) {
        let divisor = if scale == 0. { 1. } else { scale };
        // The original rotates the two basis components, then divides
        // all three coordinates. A negative scale also negates zero.
        row[a] = cos * u - sin * v;
        row[b] = sin * u + cos * v;
        for component in &mut row[..3] {
            *component /= divisor;
        }
    }
    axes
}

// Texture lookup compares floats numerically, but disk records preserve
// the sign of zero from the first side that introduced the projection.
pub(super) fn texture_key(record: &[u8]) -> Vec<u8> {
    let mut key = record.to_vec();
    for word in key[..32].as_chunks_mut::<4>().0 {
        if *word == (-0f32).to_le_bytes() {
            word.fill(0);
        }
    }
    key
}

pub(super) fn floats(
    bytes: &mut Vec<u8>,
    values: impl IntoIterator<Item = f32>,
) -> Result<(), String> {
    for v in values {
        if !v.is_finite() {
            return Err("nonfinite surface component".into());
        }
        bytes.extend((if v == 0. { 0. } else { v }).to_le_bytes());
    }
    Ok(())
}

pub(super) fn texture_fields(flags: i32, value: i32) -> [i32; 2] {
    [
        flags,
        if flags & 1 != 0 && value == 0 {
            200
        } else {
            value
        },
    ]
}

// 00430fe0 clears unused power even for the default effector. Apply
// this after lookup: the source value still participates in interning.
// A fractional SES SurfLight can set the flag and then truncate to zero.
pub(super) fn brush_fields(source_flags: i32, flags: i32, value: i32) -> [i32; 2] {
    if flags & 1 == 0 {
        [flags, 0]
    } else if source_flags & 1 == 0 {
        [flags, value]
    } else {
        texture_fields(flags, value)
    }
}

impl Draw {
    // Applying an effector can change the first matching record. The
    // original linear search then finds the next duplicate on a later
    // lookup. Brush sides often have identical axes on opposite walls.
    pub(super) fn replace_fields(
        &mut self,
        unique: &mut HashMap<Vec<u8>, i32>,
        id: i32,
        fields: &[u8],
    ) {
        let start = id as usize * super::TEX_SIZE;
        let key = |record: &[u8]| {
            let mut k = texture_key(record);
            if self.format == super::Format::V51 {
                k[40..].make_ascii_lowercase();
            }
            k
        };
        let old = key(&self.textures[start..start + super::TEX_SIZE]);
        if unique.get(&old) == Some(&id) {
            unique.remove(&old);
            if let Some((next, _)) = self
                .textures
                .as_chunks::<{ super::TEX_SIZE }>()
                .0
                .iter()
                .enumerate()
                .skip(id as usize + 1)
                .find(|(_, r)| r[32..40] == old[32..40] && key(*r) == old)
            {
                unique.insert(old, next as i32);
            }
        }
        self.textures[start + 32..start + 40].copy_from_slice(fields);
        unique
            .entry(key(&self.textures[start..start + super::TEX_SIZE]))
            .and_modify(|first| *first = (*first).min(id))
            .or_insert(id);
    }

    // 0042f9b0 looks up the original flags before applying SES to the
    // stored record. An earlier NoLightmap side may therefore no longer
    // match the next source side.
    pub(super) fn source_texture(
        &mut self,
        unique: &mut HashMap<Vec<u8>, i32>,
        face: &Face<'_>,
        axes: [[f32; 4]; 2],
        fields: [i32; 3],
    ) -> Result<i32, String> {
        let mut record = self.texture(face, axes)?;
        let [_, flags, value] = face.overrides.unwrap_or_default();
        let [_, power] = brush_fields(fields[1], flags, value);
        record[36..40].copy_from_slice(&power.to_le_bytes());
        // The default power of 200 is applied *after* lookup. A second
        // zero-power light must miss even when the stored axes match.
        let mut lookup = texture_key(&record);
        lookup[32..36].copy_from_slice(&fields[1].to_le_bytes());
        lookup[36..40].copy_from_slice(&fields[2].to_le_bytes());
        // Explicit fog contents mark the texture *after* lookup, even
        // when an earlier solid side owns it or -nodetail drops the brush.
        // Later ordinary sides must no longer find that record.
        let fog = fields[0] & 0x80 != 0;
        if let Some(&id) = unique.get(&lookup) {
            if fog && fields[1] & 0x200000 == 0 {
                unique.remove(&lookup);
                let offset = id as usize * super::TEX_SIZE + 32;
                let flags = (fields[1] | 0x200000).to_le_bytes();
                self.textures[offset..offset + 4].copy_from_slice(&flags);
                lookup[32..36].copy_from_slice(&flags);
                unique.entry(lookup).or_insert(id);
            }
            return Ok(id);
        }
        if fog {
            record[32..36].copy_from_slice(&(flags | 0x200000).to_le_bytes());
        }
        let id = (self.textures.len() / super::TEX_SIZE) as i32;
        if id >= 32768 {
            return Err("too many texture records".into());
        }
        if self.format == super::Format::V50 && lookup[32..40] != record[32..40] {
            self.link_fields
                .insert(id as usize, lookup[32..40].try_into().unwrap());
        }
        lookup[32..40].copy_from_slice(&record[32..40]);
        unique.entry(lookup).or_insert(id);
        self.textures.extend(record);
        Ok(id)
    }

    pub(super) fn texture(&self, face: &Face<'_>, axes: [[f32; 4]; 2]) -> Result<Vec<u8>, String> {
        if face.material.is_empty() || face.material.len() > 63 || face.material.contains(&0) {
            return Err(format!(
                "invalid material name (expected 1–63 bytes): {}",
                String::from_utf8_lossy(face.material)
            ));
        }
        let [_, flags, value] = face.overrides.unwrap_or_default();
        let mut record = Vec::with_capacity(super::TEX_SIZE);
        for component in axes.into_iter().flatten() {
            if !component.is_finite() {
                return Err("nonfinite texture component".into());
            }
            record.extend(component.to_le_bytes());
        }
        words(&mut record, texture_fields(flags, value));
        record.extend(face.material);
        // v51 brush spelling and lookup key. Source patches restore their
        // own spelling on first insertion (see patch::intern).
        if self.format == super::Format::V51 {
            record[40..].make_ascii_lowercase();
        }
        record.resize(super::TEX_SIZE, 0);
        Ok(record)
    }
}

// Try alternating diagonals starting at each corner before a center fan.
fn triangulate(points: &mut Vec<Point>, legacy_bugs: bool) -> Result<Vec<i32>, String> {
    let n = points.len();
    let mut indices = Vec::new();
    for start in 0..n {
        indices.clear();
        let (mut lo, mut hi) = (start, start + n - 1);
        while hi > lo + 1 {
            let [a, b, c] = if (lo - start) == (start + n - 1 - hi) {
                hi -= 1;
                [hi + 1, lo, hi]
            } else {
                lo += 1;
                [hi, lo - 1, lo]
            }
            .map(|i| i % n);
            let v = cross(sub(points[b], points[a]), sub(points[c], points[a]));
            if dot(v, v) < 100. {
                break;
            }
            indices.extend([a as i32, b as i32, c as i32]);
        }
        if indices.len() == 3 * (n - 2) {
            return Ok(indices);
        }
    }
    indices.clear();
    let center = from_fn(|k| points.iter().map(|p| p[k]).sum::<f64>() / n as f64);
    for i in 0..n {
        let j = (i + 1) % n;
        let v = cross(sub(points[i], center), sub(points[j], center));
        if !legacy_bugs && dot(v, v) == 0. {
            continue;
        }
        indices.extend([n as i32, i as i32, j as i32]);
    }
    if indices.is_empty() {
        return Err("degenerate triangle fan".into());
    }
    points.push(center);
    Ok(indices)
}

impl Draw {
    // v51 keeps the first patch or model spelling on disk. Recreate
    // the same folded keys used by texture() when resuming registration.
    pub(super) fn texture_lookup(&self) -> HashMap<Vec<u8>, i32> {
        self.textures
            .as_chunks::<{ super::TEX_SIZE }>()
            .0
            .iter()
            .enumerate()
            .map(|(i, data)| {
                let mut key = texture_key(data);
                if self.format == super::Format::V51 {
                    key[40..].make_ascii_lowercase();
                }
                (key, i as i32)
            })
            .collect()
    }

    pub fn build(
        self,
        level: &RebuiltWorld,
        entities: &[crate::map::Entity<'_>],
        raw: &[Vec<Face<'_>>],
        materials: &Materials,
        textures: super::AssetPaths<'_>,
        options: super::BspOptions,
    ) -> Result<Self, String> {
        let world = &level.world;
        let entity = &entities[0];
        let source = &entity.brushes;
        let mut draw = Self {
            links: vec![Vec::new(); world.nodes.len()],
            ..self
        };
        let mut unique = draw.texture_lookup();
        let mut patch_ids = draw
            .patch_ids
            .first_mut()
            .map(std::mem::take)
            .unwrap_or_default();
        for (i, brush) in world.brushes.iter().enumerate() {
            super::patch::register_through(
                &mut draw,
                &mut unique,
                entity,
                &mut patch_ids,
                i,
                None,
            )?;
            let mut ids = vec![-1; brush.sides.len()];
            let mut ordered: Vec<_> = brush
                .sides
                .iter()
                .enumerate()
                .filter(|(_, s)| s.source.is_some())
                .collect();
            ordered.sort_by_key(|(_, s)| s.source);
            for (j, side) in ordered {
                let k = side.source.unwrap();
                let face = &source[i][k];
                let axes = projection(side.plane.normal, face.texture);
                let id = if let Some(ids) = draw.source_ids.first() {
                    if let Some(&id) = ids[i].get(k) {
                        id
                    } else {
                        // Terrain remaps the material after parsing.
                        draw.source_texture(
                            &mut unique,
                            face,
                            axes,
                            face.overrides.unwrap_or_default(),
                        )?
                    }
                } else {
                    draw.source_texture(
                        &mut unique,
                        face,
                        axes,
                        materials.defaults_for(&raw[i][k]),
                    )?
                };
                // ParseBrushSides registers even clip materials. Only
                // after winding construction does 0042fda0 clear the ID.
                if world.contents[i] & 0x30000 == 0 {
                    ids[j] = id;
                }
            }
            if let Some(first) = brush
                .sides
                .iter()
                .position(|s| s.source == Some(brush.bevel_source()))
            {
                for (j, side) in brush.sides.iter().enumerate() {
                    if side.source.is_none() {
                        ids[j] = ids[first];
                    }
                }
            }
            draw.side_textures.push(ids);
        }
        super::patch::register_through(
            &mut draw,
            &mut unique,
            entity,
            &mut patch_ids,
            usize::MAX,
            None,
        )?;
        if unique.len() > 32768 {
            return Err("too many texture records".into());
        }
        // 00432650 builds world patches before clipped brush surfaces.
        use super::fog::Surface;
        let patches =
            super::patch::prepared_with_ids(&entity.patches, &patch_ids, draw.curve_ids.first())?;
        let mut references = draw.links.iter().map(Vec::len).sum::<usize>();
        let mut edges = super::junction::Edges::new(options);
        let parts = super::fog::partition(level, source, patches, &mut draw.fog, options)?;
        for surface in &parts {
            match surface {
                Surface::Objects => (),
                Surface::Patch(piece) => edges.register_patch(&piece.patch)?,
                Surface::Face(visible) => edges.register(&visible.points)?,
            }
        }
        edges.finish()?;
        let check_overlaps = !options.allow_overlapping_faces && !options.legacy_bugs;
        let mut emitted_by_plane: BTreeMap<u16, Vec<EmittedFace>> = BTreeMap::new();
        for surface in parts {
            let visible = match surface {
                Surface::Objects => {
                    super::mesh::append(&mut draw, &mut unique, level, entities, textures)?;
                    super::effect::append(&mut draw, &mut unique, level, entities, materials)?;
                    references = draw.links.iter().map(Vec::len).sum();
                    continue;
                }
                Surface::Face(visible) => visible,
                Surface::Patch(piece) => {
                    edges.emitting_patch(draw.vertices.len());
                    super::patch::emit(
                        &mut draw,
                        &mut unique,
                        &piece,
                        Some(level),
                        &mut references,
                    )?;
                    continue;
                }
            };
            let side = &world.brushes[visible.brush].sides[visible.side];
            let mut back;
            let side = if visible.reverse {
                back = side.clone();
                back.plane_index ^= 1;
                back.plane = world.planes.planes()[back.plane_index as usize];
                &back
            } else {
                side
            };
            let texture = draw.side_textures[visible.brush][visible.side];
            let points = edges.split(&visible.points)?;
            if points.is_empty() {
                continue;
            }
            let index = (draw.surfaces.len() / 136) as i32;
            let before = references;
            // 0042acd0 / 0042c310 rebuild the winding from the snapped,
            // T-junction-repaired vertices before assigning leaf references.
            let winding: Vec<_> = points.iter().map(|v| v.position).collect();
            world.visit_winding(Some(side.plane_index), winding, |id, _| {
                references += 1;
                if references > 128000 {
                    return Err("too many leaf face references".into());
                }
                draw.links[id].push(index);
                Ok(())
            })?;
            if references == before && !options.legacy_bugs {
                continue;
            }
            let fog_grid = if visible.fog >= 0 {
                options.fog_tess
            } else {
                0
            };
            draw.emit(side, texture, &points, materials, fog_grid)?;
            if check_overlaps
                && let Some(record) = draw
                    .textures
                    .as_chunks::<{ super::TEX_SIZE }>()
                    .0
                    .get(texture as usize)
            {
                let flags = crate::spck::word(record, 32);
                let material = record[40..].split(|&b| b == 0).next().unwrap();
                let is_fog = world.contents[visible.brush] & 0x80 != 0 || flags & 0x400 != 0;
                if flags & 0x80 == 0 && !is_fog && !is_utility_texture(material) {
                    emitted_by_plane
                        .entry(side.plane_index)
                        .or_default()
                        .push(EmittedFace {
                            brush: visible.brush,
                            material: String::from_utf8_lossy(material).into_owned(),
                            points: points.iter().map(|v| v.position).collect(),
                        });
                }
            }
            let pos = index as usize * 136 + 4;
            draw.surfaces[pos..pos + 4].copy_from_slice(&visible.fog.to_le_bytes());
        }
        if check_overlaps {
            check_overlapping_faces(&emitted_by_plane, &world.planes)?;
        }
        edges.write_patch_edges(&mut draw.vertices);
        super::effect::append_flares(&mut draw, materials, 0, Some(level))?;
        if draw.surfaces.is_empty() {
            return Err("world has no drawable faces".into());
        }
        draw.scratch_edges = edges.scratch_edges;
        Ok(draw)
    }

    pub(super) fn emit(
        &mut self,
        side: &crate::brush::Side,
        texture: i32,
        polygon: &[super::junction::Vertex],
        materials: &Materials,
        fog_grid: u32,
    ) -> Result<(), String> {
        // A translated bevel can draw with record zero, whose projection
        // and image need not resemble any source face of this brush.
        let record = self
            .textures
            .as_chunks::<{ super::TEX_SIZE }>()
            .0
            .get(texture as usize)
            .ok_or("missing planar surface texture")?;
        let material = record[40..].split(|&b| b == 0).next().unwrap();
        let size = materials.size(material);
        let flags = crate::spck::word(record, 32);
        if polygon.len() > 256 {
            return Err("draw face exceeds 256 points".into());
        }
        let mut points: Vec<_> = polygon.iter().map(|v| v.position).collect();
        let indices = triangulate(&mut points, self.legacy_bugs)?;
        let first = self.vertices.len() / 44;
        let start = self.indices.len() / 4;
        if first + points.len() > 0x80000
            || start + indices.len() > 0x80000
            || self.surfaces.len() / 136 >= 0x20000
        {
            return Err("draw geometry exceeds v50 limits".into());
        }
        let normal = side
            .plane
            .normal
            .map(|v| if v.abs() < 1e-6 { 0. } else { v as f32 });
        let axes: [[f32; 4]; 2] =
            from_fn(|i| from_fn(|j| f32::from_bits(crate::spck::word(record, 16 * i + 4 * j))));
        let uv = |p: Point| -> [f64; 2] {
            from_fn(|i| {
                let [x, y, z, w] = axes[i].map(f64::from);
                // 004296f0 stores both texel and normalized coordinates
                // before subtracting the whole repeats shared by this face.
                // 0042989b adds Z, Y, X, then the offset. On tmm_ctf a
                // shift of 8800 nearly cancels Y; keep the low bits of X
                // through that cancellation, including at the f32 midpoint.
                let [a, b, c] = [x * p[0], y * p[1], z * p[2]];
                let texel = if w == 0. {
                    c + b + a + w
                } else {
                    use crate::extended::Wide;
                    Wide(c, 0.)
                        .add(Wide(b, 0.))
                        .add(Wide(a, 0.))
                        .add(Wide(w, 0.))
                        .stored()
                };
                f64::from(texel as f32 / size[i] as f32)
            })
        };
        let mut min = [f64::INFINITY; 2];
        for v in polygon.iter().filter(|v| v.interpolation.is_none()) {
            let st = uv(v.position);
            for k in 0..2 {
                min[k] = min[k].min(st[k].floor());
            }
        }
        for (i, p) in points.iter().enumerate() {
            if i == polygon.len() {
                let uv = super::fan_average::<4>(&self.vertices[first * 44..], 12);
                floats(&mut self.vertices, p.map(|v| v as f32))?;
                floats(&mut self.vertices, uv)?;
                floats(&mut self.vertices, normal)?;
                words(&mut self.vertices, [-1]);
                continue;
            }
            // 0042d3d0 interpolates the original face's normalized ST,
            // even when a patch contributes an off-plane split point.
            let normalized = |p| -> [f32; 2] {
                let st = uv(p);
                from_fn(|k| (st[k] - min[k]) as f32)
            };
            let st = if let Some((a, b, t)) = polygon.get(i).and_then(|v| v.interpolation) {
                let [a, b] = [a, b].map(normalized);
                from_fn(|k| {
                    let (x, y) = (f64::from(a[k]), f64::from(b[k]));
                    (x + (y - x) * t) as f32
                })
            } else {
                normalized(*p)
            };
            let edge = if flags & 0x200000 != 0 {
                polygon.get(i).map_or(0., |v| v.edge)
            } else {
                0.
            };
            floats(&mut self.vertices, p.map(|v| v as f32))?;
            floats(&mut self.vertices, [st[0], st[1], edge, 0.])?;
            floats(&mut self.vertices, normal)?;
            words(&mut self.vertices, [-1]);
        }
        let mut surface = [0i32; 34];
        surface[..7].copy_from_slice(&[
            texture,
            -1,
            1,
            first as i32,
            points.len() as i32,
            start as i32,
            indices.len() as i32,
        ]);
        surface[11] = -1;
        surface[25..28].copy_from_slice(&normal.map(|v| v.to_bits() as i32));
        surface[30] = 1;
        surface[31] = i32::from(side.plane_index);
        words(&mut self.indices, indices);
        let grid = materials.tess_grid(material, fog_grid);
        if grid != 0 {
            let spans = super::tess::append(&mut self.vertices, &mut self.indices, first, grid)?;
            surface[7..11].copy_from_slice(&spans);
        }
        words(&mut self.surfaces, surface);
        Ok(())
    }
}

struct EmittedFace {
    brush: usize,
    material: String,
    points: Vec<Point>,
}

fn is_utility_texture(material: &[u8]) -> bool {
    const UTILITY: &[&[u8]] = &[
        b"t00/clip",
        b"t00/trigger",
        b"t00/origin",
        b"t00/clgauge",
        b"t00/hint",
        b"t00/skip",
        b"t00/portal",
    ];
    UTILITY.iter().any(|u| material.eq_ignore_ascii_case(u))
}

fn signed_area_2d(poly: &[[f64; 2]]) -> f64 {
    let mut sum = 0.0;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum * 0.5
}

fn clip_convex_2d(subject: &[[f64; 2]], clipper: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut poly = subject.to_vec();
    for i in 0..clipper.len() {
        if poly.is_empty() {
            return poly;
        }
        let a = clipper[i];
        let b = clipper[(i + 1) % clipper.len()];
        let edge = |p: [f64; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        let mut next = Vec::with_capacity(poly.len() + 1);
        for j in 0..poly.len() {
            let p = poly[j];
            let q = poly[(j + 1) % poly.len()];
            let dp = edge(p);
            let dq = edge(q);
            if dp >= -1e-6 {
                next.push(p);
                if dq < -1e-6 {
                    let t = dp / (dp - dq);
                    next.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]);
                }
            } else if dq >= -1e-6 {
                let t = dp / (dp - dq);
                next.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]);
            }
        }
        poly = next;
    }
    poly
}

fn polygon_centroid_2d(poly: &[[f64; 2]]) -> [f64; 2] {
    let twice_area = signed_area_2d(poly) * 2.0;
    if twice_area.abs() < 1e-9 {
        let inv = 1.0 / poly.len() as f64;
        return [
            poly.iter().map(|p| p[0]).sum::<f64>() * inv,
            poly.iter().map(|p| p[1]).sum::<f64>() * inv,
        ];
    }
    let mut cx = 0.0;
    let mut cy = 0.0;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let cross = a[0] * b[1] - b[0] * a[1];
        cx += (a[0] + b[0]) * cross;
        cy += (a[1] + b[1]) * cross;
    }
    let scale = 1.0 / (3.0 * twice_area);
    [cx * scale, cy * scale]
}

fn check_overlapping_faces(
    emitted_by_plane: &BTreeMap<u16, Vec<EmittedFace>>,
    planes: &crate::brush::PlaneTable,
) -> Result<(), String> {
    let mut overlaps = Vec::new();
    for (&plane_index, group) in emitted_by_plane {
        if group.len() < 2 {
            continue;
        }
        let plane = planes.planes()[plane_index as usize];
        let ax = (0..3)
            .max_by(|&a, &b| plane.normal[a].abs().total_cmp(&plane.normal[b].abs()))
            .unwrap();
        let axes: Vec<usize> = (0..3).filter(|&k| k != ax).collect();
        let (u, v) = (axes[0], axes[1]);
        let inv_n = 1.0 / plane.normal[ax].abs();
        let projected: Vec<(Vec<[f64; 2]>, [f64; 4])> = group
            .iter()
            .map(|face| {
                let mut poly: Vec<[f64; 2]> = face.points.iter().map(|p| [p[u], p[v]]).collect();
                if signed_area_2d(&poly) < 0.0 {
                    poly.reverse();
                }
                let mut bb = [
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                ];
                for p in &poly {
                    bb[0] = bb[0].min(p[0]);
                    bb[1] = bb[1].max(p[0]);
                    bb[2] = bb[2].min(p[1]);
                    bb[3] = bb[3].max(p[1]);
                }
                (poly, bb)
            })
            .collect();
        for i in 0..group.len() {
            let (poly_a, bb_a) = &projected[i];
            if poly_a.len() < 3 {
                continue;
            }
            for j in i + 1..group.len() {
                if group[i].brush == group[j].brush {
                    continue;
                }
                let (poly_b, bb_b) = &projected[j];
                if poly_b.len() < 3
                    || bb_a[1] <= bb_b[0] + 0.05
                    || bb_b[1] <= bb_a[0] + 0.05
                    || bb_a[3] <= bb_b[2] + 0.05
                    || bb_b[3] <= bb_a[2] + 0.05
                {
                    continue;
                }
                let clipped = clip_convex_2d(poly_a, poly_b);
                if clipped.len() < 3 {
                    continue;
                }
                let area = signed_area_2d(&clipped).abs() * inv_n;
                if area <= 0.5 {
                    continue;
                }
                let [cu, cv] = polygon_centroid_2d(&clipped);
                let mut centroid = [0.0; 3];
                centroid[u] = cu;
                centroid[v] = cv;
                centroid[ax] = (plane.distance - plane.normal[u] * cu - plane.normal[v] * cv)
                    / plane.normal[ax];
                overlaps.push((
                    centroid,
                    group[i].brush,
                    group[i].material.as_str(),
                    group[j].brush,
                    group[j].material.as_str(),
                    area,
                ));
            }
        }
    }
    if overlaps.is_empty() {
        return Ok(());
    }
    use std::fmt::Write;
    let mut msg = format!(
        "found {} overlapping coplanar world face pair(s); use --allow-overlapping-faces to skip",
        overlaps.len()
    );
    for (c, ba, ma, bb, mb, area) in overlaps.iter().take(10) {
        write!(
            msg,
            "\n  at ({:.1}, {:.1}, {:.1}): brush {ba} ({ma}) vs brush {bb} ({mb}), area {area:.1}",
            c[0], c[1], c[2]
        )
        .unwrap();
    }
    if overlaps.len() > 10 {
        write!(msg, "\n  ... and {} more", overlaps.len() - 10).unwrap();
    }
    Err(msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restored_lookup_folds_v51_names_without_changing_disk_spelling() {
        use crate::slv::{Format, TEX_SIZE};
        for format in [Format::V50, Format::V51] {
            let mut draw = Draw {
                format,
                textures: vec![0; TEX_SIZE],
                ..Draw::default()
            };
            draw.textures[40..52].copy_from_slice(b"T04/WALL03C9");
            let mut lookup = draw.textures.clone();
            lookup[40..].make_ascii_lowercase();
            assert_eq!(
                draw.texture_lookup().contains_key(&lookup),
                format == Format::V51
            );
            assert_eq!(&draw.textures[40..52], b"T04/WALL03C9");
        }
    }

    #[test]
    fn fog_marks_shared_texture_after_lookup() {
        // Both Wine versions: the first explicit fog side changes a
        // previously shared solid record. The next plain lookup misses.
        for format in [super::super::Format::V50, super::super::Format::V51] {
            let mut draw = Draw {
                format,
                ..Default::default()
            };
            let mut unique = HashMap::new();
            for (contents, flags, expected) in [
                (1, 0, 0),
                (0x80, 0, 0),
                (0x80, 0, 1),
                (1, 0, 2),
                (1, 0x200000, 0),
            ] {
                let fields = [contents, flags, 0];
                let face = Face {
                    material: b"probe/wall",
                    points: [[0.; 3]; 3],
                    overrides: Some(fields),
                    texture: [0., 0., 0., 1., 1.],
                };
                let axes = projection([0., 0., 1.], face.texture);
                assert_eq!(
                    draw.source_texture(&mut unique, &face, axes, fields)
                        .unwrap(),
                    expected
                );
            }
            let flags: Vec<_> = draw
                .textures
                .as_chunks::<{ super::super::TEX_SIZE }>()
                .0
                .iter()
                .map(|texture| crate::spck::word(texture, 32))
                .collect();
            assert_eq!(flags, [0x200000, 0x200000, 0]);
        }
    }

    #[test]
    fn raw_emission_and_signed_texture_axes() {
        let face = Face {
            material: b"probe/light_001",
            points: [[0.; 3]; 3],
            overrides: Some([64, 1, 0]),
            texture: [0., 0., 0., -1., -1.],
        };
        let axes = projection([0., 0., 1.], face.texture);
        let mut draw = Draw::default();
        let mut unique = HashMap::new();
        for id in 0..2 {
            assert_eq!(
                draw.source_texture(&mut unique, &face, axes, [64, 1, 0])
                    .unwrap(),
                id
            );
        }
        assert_eq!(&draw.textures[4..8], &(-0f32).to_le_bytes());
        let positive = axes.map(|row| row.map(|v| if v == 0. { 0. } else { v }));
        assert_eq!(
            draw.source_texture(&mut unique, &face, positive, [64, 1, 200])
                .unwrap(),
            0
        );
        let axes = projection(
            [0., 0., 1.],
            [-1851., 215., 179.99998, 70711. / 100000., 1.],
        );
        assert_eq!(axes[0][1].to_bits(), (2.6904496e-7f32).to_bits());
    }

    #[test]
    fn texture_axes_rotation_scale_and_offsets() {
        let d = std::f64::consts::FRAC_1_SQRT_2;
        assert_eq!(
            projection([0., d + 1e-9, -d], [0.; 5]),
            [[1., 0., 0., 0.], [0., -1., 0., 0.]]
        );
        assert_eq!(
            projection([0., 0., -1.], [8., -2., 90., 2., -4.]),
            [[0., 0.5, 0., 8.], [-0.25, 0., 0., -2.]]
        );
        assert_eq!(
            projection([1., 0., 0.], [0.; 5]),
            [[0., 1., 0., 0.], [0., 0., -1., 0.]]
        );
        assert_eq!(
            projection([0., -1., 0.], [0.; 5]),
            [[1., 0., 0., 0.], [0., 0., -1., 0.]]
        );
        assert_eq!(
            projection([1., 1., 1.], [0.; 5]),
            [[1., 0., 0., 0.], [0., -1., 0., 0.]]
        );
    }

    #[test]
    fn alternating_indices_and_small_face_center() {
        let mut points = vec![[0., 0., 0.], [0., 16., 0.], [16., 16., 0.], [16., 0., 0.]];
        assert_eq!(triangulate(&mut points, false).unwrap(), [3, 0, 2, 2, 0, 1]);
        for p in &mut points {
            *p = p.map(|x| x / 16.);
        }
        assert_eq!(
            triangulate(&mut points, false).unwrap(),
            [4, 0, 1, 4, 1, 2, 4, 2, 3, 4, 3, 0]
        );
        assert_eq!(points[4], [0.5, 0.5, 0.]);
    }

    #[test]
    fn overlapping_coplanar_faces_detected_and_edge_sharing_allowed() {
        use crate::brush::{Plane, PlaneTable};
        let mut planes = PlaneTable::default();
        let (pi, _) = planes
            .intern(Plane {
                normal: [0., 1., 0.],
                distance: 256.,
            })
            .unwrap();
        let quad = |x0, x1, z0, z1| vec![[x0, 256., z0], [x1, 256., z0], [x1, 256., z1], [x0, 256., z1]];

        // Edge-sharing adjacent faces pass.
        let mut map = BTreeMap::new();
        map.insert(
            pi,
            vec![
                EmittedFace { brush: 0, material: "a".into(), points: quad(0., 16., 0., 16.) },
                EmittedFace { brush: 1, material: "b".into(), points: quad(16., 32., 0., 16.) },
            ],
        );
        assert!(check_overlapping_faces(&map, &planes).is_ok());

        // Same-brush faces pass.
        map.get_mut(&pi).unwrap()[1].brush = 0;
        map.get_mut(&pi).unwrap()[1].points = quad(8., 24., 0., 16.);
        assert!(check_overlapping_faces(&map, &planes).is_ok());

        // Overlapping faces from distinct brushes fail with centroid, brushes, materials, and flag hint.
        map.get_mut(&pi).unwrap()[1].brush = 1;
        let err = check_overlapping_faces(&map, &planes).unwrap_err();
        assert!(err.contains("overlapping coplanar"), "{err}");
        assert!(err.contains("--allow-overlapping-faces"), "{err}");
        assert!(err.contains("at (12.0, 256.0, 8.0)"), "{err}");
        assert!(err.contains("area 128.0"), "{err}");
    }

    #[test]
    fn utility_texture_filter_is_case_insensitive() {
        assert!(is_utility_texture(b"T00/CLIP"));
        assert!(is_utility_texture(b"t00/trigger"));
        assert!(is_utility_texture(b"T00/Portal"));
        assert!(!is_utility_texture(b"T05/FLOR03G0"));
    }
}
